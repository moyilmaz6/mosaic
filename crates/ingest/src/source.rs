use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use arrow_schema::{DataType, Field, Fields, Schema};
use bytes::{Buf, Bytes};
use kiln_core::{Bbox, OvertureType};
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::{
    ArrowReaderMetadata, ArrowReaderOptions, ParquetRecordBatchReader,
    ParquetRecordBatchReaderBuilder,
};
use parquet::errors::ParquetError;
use parquet::file::metadata::RowGroupMetaData;
use parquet::file::reader::{ChunkReader, Length};
use parquet::file::statistics::Statistics;

use crate::attrs::AttrPath;
use crate::plan::PlannedFile;
use crate::remote::{Fetch, HttpFile, Prefetch, Remote};
use crate::{IngestError, Result, Source, io_error};

pub(crate) const BATCH_ROWS: usize = 8192;

// One Parquet file of the source, read through `Handle`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceFile {
    pub ty: OvertureType,
    pub location: Location,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Location {
    Local(PathBuf),
    Remote(String),
}

impl Location {
    pub fn name(&self) -> String {
        match self {
            Location::Local(path) => path.display().to_string(),
            Location::Remote(url) => url.clone(),
        }
    }
}

// Files of one type that may hold features in `bbox`; a remote source asks `remote::list_files`.
pub(crate) fn list_files(
    remote: &Remote,
    source: &Source,
    ty: OvertureType,
    bbox: Option<Bbox>,
) -> Result<Vec<SourceFile>> {
    let dir = match source {
        Source::Url(base) => return crate::remote::list_files(remote, base, ty, bbox),
        Source::Dir(dir) => dir
            .join(format!("theme={}", ty.theme()))
            .join(format!("type={}", ty.name())),
    };
    let none = || {
        IngestError::Source(format!(
            "{}: no parquet files; `source` must be a theme=*/type=* directory or a release's STAC root",
            dir.display()
        ))
    };
    if !dir.is_dir() {
        return Err(none());
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(&dir).map_err(io_error(&dir))? {
        let path = entry.map_err(io_error(&dir))?.path();
        if path.extension().is_some_and(|e| e == "parquet") {
            paths.push(path);
        }
    }
    if paths.is_empty() {
        return Err(none());
    }
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let bytes = fs::metadata(&path).map_err(io_error(&path))?.len();
            Ok(SourceFile {
                ty,
                location: Location::Local(path),
                bytes,
            })
        })
        .collect()
}

// A source file with its footer read once; strings and binaries read as views of the pages, the key columns as dictionaries.
pub(crate) struct OpenFile {
    pub file: SourceFile,
    meta: ArrowReaderMetadata,
    pub remote: Arc<Remote>,
}

impl OpenFile {
    pub fn open(file: SourceFile, key: &[AttrPath], remote: &Arc<Remote>) -> Result<OpenFile> {
        let handle = Handle::open(&file, remote)?;
        let plain = ArrowReaderMetadata::load(
            &handle,
            ArrowReaderOptions::new().with_skip_arrow_metadata(true),
        )?;
        let fields: Fields = plain
            .schema()
            .fields()
            .iter()
            .map(|f| {
                let tails: Vec<&[String]> = key
                    .iter()
                    .filter(|p| p.root == *f.name())
                    .map(|p| p.tail.as_slice())
                    .collect();
                dictionary(f, &tails)
            })
            .collect();
        let schema = Schema::new_with_metadata(fields, plain.schema().metadata().clone());
        let meta = ArrowReaderMetadata::try_new(
            Arc::clone(plain.metadata()),
            ArrowReaderOptions::new().with_schema(Arc::new(schema)),
        )?;
        Ok(OpenFile {
            file,
            meta,
            remote: Arc::clone(remote),
        })
    }

    pub fn http(&self) -> Option<HttpFile> {
        match &self.file.location {
            Location::Remote(url) => Some(HttpFile::new(url, self.file.bytes, &self.remote)),
            Location::Local(_) => None,
        }
    }

    pub fn fetch(&self, http: HttpFile, rg: usize, mask: &ProjectionMask) -> Fetch {
        Fetch::new(
            http,
            self.chunks(rg, mask),
            self.chunks(rg, &ProjectionMask::all()),
        )
    }

    pub fn row_groups(&self) -> &[RowGroupMetaData] {
        self.meta.metadata().row_groups()
    }

