use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use kiln_core::report::{Counters, LayerReport, Run};
use kiln_core::{Bbox, ItemId, Node, ZoomRange};
use kiln_pmtiles::{Archive, ArchiveMeta, VectorLayer, join};
use kiln_settings::Profile;
use kiln_store::{Extent, Store};
use rayon::prelude::*;

use crate::item::{is_done, merge_counters};
use crate::plan::zoom_range;
use crate::{BakeCtx, BakeError, BakeOptions, Result, RuleSet, bake_item, plan, watch};

const ITEM_BYTES: usize = 12;

// Rules, plan (or the item list saved by an earlier run of the same run-hash), items, join, check; then `watch`.
pub fn run(opts: &BakeOptions, run: &mut Run) -> Result<()> {
    bake(opts, run)?;
    if opts.watch {
        watch::watch(opts, run)?;
    }
    Ok(())
}

pub(crate) fn bake(opts: &BakeOptions, run: &mut Run) -> Result<()> {
    let build = run.build();
    let (profile_text, profile, store, rules) = {
        let _stage = run.stage("bake.rules");
        let text = match &opts.profile {
            Some(path) => fs::read_to_string(path).map_err(io_err(path))?,
            None => Profile::DEFAULT_TOML.to_owned(),
        };
        let profile = Profile::load(opts.profile.as_deref())?;
        let store = Store::open(&opts.store)?;
        let rules = RuleSet::build(&profile, store.manifest())?;
        (text, profile, store, rules)
    };
    let zooms = zoom_range(opts, &rules);
    let profile_hash = *blake3::hash(profile_text.as_bytes()).as_bytes();
    let run_hash = run_hash(&build, &profile_hash, &store, zooms, opts.bbox);
    let base = match &opts.resources.work_dir {
        Some(dir) => dir.clone(),
        None => suffixed(&opts.out, ".work"),
    };
    let work = base.join(&run_hash.to_hex()[..32]);
    fs::create_dir_all(&work).map_err(io_err(&work))?;

    let items = {
        let _stage = run.stage("bake.plan");
        let saved = work.join("items");
        match load_items(&saved)? {
            Some(items) => items,
            None => {
                let items = plan(&store, &rules, opts);
                save_items(&saved, &items)?;
                items
            }
        }
    };

    let cache = if opts.cold {
        None
    } else {
        Archive::open(&opts.out).ok()
    };
    let mut ctx = BakeCtx {
        opts: opts.clone(),
        build,
        store,
        rules,
        cache,
        work: work.clone(),
    };
    {
        let _stage = run.stage("bake.items");
        let pending: Vec<ItemId> = items
            .iter()
            .copied()
            .filter(|&item| !is_done(&work, item))
            .collect();
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(opts.resources.threads())
            .build()?;
        let counters = pool.install(|| {
            pending
                .par_iter()
                .map(|&item| bake_item(&ctx, item))
                .try_reduce(Counters::new, |mut a, b| {
                    merge_counters(&mut a, &b);
                    Ok(a)
                })
        })?;
        run.add_counters(&counters);
    }
    ctx.cache = None;

    let meta = archive_meta(&profile, &ctx, zooms, profile_hash);
    if let Some(dir) = opts.out.parent() {
        fs::create_dir_all(dir).map_err(io_err(dir))?;
    }
    join(&work, &items, &meta, &opts.out, run)?;

    {
        let _stage = run.stage("bake.check");
        run.add_layers(layer_reports(&Archive::open(&opts.out)?, &ctx.rules));
    }
    fs::remove_dir_all(&work).map_err(io_err(&work))?;
    _ = fs::remove_dir(&base);
    Ok(())
}

fn run_hash(
    build: &[u8; 32],
    profile_hash: &[u8; 32],
    store: &Store,
    zooms: ZoomRange,
    bbox: Option<Bbox>,
) -> blake3::Hash {
    let mut h = blake3::Hasher::new();
    h.update(build);
    h.update(profile_hash);
    h.update(&store.manifest().merkle_root.to_le_bytes());
    h.update(&[zooms.min, zooms.max]);
    match bbox {
        None => _ = h.update(&[0]),
        Some(b) => {
            h.update(&[1]);
            for v in [b.min_lon, b.min_lat, b.max_lon, b.max_lat] {
                h.update(&v.to_bits().to_le_bytes());
            }
        }
    }
    h.finalize()
}

