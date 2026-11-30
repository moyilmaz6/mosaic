use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use crate::camera::{MAX_ZOOM, View};
use crate::globe::{point, world_x, world_y};
use crate::gpu::{Gpu, Sprite};
use crate::groups::{BubbleSize, Group, Groups, HYSTERESIS, Sizes, TOP, cell};
use crate::labels::place::{Grid, grow};
use crate::pictures::{Pictures, Taken};
use crate::smoothstep;
use crate::vec::Vec3;

const ATLAS_SIDES: [u32; 3] = [512, 1024, 2048];
const GAP: u32 = 1;
const SLIDE: f64 = 0.25;
const TAP: f64 = 44.0;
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
    // The venue's own picture.
    pub picture: Option<String>,
    // The venue's name, drawn under its pin.
    pub title: Option<String>,
    pub importance: f32,
}

// RGBA8, sRGB, straight alpha, top row first; `anchor` is the point on the place, as fractions from the top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub anchor: [f32; 2],
}

// The bubble's picture and the pictures of the digits 0 to 9, by name in the image set.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub image: String,
    pub digits: [String; 10],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    Pin(String),
    Bubble { lon: f64, lat: f64, zoom: f64 },
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PinError {
    #[error("two pins have the id {0:?}")]
    SameId(String),
    #[error("pin {0:?}: the place is not a finite longitude and a latitude within ±90")]
    Place(String),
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

struct Kind {
    size: [u32; 2],
    anchor: [f32; 2],
    rect: [u16; 4],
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

// Where a tap on a bubble flies.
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
    // Sliding into its form after the tree's slide.
    landing: bool,
    fly: Fly,
}

// Settled items whose pictures overlap on screen, drawn as the most important one's group holding them all.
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

// A cluster's form sliding into the one it joins, or out of the one it leaves; each with its flight.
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
}

enum Tap {
    Pin(u32),
    Bubble(Fly),
}

struct Hit {
    rect: [f64; 4],
    tap: Tap,
}

