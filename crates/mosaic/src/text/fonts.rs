use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use skrifa::font::Blob;
use skrifa::font::name::Names;
use skrifa::raw::tables::head::MacStyle;
use skrifa::raw::tables::os2::SelectionFlags;
use skrifa::raw::types::NameId;
use skrifa::raw::{FileRef, FontRef, TableProvider};
use skrifa::{Font, ScalerFont, Tag};

use super::FaceSpec;
use super::sdf::PPEM;

// Bytes the host keeps alive until dropped; the last font made from them drops them.
pub struct FontData(Arc<dyn AsRef<[u8]> + Send + Sync>);

impl FontData {
    pub fn new(bytes: impl AsRef<[u8]> + Send + Sync + 'static) -> FontData {
        FontData(Arc::new(bytes))
    }

    fn bytes(&self) -> &[u8] {
        (*self.0).as_ref()
    }

    fn blob(&self) -> Blob {
        Blob::Shared(Arc::clone(&self.0))
    }
}

pub struct DeviceFont {
    pub data: FontData,
    pub index: u32,
    pub name: String,
    pub axes: Vec<([u8; 4], f32)>,
}

// `id` is unique in the process; the answer names it, and one to an ask no longer open is dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceAsk {
    pub id: u64,
    pub script: String,
    pub language: Option<String>,
    pub sample: String,
    pub weight: u16,
    pub italic: bool,
}

// A look file by name; its answer names the same `generation`, and one for an older look is dropped.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LookFile {
    pub name: String,
    pub generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Picture(String),
    Font(LookFile),
    Icon(LookFile),
    DeviceFont(DeviceAsk),
    // A model file by its name in the style, from the look's `models/`.
    Model(LookFile),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceInfo {
    pub index: u32,
    pub name: String,
    pub weight: u16,
    pub italic: bool,
}

// Every face in a font file, a collection's in order.
pub fn faces(bytes: &[u8]) -> Vec<FaceInfo> {
    let Ok(file) = FileRef::new(bytes) else {
        return Vec::new();
    };
    file.fonts()
        .enumerate()
        .filter_map(|(index, font)| {
            let font = font.ok()?;
            let os2 = font.os2().ok();
            let italic = match &os2 {
                Some(os2) => os2.fs_selection().contains(SelectionFlags::ITALIC),
                None => font
                    .head()
                    .is_ok_and(|head| head.mac_style().contains(MacStyle::ITALIC)),
            };
            Some(FaceInfo {
                index: index as u32,
                name: postscript_name(&font).unwrap_or_default(),
                weight: os2.map_or(400, |os2| os2.us_weight_class()),
                italic,
            })
        })
        .collect()
}

// Whether the face maps every character of `text` that is not a space or a control.
pub fn covers(bytes: &[u8], index: u32, text: &str) -> bool {
    let Ok(font) = FontRef::from_index(bytes, index) else {
        return false;
    };
    let Ok(cmap) = font.cmap() else {
        return false;
    };
    text.chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .all(|c| cmap.map_codepoint(c).is_some())
}

fn postscript_name(font: &FontRef) -> Option<String> {
    let name = Names::from_sfnt(font).get(NameId::POSTSCRIPT_NAME)?;
    Some(name.english_or_first()?.name().chars().collect())
}

pub(crate) struct Loaded {
    pub font: Font,
    pub scaler: ScalerFont,
    pub upem: f32,
}

impl Loaded {
    fn new(font: Font) -> Loaded {
        Loaded {
            upem: f32::from(font.units_per_em().max(1)),
            scaler: ScalerFont::force_unhinted(font.clone(), Some(PPEM)),
            font,
        }
    }

    pub fn has(&self, c: char) -> bool {
        self.font.charmap().map_unicode(c).is_some()
    }
}

enum File {
    Asked,
    Failed,
    Ready(Font),
}

enum Device {
    Asked,
    Failed,
    Ready(u16),
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct DeviceKey {
    script: [u8; 4],
    language: Option<String>,
    weight: u16,
    italic: bool,
}

pub(crate) enum Pick {
    Font(u16),
    Wait,
    None,
}

#[derive(Default)]
pub(crate) struct Fonts {
    faces: Vec<FaceSpec>,
    files: HashMap<String, File>,
    devices: HashMap<DeviceKey, Device>,
    device_ids: HashMap<u64, DeviceKey>,
    generation: u64,
    slots: Vec<Option<Loaded>>,
    looks: HashMap<(String, u16), u16>,
    asks: Vec<Ask>,
    reports: Vec<String>,
    reported: HashSet<String>,
}

impl Fonts {
    pub fn faces(&self) -> usize {
        self.faces.len()
    }

    // A new look asks again for its files; slots are never reused, so old glyph images stay unread.
    pub fn set_faces(&mut self, faces: Vec<FaceSpec>, generation: u64) {
        self.generation = generation;
        self.files.clear();
        for (_, slot) in self.looks.drain() {
            self.slots[usize::from(slot)] = None;
        }
        self.devices.retain(|_, d| !matches!(d, Device::Asked));
        let devices = &self.devices;
        self.device_ids.retain(|_, key| devices.contains_key(key));
        self.asks.clear();
        self.faces = faces;
    }

    pub fn loaded(&self, slot: u16) -> Option<&Loaded> {
        self.slots.get(usize::from(slot))?.as_ref()
    }

