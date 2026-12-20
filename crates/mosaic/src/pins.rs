use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::iter::once;

use crate::camera::{MAX_ZOOM, View};
use crate::change::Changes;
use crate::crowd::{Candidate, Showing, Step, choose};
use crate::feel::{Ease, Feel};
use crate::globe::{point, world_x, world_y};
use crate::gpu::{Gpu, Sprite};
use crate::groups::{BubbleSize, Group, Groups, Sizes, TOP, cell, longest, offset};
use crate::labels::place::{Grid, NO_OWNER, Rect, grow, side};
use crate::pictures::{Pictures, Taken};
use crate::vec::Vec3;

const ATLAS_SIDES: [u32; 3] = [512, 1024, 2048];
const GAP: u32 = 1;
const SLIDE: f64 = 0.25;
const TAP: f64 = 44.0;
const HYSTERESIS: f64 = 0.6;
const MARGIN: f64 = 0.25;
const CELL_ZOOM: u8 = 6;
const CELLS: u32 = 1 << CELL_ZOOM;
const GRID: f64 = 64.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub id: String,
    pub lon: f64,
    pub lat: f64,
    // The kind's picture, an entry of the image set.
    pub image: String,
    pub picture: Option<String>,
    // The venue's name, drawn under its pin.
    pub title: Option<String>,
    // A second text right under the title; none is drawn without a title.
    pub detail: Option<String>,
    // Draws its texts in the look's quiet colours.
    pub quiet: bool,
    pub importance: f32,
    // What assistive technology reads for it, in place of the title and the detail.
    pub accessibility_label: Option<String>,
    // Drawn this many times its picture's size, about its anchor; a change animates on the pin curve.
    pub scale: f32,
    // False keeps it out of bubbles and crowding: it is always drawn on its own, with `image`.
    pub groups: bool,
    // Smaller pictures of the image set, largest first, for when there are no bubbles and `image` has no room.
    pub smaller: Vec<String>,
}

impl Pin {
    // The texts drawn under it: its title, then its detail.
    pub(crate) fn texts(&self) -> impl Iterator<Item = &str> {
        let title = self.title.as_deref().filter(|t| !t.is_empty());
        let detail = self.detail.as_deref().filter(|d| !d.is_empty());
        title.into_iter().chain(title.and(detail))
    }

    // Its texts as assistive technology reads them, or none.
    pub(crate) fn read(&self) -> Option<String> {
        let texts: Vec<&str> = self.texts().collect();
        (!texts.is_empty()).then(|| texts.join(", "))
    }
}

// RGBA8, sRGB, straight alpha, top row first; `anchor` is the point on the place, as fractions from the top left; `margin` is drawn but takes no room: top, left, bottom, right in points; `size` is the width it is drawn at in points, `None`: a device pixel for each of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub anchor: [f32; 2],
    pub margin: [f32; 4],
    pub size: Option<f32>,
}

impl Image {
    // The device pixels it is drawn at.
    fn drawn(&self, scale: f64) -> [u32; 2] {
        let own = [self.width, self.height];
        self.size.map_or(own, |size| {
            let k = f64::from(size) * scale / f64::from(self.width);
            own.map(|v| (f64::from(v) * k).round().max(1.0) as u32)
        })
    }
}

// Image-set names of the bubble and digits 0 to 9; `label` is read aloud, `{count}` replaced, else the count alone.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub image: String,
    pub digits: [String; 10],
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    Pin(String),
    Marker(String),
    Bubble { lon: f64, lat: f64, zoom: f64 },
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PinError {
    #[error("two pins have the id {0:?}")]
    SameId(String),
    #[error("pin {0:?}: the place is not a finite longitude and a latitude within ±90")]
    Place(String),
    #[error("pin {0:?}: the scale is not a finite number of at least 0")]
    Scale(String),
    #[error("two images have the name {0:?}")]
    SameImage(String),
    #[error("image {0:?} has no pixels")]
    Empty(String),
    #[error("{name:?}: {len} bytes are not {width} by {height} RGBA pixels")]
    Pixels {
        name: String,
        width: u32,
        height: u32,
        len: usize,
    },
    #[error("image {0:?}: the anchor is not finite")]
    Anchor(String),
    #[error("image {0:?}: the margin is not four finite numbers of at least 0")]
    Margin(String),
    #[error("image {0:?}: the size is not a finite number above 0")]
    Size(String),
    #[error("image {0:?} does not fit in a 2048 by 2048 atlas with the images before it")]
    Fit(String),
    #[error(
        "pin {id:?} names image {image:?}, which is not in the images; {count} pins like it count in bubbles but are not drawn"
    )]
    NoImage {
        id: String,
        image: String,
        count: usize,
    },
    #[error(
        "pin {id:?} names smaller image {image:?}, which is not in the images; {count} pins have such a name, which is skipped"
    )]
    NoSmaller {
        id: String,
        image: String,
        count: usize,
    },
    #[error("the bubble names image {0:?}, which is not in the images; no bubble is drawn")]
    NoBubble(String),
    #[error("the zoom pins show from is {0}, which is not finite")]
    FromZoom(f64),
    #[error(
        "picture {name:?} is {} by {}, but its kind's picture is {} by {}",
        size[0], size[1], kind[0], kind[1]
    )]
    PictureSize {
        name: String,
        size: [u32; 2],
        kind: [u32; 2],
    },
}

#[derive(Clone, Copy)]
pub(crate) struct Kind {
    // In device pixels; `rect` is in the picture's own.
    pub size: [u32; 2],
    pub anchor: [f32; 2],
    margin: [f32; 4],
    pub rect: [u16; 4],
}

impl Kind {
    fn texels(&self) -> [u32; 2] {
        [self.rect[2], self.rect[3]].map(u32::from)
    }

    pub(crate) fn body(&self, scale: f64) -> Rect {
        body(self.size, self.margin, scale)
    }

    // The picture's corner on screen, drawn `k` times its size for a place at `at`.
    fn corner(&self, at: [f64; 2], k: f64) -> [f64; 2] {
        corner(at, self.anchor, self.size.map(|v| f64::from(v) * k))
    }
}

struct Art {
    bubble: u16,
    digits: [u16; 10],
    size: BubbleSize,
}

#[derive(Clone, Copy)]
struct Slide {
    from: u8,
    to: u8,
    start: f64,
}

#[derive(Clone, Copy)]
struct Fly {
    lon: f64,
    lat: f64,
    zoom: f64,
}

#[derive(Clone, Copy)]
struct Item {
    group: Group,
    at: [f64; 2],
    opacity: f32,
    settled: bool,
    landing: bool,
    fly: Fly,
}

#[derive(Clone)]
struct Cluster {
    group: Group,
    at: [f64; 2],
    members: Vec<(Group, [f64; 2])>,
    fly: Fly,
}

impl Cluster {
    fn of(item: &Item) -> Cluster {
        Cluster {
            group: item.group,
            at: item.at,
            members: vec![(item.group, item.at)],
            fly: item.fly,
        }
    }
}

#[derive(Clone, Copy)]
struct Move {
    fine: (Group, Fly),
    coarse: (Group, Fly),
    splitting: bool,
    start: f64,
}

