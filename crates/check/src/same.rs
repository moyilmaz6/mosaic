use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use kiln_core::Node;
use kiln_pmtiles::Archive;

use crate::{Findings, SameArgs, tile_name};

const CHUNK: usize = 1 << 20;
// The one value two archives from different builds may differ in.
const BUILD_KEY: &str = "engine_build";

pub(crate) fn run(args: &SameArgs) -> Result<()> {
    let mut findings = Findings::default();
    match (args.a.is_dir(), args.b.is_dir()) {
        (true, true) => stores(&args.a, &args.b, &mut findings)?,
        (false, false) => archives(&args.a, &args.b, &mut findings)?,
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

fn archives(a: &Path, b: &Path, findings: &mut Findings) -> Result<()> {
    let (archive_a, archive_b) = (Archive::open(a)?, Archive::open(b)?);
    let (mut runs, mut tiles, mut bytes) = (0u64, 0u64, 0u64);
    let (mut tiles_a, mut tiles_b) = (archive_a.tiles(), archive_b.tiles());
    loop {
        let (ra, rb) = match (tiles_a.next(), tiles_b.next()) {
            (None, None) => break,
            (Some(ra), Some(rb)) => (ra, rb),
            (ra, _) => {
                let side = if ra.is_some() { "a" } else { "b" };
                findings.add(format_args!("after {runs} runs, {side} has more runs"));
                break;
            }
        };
        runs += 1;
        tiles += ra.1;
        bytes += ra.2.len() as u64;
        let at = tile_name(Node::from_tile_id(ra.0));
        if (ra.0, ra.1) != (rb.0, rb.1) {
            findings.add(format_args!(
                "{at}: a holds {} tiles, b starts {} with {} tiles",
                ra.1,
                tile_name(Node::from_tile_id(rb.0)),
                rb.1
            ));
        } else if ra.2 != rb.2 {
            let n = ra.2.len().min(rb.2.len());
            let byte = ra.2[..n].iter().zip(&rb.2[..n]).position(|(x, y)| x != y);
            findings.add(format_args!(
                "{at} (+{} tiles): first difference at byte {} (sizes {} and {})",
                ra.1 - 1,
                byte.unwrap_or(n),
                ra.2.len(),
                rb.2.len()
            ));
        }
    }

    let (mut meta_a, mut meta_b) = (archive_a.metadata().clone(), archive_b.metadata().clone());
    let build_differs = meta_a.remove(BUILD_KEY) != meta_b.remove(BUILD_KEY);
    let keys: BTreeSet<&String> = meta_a.keys().chain(meta_b.keys()).collect();
    for key in &keys {
        if meta_a.get(*key) != meta_b.get(*key) {
            findings.add(format_args!(
                "metadata {key}: a = {}, b = {}",
                meta_a
                    .get(*key)
                    .map_or("absent".to_owned(), ToString::to_string),
                meta_b
                    .get(*key)
                    .map_or("absent".to_owned(), ToString::to_string),
            ));
        }
    }
    let units = units(&archive_a, &archive_b, !build_differs, findings);
    println!(
        "same: compared {runs} runs ({tiles} tiles, {bytes} bytes), {units} keyed units and {} metadata \
         values of archive a; {BUILD_KEY} {} (the allowed difference)",
        keys.len(),
        if build_differs { "differs" } else { "is equal" },
    );
    Ok(())
}

// The key files, through the units they name: the same (tile, layer) rows with the same bytes, and
// the same keys when both archives come from one build (a unit key hashes the build id).
fn units(a: &Archive, b: &Archive, same_build: bool, findings: &mut Findings) -> u64 {
    let (mut ua, mut ub) = (a.units().peekable(), b.units().peekable());
    let mut count = 0;
    loop {
        let order = match (ua.peek(), ub.peek()) {
            (None, None) => break,
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(x), Some(y)) => (x.0, x.1).cmp(&(y.0, y.1)),
        };
        match order {
            std::cmp::Ordering::Less => {
                let (tile, layer, ..) = ua.next().expect("peeked");
                let at = tile_name(Node::from_tile_id(tile));
                findings.add(format_args!("{at} layer {layer}: key row only in a"));
            }
            std::cmp::Ordering::Greater => {
                let (tile, layer, ..) = ub.next().expect("peeked");
                let at = tile_name(Node::from_tile_id(tile));
                findings.add(format_args!("{at} layer {layer}: key row only in b"));
            }
            std::cmp::Ordering::Equal => {
                let ((tile, layer, key_a, bytes_a), (_, _, key_b, bytes_b)) =
                    (ua.next().expect("peeked"), ub.next().expect("peeked"));
                let at = tile_name(Node::from_tile_id(tile));
                count += 1;
                if bytes_a != bytes_b {
                    findings.add(format_args!("{at} layer {layer}: unit bytes differ"));
                } else if same_build && key_a != key_b {
                    findings.add(format_args!("{at} layer {layer}: unit keys differ"));
                }
            }
        }
    }
    count
}
