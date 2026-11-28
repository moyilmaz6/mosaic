use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kiln_core::{Counts, DatasetId};
use kiln_expr::{Frame, Saved};
use kiln_profile::Layer;
use kiln_store::{Column, Store, Value};
use tessera::{MAX_CLASSES, Views};

use crate::BakeError;
use crate::attrs::Columns;
use crate::bind::BoundProfile;
use crate::line::{fill_rows, row_key, split_key};
use crate::rule::{LayerOut, LayerViews, Rule};

const MODES: [&str; 2] = ["accepted_by", "disputed_by"];

// A border's perspective: its mode (an index into MODES) and the countries it names, sorted.
type Combo = (usize, Vec<String>);

// One layer with views: its perspectives, and its view classes as (name, base class, perspective),
// sorted by name.
struct Found {
    layer: usize,
    combos: Vec<Combo>,
    named: Vec<(String, usize, usize)>,
}

// Before the first tile: every range's view code in the layers with views, their view classes, and
// one table per country named in any perspective.
pub(crate) fn find(rules: &mut BoundProfile<'_>, store: &Store) -> Result<Views, BakeError> {
    let mut found: Vec<Found> = Vec::new();
    for li in 0..rules.layers.len() {
        if rules.layers[li].views.is_none() {
            continue;
        }
        let name = rules.layers[li].name.clone();
        let mut combos: Vec<Combo> = Vec::new();
        let mut codes: BTreeMap<(DatasetId, usize), Arc<[u16]>> = BTreeMap::new();
        let mut pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
        let bases = rules.layers[li].classes.len();
        for rule in rules.zooms.iter_mut().flatten() {
            if usize::from(rule.layer) != li {
                continue;
            }
            for src in &mut rule.sources {
                let ds = src.ds;
                let Some(d) = store.dataset(ds) else {
                    continue;
                };
                for (k, shard) in src.shards.iter_mut().enumerate() {
                    let view = shard.view;
                    let [disputed, mode, countries] = Layer::VIEW_READS.map(|path| {
                        d.attribute(path)
                            .map_or(Column::Null, |a| view.tuple_column(a))
                    });
                    let shard_codes = match codes.get(&(ds, k)) {
                        Some(c) => Arc::clone(c),
                        None => {
                            let c: Arc<[u16]> = (0..view.tuple_count() as u32)
                                .map(|t| code(&name, t, disputed, mode, countries, &mut combos))
                                .collect::<Result<_, _>>()?;
                            codes.insert((ds, k), Arc::clone(&c));
                            c
                        }
                    };
                    shard.views = shard_codes;
                }
            }
            bases_seen(rule, bases, &rules.layers[li], &mut pairs);
        }
        let classes = &rules.layers[li].classes;
        let mut named: Vec<(String, usize, usize)> = pairs
            .iter()
            .map(|&(b, c)| {
                let (mode, codes) = &combos[c];
                let name = format!("{}|{}|{}", classes[b], MODES[*mode], codes.join(","));
                (name, b, c)
            })
            .collect();
        named.sort();
        found.push(Found {
            layer: li,
            combos,
            named,
        });
    }
    for f in &found {
        let layer = &mut rules.layers[f.layer];
        let bases = layer.classes.len();
        let base_names = layer.classes.clone();
        layer
            .classes
            .extend(base_names.iter().map(|b| format!("{b}_disputed")));
        let named = &f.named;
        let count = layer.classes.len() + named.len();
        if count > MAX_CLASSES {
            return Err(BakeError::Classes {
                layer: layer.name.clone(),
                count,
            });
        }
        let mut table = vec![None; (2 + f.combos.len()) * bases];
        for b in 0..bases {
            table[b] = Some(b as u8);
            table[bases + b] = Some((bases + b) as u8);
        }
        for (name, b, c) in named {
            table[(2 + c) * bases + b] = Some(layer.classes.len() as u8);
            layer
                .disputed
                .insert(name.clone(), format!("{}_disputed", base_names[*b]));
            layer.classes.push(name.clone());
        }
        layer.views = Some(LayerViews {
            bases,
            classes: table,
        });
    }
    let countries: BTreeSet<&String> = found
        .iter()
        .flat_map(|f| f.named.iter().flat_map(|&(_, _, c)| &f.combos[c].1))
        .collect();
    let mut views = Views::new();
    for country in countries {
        let per_layer = views.entry(country.clone()).or_default();
        for f in found.iter().filter(|f| !f.named.is_empty()) {
            let layer = &rules.layers[f.layer];
            let table = f
                .named
                .iter()
                .map(|(name, b, c)| {
                    let base = &layer.classes[*b];
                    let (mode, codes) = &f.combos[*c];
                    let shown = match (MODES[*mode], codes.contains(country)) {
                        ("accepted_by", true) | ("disputed_by", false) => Some(base.clone()),
                        ("accepted_by", false) => None,
                        _ => Some(format!("{base}_disputed")),
                    };
                    (name.clone(), shown)
                })
                .collect();
            per_layer.insert(layer.name.clone(), table);
        }
    }
    Ok(views)
}