// A pin or bubble the last frame drew: its box in device pixels, and the place it stands for on screen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub rect: [f64; 4],
    pub at: [f64; 2],
    pub pin: u32,
    pub count: u32,
    // A single pin drawn at its own place, not sliding.
    pub settled: bool,
    // Which of a pin's pictures it is, 0 the largest.
    pub step: usize,
    // Where a tap on it flies: longitude, latitude and zoom.
    pub split: [f64; 3],
}

enum Tap {
    Pin(u32),
    Bubble(Fly),
}

struct Hit {
    rect: [f64; 4],
    tap: Tap,
}

// The feel's values for pins: times in seconds on their curves, the tap target in points.
#[derive(Clone, Copy)]
struct PinFeel {
    slide: f64,
    hysteresis: f64,
    tap: f64,
    ease: Ease,
}

impl Default for PinFeel {
    fn default() -> PinFeel {
        PinFeel {
            slide: SLIDE,
            hysteresis: HYSTERESIS,
            tap: TAP,
            ease: Ease::default(),
        }
    }
}

pub(crate) struct Pins {
    feel: PinFeel,
    grows: Changes,
    now: f64,
    animating: bool,
    scale: f64,
    names: HashMap<String, u16>,
    kinds: Vec<Kind>,
    images: Vec<(String, Image)>,
    icons: Vec<(String, Image)>,
    icon_rects: HashMap<String, [u16; 4]>,
    pins: Vec<Pin>,
    places: Vec<Vec3>,
    cells: Vec<u32>,
    rank: Vec<u32>,
    kind_of: Vec<Option<u16>>,
    // Per pin, its pictures that are in the image set, largest first; none without its own kind's.
    steps: Vec<Vec<u16>>,
    // The pins drawn or nearly so in the last frame without bubbles.
    showing: HashMap<u32, Showing>,
    best: HashMap<String, u32>,
    bubble: Option<Bubble>,
    art: Option<Art>,
    missing_art: Option<String>,
    groups: Groups,
    stale: bool,
    shown: Option<u8>,
    slide: Option<Slide>,
    clusters: Vec<Cluster>,
    moves: Vec<Move>,
    from: f64,
    on: Option<bool>,
    fade: Option<f64>,
    pictures: Pictures,
    hits: Vec<Hit>,
    drawn: Vec<Shown>,
    frame: u64,
    reports: Vec<PinError>,
}

impl Pins {
    pub(crate) fn new() -> Pins {
        Pins {
            feel: PinFeel::default(),
            grows: Changes::default(),
            now: 0.0,
            animating: false,
            scale: 1.0,
            names: HashMap::new(),
            kinds: Vec::new(),
            images: Vec::new(),
            icons: Vec::new(),
            icon_rects: HashMap::new(),
            pins: Vec::new(),
            places: Vec::new(),
            cells: Vec::new(),
            rank: Vec::new(),
            kind_of: Vec::new(),
            steps: Vec::new(),
            showing: HashMap::new(),
            best: HashMap::new(),
            bubble: None,
            art: None,
            missing_art: None,
            groups: Groups::default(),
            stale: false,
            shown: None,
            slide: None,
            clusters: Vec::new(),
            moves: Vec::new(),
            from: 0.0,
            on: None,
            fade: None,
            pictures: Pictures::default(),
            hits: Vec::new(),
            drawn: Vec::new(),
            frame: 0,
            reports: Vec::new(),
        }
    }

    pub(crate) fn set_images(
        &mut self,
        gpu: &mut Gpu,
        images: Vec<(String, Image)>,
    ) -> Result<bool, PinError> {
        let mut names = HashMap::with_capacity(images.len());
        for (i, (name, image)) in images.iter().enumerate() {
            check_image(name, image)?;
            if !image.anchor.iter().all(|a| a.is_finite()) {
                return Err(PinError::Anchor(name.clone()));
            }
            if !image.margin.iter().all(|m| m.is_finite() && *m >= 0.0) {
                return Err(PinError::Margin(name.clone()));
            }
            if !image.size.is_none_or(|s| s.is_finite() && s > 0.0) {
                return Err(PinError::Size(name.clone()));
            }
            let Ok(index) = u16::try_from(i) else {
                return Err(PinError::Fit(name.clone()));
            };
            if names.insert(name.clone(), index).is_some() {
                return Err(PinError::SameImage(name.clone()));
            }
        }
        if images == self.images {
            return Ok(false);
        }
        let rects = upload(gpu, &images, &self.icons)?;
        let (rects, icons) = rects.split_at(images.len());
        self.icon_rects = named_rects(&self.icons, icons);
        self.kinds = images
            .iter()
            .zip(rects)
            .map(|((_, image), rect)| Kind {
                size: image.drawn(self.scale),
                anchor: image.anchor,
                margin: image.margin,
                rect: *rect,
            })
            .collect();
        let resized = self.images.iter().any(|(name, old)| {
            names.get(name).is_some_and(|&i| {
                let new = &images[usize::from(i)].1;
                [new.width, new.height] != [old.width, old.height]
            })
        });
        self.images = images;
        self.names = names;
        self.showing.clear();
        self.named();
        if resized || self.slot() != self.pictures.slot() {
            self.forget();
        }
        self.resolve_art();
        self.stale = true;
        Ok(true)
    }

    // One icon by name, packed into the kind atlas beside the images; a refused icon keeps the one before.
    pub(crate) fn set_icon(
        &mut self,
        gpu: &mut Gpu,
        name: &str,
        image: Image,
    ) -> Result<(), PinError> {
        check_image(name, &image)?;
        let mut icons: Vec<(String, Image)> = self
            .icons
            .iter()
            .filter(|(n, _)| n != name)
            .cloned()
            .collect();
        icons.push((name.to_owned(), image));
        let rects = upload(gpu, &self.images, &icons)?;
        let (rects, placed) = rects.split_at(self.images.len());
        for (kind, rect) in self.kinds.iter_mut().zip(rects) {
            kind.rect = *rect;
        }
        self.icon_rects = named_rects(&icons, placed);
        self.icons = icons;
        Ok(())
    }

    pub(crate) fn forget_icons(&mut self) {
        self.icons.clear();
        self.icon_rects.clear();
    }

    pub(crate) fn image(&self, name: &str) -> Option<&Kind> {
        Some(&self.kinds[usize::from(*self.names.get(name)?)])
    }

    // An icon's rect in the kind atlas; its size is the rect's.
    pub(crate) fn icon(&self, name: &str) -> Option<[u16; 4]> {
        self.icon_rects.get(name).copied()
    }

    // The bubble slide on `transition`, and scale changes on `pin`, from the feel.
    pub(crate) fn set_feel(&mut self, feel: &Feel, transition: Ease, pin: Ease) {
        if feel.bubble_hysteresis != self.feel.hysteresis {
            self.stale = true;
        }
        self.feel = PinFeel {
            slide: transition.time(feel.bubble_slide),
            hysteresis: feel.bubble_hysteresis,
            tap: feel.tap_target,
            ease: transition,
        };
        self.grows.set_feel(feel.pin_grow, pin);
    }

