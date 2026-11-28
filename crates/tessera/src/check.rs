use crate::{
    END_CUT, END_FIRST, END_LAST, Error, GRID, Layer, LineFault, LineLayer, Manifest, ShapeLayer,
    Tile,
};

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
        }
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
