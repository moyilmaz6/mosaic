use std::collections::HashSet;

use crate::{
    END_CUT, END_FIRST, END_LAST, Error, GRID, LabelFault, LabelLayer, Layer, LineFault, LineLayer,
    MAX_CANDIDATES, Manifest, ModelFault, ModelLayer, NO_LANGUAGE, ReliefLayer, ShapeLayer, Texts,
    Tile, VolumeFault, VolumeLayer, relief_side,
};

const LABEL_GRID: i16 = GRID as i16;

// The content checks; `Decoder::decode` and `encode` both run it.
pub fn check_tile(manifest: &Manifest, tile: &Tile) -> Result<(), Error> {
    let mut next = 0usize;
    for layer in &tile.layers {
        let index = usize::from(layer.index());
        if index < next || index >= manifest.layers.len() {
            return Err(Error::LayerIndex {
                index: layer.index(),
            });
        }
        next = index + 1;
        let info = &manifest.layers[index];
        if layer.kind() != info.kind {
            return Err(Error::Kind {
                layer: info.name.clone(),
            });
        }
        match layer {
            Layer::Shapes(l) => check_shapes(&info.name, &info.classes, l)?,
            Layer::Lines(l) => {
                check_lines(&info.classes, l).map_err(|(point, fault)| Error::Line {
                    layer: info.name.clone(),
                    point,
                    fault,
                })?
            }
            Layer::Labels(l) => check_labels(&info.classes, manifest.languages.len(), l).map_err(
                |(candidate, fault)| Error::Label {
                    layer: info.name.clone(),
                    candidate,
                    fault,
                },
            )?,
            Layer::Volumes(l) => check_volumes(&info.name, &info.classes, l)?,
            Layer::Relief(l) => check_relief(&info.name, info.relief_cells()?, l)?,
            Layer::Models(l) => {
                check_models(&info.classes, l).map_err(|(row, fault)| Error::Model {
                    layer: info.name.clone(),
                    row,
                    fault,
                })?
            }
        }
    }
    Ok(())
}

fn check_relief(name: &str, cells: u16, layer: &ReliefLayer) -> Result<(), Error> {
    let side = relief_side(cells);
    if layer.heights.len() != side * side {
        return Err(Error::Counts {
            layer: name.to_owned(),
        });
    }
    Ok(())
}

fn check_models(classes: &[String], layer: &ModelLayer) -> Result<(), (usize, ModelFault)> {
    let mut prev = None;
    for (row, r) in layer.rows.iter().enumerate() {
        let [x, y] = r.at;
        if x >= GRID || y >= GRID {
            return Err((row, ModelFault::OffTile { x, y }));
        }
        if r.model as usize >= classes.len() {
            return Err((row, ModelFault::Model(r.model)));
        }
        if !(1..=255).contains(&r.size) {
            return Err((row, ModelFault::Size(r.size)));
        }
        let key = (r.model, y, x);
        if prev.is_some_and(|p| key < p) {
            return Err((row, ModelFault::Order));
        }
        prev = Some(key);
    }
    Ok(())
}

fn check_volumes(name: &str, classes: &[String], layer: &VolumeLayer) -> Result<(), Error> {
    if !layer.indices.len().is_multiple_of(3) {
        return Err(Error::Counts {
            layer: name.to_owned(),
        });
    }
    volume_faults(classes, layer).map_err(|(corner, fault)| Error::Volume {
        layer: name.to_owned(),
        corner,
        fault,
    })
}