    pub(crate) fn set_pins(&mut self, pins: Vec<Pin>) -> Result<(), PinError> {
        let mut ids = HashSet::with_capacity(pins.len());
        for pin in &pins {
            if !(pin.lon.is_finite() && pin.lat.is_finite() && pin.lat.abs() <= 90.0) {
                return Err(PinError::Place(pin.id.clone()));
            }
            if !(pin.scale.is_finite() && pin.scale >= 0.0) {
                return Err(PinError::Scale(pin.id.clone()));
            }
            if !ids.insert(pin.id.as_str()) {
                return Err(PinError::SameId(pin.id.clone()));
            }
        }
        self.restate(&pins, &ids);
        let mut order: Vec<u32> = (0..pins.len() as u32).collect();
        order.sort_unstable_by(|&a, &b| {
            let (a, b) = (&pins[a as usize], &pins[b as usize]);
            b.importance
                .total_cmp(&a.importance)
                .then_with(|| a.id.cmp(&b.id))
        });
        self.rank = vec![0; pins.len()];
        for (r, &i) in order.iter().enumerate() {
            self.rank[i as usize] = r as u32;
        }
        self.places = pins
            .iter()
            .map(|p| point(p.lon.to_radians(), p.lat.to_radians()))
            .collect();
        self.cells = pins
            .iter()
            .map(|p| cell([world_x(p.lon), world_y(p.lat)]))
            .collect();
        self.pins = pins;
        self.named();
        self.stale = true;
        Ok(())
    }

    pub(crate) fn set_bubble(&mut self, bubble: Option<Bubble>) {
        self.bubble = bubble;
        self.resolve_art();
        self.stale = true;
    }

    pub(crate) fn set_scale(&mut self, scale: f64) {
        if scale != self.scale {
            self.scale = scale;
            for (kind, (_, image)) in self.kinds.iter_mut().zip(&self.images) {
                kind.size = image.drawn(scale);
            }
            self.resolve_art();
            self.forget();
            self.stale = true;
        }
    }

    pub(crate) fn set_from(&mut self, zoom: f64) {
        match zoom.is_finite() {
            true => self.from = zoom,
            false => self.reports.push(PinError::FromZoom(zoom)),
        }
    }

    pub(crate) fn set_picture(
        &mut self,
        gpu: &mut Gpu,
        name: &str,
        size: [u32; 2],
        pixels: &[u8],
    ) -> Result<(), PinError> {
        let kind = self.best.get(name).and_then(|&p| {
            let k = self.kind_of[p as usize]?;
            Some(self.kinds[usize::from(k)].texels())
        });
        match self.pictures.take(name, size, pixels.len(), kind)? {
            Taken::Dropped => {}
            Taken::Store(rect) => gpu.write_own(rect, pixels),
        }
        Ok(())
    }

    pub(crate) fn wanted(&mut self) -> Vec<String> {
        self.pictures.take_asked()
    }

    // Every pin and bubble the last frame drew, topmost last.
    pub(crate) fn drawn(&self) -> &[Shown] {
        &self.drawn
    }

    pub(crate) fn pin(&self, p: u32) -> &Pin {
        &self.pins[p as usize]
    }

    pub(crate) fn place(&self, p: u32) -> Vec3 {
        self.places[p as usize]
    }

    pub(crate) fn bubble_label(&self, count: u32) -> String {
        let count = count.to_string();
        match self.bubble.as_ref().and_then(|b| b.label.as_deref()) {
            Some(label) => label.replace("{count}", &count),
            None => count,
        }
    }

    // Importance, higher first, then id.
    pub(crate) fn rank(&self, p: u32) -> u32 {
        self.rank[p as usize]
    }

    pub(crate) fn busy(&self) -> bool {
        self.slide.is_some() || self.fade.is_some() || !self.moves.is_empty() || self.animating
    }

    pub(crate) fn reports(&mut self) -> Vec<PinError> {
        std::mem::take(&mut self.reports)
    }

    pub(crate) fn pick(&self, at: [f64; 2]) -> Option<Picked> {
        let hit = self.hits.iter().rev().find(|h| {
            let [x0, y0, x1, y1] = h.rect;
            (x0..=x1).contains(&at[0]) && (y0..=y1).contains(&at[1])
        })?;
        Some(match hit.tap {
            Tap::Pin(p) => Picked::Pin(self.pins[p as usize].id.clone()),
            Tap::Bubble(Fly { lon, lat, zoom }) => Picked::Bubble { lon, lat, zoom },
        })
    }

    // `blocks` are the boxes of markers, which pins give way to when there are no bubbles.
    pub(crate) fn frame(&mut self, view: &View, now: f64, blocks: &[Rect]) -> Vec<Sprite> {
        if self.stale {
            self.rebuild();
        }
        self.frame += 1;
        self.now = now;
        self.animating = false;
        self.hits.clear();
        self.drawn.clear();
        let slide = self.feel.slide;
        self.moves.retain(|m| now - m.start < slide);
        let zoom = view.camera().zoom;
        let nearest = zoom.round().clamp(0.0, f64::from(TOP)) as u8;
        match self.shown {
            None => self.shown = Some(nearest),
            Some(shown)
                if nearest != shown && (zoom - f64::from(shown)).abs() >= self.feel.hysteresis =>
            {
                self.slide = Some(Slide {
                    from: shown,
                    to: nearest,
                    start: now,
                });
                self.shown = Some(nearest);
            }
            Some(_) => {}
        }
        let shown = self.shown.unwrap_or(nearest);
        let mut eased = 1.0;
        if let Some(slide) = self.slide {
            let t = self.along(slide.start, now);
            if t < 1.0 {
                eased = self.feel.ease.at(t);
            } else {
                self.slide = None;
            }
        }
        let on = zoom >= self.from;
        let level = self.level(on, now);
        if self.pins.is_empty() || level <= 0.0 {
            self.showing.clear();
            return Vec::new();
        }
        let grown = view.grown(MARGIN);
        let mut cells: Vec<u32> = grown
            .cover_at(CELL_ZOOM)
            .iter()
            .map(|t| t.y * CELLS + t.x)
            .collect();
        let [w, h] = grown.size();
        for (lat, row) in [(90.0, 0), (-90.0, CELLS - 1)] {
            if grown
                .project(0.0, lat)
                .is_some_and(|[x, y]| (0.0..=w).contains(&x) && (0.0..=h).contains(&y))
            {
                cells.extend((0..CELLS).map(|x| row * CELLS + x));
            }
        }
        cells.sort_unstable();
        cells.dedup();
        let sprites = if self.art.is_some() {
            self.showing.clear();
            if on {
                self.ask(view, shown, &cells);
            }
            let items = self.items(view, shown, &cells, eased);
            let items = self.gather(view, items, now);
            self.sprites(view, items, level as f32)
        } else {
            self.crowd(view, &cells, blocks, on, level as f32)
        };
        if !on {
            self.hits.clear();
            self.drawn.iter_mut().for_each(|d| d.settled = false);
        }
        sprites
    }

    // The fraction of a slide `start` began, 1 once it is over.
    fn along(&self, start: f64, now: f64) -> f64 {
        match self.feel.slide > 0.0 {
            true => (now - start) / self.feel.slide,
            false => 1.0,
        }
    }

