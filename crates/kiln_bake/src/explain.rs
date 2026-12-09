use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};

use kiln_core::{DatasetId, GeomKind};
use kiln_expr::{Expr, Level, Program, Type};
use kiln_profile::{Models, Raised};

use crate::bind::BoundProfile;
use crate::rule::{NONE, Outputs};

const TRACKS: [&str; 10] = [
    "tolerance_px",
    "min_size_px",
    "label_grid",
    "merge",
    "smooth",
    "classes",
    "where",
    "feature_min_zoom",
    "feature_max_zoom",
    "rank",
];

const CLASSES_SHOWN: usize = 16;

// What a layer's bind decided, kept for `explain`.
pub(crate) struct LayerNote {
    pub kind: GeomKind,
    pub raised: Option<Raised>,
    // For a label layer, where its candidates stand.
    pub labels: Option<String>,
    // The layer's datasets, and whether the store holds each.
    pub datasets: Vec<(DatasetId, bool)>,
    pub min_zoom: u8,
    // One per zoom from `min_zoom`; empty when the store holds none of the datasets.
    pub zooms: Vec<ZoomNote>,
    pub columns: Vec<ColumnNote>,
    // The shared lets the layer reads, in profile order.
    pub shared: Vec<String>,
}

pub(crate) struct ColumnNote {
    pub name: String,
    pub ty: Type,
    pub level: Level,
    pub rank: bool,
}

// Per track, its text at one zoom; None where the layer has no such setting.
pub(crate) struct ZoomNote([Option<String>; TRACKS.len()]);

pub(crate) struct ZoomParts<'a> {
    pub tolerance: String,
    pub min_size: String,
    pub grid: Option<(f64, f64)>,
    pub merge: Option<String>,
    // The corner radius and the tolerance its curves keep, in px.
    pub smooth: Option<(f64, f64)>,
    // The class keys of the store the layer reads, and their program: NONE when no row of it passes.
    pub classes: &'a BTreeMap<[Option<&'a [u8]>; 2], u32>,
    pub at_zoom: &'a Program,
    pub outputs: &'a Outputs,
    // The `where` conjuncts that need more than the class.
    pub residual: &'a [Expr],
}

impl ZoomNote {
    pub fn new(p: &ZoomParts<'_>) -> ZoomNote {
        let expr = |out: Option<usize>| out.map(|i| p.at_zoom.output_expr(i).to_string());
        let mut note: [Option<String>; TRACKS.len()] = Default::default();
        note[0] = Some(p.tolerance.clone());
        note[1] = Some(p.min_size.clone());
        note[2] = p
            .grid
            .map(|(size, limit)| format!("{size} px cells, {limit} points each"));
        note[3] = p.merge.clone();
        note[4] = p
            .smooth
            .map(|(radius, tol)| format!("corners rounded to {radius} px, within {tol} px"));
        note[5] = Some(classes_text(p.classes));
        note[6] = p.outputs.filter.map(|_| {
            if p.residual.is_empty() {
                "true".to_owned()
            } else {
                p.residual
                    .iter()
                    .map(Expr::to_string)
                    .collect::<Vec<_>>()
                    .join(" && ")
            }
        });
        note[7] = expr(p.outputs.min_zoom);
        note[8] = expr(p.outputs.max_zoom);
        note[9] = expr(p.outputs.columns.get(p.outputs.attrs).map(|&(i, _)| i));
        ZoomNote(note)
    }
}

fn classes_text(classes: &BTreeMap<[Option<&[u8]>; 2], u32>) -> String {
    let name = |key: &[Option<&[u8]>; 2]| {
        let part = |b: Option<&[u8]>| b.map(|b| String::from_utf8_lossy(b).into_owned());
        match (part(key[0]), part(key[1])) {
            (Some(s), Some(c)) => format!("{s}/{c}"),
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => "(any)".to_owned(),
        }
    };
    let mut kept: Vec<String> = classes
        .iter()
        .filter(|&(_, &p)| p != NONE)
        .map(|(k, _)| name(k))
        .collect();
    kept.sort();
    let total = classes.len();
    match kept.len() {
        0 => "none".to_owned(),
        n if n == total => format!("all {total}"),
        n if n <= CLASSES_SHOWN => format!("{n} of {total}: {}", kept.join(", ")),
        n => format!(
            "{n} of {total}: {}, and {} more",
            kept[..CLASSES_SHOWN].join(", "),
            n - CLASSES_SHOWN
        ),
    }
}

impl<'s> BoundProfile<'s> {
    // Per layer: datasets, zooms, the settings and class set at each zoom, and the output columns.
    pub(crate) fn explain<'a>(&'a self, models: Option<&'a Models>) -> impl Display + 'a {
        Explain(self, models)
    }
}