fn volume_faults(classes: &[String], layer: &VolumeLayer) -> Result<(), (usize, VolumeFault)> {
    let corners = &layer.corners;
    for (i, c) in corners.iter().enumerate() {
        let [x, y] = c.at;
        if x > GRID || y > GRID {
            return Err((i, VolumeFault::OffTile { x, y }));
        }
        if usize::from(c.class) >= classes.len() {
            return Err((i, VolumeFault::Class(c.class)));
        }
        if c.base >= c.top {
            return Err((
                i,
                VolumeFault::Height {
                    base: c.base,
                    top: c.top,
                },
            ));
        }
        if c.wall > 1 {
            return Err((i, VolumeFault::Wall(c.wall)));
        }
    }
    // Whether a triangle runs along the edge from a corner to the next one.
    let mut walled = vec![false; corners.len()];
    for ids in layer.indices.as_chunks::<3>().0 {
        let first = ids[0] as usize;
        let mut at = [[0u16; 2]; 3];
        let mut p = [[0i64; 2]; 3];
        let mut c = [None; 3];
        for (k, &index) in ids.iter().enumerate() {
            let &v = corners
                .get(index as usize)
                .ok_or((first, VolumeFault::Index))?;
            at[k] = v.at;
            p[k] = [i64::from(v.at[0]), i64::from(v.at[1])];
            c[k] = Some((v.class, v.base, v.top));
        }
        let area2 =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area2 <= 0 {
            return Err((first, VolumeFault::Flat));
        }
        if c[0] != c[1] || c[0] != c[2] {
            return Err((first, VolumeFault::Mixed));
        }
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let from = ids[i] as usize;
            walled[from] |= corners.get(from + 1).is_some_and(|next| next.at == at[j]);
        }
    }
    // The other walls, each with its first corner until a triangle is found along it.
    let mut others = Vec::new();
    for (i, c) in corners.iter().enumerate() {
        if c.wall == 0 {
            continue;
        }
        let next = corners.get(i + 1).ok_or((i, VolumeFault::Last))?;
        if next.at == c.at || next.class != c.class || next.base != c.base || next.top != c.top {
            return Err((i, VolumeFault::WallEdge));
        }
        if !walled[i] {
            others.push(((c.at, next.at, c.class, c.base, c.top), i));
        }
    }
    others.sort_unstable();
    others.dedup_by_key(|(edge, _)| *edge);
    for ids in layer.indices.as_chunks::<3>().0 {
        let [a, b, c] = ids.map(|index| corners[index as usize]);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let edge = (from.at, to.at, from.class, from.base, from.top);
            if let Ok(k) = others.binary_search_by_key(&edge, |(edge, _)| *edge) {
                others[k].1 = usize::MAX;
            }
        }
    }
    match others.iter().map(|(_, i)| *i).min() {
        Some(i) if i < usize::MAX => Err((i, VolumeFault::Outward)),
        _ => Ok(()),
    }
}

fn check_labels(
    classes: &[String],
    languages: usize,
    layer: &LabelLayer,
) -> Result<(), (usize, LabelFault)> {
    let expected = languages + 2;
    if layer.texts.len() != expected {
        return Err((
            0,
            LabelFault::Columns {
                found: layer.texts.len(),
                expected,
            },
        ));
    }
    let count = layer.candidates.len();
    if count > MAX_CANDIDATES {
        return Err((0, LabelFault::TooMany(count)));
    }
    let mut ids = HashSet::with_capacity(count);
    let mut before: Option<(u32, u64)> = None;
    let mut used = 0usize;
    for (i, c) in layer.candidates.iter().enumerate() {
        let fault = |f| Err((i, f));
        let [x, y] = c.at;
        if !(0..LABEL_GRID).contains(&x) || !(0..LABEL_GRID).contains(&y) {
            return fault(LabelFault::OffTile { x, y });
        }
        if before.is_some_and(|b| b >= (c.rank, c.id)) {
            return fault(LabelFault::Order);
        }
        before = Some((c.rank, c.id));
        if !ids.insert(c.id) {
            return fault(LabelFault::Duplicate(c.id));
        }
        if usize::from(c.class) >= classes.len() {
            return fault(LabelFault::Class(c.class));
        }
        if c.local != NO_LANGUAGE && usize::from(c.local) >= languages {
            return fault(LabelFault::Language(c.local));
        }
        match c.path {
            0 => {}
            1 => return fault(LabelFault::PathLength(1)),
            n => {
                let points = layer.path.get(used..used + usize::from(n)).ok_or((
                    i,
                    LabelFault::PathRuns {
                        points: n,
                        available: layer.path.len() - used,
                    },
                ))?;
                if points.windows(2).any(|w| w[0] == w[1]) {
                    return fault(LabelFault::Repeat);
                }
                if !points.contains(&c.at) {
                    return fault(LabelFault::Anchor);
                }
                used += usize::from(n);
            }
        }
    }
    if used != layer.path.len() {
        return Err((
            count,
            LabelFault::PathTotal {
                found: layer.path.len(),
                expected: used,
            },
        ));
    }
    for (column, texts) in layer.texts.iter().enumerate() {
        let language = (1..=languages).contains(&column);
        check_texts(column, language, texts, &layer.texts[0], count)?;
    }
    Ok(())
}