    fn level(&mut self, on: bool, now: f64) -> f64 {
        match self.on {
            Some(was) if was != on => {
                let done = self
                    .fade
                    .map_or(1.0, |start| self.along(start, now).clamp(0.0, 1.0));
                self.fade = Some(now - (1.0 - done) * self.feel.slide);
            }
            _ => {}
        }
        self.on = Some(on);
        let Some(start) = self.fade else {
            return if on { 1.0 } else { 0.0 };
        };
        let t = self.along(start, now);
        if t >= 1.0 {
            self.fade = None;
        }
        let k = self.feel.ease.at(t).clamp(0.0, 1.0);
        if on { k } else { 1.0 - k }
    }

    fn ask(&mut self, view: &View, shown: u8, cells: &[u32]) {
        let budget = self.pictures.budget();
        if budget == 0 {
            return;
        }
        let [w, h] = view.size();
        let (mx, my) = (w * MARGIN, h * MARGIN);
        let mut found: Vec<(u32, u32)> = Vec::new();
        for zoom in [shown, (shown + 1).min(TOP)] {
            for &c in cells {
                for i in self.groups.in_cell(zoom, c) {
                    let g = self.groups.get(zoom, i);
                    let p = g.pin as usize;
                    if g.count != 1 || self.kind_of[p].is_none() || self.pins[p].picture.is_none() {
                        continue;
                    }
                    let Some([x, y]) = view.project_point(self.places[p]) else {
                        continue;
                    };
                    if x >= -mx && x <= w + mx && y >= -my && y <= h + my {
                        found.push((self.rank[p], g.pin));
                    }
                }
            }
        }
        self.want(found);
    }

    // Asks for the own pictures of these pins, each with its rank, as many as fit.
    fn want(&mut self, mut found: Vec<(u32, u32)>) {
        found.sort_unstable();
        found.dedup();
        let mut seen = HashSet::new();
        let names = found
            .iter()
            .filter_map(|&(_, p)| self.pins[p as usize].picture.as_deref())
            .filter(|n| seen.insert(*n))
            .take(self.pictures.budget());
        self.pictures.want(self.frame, names);
    }

    fn items(&self, view: &View, shown: u8, cells: &[u32], eased: f64) -> Vec<Item> {
        let mut items = Vec::new();
        let (fine, coarse) = match self.slide {
            Some(s) => (s.from.max(s.to), s.from.min(s.to)),
            None => (shown, shown),
        };
        let splitting = self.slide.is_some_and(|s| s.to > s.from);
        let mut fading = HashSet::new();
        for &c in cells {
            for i in self.groups.in_cell(fine, c) {
                let group = self.groups.get(fine, i);
                let own = self.places[group.pin as usize];
                let a = self.groups.ancestor(fine, i, coarse);
                let whole = self.groups.get(coarse, a);
                if whole.count == group.count {
                    if let Some(at) = view.project_point(own) {
                        items.push(Item {
                            group,
                            at,
                            opacity: 1.0,
                            settled: true,
                            landing: false,
                            fly: self.split(group),
                        });
                    }
                    continue;
                }
                fading.insert(a);
                let bubble = self.places[whole.pin as usize];
                let shade = eased.clamp(0.0, 1.0);
                let (place, opacity) = match splitting {
                    true => (slerp(bubble, own, eased), shade),
                    false => (slerp(own, bubble, eased), 1.0 - shade),
                };
                if let Some(at) = view.project_point(place) {
                    items.push(Item {
                        group,
                        at,
                        opacity: opacity as f32,
                        settled: false,
                        landing: splitting,
                        fly: self.split(group),
                    });
                }
            }
        }
        for a in fading {
            let group = self.groups.get(coarse, a);
            if let Some(at) = view.project_point(self.places[group.pin as usize]) {
                let shade = eased.clamp(0.0, 1.0);
                let opacity = if splitting { 1.0 - shade } else { shade };
                items.push(Item {
                    group,
                    at,
                    opacity: opacity as f32,
                    settled: false,
                    landing: !splitting,
                    fly: self.split(group),
                });
            }
        }
        items.retain(|item| item.opacity > 0.0);
        items
    }