    // Unknown statistics keep the row group.
    pub fn overlaps(&self, rg: usize, bbox: &Bbox) -> bool {
        let rg = &self.row_groups()[rg];
        let stat = |name: &str, max: bool| -> Option<f64> {
            let col = rg
                .columns()
                .iter()
                .find(|c| c.column_path().parts() == ["bbox", name])?;
            match col.statistics()? {
                Statistics::Double(s) => if max { s.max_opt() } else { s.min_opt() }.copied(),
                Statistics::Float(s) => {
                    if max { s.max_opt() } else { s.min_opt() }.map(|v| f64::from(*v))
                }
                _ => None,
            }
        };
        let outside = stat("xmin", false).is_some_and(|v| v > bbox.max_lon)
            || stat("xmax", true).is_some_and(|v| v < bbox.min_lon)
            || stat("ymin", false).is_some_and(|v| v > bbox.max_lat)
            || stat("ymax", true).is_some_and(|v| v < bbox.min_lat);
        !outside
    }

    // The leaf columns under dotted paths (lists and maps are transparent), and which paths exist.
    pub fn mask<'a>(&self, paths: impl Iterator<Item = &'a str>) -> (ProjectionMask, Vec<bool>) {
        let fields = self.meta.schema().fields();
        let mut leaves = Vec::new();
        let found = paths
            .map(|path| {
                let names: Vec<&str> = path.split('.').collect();
                let mut first = 0;
                fields.iter().any(|f| {
                    let hit = f.name() == names[0]
                        && mark(f.data_type(), &names[1..], first, &mut leaves);
                    first += leaf_count(f.data_type());
                    hit
                })
            })
            .collect();
        let mask = ProjectionMask::leaves(self.meta.parquet_schema(), leaves);
        (mask, found)
    }

    // The byte ranges of row group `rg`'s masked column chunks.
    pub fn chunks(&self, rg: usize, mask: &ProjectionMask) -> Vec<Range<u64>> {
        self.row_groups()[rg]
            .columns()
            .iter()
            .enumerate()
            .filter(|&(leaf, _)| mask.leaf_included(leaf))
            .map(|(_, c)| {
                let (start, len) = c.byte_range();
                start..start + len
            })
            .collect()
    }

    // Record batches of one row group with the masked columns; a remote file with nothing fetched fetches it here.
    pub fn read(
        &self,
        rg: usize,
        mask: ProjectionMask,
        fetched: Option<Fetched>,
    ) -> Result<ParquetRecordBatchReader> {
        let handle = match self.http() {
            Some(http) => {
                let fetched = match fetched {
                    Some(fetched) => fetched,
                    None => Fetched(self.fetch(http.clone(), rg, &mask).run()?),
                };
                Handle::Fetched(http, fetched)
            }
            None => Handle::open(&self.file, &self.remote)?,
        };
        Ok(
            ParquetRecordBatchReaderBuilder::new_with_metadata(handle, self.meta.clone())
                .with_projection(mask)
                .with_row_groups(vec![rg])
                .with_batch_size(BATCH_ROWS)
                .build()?,
        )
    }
}

// The field with every string read as Utf8View and every binary as BinaryView, at any depth.
fn viewed(f: &Field) -> Field {
    let dt = match f.data_type() {
        DataType::Utf8 => DataType::Utf8View,
        DataType::Binary => DataType::BinaryView,
        DataType::Struct(fields) => DataType::Struct(fields.iter().map(|c| viewed(c)).collect()),
        DataType::List(item) => DataType::List(Arc::new(viewed(item))),
        DataType::Map(entries, sorted) => DataType::Map(Arc::new(viewed(entries)), *sorted),
        other => other.clone(),
    };
    f.clone().with_data_type(dt)
}

// The field viewed, with the Utf8 leaves at `paths` below it read as dictionaries.
fn dictionary(f: &Field, paths: &[&[String]]) -> Field {
    let dt = match f.data_type() {
        DataType::Utf8 if paths.iter().any(|p| p.is_empty()) => {
            DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8))
        }
        DataType::Struct(fields) if !paths.is_empty() => DataType::Struct(
            fields
                .iter()
                .map(|c| {
                    let below: Vec<&[String]> = paths
                        .iter()
                        .filter_map(|p| p.split_first())
                        .filter(|(name, _)| *name == c.name())
                        .map(|(_, rest)| rest)
                        .collect();
                    dictionary(c, &below)
                })
                .collect(),
        ),
        _ => return viewed(f),
    };
    f.clone().with_data_type(dt)
}

fn leaf_count(dt: &DataType) -> usize {
    match dt {
        DataType::Struct(fields) => fields.iter().map(|f| leaf_count(f.data_type())).sum(),
        DataType::List(item) | DataType::LargeList(item) | DataType::Map(item, _) => {
            leaf_count(item.data_type())
        }
        _ => 1,
    }
}

