mod atlas;
mod fonts;
mod gpu;
mod sdf;
mod shape;

use std::borrow::Cow;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use unicode_bidi::ParagraphBidiInfo;

use atlas::Atlas;
use fonts::Fonts;
use gpu::Glyphs;
use shape::{Cache, Itemized};

pub use fonts::{Ask, DeviceAsk, DeviceFont, FaceInfo, FontData, LookFile, covers, faces};
pub(crate) use shape::LINE;

const BUDGET: f32 = 4000.0;
const SHAPE_PER_RUN: f32 = 2.0;
const SHAPE_PER_BYTE: f32 = 0.3;
const FIELD_PER_TEST: f32 = 0.001;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FaceSpec {
    pub name: String,
    pub weight: u16,
    pub italic: bool,
    pub scripts: Vec<([u8; 4], Vec<String>)>,
}

// Thousandths of an em: `tracking` after each glyph but the last, in Latin, Greek and Cyrillic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Spacing {
    pub tracking: u16,
    pub wrap: Option<u16>,
}

// `Waiting` for a font the host was asked for; `Later` for this frame's budget.
#[derive(Clone, Debug)]
pub(crate) enum Shape {
    Ready(Arc<Shaped>),
    Waiting,
    Later,
    Missing,
}

// Ems. Lines run top to bottom, `height` apart in total; a glyph's `y` is its baseline below the top.
#[derive(Clone, Debug)]
pub(crate) struct Shaped {
    pub lines: Vec<ShapedLine>,
    pub width: f32,
    pub height: f32,
}

// Ems, display order; `x` is the pen position from the left; `vertical` for Mongolian.
#[derive(Clone, Debug)]
pub(crate) struct ShapedLine {
    pub glyphs: Vec<ShapedGlyph>,
    pub width: f32,
    pub vertical: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShapedGlyph {
    pub key: GlyphKey,
    pub x: f32,
    pub y: f32,
    pub advance: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GlyphKey {
    pub font: u16,
    pub glyph: u32,
}

// `rect` in atlas texels; `offset` and `size` in ems, y down; size 0 draws nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AtlasGlyph {
    pub rect: [u16; 4],
    pub layer: u32,
    pub offset: [f32; 2],
    pub size: [f32; 2],
}

// Device pixels from the top left: the image's corner at `origin`, its edges along `x` and `y`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct GlyphInstance {
    pub origin: [f32; 2],
    pub x: [f32; 2],
    pub y: [f32; 2],
    pub rect: [u16; 4],
    pub layer: u32,
    pub fill: [f32; 4],
    pub halo: [f32; 4],
    pub halo_width: f32,
    pub opacity: f32,
}

struct Upload {
    layer: u32,
    rect: [u32; 4],
    pixels: Vec<u8>,
}

pub(crate) struct Text {
    fonts: Fonts,
    cache: Cache,
    buffer: harfrust::Buffer,
    atlas: Atlas,
    glyphs: Glyphs,
    uploads: Vec<Upload>,
    budget: f32,
    made: usize,
}

