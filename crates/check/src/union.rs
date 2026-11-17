use std::fmt::Write as _;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::Overlay;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::i_float::int::point::IntPoint;
use kiln_bake::{BakeOptions, RuleSet, Scratch, UnitInspect, inspect_unit, plan};
use kiln_core::report::Counters;
use kiln_core::{GeomKind, ItemId, Node, Resources, ZoomRange};
use kiln_geom::{Lines, RingGroups, Rings, is_valid};
use kiln_settings::Profile;
use kiln_store::Store;

use crate::{Findings, UnionArgs, tile_name};

// Placeholder: symmetric-difference area allowed per group, in tile extent units squared.
const AREA_TOLERANCE: f64 = 1.0;

type Shapes = Vec<Vec<Vec<IntPoint<i32>>>>;

struct Totals {
    units: u64,
    groups: u64,
    dropped: u64,
}

pub(crate) fn run(args: &UnionArgs) -> Result<()> {
    let store = Store::open(&args.store)?;
    let profile = Profile::load(args.profile.as_deref())?;
    let rules = RuleSet::build(&profile, store.manifest())?;
    let zooms = args.zooms.unwrap_or(ZoomRange {
        min: 0,
        max: profile.max_zoom,
    });
    let layers = polygon_layers(&profile, &args.layers)?;
    let opts = BakeOptions {
        store: args.store.clone(),
        out: PathBuf::new(),
        profile: args.profile.clone(),
        zooms: Some(zooms),
        bbox: None,
        cold: true,
        watch: false,
        resources: Resources::default(),
    };

    let mut scratch = Scratch::default();
    let mut findings = Findings::default();
    let mut totals = Totals {
        units: 0,
        groups: 0,
        dropped: 0,
    };
    for item in plan(&store, &rules, &opts) {
        for tile in tiles(item, zooms) {
            for &layer in &layers {
                let Some(rule) = rules.rule(layer, tile.z) else {
                    continue;
                };
                let mut inspect = UnitInspect {
                    kind: GeomKind::Polygon,
                    ids: Vec::new(),
                    rings: Rings::default(),
                    lines: Lines::default(),
                    points: Vec::new(),
                    groups: RingGroups::default(),
                };
                inspect_unit(&store, rule, tile, &mut scratch, &mut inspect);
                if inspect.groups.groups.is_empty() {
                    continue;
                }
                totals.units += 1;
                let name = rules.layer_name(layer);
                check_unit(
                    name,
                    tile,
                    &inspect.groups,
                    &args.corpus,
                    &mut totals,
                    &mut findings,
                )?;
            }
        }
    }

    println!(
        "union: compared {} groups in {} units of {} layers, zooms {}..{}; ours dropped {} groups as invalid",
        totals.groups,
        totals.units,
        layers.len(),
        zooms.min,
        zooms.max,
        totals.dropped
    );
    findings.finish("union")
}

fn polygon_layers(profile: &Profile, names: &[String]) -> Result<Vec<usize>> {
    if let Some(name) = names
        .iter()
        .find(|n| !profile.layers.iter().any(|l| l.name == **n))
    {
        bail!("the profile has no layer named {name}");
    }
    Ok(profile
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| names.is_empty() || names.contains(&l.name))
        .filter(|(_, l)| {
            l.datasets
                .first()
                .is_some_and(|d| d.kind == GeomKind::Polygon)
        })
        .map(|(i, _)| i)
        .collect())
}

fn tiles(item: ItemId, zooms: ZoomRange) -> impl Iterator<Item = Node> {
    let first = item.start_zoom.max(zooms.min).max(item.node.z);
    (first..=item.end_zoom.min(zooms.max)).flat_map(move |z| {
        let d = z - item.node.z;
        let (x0, y0, n) = (item.node.x << d, item.node.y << d, 1u32 << d);
        (y0..y0 + n).flat_map(move |y| (x0..x0 + n).map(move |x| Node { z, x, y }))
    })
}

