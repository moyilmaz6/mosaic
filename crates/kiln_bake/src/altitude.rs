use std::path::Path;

use kiln_core::{ALTITUDE_ZOOM, Node, WorldRect};
use rayon::prelude::*;

use crate::BakeError;
use crate::plan::tiles_in;
use crate::relief::{SOURCE_PIXELS, metres, terrarium};

pub(crate) struct Altitudes {
    x0: u32,
    y0: u32,
    columns: u32,
    rows: u32,
    pixels: Vec<i16>,
}

impl Altitudes {
    pub fn load(dir: &Path, bound: Option<WorldRect>) -> Result<Altitudes, BakeError> {
        let tiles: Vec<Node> = tiles_in(ALTITUDE_ZOOM, bound).collect();
        let (x0, y0) = tiles.first().map_or((0, 0), |t| (t.x, t.y));
        let (columns, rows) = tiles
            .last()
            .map_or((0, 0), |t| (t.x - x0 + 1, t.y - y0 + 1));
        let mut pixels = vec![0i16; tiles.len() * SOURCE_PIXELS];
        pixels
            .par_chunks_mut(SOURCE_PIXELS)
            .zip(&tiles)
            .try_for_each(|(held, &tile)| {
                for (h, v) in held.iter_mut().zip(terrarium(dir, tile)?) {
                    *h = metres(i64::from(v), 256);
                }
                Ok::<(), BakeError>(())
            })?;
        Ok(Altitudes {
            x0,
            y0,
            columns,
            rows,
            pixels,
        })
    }

    pub fn files(&self) -> usize {
        self.pixels.len() / SOURCE_PIXELS
    }

    pub fn bytes(&self) -> u64 {
        self.pixels.len() as u64 * 2
    }

    // The height in whole metres of the pixel under the tiebreak's position; None outside the box.
    #[inline]
    pub fn at(&self, tiebreak: u64) -> Option<i64> {
        let n = Node::from_hilbert(31, tiebreak);
        let shift = 31 - u32::from(ALTITUDE_ZOOM) - 8;
        let (px, py) = (n.x >> shift, n.y >> shift);
        let tx = (px >> 8).checked_sub(self.x0)?;
        let ty = (py >> 8).checked_sub(self.y0)?;
        if tx >= self.columns || ty >= self.rows {
            return None;
        }
        let i = (ty * self.columns + tx) as usize * SOURCE_PIXELS
            + ((py & 255) * 256 + (px & 255)) as usize;
        Some(i64::from(self.pixels[i]))
    }
}