    fn gather(&mut self, view: &View, items: Vec<Item>, now: f64) -> Vec<Item> {
        let [w, h] = view.size();
        let (mut taking, mut out): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| {
            i.settled
                && self
                    .boxes(i.group, i.at)
                    .is_some_and(|[r, _]| r[0] < w && r[2] > 0.0 && r[1] < h && r[3] > 0.0)
        });
        let landing: Vec<Cluster> = out.iter().filter(|i| i.landing).map(Cluster::of).collect();
        taking.sort_unstable_by_key(|i| self.rank[i.group.pin as usize]);
        let mut clusters = self.clusters(view, &taking);
        let drawn = clusters.len();
        clusters.extend(
            out.iter()
                .filter(|i| !i.settled && !i.landing)
                .map(Cluster::of),
        );
        if !same(&clusters, &self.clusters) {
            self.regroup(&clusters, now);
        }
        self.clusters = clusters;
        let key = |g: &Group| (g.pin, g.count);
        let leaving: HashSet<(u32, u32)> = self.clusters[drawn..]
            .iter()
            .map(|c| key(&c.group))
            .collect();
        let standing: HashSet<(u32, u32)> = self
            .moves
            .iter()
            .map(|m| key(if m.splitting { &m.fine.0 } else { &m.coarse.0 }))
            .collect();
        for c in &self.clusters[..drawn] {
            if !standing.contains(&key(&c.group)) {
                out.push(Item {
                    group: c.group,
                    at: c.at,
                    opacity: 1.0,
                    settled: true,
                    landing: false,
                    fly: c.fly,
                });
            }
        }
        self.clusters.extend(landing);
        let mut fading = HashSet::new();
        for m in &self.moves {
            let e = self.feel.ease.at(self.along(m.start, now));
            let place = |g: &Group| self.places[g.pin as usize];
            let (fine, coarse) = (place(&m.fine.0), place(&m.coarse.0));
            let shade = e.clamp(0.0, 1.0);
            let (at, opacity) = match m.splitting {
                true => (slerp(coarse, fine, e), shade),
                false => (slerp(fine, coarse, e), 1.0 - shade),
            };
            let mut push = |(group, fly): (Group, Fly), place: Vec3, opacity: f64| {
                if let Some(at) = view.project_point(place) {
                    out.push(Item {
                        group,
                        at,
                        opacity: opacity as f32,
                        settled: false,
                        landing: false,
                        fly,
                    });
                }
            };
            if !leaving.contains(&key(&m.fine.0)) {
                push(m.fine, at, opacity);
            }
            if fading.insert(key(&m.coarse.0)) {
                push(m.coarse, coarse, 1.0 - opacity);
            }
        }
        out.retain(|item| item.opacity > 0.0);
        out.sort_unstable_by_key(|item| {
            (
                Reverse(self.rank[item.group.pin as usize]),
                Reverse(item.group.count),
            )
        });
        out
    }

    fn clusters(&self, view: &View, taking: &[Item]) -> Vec<Cluster> {
        let last: HashMap<u32, u32> = self
            .clusters
            .iter()
            .flat_map(|c| c.members.iter().map(|(g, _)| (g.pin, c.group.pin)))
            .collect();
        let was: Vec<Option<&u32>> = taking.iter().map(|i| last.get(&i.group.pin)).collect();
        let mut found: Vec<Option<Cluster>> = taking.iter().map(|i| Some(Cluster::of(i))).collect();
        let picture = |c: &Cluster| self.picture(c.group, c.at).unwrap_or([0.0; 4]);
        let mut boxes: Vec<[f64; 4]> = found.iter().flatten().map(picture).collect();
        let [w, h] = view.size();
        let mut grid = Grid::new([0.0, 0.0, w, h], GRID * view.scale());
        for (i, &r) in boxes.iter().enumerate() {
            grid.insert(r, i as u32);
        }
        let zoom = view.camera().zoom;
        let mut grew = vec![0; found.len()];
        for pass in 1.. {
            let mut changed = false;
            for i in 1..found.len() {
                let Some(a) = &found[i] else { continue };
                if !self.pins[a.group.pin as usize].groups {
                    continue;
                }
                let ra = boxes[i];
                let fresh = |j: usize| grew[j] + 1 >= pass;
                let keeper = grid
                    .near(grow(ra, side(ra) / 10.0))
                    .map(|j| j as usize)
                    .filter(|&j| j < i && (fresh(i) || fresh(j)))
                    .filter(|&j| {
                        found[j].as_ref().is_some_and(|b| {
                            let rb = boxes[j];
                            if !self.pins[b.group.pin as usize].groups {
                                return false;
                            }
                            let together = was[i].is_some() && was[i] == was[j];
                            overlap(ra, rb)
                                > match together {
                                    true => -side(ra).min(side(rb)) / 10.0,
                                    false => 2.0,
                                }
                                && clearing(zoom, (ra, a.at), (rb, b.at)) <= MAX_ZOOM
                        })
                    })
                    .min();
                if let Some(j) = keeper {
                    let a = found[i].take().expect("checked above");
                    let b = found[j].as_mut().expect("found above");
                    b.group.count += a.group.count;
                    b.members.extend(a.members);
                    boxes[j] = picture(b);
                    grid.insert(boxes[j], j as u32);
                    grew[j] = pass;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        found
            .into_iter()
            .flatten()
            .map(|mut c| {
                if c.members.len() > 1 {
                    c.fly = self.flight(view, &c);
                }
                c
            })
            .collect()
    }

    fn flight(&self, view: &View, c: &Cluster) -> Fly {
        let (lo, hi) = c.members.iter().fold(
            ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |(lo, hi), &(_, at)| {
                (
                    [0, 1].map(|n| lo[n].min(at[n])),
                    [0, 1].map(|n| hi[n].max(at[n])),
                )
            },
        );
        let pin = &self.pins[c.group.pin as usize];
        let (lon, lat) = view
            .unproject([0, 1].map(|n| (lo[n] + hi[n]) / 2.0))
            .unwrap_or((pin.lon, pin.lat));
        let there = view.centred(lon, lat);
        let placed: Vec<([f64; 4], [f64; 2])> = c
            .members
            .iter()
            .filter_map(|&(g, _)| {
                let at = there.project_point(self.places[g.pin as usize])?;
                Some((self.picture(g, at)?, at))
            })
            .collect();
        let zoom = view.camera().zoom;
        let mut clear = zoom;
        for (i, &a) in placed.iter().enumerate() {
            for &b in &placed[i + 1..] {
                let z = clearing(zoom, a, b);
                if z <= MAX_ZOOM {
                    clear = clear.max(z);
                }
            }
        }
        let half = view.size().map(|s| s / 2.0);
        let mut fit = f64::INFINITY;
        for (r, at) in placed {
            for n in 0..2 {
                let d = at[n] - half[n];
                let reach = if d > 0.0 {
                    r[n + 2] - at[n]
                } else {
                    at[n] - r[n]
                };
                if d != 0.0 {
                    fit = fit.min((half[n] - reach) / d.abs());
                }
            }
        }
        Fly {
            lon,
            lat,
            zoom: clear.min(zoom + fit.max(1.0).log2()).min(MAX_ZOOM),
        }
    }

    fn split(&self, g: Group) -> Fly {
        let pin = &self.pins[g.pin as usize];
        Fly {
            lon: pin.lon,
            lat: pin.lat,
            zoom: f64::from(g.split),
        }
    }

    fn regroup(&mut self, new: &[Cluster], now: f64) {
        let key = |g: &Group| (g.pin, g.count);
        let alive: HashSet<(u32, u32)> = new.iter().map(|c| key(&c.group)).collect();
        self.moves
            .retain(|m| alive.contains(&key(if m.splitting { &m.fine.0 } else { &m.coarse.0 })));
        let old: HashMap<u32, usize> = self
            .clusters
            .iter()
            .enumerate()
            .flat_map(|(o, c)| c.members.iter().map(move |(g, _)| (g.pin, o)))
            .collect();
        let pins = |c: &Cluster| {
            c.members
                .iter()
                .map(|(g, _)| g.pin)
                .collect::<HashSet<u32>>()
        };
        for n in new {
            let mut olds: Vec<usize> = n
                .members
                .iter()
                .filter_map(|(g, _)| old.get(&g.pin).copied())
                .collect();
            olds.sort_unstable();
            olds.dedup();
            let mine = pins(n);
            for o in olds {
                let was = &self.clusters[o];
                let theirs = pins(was);
                if theirs == mine {
                    continue;
                }
                let splitting = mine.is_subset(&theirs);
                let (n, was) = ((n.group, n.fly), (was.group, was.fly));
                self.moves.push(Move {
                    fine: if splitting { n } else { was },
                    coarse: if splitting { was } else { n },
                    splitting,
                    start: now,
                });
            }
        }
    }

    // The box of the whole picture drawn for a pin or bubble, and its body's, in device pixels.
    fn boxes(&self, g: Group, at: [f64; 2]) -> Option<[Rect; 2]> {
        let (kind, width) = if g.count == 1 {
            let kind = &self.kinds[usize::from(self.kind_of[g.pin as usize]?)];
            (kind, kind.size[0])
        } else {
            let art = self.art.as_ref()?;
            let kind = &self.kinds[usize::from(art.bubble)];
            (kind, art.size.wide(g.count))
        };
        let size = [width, kind.size[1]];
        let [w, h] = size.map(f64::from);
        let corner = corner(at, kind.anchor, [w, h]);
        Some([
            placed(corner, [0.0, 0.0, w, h], 1.0),
            placed(corner, body(size, kind.margin, self.scale), 1.0),
        ])
    }

    fn picture(&self, g: Group, at: [f64; 2]) -> Option<Rect> {
        self.boxes(g, at).map(|[_, body]| body)
    }

    fn sprites(&mut self, view: &View, items: Vec<Item>, level: f32) -> Vec<Sprite> {
        let [w, h] = view.size();
        let mut sprites = Vec::with_capacity(items.len());
        for item in items {
            let g = item.group;
            let (rect, tap) = if g.count == 1 {
                let p = g.pin as usize;
                let Some(k) = self.kind_of[p] else { continue };
                let kind = self.kinds[usize::from(k)];
                let grow = self.grow(p);
                let size = kind.size.map(|v| f64::from(v) * grow);
                let at = top_left(item.at, kind.anchor, size);
                if !on_screen(at, size, [w, h]) {
                    continue;
                }
                let (rect, texture) = self.texture(p, &kind);
                sprites.push(sized(at, size, rect, item.opacity * level, texture));
                let body = placed(at.map(f64::from), kind.body(self.scale), grow);
                (body, Tap::Pin(g.pin))
            } else {
                let Some(art) = &self.art else { continue };
                let b = &self.kinds[usize::from(art.bubble)];
                let size = [art.size.wide(g.count), b.size[1]];
                let at = top_left(item.at, b.anchor, size.map(f64::from));
                if !on_screen(at, size.map(f64::from), [w, h]) {
                    continue;
                }
                let o = item.opacity * level;
                widened(&mut sprites, at, b.rect, b.size, size[0], o, [0.0; 4]);
                let body = body(size, b.margin, self.scale);
                let start = |i: usize, long: u32| {
                    at[i] + ((body[i] + body[i + 2] - f64::from(long)) / 2.0).floor() as f32
                };
                let mut x = start(0, art.size.number(g.count));
                for digit in g.count.to_string().bytes().map(|d| usize::from(d - b'0')) {
                    let d = &self.kinds[usize::from(art.digits[digit])];
                    let [left, ink] = art.size.inks[digit];
                    let y = start(1, d.size[1]);
                    sprites.push(sprite([x - left as f32, y], d.size, d.rect, o, 0));
                    x += (ink + art.size.gap) as f32;
                }
                (placed(at.map(f64::from), body, 1.0), Tap::Bubble(item.fly))
            };
            let shown = Shown {
                rect,
                at: item.at,
                pin: g.pin,
                count: g.count,
                settled: item.settled && g.count == 1,
                step: 0,
                split: [item.fly.lon, item.fly.lat, item.fly.zoom],
            };
            self.record(shown, tap);
        }
        sprites
    }

    // Every pin near the screen with its largest picture that has room: markers come first, then pins out of crowding, then the rest by rank.
    fn crowd(
        &mut self,
        view: &View,
        cells: &[u32],
        blocks: &[Rect],
        on: bool,
        level: f32,
    ) -> Vec<Sprite> {
        let [w, h] = view.size();
        let (mx, my) = (w * MARGIN, h * MARGIN);
        let area = [-mx, -my, w + mx, h + my];
        let near = self.near(view, cells, area);
        let steps = self.room(&near, area, blocks);
        let mut pins: Vec<((Group, [f64; 2]), Step)> = near.into_iter().zip(steps).collect();
        if on {
            let full = pins.iter().filter(|(_, step)| *step == Some(0));
            let own = full
                .map(|((g, _), _)| (self.rank[g.pin as usize], g.pin))
                .filter(|&(_, p)| self.pins[p as usize].picture.is_some())
                .collect();
            self.want(own);
        }
        pins.sort_unstable_by_key(|((g, _), _)| Reverse(self.rank[g.pin as usize]));
        let before = std::mem::take(&mut self.showing);
        let mut sprites = Vec::with_capacity(pins.len());
        for ((g, at), step) in pins {
            let mut showing = before.get(&g.pin).copied().unwrap_or(Showing::at(step));
            let along = showing.turn(step, self.now, self.feel.slide);
            self.animating |= along.is_some();
            self.showing.insert(g.pin, showing);
            let p = g.pin as usize;
            let grow = self.grow(p);
            let side = |kind: Option<Kind>| {
                kind.map_or(0.0, |kind| f64::from(longest(kind.body(self.scale))))
            };
            let (from, to) = (self.kind_at(p, showing.from), self.kind_at(p, showing.to));
            let e = along.map_or(1.0, |t| self.feel.ease.at(t));
            let size = (side(from) + (side(to) - side(from)) * e).max(0.0);
            let fades = [(showing.from, from, 1.0 - e), (showing.to, to, e)]
                .map(|(step, kind, shade)| (step, kind, size / side(kind), shade));
            for (step, kind, k, shade) in fades {
                let Some(kind) = kind.filter(|_| shade > 0.0) else {
                    continue;
                };
                let size = kind.size.map(|v| f64::from(v) * k * grow);
                let at = top_left(at, kind.anchor, size);
                if !on_screen(at, size, [w, h]) {
                    continue;
                }
                let (rect, texture) = match step {
                    Some(0) => self.texture(p, &kind),
                    _ => (kind.rect, 0),
                };
                let opacity = shade.min(1.0) as f32 * level;
                sprites.push(sized(at, size, rect, opacity, texture));
            }
            let (Some(step), Some(kind)) = (step, self.kind_at(p, step)) else {
                continue;
            };
            let size = kind.size.map(|v| f64::from(v) * grow);
            let corner = top_left(at, kind.anchor, size);
            if on_screen(corner, size, [w, h]) {
                let fly = self.split(g);
                let shown = Shown {
                    rect: placed(corner.map(f64::from), kind.body(self.scale), grow),
                    at,
                    pin: g.pin,
                    count: 1,
                    settled: step == 0,
                    step,
                    split: [fly.lon, fly.lat, fly.zoom],
                };
                self.record(shown, Tap::Pin(g.pin));
            }
        }
        sprites
    }

    // The pins whose largest picture meets `area`, in the order they take room.
    fn near(&self, view: &View, cells: &[u32], area: Rect) -> Vec<(Group, [f64; 2])> {
        let mut near: Vec<(Group, [f64; 2])> = cells
            .iter()
            .flat_map(|&c| self.groups.in_cell(TOP, c))
            .filter_map(|i| {
                let g = self.groups.get(TOP, i);
                let p = g.pin as usize;
                let kind = self.kind_at(p, Some(0))?;
                let at = view.project_point(self.places[p])?;
                let k = f64::from(self.pins[p].scale);
                let [w, h] = kind.size.map(f64::from);
                let whole = placed(kind.corner(at, k), [0.0, 0.0, w, h], k);
                (overlap(whole, area) >= 0.0).then_some((g, at))
            })
            .collect();
        near.sort_unstable_by_key(|(g, _)| {
            let p = g.pin as usize;
            (self.pins[p].groups, self.rank[p])
        });
        near
    }

    // The step each pin has room for beside the markers' `blocks` and the pins before it.
    fn room(&self, near: &[(Group, [f64; 2])], area: Rect, blocks: &[Rect]) -> Vec<Step> {
        let mut boxes = Vec::with_capacity(near.len());
        let mut candidates = Vec::with_capacity(near.len());
        for &(g, at) in near {
            let pin = &self.pins[g.pin as usize];
            let (first, k) = (boxes.len(), f64::from(pin.scale));
            boxes.extend(self.steps[g.pin as usize].iter().map(|&i| {
                let kind = &self.kinds[usize::from(i)];
                placed(kind.corner(at, k), kind.body(self.scale), k)
            }));
            candidates.push(Candidate {
                boxes: first..boxes.len(),
                last: self.showing.get(&g.pin).map_or(Some(0), |s| s.step),
                forced: !pin.groups,
            });
        }
        let mut taken = Grid::new(area, GRID * self.scale);
        for &r in blocks {
            taken.insert(r, NO_OWNER);
        }
        choose(&candidates, &boxes, &mut taken)
    }

    fn kind_at(&self, p: usize, step: Step) -> Option<Kind> {
        let kind = *self.steps[p].get(step?)?;
        Some(self.kinds[usize::from(kind)])
    }

    fn record(&mut self, shown: Shown, tap: Tap) {
        let rect = around(shown.rect, self.feel.tap * self.scale);
        self.hits.push(Hit { rect, tap });
        self.drawn.push(shown);
    }

    // A pin's own picture once it is held, else its kind's: its rect and texture.
    fn texture(&mut self, p: usize, kind: &Kind) -> ([u16; 4], u32) {
        self.pins[p]
            .picture
            .as_deref()
            .and_then(|n| self.pictures.held(n, self.frame))
            .filter(|&(_, size)| size == kind.texels())
            .map_or((kind.rect, 0), |(rect, _)| (rect, 1))
    }

    // Starts the scale changes, and hands what each pin shows on to the pin with its id.
    fn restate(&mut self, pins: &[Pin], ids: &HashSet<&str>) {
        let old: HashMap<&str, u32> = self.pins.iter().map(|p| p.id.as_str()).zip(0..).collect();
        let mut showing = HashMap::with_capacity(self.showing.len());
        self.grows.keep(ids);
        for (pin, p) in pins.iter().zip(0..) {
            let Some(&was) = old.get(pin.id.as_str()) else {
                continue;
            };
            let scales = [self.pins[was as usize].scale, pin.scale].map(f64::from);
            self.grows.set(&pin.id, scales[0], scales[1], self.now);
            let same = self.pins[was as usize].smaller == pin.smaller;
            if let Some(s) = self.showing.remove(&was).filter(|_| same) {
                showing.insert(p, s);
            }
        }
        self.showing = showing;
    }

    // A drawn pin's scale, stepped to `now`.
    fn grow(&mut self, p: usize) -> f64 {
        let pin = &self.pins[p];
        let Some(scale) = self.grows.at(&pin.id, self.now) else {
            return f64::from(pin.scale);
        };
        self.animating = true;
        scale
    }

    fn named(&mut self) {
        self.kind_of = self
            .pins
            .iter()
            .map(|p| self.names.get(&p.image).copied())
            .collect();
        self.steps = (self.pins.iter().zip(&self.kind_of))
            .map(|(p, kind)| {
                let smaller = p.smaller.iter().filter_map(|n| self.names.get(n));
                kind.map_or_else(Vec::new, |kind| {
                    once(kind).chain(smaller.copied()).collect()
                })
            })
            .collect();
        let mut order: Vec<u32> = (0..self.pins.len() as u32).collect();
        order.sort_unstable_by_key(|&p| self.rank[p as usize]);
        self.best.clear();
        for p in order {
            if let (Some(_), Some(name)) =
                (self.kind_of[p as usize], &self.pins[p as usize].picture)
            {
                self.best.entry(name.clone()).or_insert(p);
            }
        }
        let named: HashSet<&str> = self
            .pins
            .iter()
            .filter_map(|p| p.picture.as_deref())
            .collect();
        self.pictures.name(&named);
        self.hits.clear();
    }

    fn slot(&self) -> [u32; 2] {
        self.kinds.iter().fold([0, 0], |slot, kind| {
            let [w, h] = kind.texels();
            [slot[0].max(w), slot[1].max(h)]
        })
    }

    fn forget(&mut self) {
        self.pictures.reset(self.slot());
    }

    fn resolve_art(&mut self) {
        self.art = None;
        self.missing_art = None;
        let Some(bubble) = &self.bubble else {
            return;
        };
        let find = |name: &String| self.names.get(name).copied().ok_or_else(|| name.clone());
        let art = find(&bubble.image).and_then(|image| {
            let mut digits = [0; 10];
            for (d, name) in digits.iter_mut().zip(&bubble.digits) {
                *d = find(name)?;
            }
            let kind = |k: u16| &self.kinds[usize::from(k)];
            let inks = digits.map(|d| inked(&self.images[usize::from(d)].1, kind(d).size[0]));
            let gap = digits
                .iter()
                .zip(&inks)
                .map(|(&d, ink)| kind(d).size[0] - ink[1])
                .min()
                .unwrap_or(0);
            let b = kind(image);
            Ok(Art {
                bubble: image,
                digits,
                size: BubbleSize {
                    width: b.size[0],
                    height: b.size[1],
                    anchor: b.anchor,
                    margin: b.margin,
                    inks,
                    gap,
                },
            })
        });
        match art {
            Ok(art) => self.art = Some(art),
            Err(name) => self.missing_art = Some(name),
        }
    }

    fn rebuild(&mut self) {
        self.stale = false;
        let missing = self.kind_of.iter().filter(|k| k.is_none()).count();
        if let Some(p) = self.kind_of.iter().position(Option::is_none) {
            self.reports.push(PinError::NoImage {
                id: self.pins[p].id.clone(),
                image: self.pins[p].image.clone(),
                count: missing,
            });
        }
        let mut lacking = (self.pins.iter())
            .filter_map(|p| Some((p, p.smaller.iter().find(|n| !self.names.contains_key(*n))?)));
        if let Some((pin, image)) = lacking.next() {
            self.reports.push(PinError::NoSmaller {
                id: pin.id.clone(),
                image: image.clone(),
                count: 1 + lacking.count(),
            });
        }
        if let Some(name) = &self.missing_art {
            self.reports.push(PinError::NoBubble(name.clone()));
        }
        let bodies: Vec<Option<(&Kind, Rect)>> = self
            .kind_of
            .iter()
            .map(|k| {
                let kind = &self.kinds[usize::from((*k)?)];
                Some((kind, kind.body(self.scale)))
            })
            .collect();
        let sizes = Sizes {
            pins: bodies
                .iter()
                .map(|b| b.map_or(0, |(_, body)| longest(body)))
                .collect(),
            offsets: bodies
                .iter()
                .map(|b| {
                    b.map_or([0.0; 2], |(kind, body)| {
                        offset(body, kind.size, kind.anchor)
                    })
                })
                .collect(),
            alone: self.pins.iter().map(|p| !p.groups).collect(),
            bubble: self.art.as_ref().map(|art| art.size),
            scale: self.scale,
            hysteresis: self.feel.hysteresis,
        };
        self.groups = Groups::build(&self.places, &self.cells, &self.rank, &sizes);
        self.shown = None;
        self.slide = None;
        self.clusters.clear();
        self.moves.clear();
        self.hits.clear();
    }
}

// A picture less its margin in points, never below 1 px a side: a box in its own pixels.
pub(crate) fn body(size: [u32; 2], margin: [f32; 4], scale: f64) -> Rect {
    let [top, left, bottom, right] = margin.map(|m| f64::from(m) * scale);
    let span = |size: u32, before: f64, after: f64| {
        let size = f64::from(size);
        let start = before.min(size - 1.0);
        (start, (size - after).max(start + 1.0))
    };
    let (x0, x1) = span(size[0], left, right);
    let (y0, y1) = span(size[1], top, bottom);
    [x0, y0, x1, y1]
}

fn check_image(name: &str, image: &Image) -> Result<(), PinError> {
    if image.width == 0 || image.height == 0 {
        return Err(PinError::Empty(name.to_owned()));
    }
    let len = u64::from(image.width) * u64::from(image.height) * 4;
    if u64::try_from(image.pixels.len()).ok() != Some(len) {
        return Err(PinError::Pixels {
            name: name.to_owned(),
            width: image.width,
            height: image.height,
            len: image.pixels.len(),
        });
    }
    Ok(())
}

// The columns with ink, the first and how many, of an image drawn `drawn` device pixels wide.
fn inked(image: &Image, drawn: u32) -> [u32; 2] {
    let width = image.width as usize;
    let mut columns = (0..width).filter(|&x| {
        image
            .pixels
            .chunks_exact(4 * width)
            .any(|row| row[4 * x + 3] > 0)
    });
    let Some(first) = columns.next() else {
        return [0, drawn];
    };
    let end = columns.next_back().unwrap_or(first) + 1;
    let k = f64::from(drawn) / f64::from(image.width);
    let start = (first as f64 * k).floor() as u32;
    let end = ((end as f64 * k).ceil() as u32).min(drawn);
    [start, end - start]
}

fn named_rects(icons: &[(String, Image)], rects: &[[u16; 4]]) -> HashMap<String, [u16; 4]> {
    icons
        .iter()
        .zip(rects)
        .map(|((name, _), rect)| (name.clone(), *rect))
        .collect()
}

fn upload(
    gpu: &mut Gpu,
    images: &[(String, Image)],
    icons: &[(String, Image)],
) -> Result<Vec<[u16; 4]>, PinError> {
    let all: Vec<&(String, Image)> = images.iter().chain(icons).collect();
    let (side, rects) = pack(&all)?;
    let placed: Vec<([u16; 4], &[u8])> = rects
        .iter()
        .zip(&all)
        .map(|(rect, (_, image))| (*rect, &image.pixels[..]))
        .collect();
    gpu.set_atlas(side, &placed);
    Ok(rects)
}

fn pack(images: &[&(String, Image)]) -> Result<(u32, Vec<[u16; 4]>), PinError> {
    let mut order: Vec<usize> = (0..images.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&images[a], &images[b]);
        (b.1.height, b.1.width, &a.0).cmp(&(a.1.height, a.1.width, &b.0))
    });
    let mut first_out = 0;
    for side in ATLAS_SIDES {
        let mut rects = vec![[0; 4]; images.len()];
        let (mut x, mut y, mut row) = (0, 0, 0);
        let mut fits = true;
        for &i in &order {
            let (w, h) = (images[i].1.width, images[i].1.height);
            if x + w > side {
                (x, y, row) = (0, y + row + GAP, 0);
            }
            if w > side || y + h > side {
                (first_out, fits) = (i, false);
                break;
            }
            rects[i] = [x, y, w, h].map(|v| v as u16);
            x += w + GAP;
            row = row.max(h);
        }
        if fits {
            return Ok((side, rects));
        }
    }
    Err(PinError::Fit(images[first_out].0.clone()))
}

