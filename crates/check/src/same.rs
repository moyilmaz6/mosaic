use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use kiln_core::Node;
use kiln_pmtiles::Archive;
use mlt_core::{Decoder, Parser, PropKind, PropValue, TileLayer};

use crate::{Findings, SameArgs, tile_name};

const CHUNK: usize = 1 << 20;
// The one value two archives from different builds may differ in.
const BUILD_KEY: &str = "engine_build";

pub(crate) fn run(args: &SameArgs) -> Result<()> {
    let mut findings = Findings::default();
    match (args.a.is_dir(), args.b.is_dir()) {
        (true, true) => stores(&args.a, &args.b, &mut findings)?,
        (false, false) => archives(&args.a, &args.b, args.payload, &mut findings)?,
        _ => bail!(
            "{} and {} are not the same kind: two stores or two archives",
            args.a.display(),
            args.b.display()
        ),
    }
    findings.finish("same")
}

fn stores(a: &Path, b: &Path, findings: &mut Findings) -> Result<()> {
    let (files_a, files_b) = (files(a)?, files(b)?);
    let names: BTreeSet<&PathBuf> = files_a.keys().chain(files_b.keys()).collect();
    let mut bytes = 0u64;
    for name in &names {
        match (files_a.get(*name), files_b.get(*name)) {
            (Some(len), Some(_)) => {
                bytes += len;
                if let Some(at) = first_difference(&a.join(name), &b.join(name))
                    .with_context(|| format!("comparing {}", name.display()))?
                {
                    let (la, lb) = (files_a[*name], files_b[*name]);
                    findings.add(format_args!(
                        "{}: first difference at byte {at} (sizes {la} and {lb})",
                        name.display()
                    ));
                }
            }
            (Some(_), None) => findings.add(format_args!("{}: only in a", name.display())),
            _ => findings.add(format_args!("{}: only in b", name.display())),
        }
    }
    println!(
        "same: compared {} files, {bytes} bytes of store a, in {} and {}",
        names.len(),
        a.display(),
        b.display()
    );
    Ok(())
}

// Relative path -> size of every file below `root`; dot-entries (the work dir) are skipped.
fn files(root: &Path) -> Result<BTreeMap<PathBuf, u64>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let meta = entry.metadata()?;
            if meta.is_dir() {
                pending.push(entry.path());
            } else {
                found.insert(entry.path().strip_prefix(root)?.to_owned(), meta.len());
            }
        }
    }
    Ok(found)
}

fn first_difference(a: &Path, b: &Path) -> io::Result<Option<u64>> {
    let (mut file_a, mut file_b) = (File::open(a)?, File::open(b)?);
    let (mut buf_a, mut buf_b) = (vec![0; CHUNK], vec![0; CHUNK]);
    let mut offset = 0u64;
    loop {
        let na = fill(&mut file_a, &mut buf_a)?;
        let nb = fill(&mut file_b, &mut buf_b)?;
        let n = na.min(nb);
        if let Some(i) = buf_a[..n].iter().zip(&buf_b[..n]).position(|(x, y)| x != y) {
            return Ok(Some(offset + i as u64));
        }
        if na != nb {
            return Ok(Some(offset + n as u64));
        }
        if na == 0 {
            return Ok(None);
        }
        offset += n as u64;
    }
}