struct Explain<'a, 's>(&'a BoundProfile<'s>, Option<&'a Models>);

impl Display for Explain<'_, '_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (i, (layer, note)) in self.0.layers.iter().zip(&self.0.notes).enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            let datasets: Vec<String> = note
                .datasets
                .iter()
                .map(|(d, present)| match present {
                    true => d.to_string(),
                    false => format!("{d} (not in the store)"),
                })
                .collect();
            writeln!(
                f,
                "{} ({}) from {}, zooms {}..={}",
                layer.name,
                note.kind.name(),
                datasets.join(", "),
                layer.min_zoom,
                layer.max_zoom
            )?;
            if let Some(labels) = &note.labels {
                writeln!(f, "  labels: {labels}")?;
            }
            match note.raised {
                Some(Raised::Volumes) => writeln!(
                    f,
                    "  volumes: each footprint raised from base to top, in steps of {} m",
                    tessera::HEIGHT_STEP_M
                )?,
                Some(Raised::Models) => writeln!(
                    f,
                    "  models: the model class names at each point, turned by turn and scaled by size in 1/{} steps",
                    tessera::SIZE_ONE
                )?,
                None => {}
            }
            if note.zooms.is_empty() {
                writeln!(f, "  no data in the store")?;
                continue;
            }
            if !note.shared.is_empty() {
                writeln!(f, "  shared lets: {}", note.shared.join(", "))?;
            }
            for (t, track) in TRACKS.iter().enumerate() {
                let runs = runs(note, t);
                let last = note.min_zoom + (note.zooms.len() - 1) as u8;
                match runs.as_slice() {
                    [] => {}
                    [(from, to, text)] if (*from, *to) == (note.min_zoom, last) => {
                        writeln!(f, "  {track}: {text}")?
                    }
                    runs => {
                        writeln!(f, "  {track}")?;
                        for (from, to, text) in runs {
                            let zooms = if from == to {
                                format!("z{from}")
                            } else {
                                format!("z{from}-{to}")
                            };
                            writeln!(f, "    {zooms:<8} {text}")?;
                        }
                    }
                }
            }
            writeln!(f, "  columns")?;
            for c in &note.columns {
                let name = if c.rank {
                    "rank".to_owned()
                } else {
                    c.name.clone()
                };
                writeln!(
                    f,
                    "    {name:<16} {:<6} level {} ({})",
                    c.ty.to_string(),
                    c.level.0,
                    level_name(note.kind, c.level)
                )?;
            }
        }
        if let (Some(p), Some(m)) = (&self.0.placed, self.1) {
            writeln!(f)?;
            writeln!(
                f,
                "{} (models), zooms {}..={}",
                m.name, p.min_zoom, p.max_zoom
            )?;
            writeln!(
                f,
                "  placed: {} models of {} names, at the coordinates of [[model]]",
                p.rows.len(),
                m.classes.len()
            )?;
            let shown: Vec<String> = (p.min_zoom..=p.max_zoom)
                .map(|z| {
                    let n = p.rows.iter().filter(|r| r.min_zoom <= z).count();
                    format!("{z}: {n}")
                })
                .collect();
            writeln!(f, "  rows per zoom: {}", shown.join(", "))?;
            writeln!(
                f,
                "  replaced: {} buildings, each left out with its parts where a layer's where reads replaced",
                p.replaced.len()
            )?;
            for r in &p.replaces {
                let ids: Vec<String> = r.buildings.iter().map(ToString::to_string).collect();
                writeln!(
                    f,
                    "    {} at {}, {}: {}",
                    r.model,
                    r.at[0],
                    r.at[1],
                    ids.join(", ")
                )?;
            }
        }
        Ok(())
    }
}

fn runs(note: &LayerNote, track: usize) -> Vec<(u8, u8, &str)> {
    let mut runs: Vec<(u8, u8, &str)> = Vec::new();
    for (z, zoom) in (note.min_zoom..).zip(&note.zooms) {
        let Some(text) = zoom.0[track].as_deref() else {
            continue;
        };
        match runs.last_mut() {
            Some((_, to, last)) if *last == text && *to + 1 == z => *to = z,
            _ => runs.push((z, z, text)),
        }
    }
    runs
}

fn level_name(kind: GeomKind, level: Level) -> &'static str {
    match (level.0, kind) {
        (0, _) => "zoom",
        (1, _) => "class",
        (2, GeomKind::Line) => "stroke",
        (2, _) => "feature",
        _ => "range",
    }
}