fn overlap(a: [f64; 4], b: [f64; 4]) -> f64 {
    (a[2].min(b[2]) - a[0].max(b[0])).min(a[3].min(b[3]) - a[1].max(b[1]))
}

fn clearing(zoom: f64, (a, pa): ([f64; 4], [f64; 2]), (b, pb): ([f64; 4], [f64; 2])) -> f64 {
    let margin = side(a).min(side(b)) / 10.0;
    let axis = |n: usize| {
        let need = (a[n + 2] - a[n] + b[n + 2] - b[n]) / 2.0 + margin;
        let shift = (b[n] + b[n + 2] - a[n] - a[n + 2]) / 2.0 - (pb[n] - pa[n]);
        let d = pb[n] - pa[n];
        match d == 0.0 {
            true => f64::INFINITY,
            false => (need - shift * d.signum()) / d.abs(),
        }
    };
    zoom + axis(0).min(axis(1)).max(1.0).log2()
}

fn same(a: &[Cluster], b: &[Cluster]) -> bool {
    let pins = |c: &Cluster| {
        c.members
            .iter()
            .map(|(g, _)| (g.pin, g.count))
            .collect::<Vec<_>>()
    };
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| pins(a) == pins(b))
}

// A box in a picture's own pixels, drawn `k` times its size with its corner at `corner`.
fn placed(corner: [f64; 2], r: Rect, k: f64) -> Rect {
    let [x, y] = corner;
    [x + r[0] * k, y + r[1] * k, x + r[2] * k, y + r[3] * k]
}

