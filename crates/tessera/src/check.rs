use crate::{Error, GRID, Manifest, ShapeLayer, Tile};

// The content checks; `Decoder::decode` and `encode` both run it.
pub fn check_tile(manifest: &Manifest, tile: &Tile) -> Result<(), Error> {
    let mut next = 0usize;
    for layer in &tile.layers {
        let index = usize::from(layer.layer);
        if index < next || index >= manifest.layers.len() {
            return Err(Error::LayerIndex { index: layer.layer });
        }
        next = index + 1;
        check_layer(
            &manifest.layers[index].name,
            &manifest.layers[index].classes,
            layer,
        )?;
    }
    Ok(())
}

fn check_layer(name: &str, classes: &[String], layer: &ShapeLayer) -> Result<(), Error> {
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
        if usize::from(class) >= classes.len() {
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