fn fill(reader: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

fn archives(a: &Path, b: &Path, payload: bool, findings: &mut Findings) -> Result<()> {
    let (archive_a, archive_b) = (Archive::open(a)?, Archive::open(b)?);
    let (mut tiles, mut bytes) = (0u64, 0u64);
    let (mut ta, mut tb) = (
        archive_a.each_tile().peekable(),
        archive_b.each_tile().peekable(),
    );
    loop {
        let order = match (ta.peek(), tb.peek()) {
            (None, None) => break,
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (Some(x), Some(y)) => x.0.cmp(&y.0),
        };
        match order {
            Ordering::Less => {
                let (id, _) = ta.next().expect("peeked");
                findings.add(format_args!(
                    "{}: only in a",
                    tile_name(Node::from_tile_id(id))
                ));
            }
            Ordering::Greater => {
                let (id, _) = tb.next().expect("peeked");
                findings.add(format_args!(
                    "{}: only in b",
                    tile_name(Node::from_tile_id(id))
                ));
            }
            Ordering::Equal => {
                let ((id, bytes_a), (_, bytes_b)) =
                    (ta.next().expect("peeked"), tb.next().expect("peeked"));
                tiles += 1;
                bytes += bytes_a.len() as u64;
                let at = tile_name(Node::from_tile_id(id));
                if payload {
                    if bytes_a != bytes_b {
                        let n = bytes_a.len().min(bytes_b.len());
                        let at_byte = bytes_a[..n]
                            .iter()
                            .zip(&bytes_b[..n])
                            .position(|(x, y)| x != y);
                        findings.add(format_args!(
                            "{at}: first difference at byte {} (sizes {} and {})",
                            at_byte.unwrap_or(n),
                            bytes_a.len(),
                            bytes_b.len()
                        ));
                    }
                } else if bytes_a != bytes_b {
                    match (decode(bytes_a), decode(bytes_b)) {
                        (Ok(la), Ok(lb)) => layers(&at, &la, &lb, findings),
                        (Err(e), _) => findings.add(format_args!("{at}: a does not decode: {e}")),
                        (_, Err(e)) => findings.add(format_args!("{at}: b does not decode: {e}")),
                    }
                }
            }
        }
    }
    let mut keys = 0;
    if !payload {
        keys = metadata(&archive_a, &archive_b, findings);
    }
    println!(
        "same ({}): compared {tiles} tiles ({bytes} bytes of archive a){}",
        if payload { "payload" } else { "logical" },
        if payload {
            String::new()
        } else {
            format!(" and {keys} metadata values; {BUILD_KEY} ignored")
        },
    );
    Ok(())
}

fn metadata(a: &Archive, b: &Archive, findings: &mut Findings) -> usize {
    let (mut meta_a, mut meta_b) = (a.metadata().clone(), b.metadata().clone());
    meta_a.remove(BUILD_KEY);
    meta_b.remove(BUILD_KEY);
    let keys: BTreeSet<&String> = meta_a.keys().chain(meta_b.keys()).collect();
    for key in &keys {
        if meta_a.get(*key) != meta_b.get(*key) {
            let show = |v: Option<&_>| v.map_or("absent".to_owned(), ToString::to_string);
            findings.add(format_args!(
                "metadata {key}: a = {}, b = {}",
                show(meta_a.get(*key)),
                show(meta_b.get(*key))
            ));
        }
    }
    keys.len()
}

fn decode(bytes: &[u8]) -> Result<Vec<TileLayer>> {
    let layers = Parser::with_max_size(u32::MAX).parse_layers(bytes)?;
    let mut decoder = Decoder::with_max_size(u32::MAX);
    layers
        .into_iter()
        .map(|layer| {
            layer
                .into_tile(&mut decoder)?
                .ok_or_else(|| anyhow::anyhow!("layer with an unknown tag"))
        })
        .collect()
}

// Reports the first difference per tile only, so one bad tile does not flood the output.
fn layers(at: &str, a: &[TileLayer], b: &[TileLayer], findings: &mut Findings) {
    let names = |l: &[TileLayer]| l.iter().map(|x| x.name().to_owned()).collect::<Vec<_>>();
    if names(a) != names(b) {
        findings.add(format_args!(
            "{at}: layers {:?} and {:?}",
            names(a),
            names(b)
        ));
        return;
    }
    for (la, lb) in a.iter().zip(b) {
        let name = la.name();
        if la.extent() != lb.extent() {
            findings.add(format_args!(
                "{at} layer {name}: extent {} and {}",
                la.extent().get(),
                lb.extent().get()
            ));
        } else if la.property_names() != lb.property_names()
            || !same_kinds(la.property_kinds(), lb.property_kinds())
        {
            findings.add(format_args!(
                "{at} layer {name}: columns {:?} {:?} and {:?} {:?}",
                la.property_names(),
                la.property_kinds(),
                lb.property_names(),
                lb.property_kinds()
            ));
        } else if la.feature_count() != lb.feature_count() {
            findings.add(format_args!(
                "{at} layer {name}: {} features and {}",
                la.feature_count(),
                lb.feature_count()
            ));
        } else if let Some((i, what)) = la
            .features()
            .iter()
            .zip(lb.features())
            .enumerate()
            .find_map(|(i, (fa, fb))| feature(la, fa, fb).map(|w| (i, w)))
        {
            findings.add(format_args!("{at} layer {name} feature {i}: {what}"));
        }
    }
}

fn feature(
    layer: &TileLayer,
    a: &mlt_core::TileFeature,
    b: &mlt_core::TileFeature,
) -> Option<String> {
    if a.id() != b.id() {
        return Some(format!("id {:?} and {:?}", a.id(), b.id()));
    }
    if a.geometry() != b.geometry() {
        return Some(format!(
            "geometry {:?} and {:?}",
            a.geometry(),
            b.geometry()
        ));
    }
    let column = a
        .properties()
        .iter()
        .zip(b.properties())
        .position(|(x, y)| !same_value(x, y))?;
    Some(format!(
        "property {}: {:?} and {:?}",
        layer.property_names()[column],
        a.properties()[column],
        b.properties()[column]
    ))
}

// Integers compare by value whatever their width: a column is INT_32 in a tile where it fits.
fn int_kind(k: PropKind) -> bool {
    matches!(
        k,
        PropKind::I8 | PropKind::U8 | PropKind::I32 | PropKind::U32 | PropKind::I64 | PropKind::U64
    )
}

fn same_kinds(a: &[PropKind], b: &[PropKind]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(&x, &y)| x == y || (int_kind(x) && int_kind(y)))
}

fn int(v: &PropValue) -> Option<Option<i128>> {
    Some(match *v {
        PropValue::I8(x) => x.map(i128::from),
        PropValue::U8(x) => x.map(i128::from),
        PropValue::I32(x) => x.map(i128::from),
        PropValue::U32(x) => x.map(i128::from),
        PropValue::I64(x) => x.map(i128::from),
        PropValue::U64(x) => x.map(i128::from),
        _ => return None,
    })
}

fn same_value(a: &PropValue, b: &PropValue) -> bool {
    match (int(a), int(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}