// The tap target about a box, at least `least` a side.
pub(crate) fn around(r: Rect, least: f64) -> Rect {
    let centre = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    let half = [
        (r[2] - r[0]).max(least) / 2.0,
        (r[3] - r[1]).max(least) / 2.0,
    ];
    [
        centre[0] - half[0],
        centre[1] - half[1],
        centre[0] + half[0],
        centre[1] + half[1],
    ]
}

fn corner(at: [f64; 2], anchor: [f32; 2], size: [f64; 2]) -> [f64; 2] {
    [0, 1].map(|i| at[i] - f64::from(anchor[i]) * size[i])
}

fn top_left(at: [f64; 2], anchor: [f32; 2], size: [f64; 2]) -> [f32; 2] {
    corner(at, anchor, size).map(|v| v.round() as f32)
}

fn on_screen(at: [f32; 2], size: [f64; 2], screen: [f64; 2]) -> bool {
    (0..2).all(|i| {
        let a = f64::from(at[i]);
        a < screen[i] && a + size[i] > 0.0
    })
}

fn sized(at: [f32; 2], size: [f64; 2], rect: [u16; 4], opacity: f32, texture: u32) -> Sprite {
    Sprite {
        size: size.map(|v| v as f32),
        ..sprite(at, [0, 0], rect, opacity, texture)
    }
}