fn check_unit(
    layer: &str,
    tile: Node,
    input: &RingGroups,
    corpus: &Path,
    totals: &mut Totals,
    findings: &mut Findings,
) -> Result<()> {
    let mut ours = Rings::default();
    let mut counters = Counters::new();
    kiln_geom::union(input, &mut ours, &mut counters);
    totals.dropped += counters
        .get("dropped.invalid_after_union")
        .copied()
        .unwrap_or(0);

    let at = format!("{layer} {}", tile_name(tile));
    if !is_valid(&ours) {
        findings.add(format_args!("{at}: our union output is not valid"));
    }
    if ours.features.len() != input.groups.len() {
        findings.add(format_args!(
            "{at}: {} groups in, {} features out",
            input.groups.len(),
            ours.features.len()
        ));
        return Ok(());
    }

    for (g, group) in input.groups.iter().enumerate() {
        totals.groups += 1;
        let contours = group_contours(&input.rings, group);
        let reference =
            Overlay::<i32>::from_subj(&contours).overlay(OverlayRule::Union, FillRule::NonZero);
        let ours = feature_shapes(&ours, g);
        let Some(problem) = difference(&ours, &reference) else {
            continue;
        };
        findings.add(format_args!("{at} group {g}: {problem}"));
        Case {
            layer,
            tile,
            group: g,
            problem: &problem,
            input: &contours,
            ours: &ours,
            reference: &reference,
        }
        .write(corpus)?;
    }
    Ok(())
}

fn difference(ours: &Shapes, reference: &Shapes) -> Option<String> {
    let (islands, holes) = counts(ours);
    let (ref_islands, ref_holes) = counts(reference);
    if (islands, holes) != (ref_islands, ref_holes) {
        return Some(format!(
            "{islands} islands and {holes} holes, i_overlay has {ref_islands} and {ref_holes}"
        ));
    }
    let xor = Overlay::<i32>::from_subj_and_clip(ours, reference)
        .overlay(OverlayRule::Xor, FillRule::NonZero);
    let area = area2(&xor) as f64 / 2.0;
    (area > AREA_TOLERANCE)
        .then(|| format!("symmetric difference area {area} (tolerance {AREA_TOLERANCE})"))
}

fn counts(shapes: &Shapes) -> (usize, usize) {
    (
        shapes.len(),
        shapes.iter().map(|s| s.len().saturating_sub(1)).sum(),
    )
}

// Twice the area: outer contours minus holes.
fn area2(shapes: &Shapes) -> i128 {
    shapes
        .iter()
        .map(|shape| {
            let mut contours = shape.iter().map(|c| contour_area2(c).abs());
            contours.next().unwrap_or(0) - contours.sum::<i128>()
        })
        .sum()
}

fn contour_area2(contour: &[IntPoint<i32>]) -> i128 {
    let next = contour.iter().cycle().skip(1);
    contour
        .iter()
        .zip(next)
        .map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y))
        .sum()
}

fn slice<'a, T>(items: &'a [T], r: &Range<u32>) -> &'a [T] {
    &items[r.start as usize..r.end as usize]
}

fn contour(rings: &Rings, ring: &Range<u32>) -> Vec<IntPoint<i32>> {
    slice(&rings.xy, ring)
        .iter()
        .map(|p| IntPoint::new(p.x, p.y))
        .collect()
}

fn feature_shapes(rings: &Rings, feature: usize) -> Shapes {
    slice(&rings.polygons, &rings.features[feature])
        .iter()
        .map(|polygon| {
            slice(&rings.rings, polygon)
                .iter()
                .map(|r| contour(rings, r))
                .collect()
        })
        .collect()
}

// Every ring of every polygon of the group's features, as one set of contours.
fn group_contours(rings: &Rings, group: &Range<u32>) -> Vec<Vec<IntPoint<i32>>> {
    (group.start..group.end)
        .flat_map(|f| feature_shapes(rings, f as usize))
        .flatten()
        .collect()
}

// One mismatching group, as written to the corpus.
struct Case<'a> {
    layer: &'a str,
    tile: Node,
    group: usize,
    problem: &'a str,
    input: &'a [Vec<IntPoint<i32>>],
    ours: &'a Shapes,
    reference: &'a Shapes,
}

impl Case<'_> {
    fn write(&self, dir: &Path) -> Result<()> {
        let Node { z, x, y } = self.tile;
        let mut text = format!(
            "layer {}\ntile z{z}/{x}/{y}\ngroup {}\n{}\n",
            self.layer, self.group, self.problem
        );
        push_contours(&mut text, "input", self.input.iter());
        for (label, shapes) in [("ours", self.ours), ("reference", self.reference)] {
            for shape in shapes {
                push_contours(&mut text, &format!("{label} ring"), shape.iter());
                let _ = writeln!(text, "{label} end-of-polygon");
            }
        }
        fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        let file = dir.join(format!("{}-z{z}-{x}-{y}-g{}.txt", self.layer, self.group));
        fs::write(&file, text).with_context(|| format!("writing {}", file.display()))
    }
}

fn push_contours<'a>(
    text: &mut String,
    label: &str,
    contours: impl Iterator<Item = &'a Vec<IntPoint<i32>>>,
) {
    for contour in contours {
        text.push_str(label);
        for p in contour {
            let _ = write!(text, " {},{}", p.x, p.y);
        }
        text.push('\n');
    }
}
