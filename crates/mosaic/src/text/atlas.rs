use std::collections::HashMap;

use super::{AtlasGlyph, GlyphKey};

pub(crate) const SIDE: u32 = 2048;
pub(crate) const MAX_LAYERS: u32 = 4;
pub(crate) const FIRST_LAYERS: u32 = 2;
const ROUND: u32 = 4;

#[derive(Default)]
struct Layer {
    shelves: Vec<Shelf>,
    bottom: u32,
    used: u64,
}

struct Shelf {
    y: u32,
    height: u32,
    x: u32,
}

impl Layer {
    fn place(&mut self, w: u32, h: u32) -> Option<[u32; 2]> {
        let best = self
            .shelves
            .iter_mut()
            .filter(|s| s.height >= h && s.height <= h + h / 4 + ROUND && s.x + w <= SIDE)
            .min_by_key(|s| s.height);
        if let Some(shelf) = best {
            let at = [shelf.x, shelf.y];
            shelf.x += w;
            return Some(at);
        }
        let height = h.div_ceil(ROUND) * ROUND;
        if w > SIDE || self.bottom + height > SIDE {
            return None;
        }
        self.shelves.push(Shelf {
            y: self.bottom,
            height,
            x: w,
        });
        self.bottom += height;
        Some([0, self.bottom - height])
    }
}

pub(crate) struct Atlas {
    layers: Vec<Layer>,
    glyphs: HashMap<GlyphKey, AtlasGlyph>,
    frame: u64,
}

impl Atlas {
    pub fn new() -> Atlas {
        Atlas {
            layers: (0..FIRST_LAYERS).map(|_| Layer::default()).collect(),
            glyphs: HashMap::new(),
            frame: 1,
        }
    }

    pub fn layers(&self) -> u32 {
        self.layers.len() as u32
    }

    pub fn begin(&mut self) {
        self.frame += 1;
    }

    pub fn get(&mut self, key: GlyphKey) -> Option<AtlasGlyph> {
        let glyph = *self.glyphs.get(&key)?;
        if glyph.rect[2] > 0 {
            self.layers[glyph.layer as usize].used = self.frame;
        }
        Some(glyph)
    }

    pub fn insert(&mut self, key: GlyphKey, glyph: AtlasGlyph) {
        self.glyphs.insert(key, glyph);
    }

    pub fn place(&mut self, w: u32, h: u32) -> Option<(u32, [u32; 2])> {
        for (i, layer) in self.layers.iter_mut().enumerate() {
            if let Some(at) = layer.place(w, h) {
                layer.used = self.frame;
                return Some((i as u32, at));
            }
        }
        let i = match self.layers.len() < MAX_LAYERS as usize {
            true => {
                self.layers.push(Layer::default());
                self.layers.len() - 1
            }
            false => {
                let (i, layer) = self
                    .layers
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, l)| l.used)
                    .expect("at least one layer");
                if layer.used + 1 >= self.frame {
                    return None;
                }
                self.glyphs
                    .retain(|_, g| g.layer != i as u32 || g.rect[2] == 0);
                self.layers[i] = Layer::default();
                i
            }
        };
        let layer = &mut self.layers[i];
        let at = layer.place(w, h)?;
        layer.used = self.frame;
        Some((i as u32, at))
    }
}