// A kind atlas picture of `size` device pixels, drawn `width` wide from `at` by repeating its middle column.
pub(crate) fn widened(
    out: &mut Vec<Sprite>,
    at: [f32; 2],
    rect: [u16; 4],
    size: [u32; 2],
    width: u32,
    opacity: f32,
    tint: [f32; 4],
) {
    let [bx, by, bw, bh] = rect;
    let [own, height] = size;
    let extra = width.saturating_sub(own);
    let (mid, left) = (bw / 2, own / 2);
    let (past, right) = (bw - mid - 1, own - left - 1);
    let tinted = |at, size, rect| Sprite {
        tint,
        ..sprite(at, size, rect, opacity, 0)
    };
    if mid > 0 && left > 0 {
        out.push(tinted(at, [left, height], [bx, by, mid, bh]));
    }
    out.push(tinted(
        [at[0] + left as f32, at[1]],
        [1 + extra, height],
        [bx + mid, by, 1, bh],
    ));
    if past > 0 && right > 0 {
        out.push(tinted(
            [at[0] + (left + 1 + extra) as f32, at[1]],
            [right, height],
            [bx + mid + 1, by, past, bh],
        ));
    }
}

pub(crate) fn sprite(
    at: [f32; 2],
    size: [u32; 2],
    rect: [u16; 4],
    opacity: f32,
    texture: u32,
) -> Sprite {
    Sprite {
        at,
        size: size.map(|v| v as f32),
        rect,
        opacity,
        texture,
        tint: [0.0; 4],
        axes: [1.0, 0.0, 0.0, 1.0],
        pivot: [0.0; 2],
    }
}

fn slerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    let angle = a.dot(b).clamp(-1.0, 1.0).acos();
    if angle < 1e-9 {
        return a;
    }
    let s = angle.sin();
    (a * (((1.0 - t) * angle).sin() / s) + b * ((t * angle).sin() / s)).normalised()
}