fn archive_meta(
    profile: &Profile,
    ctx: &BakeCtx,
    zooms: ZoomRange,
    profile_hash: [u8; 32],
) -> ArchiveMeta {
    let manifest = ctx.store.manifest();
    let bounds = ctx.opts.bbox.unwrap_or(match manifest.extent {
        Extent::Bbox(b) => b,
        Extent::Planet => Bbox {
            min_lon: -180.0,
            min_lat: -85.051_128_779_806_59,
            max_lon: 180.0,
            max_lat: 85.051_128_779_806_59,
        },
    });
    ArchiveMeta {
        name: profile.name.clone(),
        attribution: profile.attribution.clone(),
        layers: profile
            .layers
            .iter()
            .enumerate()
            .map(|(i, layer)| VectorLayer {
                id: layer.name.clone(),
                min_zoom: layer.min_zoom,
                max_zoom: layer.max_zoom.min(profile.max_zoom),
                fields: ctx
                    .rules
                    .layer_fields(i)
                    .iter()
                    .map(|(name, ty)| (name.clone(), ty.field_type().to_owned()))
                    .collect(),
            })
            .collect(),
        min_zoom: zooms.min,
        max_zoom: zooms.max,
        bounds,
        extra: match serde_json::to_value(&profile.metadata) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => unreachable!("a TOML table is a JSON object"),
        },
        engine_build: ctx.build,
        profile_hash,
        store_root: manifest.merkle_root,
    }
}

// Data unit sizes per (layer, zoom) from the key rows of the finished archive.
fn layer_reports(archive: &Archive, rules: &RuleSet) -> Vec<LayerReport> {
    let index: HashMap<&str, usize> = (0..rules.layer_count())
        .map(|l| (rules.layer_name(l), l))
        .collect();
    let mut sizes: BTreeMap<(usize, u8), Vec<u64>> = BTreeMap::new();
    for (tile_id, layer, _, bytes) in archive.units() {
        if let Some(&l) = index.get(layer) {
            sizes
                .entry((l, Node::from_tile_id(tile_id).z))
                .or_default()
                .push(bytes.len() as u64);
        }
    }
    sizes
        .into_iter()
        .map(|((layer, zoom), mut sizes)| {
            sizes.sort_unstable();
            LayerReport {
                layer: rules.layer_name(layer).to_owned(),
                zoom,
                units: sizes.len() as u64,
                bytes_total: sizes.iter().sum(),
                bytes_max: sizes[sizes.len() - 1],
                bytes_p99: sizes[(sizes.len() * 99).div_ceil(100) - 1],
            }
        })
        .collect()
}

fn load_items(path: &Path) -> Result<Option<Vec<ItemId>>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_err(path)(e)),
    };
    let (chunks, rest) = bytes.as_chunks::<ITEM_BYTES>();
    if !rest.is_empty() {
        let corrupt = io::Error::new(io::ErrorKind::InvalidData, "item list is truncated");
        return Err(io_err(path)(corrupt));
    }
    let u32_at = |b: &[u8; ITEM_BYTES], i: usize| {
        u32::from_le_bytes(b[i..i + 4].try_into().expect("4 bytes"))
    };
    Ok(Some(
        chunks
            .iter()
            .map(|b| ItemId {
                node: Node {
                    z: b[0],
                    x: u32_at(b, 4),
                    y: u32_at(b, 8),
                },
                start_zoom: b[1],
                end_zoom: b[2],
            })
            .collect(),
    ))
}

fn save_items(path: &Path, items: &[ItemId]) -> Result<()> {
    let mut bytes = Vec::with_capacity(items.len() * ITEM_BYTES);
    for item in items {
        bytes.extend_from_slice(&[item.node.z, item.start_zoom, item.end_zoom, 0]);
        bytes.extend_from_slice(&item.node.x.to_le_bytes());
        bytes.extend_from_slice(&item.node.y.to_le_bytes());
    }
    let tmp = suffixed(path, ".tmp");
    fs::write(&tmp, bytes).map_err(io_err(&tmp))?;
    fs::rename(&tmp, path).map_err(io_err(path))
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut s: OsString = path.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

pub(crate) fn io_err(path: &Path) -> impl FnOnce(io::Error) -> BakeError + '_ {
    move |source| BakeError::Io {
        path: path.to_path_buf(),
        source,
    }
}