    pub fn asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    pub fn reports(&mut self) -> Vec<String> {
        std::mem::take(&mut self.reports)
    }

    pub fn report(&mut self, line: String) {
        if self.reported.insert(line.clone()) {
            self.reports.push(line);
        }
    }

    pub fn pick(
        &mut self,
        face: usize,
        script: [u8; 4],
        language: Option<&str>,
        c: char,
        sample: &dyn Fn() -> String,
    ) -> Pick {
        let Fonts {
            faces,
            files,
            devices,
            device_ids,
            slots,
            looks,
            asks,
            generation,
            ..
        } = self;
        let generation = *generation;
        let Some(spec) = faces.get(face) else {
            return Pick::None;
        };
        let has = |slots: &[Option<Loaded>], slot: u16| {
            slots[usize::from(slot)].as_ref().is_some_and(|l| l.has(c))
        };
        let (weight, italic) = (spec.weight, spec.italic);
        let chain = |script: [u8; 4]| {
            spec.scripts
                .iter()
                .find(|(s, _)| *s == script)
                .map_or(&[][..], |(_, chain)| &chain[..])
        };
        let latin = match script == *b"Latn" {
            true => &[][..],
            false => chain(*b"Latn"),
        };
        for name in chain(script).iter().chain(latin) {
            let base = match files.get(name) {
                None => {
                    files.insert(name.clone(), File::Asked);
                    asks.push(Ask::Font(LookFile {
                        name: name.clone(),
                        generation,
                    }));
                    return Pick::Wait;
                }
                Some(File::Asked) => return Pick::Wait,
                Some(File::Failed) => continue,
                Some(File::Ready(base)) => base,
            };
            let key = (name.clone(), weight);
            let slot = match looks.get(&key) {
                Some(slot) => *slot,
                None => {
                    let font = base
                        .instance_builder()
                        .variations([(Tag::new(b"wght"), f32::from(weight))])
                        .build();
                    let Some(slot) = push(slots, Loaded::new(font)) else {
                        return Pick::None;
                    };
                    looks.insert(key, slot);
                    slot
                }
            };
            if has(slots, slot) {
                return Pick::Font(slot);
            }
        }
        let key = DeviceKey {
            script,
            language: language.map(str::to_owned),
            weight,
            italic,
        };
        match devices.get(&key) {
            None => {
                let id = crate::generation();
                asks.push(Ask::DeviceFont(DeviceAsk {
                    id,
                    script: script_name(script),
                    language: key.language.clone(),
                    sample: sample(),
                    weight,
                    italic,
                }));
                device_ids.insert(id, key.clone());
                devices.insert(key, Device::Asked);
                Pick::Wait
            }
            Some(Device::Asked) => Pick::Wait,
            Some(Device::Failed) => Pick::None,
            Some(Device::Ready(slot)) if has(slots, *slot) => Pick::Font(*slot),
            Some(Device::Ready(_)) => Pick::None,
        }
    }

    pub fn set_font(&mut self, name: &str, data: Option<FontData>) {
        if !matches!(self.files.get(name), Some(File::Asked)) {
            return;
        }
        let file = match data {
            None => File::Failed,
            Some(data) => match Font::new(data.blob(), 0) {
                Some(font) => File::Ready(font),
                None => {
                    self.report(format!("font {name}: not a font"));
                    File::Failed
                }
            },
        };
        self.files.insert(name.to_owned(), file);
    }

    pub fn set_device_font(&mut self, id: u64, font: Option<DeviceFont>) {
        let Some(key) = self.device_ids.get(&id).cloned() else {
            return;
        };
        if !matches!(self.devices.get(&key), Some(Device::Asked)) {
            return;
        }
        let loaded = font.and_then(|font| {
            let made = device_font(font, key.weight);
            if made.is_none() {
                self.report(format!(
                    "device font for {}: not a font",
                    script_name(key.script)
                ));
            }
            made
        });
        let device = match loaded.and_then(|l| push(&mut self.slots, l)) {
            Some(slot) => Device::Ready(slot),
            None => Device::Failed,
        };
        self.devices.insert(key, device);
    }
}

fn device_font(font: DeviceFont, weight: u16) -> Option<Loaded> {
    let index = match font.name.is_empty() {
        true => font.index,
        false => {
            let file = FileRef::new(font.data.bytes()).ok()?;
            let found = file
                .fonts()
                .position(|f| f.is_ok_and(|f| postscript_name(&f).as_deref() == Some(&font.name)));
            found.map_or(font.index, |i| i as u32)
        }
    };
    let base = Font::new(font.data.blob(), index)?;
    let instance = match font.axes.is_empty() {
        true => base
            .instance_builder()
            .variations([(Tag::new(b"wght"), f32::from(weight))])
            .build(),
        false => base
            .instance_builder()
            .variations(font.axes.iter().map(|(tag, v)| (Tag::new(tag), *v)))
            .build(),
    };
    Some(Loaded::new(instance))
}

fn push(slots: &mut Vec<Option<Loaded>>, loaded: Loaded) -> Option<u16> {
    let slot = u16::try_from(slots.len()).ok()?;
    slots.push(Some(loaded));
    Some(slot)
}

pub(crate) fn script_name(script: [u8; 4]) -> String {
    String::from_utf8_lossy(&script).into_owned()
}