impl Text {
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        frame: &wgpu::BindGroupLayout,
    ) -> Text {
        Text {
            fonts: Fonts::default(),
            cache: Cache::default(),
            buffer: harfrust::Buffer::new(),
            atlas: Atlas::new(),
            glyphs: Glyphs::new(device, format, frame),
            uploads: Vec::new(),
            budget: BUDGET,
            made: 0,
        }
    }

    pub(crate) fn set_faces(&mut self, faces: Vec<FaceSpec>, generation: u64) {
        self.fonts.set_faces(faces, generation);
        self.cache.clear();
    }

    // Starts this frame's budget for shaping and distance fields: about 4 ms of work, estimated.
    pub(crate) fn begin(&mut self) {
        self.budget = BUDGET;
        self.atlas.begin();
    }

    pub(crate) fn shape(
        &mut self,
        text: &str,
        language: Option<&str>,
        face: usize,
        spacing: Spacing,
        upper: bool,
    ) -> Shape {
        if text.is_empty() || face >= self.fonts.faces() {
            return Shape::Missing;
        }
        if let Some(shaped) = self.cache.get(text, language, face, spacing, upper) {
            return Shape::Ready(shaped);
        }
        let mut cased = match upper {
            true => Cow::Owned(upper_case(text, language)),
            false => Cow::Borrowed(text),
        };
        let (bidi, items) = loop {
            let bidi = ParagraphBidiInfo::new(&cased, None);
            match shape::itemize(&mut self.fonts, &cased, &bidi.levels, language, face) {
                Itemized::Ready(items) => break (bidi, items),
                Itemized::Waiting => return Shape::Waiting,
                Itemized::Missing(script) => {
                    self.fonts.report(format!(
                        "script {}: no font draws it",
                        fonts::script_name(script)
                    ));
                    return Shape::Missing;
                }
                Itemized::Undrawn { at, symbols } => {
                    for c in symbols {
                        self.fonts.report(format!(
                            "character {c:?} (U+{:04X}): no font draws it; labels show without it",
                            u32::from(c)
                        ));
                    }
                    let kept: String = cased
                        .char_indices()
                        .filter(|(i, _)| !at.contains(i))
                        .map(|(_, c)| c)
                        .collect();
                    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
                    if kept.is_empty() {
                        return Shape::Missing;
                    }
                    cased = Cow::Owned(kept);
                }
            }
        };
        if self.budget <= 0.0 {
            return Shape::Later;
        }
        self.budget -= SHAPE_PER_RUN * items.len() as f32 + SHAPE_PER_BYTE * cased.len() as f32;
        let Some(shaped) = shape::layout(
            &self.fonts,
            &mut self.buffer,
            &cased,
            &bidi,
            language,
            &items,
            spacing,
        ) else {
            self.fonts
                .report(format!("text {cased:?}: could not be shaped"));
            return Shape::Missing;
        };
        let shaped = Arc::new(shaped);
        self.cache
            .insert(text, language, face, spacing, upper, Arc::clone(&shaped));
        Shape::Ready(shaped)
    }

    // None: not made yet, for this frame's budget or a full atlas; ask again next frame.
    pub(crate) fn glyph(&mut self, queue: &wgpu::Queue, key: GlyphKey) -> Option<AtlasGlyph> {
        if let Some(glyph) = self.atlas.get(key) {
            return Some(glyph);
        }
        if self.budget <= 0.0 {
            return None;
        }
        let loaded = self.fonts.loaded(key.font)?;
        let (field, work) = sdf::field(&loaded.scaler, key.glyph);
        self.budget -= work as f32 * FIELD_PER_TEST;
        self.made += 1;
        let Some(field) = field else {
            let empty = AtlasGlyph {
                rect: [0; 4],
                layer: 0,
                offset: [0.0; 2],
                size: [0.0; 2],
            };
            self.atlas.insert(key, empty);
            return Some(empty);
        };
        let (w, h) = (field.width + 2, field.height + 2);
        let (layer, [x, y]) = self.atlas.place(w, h)?;
        let mut pixels = vec![0u8; (w * h) as usize];
        for (row, src) in field.pixels.chunks_exact(field.width as usize).enumerate() {
            let at = (row + 1) * w as usize + 1;
            pixels[at..at + src.len()].copy_from_slice(src);
        }
        let rect = [x, y, w, h];
        match layer < self.glyphs.layers() {
            true => self.glyphs.write(queue, layer, rect, &pixels),
            false => self.uploads.push(Upload {
                layer,
                rect,
                pixels,
            }),
        }
        let ppem = sdf::PPEM;
        let glyph = AtlasGlyph {
            rect: [x + 1, y + 1, field.width, field.height].map(|v| v as u16),
            layer,
            offset: [field.left / ppem, -field.top / ppem],
            size: [field.width as f32 / ppem, field.height as f32 / ppem],
        };
        self.atlas.insert(key, glyph);
        Some(glyph)
    }

    // Glyph images made since the last call.
    pub(crate) fn made(&mut self) -> usize {
        std::mem::take(&mut self.made)
    }

    pub(crate) fn asks(&mut self) -> Vec<Ask> {
        self.fonts.asks()
    }

    pub(crate) fn set_font(&mut self, name: &str, data: Option<FontData>) {
        self.fonts.set_font(name, data);
    }

    pub(crate) fn set_device_font(&mut self, id: u64, font: Option<DeviceFont>) {
        self.fonts.set_device_font(id, font);
    }

    pub(crate) fn reports(&mut self) -> Vec<String> {
        self.fonts.reports()
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        glyphs: &[GlyphInstance],
    ) {
        let layers = self.atlas.layers();
        if layers > self.glyphs.layers() {
            self.glyphs.grow(device, queue, layers);
        }
        for up in self.uploads.drain(..) {
            self.glyphs.write(queue, up.layer, up.rect, &up.pixels);
        }
        self.glyphs.upload(device, queue, glyphs);
    }

    // Every outline, then every fill, inside the map's pass.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, frame: &wgpu::BindGroup) {
        self.glyphs.draw(pass, frame);
    }
}

fn upper_case(text: &str, language: Option<&str>) -> String {
    match language.and_then(|l| l.split(['-', '_']).next()) {
        Some("tr" | "az") => text.replace('i', "İ").to_uppercase(),
        Some("el") => text
            .chars()
            .filter(|&c| c != '\u{301}')
            .map(|c| match c {
                'ά' | 'Ά' => 'α',
                'έ' | 'Έ' => 'ε',
                'ή' | 'Ή' => 'η',
                'ί' | 'Ί' => 'ι',
                'ό' | 'Ό' => 'ο',
                'ύ' | 'Ύ' => 'υ',
                'ώ' | 'Ώ' => 'ω',
                'ΐ' => 'ϊ',
                'ΰ' => 'ϋ',
                c => c,
            })
            .collect::<String>()
            .to_uppercase(),
        _ => text.to_uppercase(),
    }
}