fn check_texts(
    column: usize,
    language: bool,
    texts: &Texts,
    local: &Texts,
    count: usize,
) -> Result<(), (usize, LabelFault)> {
    if texts.at.len() != texts.ends.len() {
        return Err((
            0,
            LabelFault::ColumnCounts {
                column,
                at: texts.at.len(),
                ends: texts.ends.len(),
            },
        ));
    }
    let mut start = 0usize;
    for (i, (&index, &end)) in texts.at.iter().zip(&texts.ends).enumerate() {
        let candidate = usize::from(index);
        let fault = |f| Err((candidate, f));
        if candidate >= count || (i > 0 && index <= texts.at[i - 1]) {
            return fault(LabelFault::ColumnIndex { column, index });
        }
        let end = end as usize;
        if end < start || end > texts.bytes.len() {
            return fault(LabelFault::Ends { column });
        }
        let bytes = &texts.bytes[start..end];
        start = end;
        if bytes.is_empty() && !language {
            return fault(LabelFault::Empty { column });
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            return fault(LabelFault::Utf8 { column });
        };
        if text.chars().any(char::is_control) {
            return fault(LabelFault::Control { column });
        }
        if language
            && local
                .at
                .binary_search(&index)
                .is_ok_and(|j| local.get(j) == Some(bytes))
        {
            return fault(LabelFault::SameAsLocal { column });
        }
    }
    if start != texts.bytes.len() {
        return Err((0, LabelFault::Ends { column }));
    }
    if column == 0 && texts.at.len() != count {
        return Err((0, LabelFault::LocalMissing));
    }
    Ok(())
}

fn check_lines(classes: &[String], layer: &LineLayer) -> Result<(), (usize, LineFault)> {
    let mut first: Option<usize> = None;
    let mut last_key: Option<(i16, u8)> = None;
    for (i, p) in layer.points.iter().enumerate() {
        let fault = |f| Err((i, f));
        let [x, y] = p.at;
        if x > GRID || y > GRID {
            return fault(LineFault::OffGrid { x, y });
        }
        if usize::from(p.class) >= classes.len() {
            return fault(LineFault::Class(p.class));
        }
        let opens = p.end & END_FIRST != 0;
        let closes = p.end & END_LAST != 0;
        if p.end & !(END_FIRST | END_LAST | END_CUT) != 0
            || opens == first.is_some()
            || (p.end & END_CUT != 0 && !opens && !closes)
        {
            return fault(LineFault::Ends(p.end));
        }
        if opens && closes {
            return fault(LineFault::Short);
        }
        if p.end & END_CUT != 0 && x != 0 && x != GRID && y != 0 && y != GRID {
            return fault(LineFault::CutInside { x, y });
        }
        match first {
            None => {
                let key = (p.level, p.class);
                if last_key.is_some_and(|k| key < k) {
                    return fault(LineFault::Order {
                        level: p.level,
                        class: p.class,
                    });
                }
                last_key = Some(key);
                first = Some(i);
            }
            Some(start) => {
                let (head, prev) = (&layer.points[start], &layer.points[i - 1]);
                if (p.class, p.level) != (head.class, head.level) {
                    return fault(LineFault::Mixed);
                }
                if p.at == prev.at {
                    return fault(LineFault::Repeat);
                }
                if p.along < prev.along {
                    return fault(LineFault::Backwards {
                        along: p.along,
                        before: prev.along,
                    });
                }
                if closes {
                    first = None;
                }
            }
        }
    }
    match (first, layer.points.last()) {
        (Some(_), Some(p)) => Err((layer.points.len() - 1, LineFault::Ends(p.end))),
        _ => Ok(()),
    }
}

fn check_shapes(name: &str, classes: &[String], layer: &ShapeLayer) -> Result<(), Error> {
    let own = || name.to_owned();
    let corners = layer.corners.len();
    if layer.classes.len() != corners || !layer.indices.len().is_multiple_of(3) {
        return Err(Error::Counts { layer: own() });
    }
    for (corner, &[x, y]) in layer.corners.iter().enumerate() {
        if x > GRID || y > GRID {
            return Err(Error::OffGrid {
                layer: own(),
                corner,
                x,
                y,
            });
        }
    }
    for (corner, &class) in layer.classes.iter().enumerate() {
        if class as usize >= classes.len() {
            return Err(Error::Class {
                layer: own(),
                corner,
                class,
            });
        }
    }
    for (triangle, ids) in layer.indices.as_chunks::<3>().0.iter().enumerate() {
        let mut p = [[0i64; 2]; 3];
        for (slot, &index) in p.iter_mut().zip(ids) {
            let &[x, y] = layer
                .corners
                .get(index as usize)
                .ok_or_else(|| Error::IndexRange {
                    layer: own(),
                    triangle,
                    index,
                    corners,
                })?;
            *slot = [i64::from(x), i64::from(y)];
        }
        let area2 =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        match area2 {
            0 => {
                return Err(Error::Flat {
                    layer: own(),
                    triangle,
                });
            }
            ..0 => {
                return Err(Error::Winding {
                    layer: own(),
                    triangle,
                });
            }
            _ => {}
        }
    }
    Ok(())
}