// A range tuple's view code: 2 + its perspective's index in `combos`, else 1 where disputed, else 0.
fn code(
    layer: &str,
    t: u32,
    disputed: Column<'_>,
    mode: Column<'_>,
    countries: Column<'_>,
    combos: &mut Vec<Combo>,
) -> Result<u16, BakeError> {
    if let (Some(Value::Str(m)), Some(Value::List(list))) = (mode.get(t), countries.get(t)) {
        let mut codes: Vec<String> = list
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect();
        codes.sort_unstable();
        codes.dedup();
        if !codes.is_empty() {
            let m = MODES
                .iter()
                .position(|x| x.as_bytes() == m)
                .ok_or_else(|| BakeError::Mode {
                    layer: layer.to_owned(),
                    mode: String::from_utf8_lossy(m).into_owned(),
                })?;
            let combo = (m, codes);
            let i = match combos.iter().position(|c| *c == combo) {
                Some(i) => i,
                None => {
                    combos.push(combo);
                    combos.len() - 1
                }
            };
            return Ok(2 + i as u16);
        }
    }
    Ok(u16::from(matches!(
        disputed.get(t),
        Some(Value::Bool(true))
    )))
}

// The (base class, perspective) pairs of the rule's shown ranges with a perspective.
fn bases_seen(
    rule: &Rule<'_>,
    bases: usize,
    layer: &LayerOut,
    pairs: &mut BTreeSet<(usize, usize)>,
) {
    let (mut frame, saved, mut counts) = (Frame::new(), Saved::new(), Counts::default());
    let mut keys: Vec<u128> = Vec::new();
    for (si, src) in rule.sources.iter().enumerate() {
        for (k, shard) in src.shards.iter().enumerate() {
            for row in 0..shard.view.features().len() as u32 {
                let ranges = shard.view.ranges(row);
                if ranges
                    .iter()
                    .all(|r| shard.views.get(r.tuple as usize).is_none_or(|&c| c < 2))
                {
                    continue;
                }
                let Some((prog, _)) = rule.select(shard, row, &mut frame, None, &mut counts) else {
                    continue;
                };
                let stroke = if rule.stroke_rows { row } else { 0 };
                for r in ranges {
                    if shard.views.get(r.tuple as usize).is_some_and(|&c| c >= 2) {
                        keys.push(row_key(prog, si as u8, k as u16, stroke, r.tuple));
                    }
                }
            }
        }
    }
    keys.sort_unstable();
    keys.dedup();
    let mut cols = Columns::default();
    fill_rows(rule, &mut cols, &mut frame, &saved, &mut counts, &keys);
    for (i, &key) in (0u32..).zip(&keys) {
        if !cols.shown(i) {
            continue;
        }
        let Some(base) = cols.text(0, i).and_then(|v| {
            layer.classes[..bases]
                .iter()
                .position(|c| c.as_bytes() == v)
        }) else {
            continue;
        };
        let (_, src, shard, _, tuple) = split_key(key);
        let shard = &rule.sources[usize::from(src)].shards[usize::from(shard)];
        pairs.insert((base, usize::from(shard.views[tuple as usize]) - 2));
    }
}
