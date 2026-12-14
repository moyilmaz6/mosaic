use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kiln_core::{Counts, DatasetId, GeomKind};
use kiln_expr::{Frame, Saved};
use kiln_profile::Layer;
use kiln_store::{Column, Store, Value};
use tessera::{MAX_CLASSES, Views};

use crate::BakeError;
use crate::attrs::Columns;
use crate::bind::BoundProfile;
use crate::line::{fill_rows, row_key, split_key};
use crate::row::StoreRow;
use crate::rule::{LayerOut, LayerViews, NONE, Rule};

const MODES: [&str; 2] = ["accepted_by", "disputed_by"];

type Combo = (usize, Vec<String>);

struct Found {
    layer: usize,
    combos: Vec<Combo>,
    pairs: BTreeSet<(usize, usize)>,
}

// Every range's view code (every place's in a label layer) in every part, the view classes, a table per country; `parts[i]` is bound to `stores[i]`, and every part gets the same classes.
pub(crate) fn find(parts: &mut [BoundProfile<'_>], stores: &[Store]) -> Result<Views, BakeError> {
    let Some(first) = parts.first() else {
        return Ok(Views::new());
    };
    let with_views: Vec<usize> = (0..first.layers.len())
        .filter(|&li| first.layers[li].views.is_some())
        .collect();
    let mut found: Vec<Found> = Vec::new();
    for li in with_views {
        let mut combos: Vec<Combo> = Vec::new();
        let mut pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
        for (rules, store) in parts.iter_mut().zip(stores) {
            codes(rules, store, li, &mut combos, &mut pairs)?;
        }
        found.push(Found {
            layer: li,
            combos,
            pairs,
        });
    }
    let (head, rest) = parts.split_first_mut().expect("a part");
    let views = tables(&mut head.layers, &found)?;
    for rules in rest {
        for f in &found {
            rules.layers[f.layer] = head.layers[f.layer].clone();
        }
    }
    Ok(views)
}

fn codes(
    rules: &mut BoundProfile<'_>,
    store: &Store,
    li: usize,
    combos: &mut Vec<Combo>,
    pairs: &mut BTreeSet<(usize, usize)>,
) -> Result<(), BakeError> {
    let name = rules.layers[li].name.clone();
    let mut codes: BTreeMap<(DatasetId, usize), Arc<[u16]>> = BTreeMap::new();
    let bases = rules.layers[li].classes.len();
    for rule in rules.zooms.iter_mut().flatten() {
        if usize::from(rule.layer) != li {
            continue;
        }
        let line = rule.kind == GeomKind::Line;
        for src in &mut rule.sources {
            let ds = src.ds;
            let Some(d) = store.dataset(ds) else {
                continue;
            };
            for (k, shard) in src.shards.iter_mut().enumerate() {
                let view = shard.view;
                let [disputed, mode, countries] = Layer::VIEW_READS.map(|path| {
                    d.attribute(path).map_or(Column::Null, |a| match line {
                        true => view.tuple_column(a),
                        false => view.column(a),
                    })
                });
                let rows = match line {
                    true => view.tuple_count(),
                    false => view.features().len(),
                };
                let shard_codes = match codes.get(&(ds, k)) {
                    Some(c) => Arc::clone(c),
                    None => {
                        let c: Arc<[u16]> = (0..rows as u32)
                            .map(|t| code(&name, t, disputed, mode, countries, combos))
                            .collect::<Result<_, _>>()?;
                        codes.insert((ds, k), Arc::clone(&c));
                        c
                    }
                };
                shard.views = shard_codes;
            }
        }
        match line {
            true => bases_seen(rule, bases, &rules.layers[li], pairs),
            false => places_seen(rule, bases, &rules.layers[li], pairs),
        }
    }
    Ok(())
}

fn tables(layers: &mut [LayerOut], found: &[Found]) -> Result<Views, BakeError> {
    let mut named_by_layer: Vec<Vec<(String, usize, usize)>> = Vec::new();
    for f in found {
        let layer = &mut layers[f.layer];
        let bases = layer.classes.len();
        let base_names = layer.classes.clone();
        let mut named: Vec<(String, usize, usize)> = f
            .pairs
            .iter()
            .map(|&(b, c)| {
                let (mode, codes) = &f.combos[c];
                let name = format!("{}|{}|{}", base_names[b], MODES[*mode], codes.join(","));
                (name, b, c)
            })
            .collect();
        named.sort();
        layer
            .classes
            .extend(base_names.iter().map(|b| format!("{b}_disputed")));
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
        for (name, b, c) in &named {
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
        named_by_layer.push(named);
    }
    let countries: BTreeSet<&String> = found
        .iter()
        .flat_map(|f| f.combos.iter().flat_map(|(_, codes)| codes))
        .collect();
    let mut views = Views::new();
    for country in countries {
        let per_layer = views.entry(country.clone()).or_default();
        for (f, named) in found.iter().zip(&named_by_layer) {
            if named.is_empty() {
                continue;
            }
            let layer = &layers[f.layer];
            let table = named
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

fn places_seen(
    rule: &Rule<'_>,
    bases: usize,
    layer: &LayerOut,
    pairs: &mut BTreeSet<(usize, usize)>,
) {
    let (mut frame, saved, mut counts) = (Frame::new(), Saved::new(), Counts::default());
    let mut rows: Vec<(u32, u8, u16, u32)> = Vec::new();
    for (si, src) in rule.sources.iter().enumerate() {
        for (k, shard) in src.shards.iter().enumerate() {
            for row in 0..shard.view.features().len() as u32 {
                if shard.views.get(row as usize).is_none_or(|&c| c < 2) {
                    continue;
                }
                if let Some((prog, _)) = rule.select(shard, row, &mut frame, None, &mut counts) {
                    rows.push((prog, si as u8, k as u16, row));
                }
            }
        }
    }
    let mut cols = Columns::default();
    cols.fill(rule, &mut frame, &saved, &mut counts, rows.len(), |i| {
        let (prog, src, shard, row) = rows[i];
        let shard = &rule.sources[usize::from(src)].shards[usize::from(shard)];
        let f = shard.view.feature(row);
        let store = StoreRow::new(
            &shard.columns,
            row,
            f.fact,
            f.tiebreak,
            Some(f.id().0),
            rule.altitudes.as_deref(),
        );
        (prog, NONE, store)
    });
    for (i, &(_, src, shard, row)) in (0u32..).zip(&rows) {
        let Some(base) = cols.text(0, i).and_then(|v| {
            layer.classes[..bases]
                .iter()
                .position(|c| c.as_bytes() == v)
        }) else {
            continue;
        };
        let shard = &rule.sources[usize::from(src)].shards[usize::from(shard)];
        pairs.insert((base, usize::from(shard.views[row as usize]) - 2));
    }
}

// How many places of the label layers with views carry a perspective, per layer.
pub(crate) fn places_with_perspectives(rules: &BoundProfile<'_>) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    for (li, layer) in rules.layers.iter().enumerate() {
        if !layer.labels || layer.views.is_none() {
            continue;
        }
        let mut seen: BTreeSet<(DatasetId, usize)> = BTreeSet::new();
        let mut count = 0u64;
        for rule in rules.zooms.iter().flatten() {
            if usize::from(rule.layer) != li {
                continue;
            }
            for src in &rule.sources {
                for (k, shard) in src.shards.iter().enumerate() {
                    if seen.insert((src.ds, k)) {
                        count += shard.views.iter().filter(|&&c| c >= 2).count() as u64;
                    }
                }
            }
        }
        out.push((layer.name.clone(), count));
    }
    out
}

#[cfg(test)]
mod tests {
    use kiln_core::GeomKind;
    use tessera::{Kind, LayerInfo, Manifest};

    use super::*;

    fn layer(bases: usize) -> LayerOut {
        let names = ["country", "region"];
        LayerOut {
            name: "borders".to_owned(),
            kind: GeomKind::Line,
            labels: false,
            raised: None,
            min_zoom: 0,
            max_zoom: 6,
            classes: (0..bases)
                .map(|b| names.get(b).map_or(format!("c{b}"), |n| (*n).to_owned()))
                .collect(),
            disputed: BTreeMap::new(),
            views: Some(LayerViews::default()),
            spacing_px: None,
        }
    }

    fn combo(mode: usize, codes: &[&str]) -> Combo {
        (mode, codes.iter().map(|c| (*c).to_owned()).collect())
    }

    #[test]
    fn border_view_tables_follow_the_view_rule() {
        let mut layers = [layer(2)];
        let found = [Found {
            layer: 0,
            combos: vec![
                combo(0, &["IN"]),
                combo(1, &["CN", "PK"]),
                combo(0, &["XX"]),
            ],
            pairs: [(0, 0), (0, 1), (1, 1)].into(),
        }];
        let views = tables(&mut layers, &found).unwrap();
        let l = &layers[0];
        let (accepted, disputed, region) = (
            "country|accepted_by|IN",
            "country|disputed_by|CN,PK",
            "region|disputed_by|CN,PK",
        );
        assert_eq!(
            l.classes,
            [
                "country",
                "region",
                "country_disputed",
                "region_disputed",
                accepted,
                disputed,
                region
            ]
        );
        let no_view: BTreeMap<String, String> = [
            (accepted, "country_disputed"),
            (disputed, "country_disputed"),
            (region, "region_disputed"),
        ]
        .map(|(v, t)| (v.to_owned(), t.to_owned()))
        .into();
        assert_eq!(l.disputed, no_view);
        let lv = l.views.as_ref().unwrap();
        assert_eq!((lv.class(0, 0), lv.class(1, 1)), (Some(0), Some(3)));
        assert_eq!(
            (lv.class(0, 2), lv.class(0, 3), lv.class(1, 3)),
            (Some(4), Some(5), Some(6))
        );
        assert_eq!((lv.class(1, 2), lv.class(0, 4)), (None, None));

        let countries: Vec<&str> = views.keys().map(String::as_str).collect();
        assert_eq!(
            countries,
            ["CN", "IN", "PK", "XX"],
            "a country only hidden rows name still gets a table"
        );
        let shown = |country: &str, view: &str| views[country]["borders"][view].clone();
        let named = |c: &str| Some(c.to_owned());
        assert_eq!(shown("IN", accepted), named("country"));
        assert_eq!(shown("IN", disputed), named("country"));
        assert_eq!(shown("CN", accepted), None);
        assert_eq!(shown("CN", disputed), named("country_disputed"));
        assert_eq!(shown("PK", region), named("region_disputed"));
        assert_eq!(shown("XX", accepted), None);
        assert_eq!(shown("XX", region), named("region"));

        let mut manifest = Manifest::new(
            1,
            vec![LayerInfo {
                name: l.name.clone(),
                kind: Kind::Lines,
                min_zoom: l.min_zoom,
                max_zoom: l.max_zoom,
                classes: l.classes.clone(),
                disputed: l.disputed.clone(),
                spacing_px: None,
                cells: None,
            }],
        );
        manifest.views = views;
        assert!(manifest.to_json().is_ok());

        let full = |bases: usize, pairs: &[(usize, usize)]| {
            let found = [Found {
                layer: 0,
                combos: vec![combo(0, &["IN"]), combo(1, &["IN"])],
                pairs: pairs.iter().copied().collect(),
            }];
            tables(&mut [layer(bases)], &found)
        };
        assert!(full(127, &[(0, 0), (0, 1)]).is_ok());
        assert!(matches!(
            full(128, &[(0, 0)]),
            Err(BakeError::Classes { count: 257, .. })
        ));
    }
}