pub(crate) struct Pins {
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
    showing: Option<bool>,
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
            showing: None,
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
    ) -> Result<(), PinError> {
        let mut names = HashMap::with_capacity(images.len());
        for (i, (name, image)) in images.iter().enumerate() {
            check_image(name, image)?;
            if !image.anchor.iter().all(|a| a.is_finite()) {
                return Err(PinError::Anchor(name.clone()));
            }
            let Ok(index) = u16::try_from(i) else {
                return Err(PinError::Fit(name.clone()));
            };
            if names.insert(name.clone(), index).is_some() {
                return Err(PinError::SameImage(name.clone()));
            }
        }
        let rects = upload(gpu, &images, &self.icons)?;
        let (rects, icons) = rects.split_at(images.len());
        self.icon_rects = named_rects(&self.icons, icons);
        self.kinds = images
            .iter()
            .zip(rects)
            .map(|((_, image), rect)| Kind {
                size: [image.width, image.height],
                anchor: image.anchor,
                rect: *rect,
            })
            .collect();
        self.images = images;
        self.names = names;
        self.named();
        self.forget();
        self.resolve_art();
        self.stale = true;
        Ok(())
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

    // An icon's rect in the kind atlas; its size is the rect's.
    pub(crate) fn icon(&self, name: &str) -> Option<[u16; 4]> {
        self.icon_rects.get(name).copied()
    }

    pub(crate) fn set_pins(&mut self, pins: Vec<Pin>) -> Result<(), PinError> {
        let mut ids = HashSet::with_capacity(pins.len());
        for pin in &pins {
            if !(pin.lon.is_finite() && pin.lat.is_finite() && pin.lat.abs() <= 90.0) {
                return Err(PinError::Place(pin.id.clone()));
            }
            if !ids.insert(pin.id.as_str()) {
                return Err(PinError::SameId(pin.id.clone()));
            }
        }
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
            Some(self.kinds[usize::from(k)].size)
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

    // Importance, higher first, then id.
    pub(crate) fn rank(&self, p: u32) -> u32 {
        self.rank[p as usize]
    }

    pub(crate) fn busy(&self) -> bool {
        self.slide.is_some() || self.fade.is_some() || !self.moves.is_empty()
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

    pub(crate) fn frame(&mut self, view: &View, now: f64) -> Vec<Sprite> {
        if self.stale {
            self.rebuild();
        }
        self.frame += 1;
        self.hits.clear();
        self.drawn.clear();
        self.moves.retain(|m| now - m.start < SLIDE);
        let zoom = view.camera().zoom;
        let nearest = zoom.round().clamp(0.0, f64::from(TOP)) as u8;
        match self.shown {
            None => self.shown = Some(nearest),
            Some(shown) if nearest != shown && (zoom - f64::from(shown)).abs() >= HYSTERESIS => {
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
            let t = (now - slide.start) / SLIDE;
            if t < 1.0 {
                eased = smoothstep(t);
            } else {
                self.slide = None;
            }
        }
        let on = zoom >= self.from;
        let level = self.level(on, now);
        if self.pins.is_empty() || level <= 0.0 {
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
        if on {
            self.ask(view, shown, &cells);
        }
        let items = self.items(view, shown, &cells, eased);
        let items = self.gather(view, items, now);
        let sprites = self.sprites(view, items, level as f32);
        if !on {
            self.hits.clear();
            self.drawn.iter_mut().for_each(|d| d.settled = false);
        }
        sprites
    }

    fn level(&mut self, on: bool, now: f64) -> f64 {
        match self.showing {
            Some(was) if was != on => {
                let done = self
                    .fade
                    .map_or(1.0, |start| ((now - start) / SLIDE).clamp(0.0, 1.0));
                self.fade = Some(now - (1.0 - done) * SLIDE);
            }
            _ => {}
        }
        self.showing = Some(on);
        let Some(start) = self.fade else {
            return if on { 1.0 } else { 0.0 };
        };
        let t = (now - start) / SLIDE;
        if t >= 1.0 {
            self.fade = None;
        }
        let k = smoothstep(t);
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
        found.sort_unstable();
        found.dedup();
        let mut seen = HashSet::new();
        let names = found
            .iter()
            .filter_map(|&(_, p)| self.pins[p as usize].picture.as_deref())
            .filter(|n| seen.insert(*n))
            .take(budget);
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
                let (place, opacity) = match splitting {
                    true => (slerp(bubble, own, eased), eased),
                    false => (slerp(own, bubble, eased), 1.0 - eased),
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
                let opacity = if splitting { 1.0 - eased } else { eased };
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

    // Merges settled items whose pictures touch the screen and overlap into the more important one's bubble, and moves those that join or leave one.
    fn gather(&mut self, view: &View, items: Vec<Item>, now: f64) -> Vec<Item> {
        let mut out = items;
        if self.art.is_some() {
            let [w, h] = view.size();
            let (mut taking, rest): (Vec<Item>, Vec<Item>) = out.into_iter().partition(|i| {
                i.settled
                    && self
                        .picture(i.group, i.at)
                        .is_some_and(|r| r[0] < w && r[2] > 0.0 && r[1] < h && r[3] > 0.0)
            });
            out = rest;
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
                let e = smoothstep((now - m.start) / SLIDE);
                let place = |g: &Group| self.places[g.pin as usize];
                let (fine, coarse) = (place(&m.fine.0), place(&m.coarse.0));
                let (at, opacity) = match m.splitting {
                    true => (slerp(coarse, fine, e), e),
                    false => (slerp(fine, coarse, e), 1.0 - e),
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
        }
        out.sort_unstable_by_key(|item| {
            (
                Reverse(self.rank[item.group.pin as usize]),
                Reverse(item.group.count),
            )
        });
        out
    }

    // In rank order, an item is absorbed by the first kept one its picture overlaps by more than 2 px and clears by `MAX_ZOOM`; a pair together last time stays so until clear by a tenth of the smaller side.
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
                let ra = boxes[i];
                let fresh = |j: usize| grew[j] + 1 >= pass;
                let keeper = grid
                    .near(grow(ra, side(ra) / 10.0))
                    .map(|j| j as usize)
                    .filter(|&j| j < i && (fresh(i) || fresh(j)))
                    .filter(|&j| {
                        found[j].as_ref().is_some_and(|b| {
                            let rb = boxes[j];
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

    // To the members' centre, at the zoom where their pictures clear each other, short of any leaving the screen; pairs that never clear are left to draw apart.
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

    // A tree group's flight: to its own place, at the zoom it splits.
    fn split(&self, g: Group) -> Fly {
        let pin = &self.pins[g.pin as usize];
        Fly {
            lon: pin.lon,
            lat: pin.lat,
            zoom: f64::from(g.split),
        }
    }

    // Starts the moves from the last clusters to `new`: one that joins another slides into it, one that leaves slides out.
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

    // A group's picture box with its place at `at`, as `sprites` draws it.
    fn picture(&self, g: Group, at: [f64; 2]) -> Option<[f64; 4]> {
        let (anchor, size) = if g.count == 1 {
            let kind = &self.kinds[usize::from(self.kind_of[g.pin as usize]?)];
            (kind.anchor, kind.size)
        } else {
            let art = self.art.as_ref()?;
            let b = &self.kinds[usize::from(art.bubble)];
            (b.anchor, [art.size.wide(g.count), b.size[1]])
        };
        let [x, y] = [0, 1].map(|i| at[i] - f64::from(anchor[i]) * f64::from(size[i]));
        Some([x, y, x + f64::from(size[0]), y + f64::from(size[1])])
    }

    fn sprites(&mut self, view: &View, items: Vec<Item>, level: f32) -> Vec<Sprite> {
        let [w, h] = view.size();
        let tap = TAP * view.scale();
        let mut sprites = Vec::with_capacity(items.len());
        for item in items {
            let g = item.group;
            let (at, size, tap_of) = if g.count == 1 {
                let p = g.pin as usize;
                let Some(k) = self.kind_of[p] else { continue };
                let kind = &self.kinds[usize::from(k)];
                let at = top_left(item.at, kind.anchor, kind.size);
                if !on_screen(at, kind.size, [w, h]) {
                    continue;
                }
                let held = self.pins[p]
                    .picture
                    .as_deref()
                    .and_then(|n| self.pictures.held(n, self.frame))
                    .filter(|&(_, size)| size == kind.size);
                let (rect, texture) = match held {
                    Some((rect, _)) => (rect, 1),
                    None => (kind.rect, 0),
                };
                sprites.push(sprite(at, kind.size, rect, item.opacity * level, texture));
                (at, kind.size, Tap::Pin(g.pin))
            } else {
                let Some(art) = &self.art else { continue };
                let b = &self.kinds[usize::from(art.bubble)];
                let size = [art.size.wide(g.count), b.size[1]];
                let at = top_left(item.at, b.anchor, size);
                if !on_screen(at, size, [w, h]) {
                    continue;
                }
                let o = item.opacity * level;
                widened(&mut sprites, at, b.rect, size[0], o, [0.0; 4]);
                let number = art.size.number(g.count);
                let mut x = at[0] + ((f64::from(size[0]) - f64::from(number)) / 2.0).floor() as f32;
                for digit in g.count.to_string().bytes().map(|d| usize::from(d - b'0')) {
                    let d = &self.kinds[usize::from(art.digits[digit])];
                    let [left, ink] = art.size.inks[digit];
                    let y =
                        at[1] + ((f64::from(size[1]) - f64::from(d.size[1])) / 2.0).floor() as f32;
                    sprites.push(sprite([x - left as f32, y], d.size, d.rect, o, 0));
                    x += (ink + art.size.gap) as f32;
                }
                (at, size, Tap::Bubble(item.fly))
            };
            let corner = [f64::from(at[0]), f64::from(at[1])];
            self.drawn.push(Shown {
                rect: [
                    corner[0],
                    corner[1],
                    corner[0] + f64::from(size[0]),
                    corner[1] + f64::from(size[1]),
                ],
                at: item.at,
                pin: g.pin,
                count: g.count,
                settled: item.settled && g.count == 1,
            });
            let centre = [
                corner[0] + f64::from(size[0]) / 2.0,
                corner[1] + f64::from(size[1]) / 2.0,
            ];
            let half = [
                f64::from(size[0]).max(tap) / 2.0,
                f64::from(size[1]).max(tap) / 2.0,
            ];
            self.hits.push(Hit {
                rect: [
                    centre[0] - half[0],
                    centre[1] - half[1],
                    centre[0] + half[0],
                    centre[1] + half[1],
                ],
                tap: tap_of,
            });
        }
        sprites
    }

    fn named(&mut self) {
        self.kind_of = self
            .pins
            .iter()
            .map(|p| self.names.get(&p.image).copied())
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

    fn forget(&mut self) {
        let mut slot = [0, 0];
        for kind in &self.kinds {
            slot = [slot[0].max(kind.size[0]), slot[1].max(kind.size[1])];
        }
        self.pictures.reset(slot);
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
            let picture = |k: u16| &self.images[usize::from(k)].1;
            let inks = digits.map(|d| inked(picture(d)));
            let gap = digits
                .iter()
                .zip(&inks)
                .map(|(&d, ink)| picture(d).width - ink[1])
                .min()
                .unwrap_or(0);
            let b = picture(image);
            Ok(Art {
                bubble: image,
                digits,
                size: BubbleSize {
                    width: b.width,
                    height: b.height,
                    anchor: b.anchor,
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
        if let Some(name) = &self.missing_art {
            self.reports.push(PinError::NoBubble(name.clone()));
        }
        let size = |k: u16| self.kinds[usize::from(k)].size;
        let sizes = Sizes {
            pins: self
                .kind_of
                .iter()
                .map(|k| k.map_or(0, |k| size(k)[0].max(size(k)[1])))
                .collect(),
            offsets: self
                .kind_of
                .iter()
                .map(|k| {
                    k.map_or([0.0; 2], |k| {
                        let kind = &self.kinds[usize::from(k)];
                        [0, 1].map(|i| (0.5 - f64::from(kind.anchor[i])) * f64::from(kind.size[i]))
                    })
                })
                .collect(),
            bubble: self.art.as_ref().map(|art| art.size),
            scale: self.scale,
        };
        self.groups = Groups::build(&self.places, &self.cells, &self.rank, &sizes);
        self.shown = None;
        self.slide = None;
        self.clusters.clear();
        self.moves.clear();
        self.hits.clear();
    }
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

// A picture's inked columns, any alpha above 0: the first and how many; all of it when none is inked.
fn inked(image: &Image) -> [u32; 2] {
    let width = image.width as usize;
    let mut columns = (0..width).filter(|&x| {
        image
            .pixels
            .chunks_exact(4 * width)
            .any(|row| row[4 * x + 3] > 0)
    });
    match (columns.next(), columns.next_back()) {
        (Some(first), last) => [first as u32, (last.unwrap_or(first) - first + 1) as u32],
        (None, _) => [0, image.width],
    }
}

fn named_rects(icons: &[(String, Image)], rects: &[[u16; 4]]) -> HashMap<String, [u16; 4]> {
    icons
        .iter()
        .zip(rects)
        .map(|((name, _), rect)| (name.clone(), *rect))
        .collect()
}

// Packs the images, then the icons, into a new kind atlas; the rects of both, in order.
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

// How far two boxes overlap on the axis they overlap least; negative, the gap between them.
fn overlap(a: [f64; 4], b: [f64; 4]) -> f64 {
    (a[2].min(b[2]) - a[0].max(b[0])).min(a[3].min(b[3]) - a[1].max(b[1]))
}

fn side(r: [f64; 4]) -> f64 {
    (r[2] - r[0]).min(r[3] - r[1])
}

// The zoom at which two pictures, each with its place, clear by a tenth of the smaller side, the view scaling about the places.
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

fn top_left(at: [f64; 2], anchor: [f32; 2], size: [u32; 2]) -> [f32; 2] {
    [0, 1].map(|i| (at[i] - f64::from(anchor[i]) * f64::from(size[i])).round() as f32)
}

fn on_screen(at: [f32; 2], size: [u32; 2], screen: [f64; 2]) -> bool {
    (0..2).all(|i| {
        let a = f64::from(at[i]);
        a < screen[i] && a + f64::from(size[i]) > 0.0
    })
}

// A kind atlas picture drawn `width` device pixels wide from `at` by repeating its middle column.
pub(crate) fn widened(
    out: &mut Vec<Sprite>,
    at: [f32; 2],
    rect: [u16; 4],
    width: u32,
    opacity: f32,
    tint: [f32; 4],
) {
    let [bx, by, bw, bh] = rect;
    let extra = width.saturating_sub(u32::from(bw));
    let height = u32::from(bh);
    let mid = bw / 2;
    let right = bw - mid - 1;
    let tinted = |at, size, rect| Sprite {
        tint,
        ..sprite(at, size, rect, opacity, 0)
    };
    if mid > 0 {
        out.push(tinted(at, [u32::from(mid), height], [bx, by, mid, bh]));
    }
    out.push(tinted(
        [at[0] + f32::from(mid), at[1]],
        [1 + extra, height],
        [bx + mid, by, 1, bh],
    ));
    if right > 0 {
        out.push(tinted(
            [at[0] + f32::from(mid) + 1.0 + extra as f32, at[1]],
            [u32::from(right), height],
            [bx + mid + 1, by, right, bh],
        ));
    }
}

fn sprite(at: [f32; 2], size: [u32; 2], rect: [u16; 4], opacity: f32, texture: u32) -> Sprite {
    Sprite {
        at,
        size: size.map(|v| v as f32),
        rect,
        opacity,
        texture,
        tint: [0.0; 4],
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