fn mark(dt: &DataType, names: &[&str], first: usize, leaves: &mut Vec<usize>) -> bool {
    let Some((name, rest)) = names.split_first() else {
        leaves.extend(first..first + leaf_count(dt));
        return true;
    };
    match dt {
        DataType::Struct(fields) => {
            let mut at = first;
            fields.iter().any(|f| {
                let hit = f.name() == name && mark(f.data_type(), rest, at, leaves);
                at += leaf_count(f.data_type());
                hit
            })
        }
        DataType::List(item) | DataType::LargeList(item) => {
            mark(item.data_type(), names, first, leaves)
        }
        _ => false,
    }
}

// Row groups of remote files fetched ahead of map, in the order map is expected to read them.
pub(crate) struct Prefetcher {
    // (plan file, row group) to its fetch.
    index: HashMap<(usize, usize), usize>,
    pool: Prefetch,
    // Bytes the fetched row groups may hold: `cap` when some file is remote, else 0.
    pub reserved: u64,
}

impl Prefetcher {
    pub fn new(
        files: &[PlannedFile],
        order: impl IntoIterator<Item = (usize, usize)>,
        cap: u64,
    ) -> Prefetcher {
        let mut index = HashMap::new();
        let mut fetches = Vec::new();
        for (f, rg) in order {
            let file = &files[f];
            let Some(http) = file.open.http() else {
                continue;
            };
            index.insert((f, rg), fetches.len());
            fetches.push(file.open.fetch(http, rg, &file.mask));
        }
        let reserved = if fetches.is_empty() { 0 } else { cap };
        Prefetcher {
            index,
            pool: Prefetch::new(fetches, reserved),
            reserved,
        }
    }

    // None for a row group of a local file.
    pub fn take(&self, f: usize, rg: usize) -> Result<Option<Fetched>> {
        self.index
            .get(&(f, rg))
            .map(|&i| self.pool.take(i).map(Fetched))
            .transpose()
    }
}

// Ranges of a remote file in memory: each one's start and bytes, by start.
pub(crate) struct Fetched(Vec<(u64, Bytes)>);

impl Fetched {
    // The bytes from `start` to the end of the range holding it.
    fn tail(&self, start: u64) -> Option<Bytes> {
        let i = self
            .0
            .partition_point(|(s, _)| *s <= start)
            .checked_sub(1)?;
        let (s, bytes) = &self.0[i];
        let at = (start - s) as usize;
        (at < bytes.len()).then(|| bytes.slice(at..))
    }

    fn get(&self, start: u64, length: usize) -> Option<Bytes> {
        self.tail(start)
            .filter(|b| b.len() >= length)
            .map(|b| b.slice(..length))
    }
}

// The one handle type parquet reads a source file through: a local file, a remote one by range
// requests (two for the footer, both through the cache), or a remote one's fetched ranges.
pub(crate) enum Handle {
    Local(File),
    Remote(HttpFile),
    Fetched(HttpFile, Fetched),
}

const FOOTER_TAIL: u64 = 8;

impl Handle {
    fn open(file: &SourceFile, remote: &Arc<Remote>) -> Result<Handle> {
        Ok(match &file.location {
            Location::Local(path) => Handle::Local(File::open(path).map_err(io_error(path))?),
            Location::Remote(url) => Handle::Remote(HttpFile::new(url, file.bytes, remote)),
        })
    }
}

impl Length for Handle {
    fn len(&self) -> u64 {
        match self {
            Handle::Local(f) => f.len(),
            Handle::Remote(h) | Handle::Fetched(h, _) => h.len,
        }
    }
}

impl ChunkReader for Handle {
    type T = Box<dyn Read + Send>;

    fn get_read(&self, start: u64) -> parquet::errors::Result<Self::T> {
        Ok(match self {
            Handle::Local(f) => Box::new(f.get_read(start)?),
            Handle::Fetched(_, fetched) if let Some(bytes) = fetched.tail(start) => {
                Box::new(bytes.reader())
            }
            Handle::Remote(h) if start + FOOTER_TAIL == h.len => {
                let tail = h.read_cached(start, FOOTER_TAIL as usize);
                Box::new(tail.map_err(remote_error)?.reader())
            }
            Handle::Remote(h) | Handle::Fetched(h, _) => Box::new(h.reader(start)),
        })
    }

    fn get_bytes(&self, start: u64, length: usize) -> parquet::errors::Result<Bytes> {
        match self {
            Handle::Local(f) => f.get_bytes(start, length),
            Handle::Fetched(_, fetched) if let Some(bytes) = fetched.get(start, length) => {
                Ok(bytes)
            }
            Handle::Remote(h) => h.read_cached(start, length).map_err(remote_error),
            Handle::Fetched(h, _) => h.read(start, length).map(Bytes::from).map_err(remote_error),
        }
    }
}

fn remote_error(e: IngestError) -> ParquetError {
    ParquetError::External(Box::new(e))
}
