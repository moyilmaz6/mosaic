mod path;
pub(crate) mod place;

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use tessera::{GRID, LabelLayer, NO_LANGUAGE, anchor_every};

use crate::camera::{Camera, View};
use crate::feel::Ease;
use crate::globe::{EARTH_RADIUS_M, Pick, TileKey, tile_point};
use crate::gpu::{Gpu, Sprite};
use crate::look::LabelLook;
use crate::model;
use crate::pins::{Pin, Pins, Shown, widened};
use crate::style::{IconLook, LabelStyle, Outline, Part, Stops, Title, Tone};
use crate::text::{GlyphInstance, LINE, Shape, Shaped, ShapedGlyph, ShapedLine, Spacing, Text};
use crate::vec::{Vec3, hull};
use path::Laid;
use place::{
    Grid, MOVED, NO_OWNER, Rect, bounds, contains, grow, join, overlaps_convex, spread, widen,
};

const FADE: f64 = 0.25;
const EVERY: f64 = 0.25;
const MARGIN: f64 = 0.125;
const CELL: f64 = 64.0;
const GAP: f64 = 0.25;
const LINE_GAP: f64 = 1.0;
const SHIELD_SIDE: f64 = 0.3;
const VENUE_SPACING: Spacing = Spacing {
    tracking: 0,
    wrap: Some(8000),
};
const SPLITS: u32 = 8;

// The last pass's counts and work summed since `Map::stats`; times are 0 where there is no clock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub candidates: usize,
    pub shown: usize,
    pub glyphs: usize,
    pub shaping_ms: f64,
    pub glyphs_ms: f64,
    pub placing_ms: f64,
}

// One tile's label layer, with each candidate's place and path points on the sphere.
pub(crate) struct TileLabels {
    layer: LabelLayer,
    places: Vec<Vec3>,
    paths: Vec<(usize, usize)>,
    path: Vec<Vec3>,
}

impl TileLabels {
    pub(crate) fn new(key: TileKey, layer: LabelLayer) -> TileLabels {
        let grid = f64::from(GRID);
        let on_sphere = |at: [i16; 2]| {
            tile_point(
                key.z,
                f64::from(key.x) + f64::from(at[0]) / grid,
                f64::from(key.y) + f64::from(at[1]) / grid,
            )
        };
        let places = layer.candidates.iter().map(|c| on_sphere(c.at)).collect();
        let path = layer.path.iter().map(|&p| on_sphere(p)).collect();
        let mut start = 0;
        let paths = layer
            .candidates
            .iter()
            .map(|c| {
                let end = start + usize::from(c.path);
                let points = layer.path.get(start..end).unwrap_or_default();
                let anchor = points.iter().position(|&p| p == c.at).unwrap_or(0);
                let at = start;
                start = end;
                (at, anchor)
            })
            .collect();
        TileLabels {
            layer,
            places,
            paths,
            path,
        }
    }

    fn text(&self, column: usize, i: usize) -> Option<&str> {
        let texts = self.layer.texts.get(column)?;
        let j = texts.at.binary_search(&u16::try_from(i).ok()?).ok()?;
        std::str::from_utf8(texts.get(j)?).ok()
    }

    fn code(&self, i: usize) -> Option<&str> {
        let column = self.layer.texts.len().checked_sub(1).filter(|&c| c > 0)?;
        self.text(column, i)
    }

    fn locate(&self, i: usize, along: f64) -> Option<(usize, f64)> {
        let (start, anchor) = self.paths[i];
        let points = self
            .layer
            .path
            .get(start..start + usize::from(self.layer.candidates[i].path))?;
        if points.len() < 2 {
            return None;
        }
        let mut left = along.abs();
        if along >= 0.0 {
            for j in anchor + 1..points.len() {
                let d = step(points[j - 1], points[j]);
                if left <= d {
                    return Some((j, if d > 0.0 { left / d } else { 0.0 }));
                }
                left -= d;
            }
            (left <= 0.0).then_some((points.len() - 1, 1.0))
        } else {
            for j in (1..=anchor).rev() {
                let d = step(points[j - 1], points[j]);
                if left <= d {
                    return Some((j, if d > 0.0 { 1.0 - left / d } else { 1.0 }));
                }
                left -= d;
            }
            None
        }
    }

    fn point_at(&self, i: usize, along: f64) -> Option<Vec3> {
        let (j, t) = self.locate(i, along)?;
        let start = self.paths[i].0;
        let (a, b) = (self.path[start + j - 1], self.path[start + j]);
        Some((a * (1.0 - t) + b * t).normalised())
    }

    fn path_at(&self, i: usize, along: f64) -> Option<(Vec<Vec3>, usize)> {
        let (j, t) = self.locate(i, along)?;
        let start = self.paths[i].0;
        let mut path =
            self.path[start..start + usize::from(self.layer.candidates[i].path)].to_vec();
        Some(match t {
            t if t <= 0.0 => (path, j - 1),
            t if t >= 1.0 => (path, j),
            t => {
                let at = (path[j - 1] * (1.0 - t) + path[j] * t).normalised();
                path.insert(j, at);
                (path, j)
            }
        })
    }
}

fn step(a: [i16; 2], b: [i16; 2]) -> f64 {
    (f64::from(b[0]) - f64::from(a[0])).hypot(f64::from(b[1]) - f64::from(a[1]))
}

fn grid_steps(every: u64, z: u8, at: Vec3) -> f64 {
    every as f64 * f64::from(GRID) * 2f64.powi(i32::from(z) - 28) / at.x.hypot(at.y)
}

// One label layer's look and its chosen tiles, deepest first.
pub(crate) struct Source<'a> {
    pub look: &'a LabelLook,
    pub tiles: Vec<(Pick, &'a TileLabels)>,
}

pub(crate) struct Scene<'a> {
    pub view: &'a View,
    pub sources: Vec<Source<'a>>,
    // The manifest's languages, and the indices the app's order matched, most preferred first.
    pub languages: &'a [String],
    pub columns: &'a [usize],
    pub pins: &'a Pins,
    // Screen boxes of markers, which labels give way to.
    pub blocks: &'a [[f64; 4]],
    pub titles: &'a [Arc<Title>],
    pub light: f32,
    pub landmarks: Vec<Landmark<'a>>,
}

// A landmark model where a row places it: `turn` in radians clockwise from north, `scale` in metres per model unit.
pub(crate) struct Landmark<'a> {
    pub anchor: Vec3,
    pub turn: f64,
    pub scale: f64,
    pub outline: &'a model::Outline,
}

impl Landmark<'_> {
    // Each slab's outline on screen, as a convex polygon and its bounding box.
    fn silhouettes(&self, view: &View) -> Vec<(Vec<[f64; 2]>, Rect)> {
        let up = self.anchor;
        let east = Vec3::new(-up.y, up.x, 0.0).normalised();
        let north = up.cross(east);
        let (s, c) = self.turn.sin_cos();
        let (ax, az) = (east * c - north * s, -east * s - north * c);
        let k = self.scale / EARTH_RADIUS_M;
        self.outline
            .slabs
            .iter()
            .filter_map(|slab| {
                let points = [slab.low, slab.high]
                    .into_iter()
                    .flat_map(|y| {
                        slab.ring.iter().map(move |&[x, z]| {
                            let (x, y, z) = (f64::from(x), f64::from(y), f64::from(z));
                            up + (ax * x + az * z + up * y) * k
                        })
                    })
                    .filter_map(|p| view.project_point(p))
                    .collect();
                let ring = hull(points);
                (ring.len() >= 3).then(|| {
                    let bounds = bounds(&ring);
                    (ring, bounds)
                })
            })
            .collect()
    }
}

fn on_landmark(landmarks: &[(Vec<[f64; 2]>, Rect)], r: Rect) -> bool {
    (landmarks.iter()).any(|(ring, bounds)| overlaps_convex(r, ring, *bounds))
}

impl<'a> Scene<'a> {
    fn key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        let camera = self.view.camera();
        camera.zoom.to_bits().hash(&mut h);
        camera.bearing.to_bits().hash(&mut h);
        camera.tilt.to_bits().hash(&mut h);
        for s in &self.sources {
            s.look.layer.hash(&mut h);
            for (pick, _) in &s.tiles {
                pick.hash(&mut h);
            }
        }
        for d in self.pins.drawn() {
            (d.pin, d.count, d.settled, d.step).hash(&mut h);
        }
        for b in self.blocks {
            b.map(f64::to_bits).hash(&mut h);
        }
        self.titles.len().hash(&mut h);
        for l in &self.landmarks {
            [l.anchor.x, l.anchor.y, l.anchor.z, l.turn, l.scale]
                .map(f64::to_bits)
                .hash(&mut h);
            std::ptr::from_ref(l.outline).hash(&mut h);
        }
        h.finish()
    }

    fn name(&self, tile: &'a TileLabels, i: usize) -> (&'a str, Option<&'a str>) {
        let local = tile.text(0, i).unwrap_or_default();
        for &c in self.columns {
            if let Some(text) = tile.text(1 + c, i) {
                let text = if text.is_empty() { local } else { text };
                return (text, Some(self.languages[c].as_str()));
            }
        }
        let language = match tile.layer.candidates[i].local {
            NO_LANGUAGE => None,
            l => self.languages.get(usize::from(l)).map(String::as_str),
        };
        (local, language)
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Map(usize, u64, i64),
    Venue(String),
}

enum Styled {
    Label(Arc<LabelStyle>),
    Title(Arc<Title>),
}

impl Styled {
    fn size(&self) -> &Stops<f32> {
        match self {
            Styled::Label(l) => &l.size,
            Styled::Title(t) => &t.size,
        }
    }

    fn colour(&self) -> &Tone {
        match self {
            Styled::Label(l) => &l.colour,
            Styled::Title(t) => &t.colour,
        }
    }

    fn outline(&self) -> Option<&Outline> {
        match self {
            Styled::Label(l) => l.outline.as_ref(),
            Styled::Title(t) => t.outline.as_ref(),
        }
    }

    fn padding(&self) -> &Stops<f32> {
        match self {
            Styled::Label(l) => &l.padding,
            Styled::Title(t) => &t.padding,
        }
    }

    fn icon(&self) -> Option<&IconLook> {
        match self {
            Styled::Label(l) => l.icon.as_ref(),
            Styled::Title(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Right,
    Left,
    Below,
    Centre,
    Above,
}

const ICON_SIDES: [Side; 3] = [Side::Right, Side::Left, Side::Below];
const TEXT_SIDES: [Side; 3] = [Side::Centre, Side::Below, Side::Above];

#[derive(Clone, Copy)]
enum Align {
    Start,
    Centre,
    End,
}

#[derive(Clone)]
struct Block {
    parts: Vec<Arc<Shaped>>,
    width: f32,
    height: f32,
}

impl Block {
    fn new(parts: Vec<Arc<Shaped>>) -> Block {
        let rows = rows(&parts);
        let width = rows.iter().map(|r| r.width).fold(0.0, f32::max);
        let height = rows.iter().map(|r| r.height).sum();
        Block {
            parts,
            width,
            height,
        }
    }

    fn size(&self, px: f64) -> [f64; 2] {
        [f64::from(self.width) * px, f64::from(self.height) * px]
    }
}

// A pin's title or its detail, in its look.
#[derive(Clone)]
struct Caption {
    block: Block,
    look: Arc<Title>,
    quiet: bool,
}

struct Badge {
    icon: String,
    size: [u16; 2],
    code: Option<Arc<Shaped>>,
}

impl Badge {
    fn size(&self, px: f64) -> [f64; 2] {
        let width = f64::from(self.size[0]);
        let width = match &self.code {
            Some(code) => width.max((f64::from(code.width) * px + 2.0 * SHIELD_SIDE * px).ceil()),
            None => width,
        };
        [width, f64::from(self.size[1])]
    }
}

struct Row<'a> {
    lines: Vec<(&'a ShapedLine, f32)>,
    vertical: bool,
    width: f32,
    height: f32,
}

fn rows(parts: &[Arc<Shaped>]) -> Vec<Row<'_>> {
    let mut rows: Vec<Row> = Vec::new();
    for part in parts {
        let first = rows.len();
        for (n, line) in part.lines.iter().enumerate() {
            let top = n as f32 * LINE;
            let joins = rows.len() > first;
            match rows.last_mut() {
                Some(row) if joins && row.vertical && line.vertical => {
                    row.lines.push((line, top));
                    row.width += LINE;
                    row.height = row.height.max(line.width);
                }
                _ => rows.push(Row {
                    lines: vec![(line, top)],
                    vertical: line.vertical,
                    width: if line.vertical { LINE } else { line.width },
                    height: if line.vertical { line.width } else { LINE },
                }),
            }
        }
    }
    rows
}

enum Form {
    Point {
        block: Block,
        badge: Option<Badge>,
        side: Side,
    },
    Under {
        captions: Vec<Caption>,
        under: [f64; 2],
    },
    Path {
        shaped: Arc<Shaped>,
        path: Vec<Vec3>,
        anchor: usize,
    },
}

struct Draw {
    place: Vec3,
    form: Form,
    styled: Styled,
    pin: Option<String>,
}

struct State {
    shown: bool,
    from: f64,
    since: f64,
    draw: Draw,
}

// How long a label takes to fade in or out, and on which curve.
#[derive(Clone, Copy)]
struct Fade {
    time: f64,
    ease: Ease,
}

impl Default for Fade {
    fn default() -> Fade {
        Fade {
            time: FADE,
            ease: Ease::default(),
        }
    }
}

impl State {
    fn level(&self, now: f64, time: f64) -> f64 {
        let t = match time > 0.0 {
            true => ((now - self.since) / time).max(0.0),
            false => 1.0,
        };
        match self.shown {
            true => (self.from + t).min(1.0),
            false => (self.from - t).max(0.0),
        }
    }

    fn turn(&mut self, shown: bool, now: f64, time: f64) {
        if self.shown != shown {
            self.from = self.level(now, time);
            self.since = now;
            self.shown = shown;
        }
    }
}

struct Offer<'a> {
    priority: f32,
    rank: u32,
    id: u64,
    source: usize,
    tile: &'a TileLabels,
    i: usize,
    position: i64,
    along: f64,
    place: Vec3,
    at: [f64; 2],
    look: &'a Arc<LabelStyle>,
}

struct Fit<'f> {
    parts: Vec<(Part, &'f str, Option<&'f str>)>,
    icon: Option<&'f IconLook>,
    px: f64,
    pad: f64,
    // The ground's depth here over its depth at the centre: the clear space around the label grows with it.
    far: f64,
    spacing: Spacing,
    side: Option<Side>,
    order: u32,
    priorities: &'f [f32],
    kinds: &'f [u32],
}

enum Placing {
    Placed(Form),
    Waiting,
    Later(Vec<Rect>),
    Skipped,
}

enum IconAsk {
    Asked,
    Missing,
}

enum Icon {
    Held([u16; 2]),
    Waiting,
    Missing,
}

struct Paint {
    fill: [f32; 4],
    halo: [f32; 4],
    halo_width: f32,
    opacity: f32,
}

#[derive(Default)]
pub(crate) struct Labels {
    fade: Fade,
    states: HashMap<Key, State>,
    key: Option<u64>,
    camera: Option<Camera>,
    last: Option<f64>,
    placed_at: Option<Camera>,
    due: bool,
    later: bool,
    unfinished: bool,
    fading: bool,
    taps: Vec<(Rect, String)>,
    icons: HashMap<String, IconAsk>,
    icon_asks: Vec<String>,
    points: Grid,
    lines: Grid,
    priorities: Vec<f32>,
    kinds: Vec<u32>,
    stats: Stats,
}

impl Labels {
    // Seconds a label takes to fade in or out, on `ease`.
    pub(crate) fn set_fade(&mut self, time: f64, ease: Ease) {
        self.fade = Fade {
            time: ease.time(time),
            ease,
        };
    }

    // Something placement reads changed: the next frame places again.
    pub(crate) fn invalidate(&mut self) {
        self.due = true;
    }

    // A fade runs, a pass is due, or labels wait for budget or atlas room; a host answer makes a pass due.
    pub(crate) fn busy(&self) -> bool {
        self.fading || self.due || self.later || self.unfinished
    }

    pub(crate) fn forget_icons(&mut self) {
        self.icons.clear();
        self.icon_asks.clear();
        self.due = true;
    }

    pub(crate) fn stats(&mut self) -> Stats {
        let stats = self.stats;
        self.stats = Stats {
            candidates: stats.candidates,
            shown: stats.shown,
            ..Stats::default()
        };
        stats
    }

    // The icons asked for since the last call, each once.
    pub(crate) fn icon_asks(&mut self) -> Vec<String> {
        std::mem::take(&mut self.icon_asks)
    }

    // The host's answer to an icon asked for: now in the kind atlas, or missing, so labels draw without it.
    pub(crate) fn icon_answered(&mut self, name: &str, held: bool) {
        match held {
            true => self.icons.remove(name),
            false => self.icons.insert(name.to_owned(), IconAsk::Missing),
        };
        self.due = true;
    }

    // The pin whose shown venue name the last frame drew at a point in device pixels.
    pub(crate) fn pick(&self, at: [f64; 2]) -> Option<String> {
        self.taps
            .iter()
            .rev()
            .find(|(r, _)| contains(*r, at))
            .map(|(_, id)| id.clone())
    }

    // The glyphs to draw, and the label icons, which draw under them.
    pub(crate) fn frame(
        &mut self,
        scene: &Scene,
        text: &mut Text,
        gpu: &Gpu,
        now: f64,
    ) -> (Vec<GlyphInstance>, Vec<Sprite>) {
        let key = scene.key();
        let camera = scene.view.camera();
        let moving = self.camera.is_some_and(|c| c != camera);
        self.camera = Some(camera);
        if self.key != Some(key) || self.panned(scene.view) {
            self.due = true;
        }
        let rested = self.last.is_none_or(|last| now - last >= EVERY);
        if (self.due || self.later) && (!moving || rested) {
            self.pass(scene, text, gpu.queue(), now);
            self.key = Some(key);
        }
        self.draw(scene, text, gpu, now)
    }

    fn panned(&self, view: &View) -> bool {
        let Some(c) = self.placed_at else {
            return false;
        };
        let [w, h] = view.size();
        match view.project(c.lon, c.lat) {
            None => true,
            Some([x, y]) => (x - w / 2.0).abs() > w * MARGIN || (y - h / 2.0).abs() > h * MARGIN,
        }
    }

    fn icon(&mut self, pins: &Pins, name: &str) -> Icon {
        if let Some(rect) = pins.icon(name) {
            return Icon::Held([rect[2], rect[3]]);
        }
        match self.icons.get(name) {
            Some(IconAsk::Missing) => Icon::Missing,
            Some(IconAsk::Asked) => Icon::Waiting,
            None => {
                self.icons.insert(name.to_owned(), IconAsk::Asked);
                self.icon_asks.push(name.to_owned());
                Icon::Waiting
            }
        }
    }

    fn pass(&mut self, scene: &Scene, text: &mut Text, queue: &wgpu::Queue, now: f64) {
        let start = clock();
        let spent = self.stats.shaping_ms + self.stats.glyphs_ms;
        self.due = false;
        self.last = Some(now);
        self.placed_at = Some(scene.view.camera());
        let mut later = false;
        let view = scene.view;
        let zoom = view.camera().zoom as f32;
        let scale = view.scale();
        let [w, h] = view.size();
        let area = [
            -w * MARGIN,
            -h * MARGIN,
            w * (1.0 + MARGIN),
            h * (1.0 + MARGIN),
        ];
        let mut grid = Grid::new(area, CELL * scale);
        for d in scene.pins.drawn() {
            grid.insert(d.rect, if d.settled { d.pin } else { NO_OWNER });
        }
        for &rect in scene.blocks {
            grid.insert(rect, NO_OWNER);
        }
        let mut placed: HashMap<Key, Draw> = HashMap::new();
        let landmarks: Vec<(Vec<[f64; 2]>, Rect)> = scene
            .landmarks
            .iter()
            .flat_map(|l| l.silhouettes(view))
            .collect();

        if let Some(title) = scene.titles.first().filter(|t| t.size.at(zoom) > 0.0) {
            let pad = f64::from(title.padding.at(zoom)) * scale;
            let mut venues: Vec<&Shown> = scene
                .pins
                .drawn()
                .iter()
                .filter(|d| d.settled && scene.pins.pin(d.pin).texts().next().is_some())
                .collect();
            venues.sort_unstable_by_key(|d| scene.pins.rank(d.pin));
            for d in venues {
                let pin = scene.pins.pin(d.pin);
                let key = Key::Venue(pin.id.clone());
                let under = [(d.rect[0] + d.rect[2]) / 2.0, d.rect[3]];
                let free = |captions: &[Caption], grid: &Grid| {
                    let text_box = stack(captions, zoom, scale, under)
                        .map(|(_, _, r)| r)
                        .reduce(join)?;
                    let r = grow(text_box, pad);
                    (view.on_globe(text_box) && !grid.hits(r, d.pin)).then_some(r)
                };
                let mut captions = match self.captions(text, scene.titles, pin, zoom) {
                    Ok(captions) => captions,
                    Err(Shape::Missing) => continue,
                    Err(wait) => {
                        later |= matches!(wait, Shape::Later);
                        let Some(before) = self.before(&key) else {
                            continue;
                        };
                        before
                    }
                };
                let Some(mut r) = free(&captions, &grid) else {
                    continue;
                };
                let glyphs = captions.iter().flat_map(|c| &c.block.parts);
                if !self.ready(text, queue, glyphs.flat_map(|p| glyphs_of(p))) {
                    later = true;
                    let before = self.before(&key).and_then(|c| Some((free(&c, &grid)?, c)));
                    let Some(before) = before else {
                        grid.insert(r, NO_OWNER);
                        continue;
                    };
                    (r, captions) = before;
                }
                grid.insert(r, NO_OWNER);
                placed.insert(
                    key,
                    Draw {
                        place: scene.pins.place(d.pin),
                        form: Form::Under {
                            captions,
                            under: [under[0] - d.at[0], under[1] - d.at[1]],
                        },
                        styled: Styled::Title(Arc::clone(title)),
                        pin: Some(pin.id.clone()),
                    },
                );
            }
        }

        let mut offers = Vec::new();
        let mut seen = HashSet::new();
        let mut candidates = 0;
        for (s, source) in scene.sources.iter().enumerate() {
            for &(pick, tile) in &source.tiles {
                let key = pick.key;
                let past = (view.camera().zoom - f64::from(key.z)).floor();
                let split = 1i32 << past.clamp(0.0, f64::from(SPLITS)) as u32;
                for (i, c) in tile.layer.candidates.iter().enumerate() {
                    if !pick.holds(c.at) {
                        continue;
                    }
                    candidates += 1;
                    let Some(look) = source.look.class(c.class) else {
                        continue;
                    };
                    if look.size.at(zoom) <= 0.0 || !seen.insert((source.look.layer, c.id)) {
                        continue;
                    }
                    let anchor = tile.places[i];
                    let (splits, every) = match (c.path, source.look.spacing_px) {
                        (0, _) | (_, None) => (1, 0),
                        (_, Some(px)) => (split, anchor_every(u32::from(px), key.z)),
                    };
                    let spacing = grid_steps(every, key.z, anchor);
                    for j in -(splits / 2)..splits - splits / 2 {
                        let along = f64::from(j) * spacing / f64::from(splits);
                        let place = match j {
                            0 => Some(anchor),
                            _ => tile.point_at(i, along),
                        };
                        let Some(at) = place.and_then(|p| view.project_point(p)) else {
                            continue;
                        };
                        if !contains(area, at) {
                            continue;
                        }
                        offers.push(Offer {
                            priority: look.priority.at(zoom),
                            rank: c.rank,
                            id: c.id,
                            source: s,
                            tile,
                            i,
                            position: i64::from(j) * every as i64 / i64::from(splits),
                            along,
                            place: place.unwrap_or(anchor),
                            at,
                            look,
                        });
                    }
                }
            }
        }
        offers.sort_by(|a, b| {
            b.priority
                .total_cmp(&a.priority)
                .then(
                    b.position
                        .trailing_zeros()
                        .cmp(&a.position.trailing_zeros()),
                )
                .then(a.rank.cmp(&b.rank))
                .then(a.id.cmp(&b.id))
                .then(a.position.cmp(&b.position))
        });
        let mut points = std::mem::take(&mut self.points);
        points.reset(area, CELL * scale);
        let mut lines = std::mem::take(&mut self.lines);
        lines.reset(area, CELL * scale);
        let mut priorities = std::mem::take(&mut self.priorities);
        priorities.clear();
        priorities.extend(offers.iter().map(|o| o.priority));
        let mut kinds = std::mem::take(&mut self.kinds);
        kinds.clear();
        kinds.extend(offers.iter().map(|o| {
            let layer = scene.sources[o.source].look.layer as u32;
            layer << 8 | u32::from(o.tile.layer.candidates[o.i].class)
        }));
        for (k, o) in offers.iter().enumerate() {
            let Some(icon) = icon_at(o.look, zoom) else {
                continue;
            };
            if o.tile.layer.candidates[o.i].path > 0 {
                continue;
            }
            let [w, h] = scene
                .pins
                .icon(&icon.name)
                .map_or([0.0; 2], |r| [f64::from(r[2]), f64::from(r[3])]);
            let [x, y] = o.at;
            let pad = f64::from(o.look.padding.at(zoom)) * scale;
            let r = [x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0];
            points.insert(grow(r, pad), k as u32);
        }
        let mut repeats: HashMap<&str, Vec<[f64; 2]>> = HashMap::new();
        for (k, o) in offers.into_iter().enumerate() {
            let key = Key::Map(scene.sources[o.source].look.layer, o.id, o.position);
            let px = f64::from(o.look.size.at(zoom)) * scale;
            let pad = f64::from(o.look.padding.at(zoom)) * scale;
            let repeat = f64::from(o.look.repeat.at(zoom)) * scale;
            let parts: Vec<(Part, &str, Option<&str>)> = o
                .look
                .text
                .iter()
                .filter_map(|&part| match part {
                    Part::Name => {
                        let (s, language) = scene.name(o.tile, o.i);
                        Some((part, s, language))
                    }
                    Part::Code => o.tile.code(o.i).map(|s| (part, s, None)),
                })
                .collect();
            let Some(&(_, first, _)) = parts.first() else {
                continue;
            };
            let Some(far) = view.depth_ratio(o.at) else {
                continue;
            };
            let [x, y] = o.at;
            let near = repeats
                .get(first)
                .is_some_and(|ps| ps.iter().any(|p| (p[0] - x).hypot(p[1] - y) < repeat * far));
            if near {
                continue;
            }
            let icon = icon_at(o.look, zoom);
            let side = match self.states.get(&key) {
                Some(State {
                    draw:
                        Draw {
                            form: Form::Point { side, .. },
                            ..
                        },
                    ..
                }) => Some(*side),
                _ => None,
            };
            let fit = Fit {
                parts,
                icon,
                px,
                pad,
                far,
                spacing: o.look.spacing(zoom),
                side,
                order: k as u32,
                priorities: &priorities,
                kinds: &kinds,
            };
            let placing = match o.tile.layer.candidates[o.i].path {
                0 => self.point_label(
                    text, queue, scene.pins, view, &mut grid, &points, &mut lines, &landmarks, &o,
                    &fit,
                ),
                _ => self.path_label(text, queue, view, &mut grid, &landmarks, &o, &fit),
            };
            let form = match placing {
                Placing::Placed(form) => form,
                Placing::Later(boxes) => {
                    for r in boxes {
                        grid.insert(r, NO_OWNER);
                    }
                    later = true;
                    continue;
                }
                Placing::Waiting | Placing::Skipped => continue,
            };
            repeats.entry(first).or_default().push(o.at);
            placed.insert(
                key,
                Draw {
                    place: o.place,
                    form,
                    styled: Styled::Label(Arc::clone(o.look)),
                    pin: None,
                },
            );
        }

        self.stats.candidates = candidates;
        self.stats.shown = placed.len();
        let time = self.fade.time;
        for (key, state) in &mut self.states {
            if !placed.contains_key(key) {
                state.turn(false, now, time);
            }
        }
        for (key, draw) in placed {
            match self.states.entry(key) {
                Entry::Occupied(mut e) => {
                    let state = e.get_mut();
                    state.draw = draw;
                    state.turn(true, now, time);
                }
                Entry::Vacant(e) => {
                    e.insert(State {
                        shown: true,
                        from: 0.0,
                        since: now,
                        draw,
                    });
                }
            }
        }
        self.later = later;
        self.points = points;
        self.lines = lines;
        self.priorities = priorities;
        self.kinds = kinds;
        let work = self.stats.shaping_ms + self.stats.glyphs_ms - spent;
        self.stats.placing_ms += ((clock() - start) * 1000.0 - work).max(0.0);
    }

    #[expect(clippy::too_many_arguments)]
    fn path_label(
        &mut self,
        text: &mut Text,
        queue: &wgpu::Queue,
        view: &View,
        grid: &mut Grid,
        landmarks: &[(Vec<[f64; 2]>, Rect)],
        o: &Offer,
        fit: &Fit,
    ) -> Placing {
        let (_, s, language) = &fit.parts[0];
        let spacing = Spacing {
            wrap: None,
            ..fit.spacing
        };
        let shaped = match self.shape(text, s, *language, o.look.face, spacing, o.look.upper) {
            Shape::Ready(s) => s,
            Shape::Waiting => return Placing::Waiting,
            Shape::Later => return Placing::Later(Vec::new()),
            Shape::Missing => return Placing::Skipped,
        };
        let Some((points, anchor)) = o.tile.path_at(o.i, o.along) else {
            return Placing::Skipped;
        };
        let Some(laid) = lay_path(view, &points, anchor, &shaped, fit.px, true) else {
            return Placing::Skipped;
        };
        let half = fit.px / 2.0;
        let squares: Vec<Rect> = glyphs_of(&shaped)
            .zip(&laid)
            .filter(|(g, _)| g.advance > 0.0)
            .map(|(_, l)| {
                let [x, y] = l.at;
                [x - half, y - half, x + half, y + half]
            })
            .collect();
        if !squares.iter().all(|r| view.on_globe(*r)) {
            return Placing::Skipped;
        }
        if squares
            .iter()
            .any(|&r| on_landmark(landmarks, grow(r, fit.pad)))
        {
            return Placing::Skipped;
        }
        let boxes: Vec<Rect> = squares
            .into_iter()
            .map(|r| spread(r, fit.pad, fit.far))
            .collect();
        if boxes.iter().any(|r| grid.hits(*r, NO_OWNER)) {
            return Placing::Skipped;
        }
        if !self.ready(text, queue, glyphs_of(&shaped)) {
            return Placing::Later(boxes);
        }
        for r in boxes {
            grid.insert(r, NO_OWNER);
        }
        Placing::Placed(Form::Path {
            shaped,
            path: points,
            anchor,
        })
    }

    #[expect(clippy::too_many_arguments)]
    fn point_label(
        &mut self,
        text: &mut Text,
        queue: &wgpu::Queue,
        pins: &Pins,
        view: &View,
        grid: &mut Grid,
        points: &Grid,
        lines: &mut Grid,
        landmarks: &[(Vec<[f64; 2]>, Rect)],
        o: &Offer,
        fit: &Fit,
    ) -> Placing {
        let art = match fit.icon {
            None => None,
            Some(icon) => match self.icon(pins, &icon.name) {
                Icon::Held(size) => Some((icon.name.clone(), size)),
                Icon::Waiting => return Placing::Waiting,
                Icon::Missing => None,
            },
        };
        let (mut shapes, mut code) = (Vec::new(), None);
        for (part, s, language) in &fit.parts {
            let part = *part;
            let spacing = match part {
                Part::Name => fit.spacing,
                Part::Code => Spacing {
                    wrap: None,
                    ..fit.spacing
                },
            };
            match self.shape(text, s, *language, o.look.face, spacing, o.look.upper) {
                Shape::Ready(shaped) if part == Part::Code && art.is_some() => code = Some(shaped),
                Shape::Ready(shaped) => shapes.push(shaped),
                Shape::Waiting => return Placing::Waiting,
                Shape::Later => return Placing::Later(Vec::new()),
                Shape::Missing => return Placing::Skipped,
            }
        }
        let block = Block::new(shapes);
        let badge = art.map(|(icon, size)| Badge { icon, size, code });
        let icon = badge.as_ref().map(|b| b.size(fit.px));
        let size = block.size(fit.px);
        let sides: &[Side] = match (icon, block.parts.is_empty()) {
            (_, true) => &[Side::Right],
            (Some(_), false) => &ICON_SIDES,
            (None, false) => &TEXT_SIDES,
        };
        let held = fit.side.filter(|s| sides.contains(s));
        let [w, h] = view.size();
        let worth: [f32; 3] = std::array::from_fn(|k| {
            sides.get(k).map_or(f32::NEG_INFINITY, |&side| {
                let (t, _) = point_boxes(o.at, fit.px, fit.pad, size, icon, side);
                t.map_or(f32::INFINITY, |t| {
                    let cut = t[0] < 0.0 || t[1] < 0.0 || t[2] > w || t[3] > h;
                    match cut {
                        true => f32::NEG_INFINITY,
                        false => points
                            .first_after(grow(t, fit.pad), fit.order)
                            .map_or(f32::INFINITY, |k| -fit.priorities[k as usize]),
                    }
                })
            })
        });
        let mut order = [0, 1, 2];
        let order = &mut order[..sides.len()];
        order.sort_unstable_by(|&a, &b| worth[b].total_cmp(&worth[a]).then(a.cmp(&b)));
        let kind = fit.kinds[fit.order as usize];
        let apart = LINE_GAP * fit.px * fit.far;
        let chosen = held
            .into_iter()
            .chain(
                order
                    .iter()
                    .filter(|&&k| held != Some(sides[k]))
                    .map(|&k| sides[k]),
            )
            .find_map(|side| {
                let drawn = point_boxes(o.at, fit.px, fit.pad, size, icon, side);
                let drawn = [drawn.0, drawn.1];
                let boxes = drawn.map(|r| r.map(|r| spread(r, fit.pad, fit.far)));
                let moved = side != Side::Centre;
                let beside =
                    |b: u32| fit.kinds[(b & !MOVED) as usize] == kind && (moved || b & MOVED != 0);
                let free = drawn.iter().flatten().all(|r| view.on_globe(*r))
                    && !(o.look.under_landmark
                        && (drawn.iter().flatten())
                            .any(|&r| on_landmark(landmarks, grow(r, fit.pad))))
                    && !boxes.iter().flatten().any(|r| grid.hits(*r, NO_OWNER))
                    && (icon.is_some()
                        || !boxes[0].is_some_and(|r| lines.hits_owned(widen(r, apart), beside)));
                free.then_some((side, boxes))
            });
        let Some((side, boxes)) = chosen else {
            return Placing::Skipped;
        };
        let on_icon = badge.as_ref().and_then(|b| b.code.as_deref());
        let glyphs = block
            .parts
            .iter()
            .flat_map(|p| glyphs_of(p))
            .chain(on_icon.into_iter().flat_map(glyphs_of));
        if !self.ready(text, queue, glyphs) {
            return Placing::Later(boxes.into_iter().flatten().collect());
        }
        if icon.is_none()
            && let Some(r) = boxes[0]
        {
            let moved = if side == Side::Centre { 0 } else { MOVED };
            lines.insert(r, fit.order | moved);
        }
        for r in boxes.into_iter().flatten() {
            grid.insert(r, NO_OWNER);
        }
        Placing::Placed(Form::Point { block, badge, side })
    }

    fn draw(
        &mut self,
        scene: &Scene,
        text: &mut Text,
        gpu: &Gpu,
        now: f64,
    ) -> (Vec<GlyphInstance>, Vec<Sprite>) {
        let view = scene.view;
        let zoom = view.camera().zoom as f32;
        let scale = view.scale();
        let queue = gpu.queue();
        let start = clock();
        let Fade { time, ease } = self.fade;
        self.states
            .retain(|_, s| s.shown || s.level(now, time) > 0.0);
        let Labels {
            states,
            taps,
            fading,
            unfinished,
            ..
        } = self;
        taps.clear();
        *fading = false;
        *unfinished = false;
        let (mut out, mut icons) = (Vec::new(), Vec::new());
        for state in states.values_mut() {
            let px = f64::from(state.draw.styled.size().at(zoom)) * scale;
            let laid = match &state.draw.form {
                Form::Path {
                    shaped,
                    path,
                    anchor,
                } if px > 0.0 => {
                    let lay = |strict| lay_path(view, path, *anchor, shaped, px, strict);
                    lay(true)
                        .map(|laid| (laid, true))
                        .or_else(|| Some((lay(false)?, false)))
                }
                _ => None,
            };
            if laid.as_ref().is_some_and(|(_, fits)| !fits) {
                state.turn(false, now, time);
            }
            let level = state.level(now, time);
            *fading |= match state.shown {
                true => level < 1.0,
                false => level > 0.0,
            };
            if level <= 0.0 || px <= 0.0 {
                continue;
            }
            let d = &state.draw;
            let Some(at) = view.project_point(d.place) else {
                continue;
            };
            let s = &d.styled;
            let opacity = ease.at(level).clamp(0.0, 1.0) as f32;
            let painted = |colour: &Tone, outline: Option<&Outline>| {
                let (halo, halo_width) = match outline {
                    Some(o) => (
                        gpu.colour(o.colour.at(zoom, scene.light)),
                        o.width.at(zoom) * scale as f32,
                    ),
                    None => ([0.0; 4], 0.0),
                };
                Paint {
                    fill: gpu.colour(colour.at(zoom, scene.light)),
                    halo,
                    halo_width,
                    opacity,
                }
            };
            let paint = painted(s.colour(), s.outline());
            let (first, first_icon) = (out.len(), icons.len());
            let whole = match &d.form {
                Form::Under { captions, under } => {
                    let under = [at[0] + under[0], at[1] + under[1]];
                    let (mut whole, mut tap) = (true, None);
                    for (c, px, r) in stack(captions, zoom, scale, under) {
                        let [left, top] = [r[0].round(), r[1].round()];
                        let (w, h) = (r[2] - r[0], r[3] - r[1]);
                        whole &= upright(
                            &mut out,
                            text,
                            queue,
                            &c.block.parts,
                            [left, top],
                            w,
                            Align::Centre,
                            px,
                            &painted(c.look.tone(c.quiet), c.look.outline.as_ref()),
                        );
                        let own = [left, top, left + w, top + h];
                        tap = Some(tap.map_or(own, |tap| join(tap, own)));
                    }
                    if whole
                        && state.shown
                        && let (Some(pin), Some(tap)) = (&d.pin, tap)
                    {
                        taps.push((tap, pin.clone()));
                    }
                    whole
                }
                Form::Point { block, badge, side } => {
                    let size = badge.as_ref().map(|b| b.size(px));
                    let pad = f64::from(s.padding().at(zoom)) * scale;
                    let (t, i) = point_boxes(at, px, pad, block.size(px), size, *side);
                    let mut whole = true;
                    let rect = badge.as_ref().map(|b| scene.pins.icon(&b.icon));
                    if rect == Some(None) {
                        continue;
                    }
                    if let (Some(b), Some(r), Some(Some(rect))) = (badge, i, rect) {
                        let corner = [r[0].round(), r[1].round()];
                        let tint = s
                            .icon()
                            .and_then(|i| i.tint.as_ref())
                            .map_or([0.0; 4], |t| gpu.colour(t.at(zoom, scene.light)));
                        widened(
                            &mut icons,
                            corner.map(|v| v as f32),
                            rect,
                            [rect[2], rect[3]].map(u32::from),
                            (r[2] - r[0]) as u32,
                            paint.opacity,
                            tint,
                        );
                        if let Some(code) = &b.code {
                            let (cw, ch) =
                                (f64::from(code.width) * px, f64::from(code.height) * px);
                            let left = (corner[0] + (r[2] - r[0] - cw) / 2.0).round();
                            let top = (corner[1] + (r[3] - r[1] - ch) / 2.0).round();
                            let plain = Paint {
                                fill: if paint.halo_width > 0.0 {
                                    paint.halo
                                } else {
                                    paint.fill
                                },
                                halo_width: 0.0,
                                ..paint
                            };
                            whole &= upright(
                                &mut out,
                                text,
                                queue,
                                std::slice::from_ref(code),
                                [left, top],
                                cw,
                                Align::Centre,
                                px,
                                &plain,
                            );
                        }
                    }
                    if let Some(r) = t {
                        let align = match (badge, side) {
                            (None, _) | (Some(_), Side::Below | Side::Centre | Side::Above) => {
                                Align::Centre
                            }
                            (Some(_), Side::Right) => Align::Start,
                            (Some(_), Side::Left) => Align::End,
                        };
                        whole &= upright(
                            &mut out,
                            text,
                            queue,
                            &block.parts,
                            [r[0].round(), r[1].round()],
                            r[2] - r[0],
                            align,
                            px,
                            &paint,
                        );
                    }
                    whole
                }
                Form::Path { shaped, .. } => match &laid {
                    Some((laid, _)) => along(&mut out, text, queue, shaped, laid, px, &paint),
                    None => true,
                },
            };
            if !whole {
                out.truncate(first);
                icons.truncate(first_icon);
                *unfinished = true;
            }
        }
        self.stats.glyphs_ms += (clock() - start) * 1000.0;
        (out, icons)
    }

    fn shape(
        &mut self,
        text: &mut Text,
        s: &str,
        language: Option<&str>,
        face: usize,
        spacing: Spacing,
        upper: bool,
    ) -> Shape {
        let start = clock();
        let shape = text.shape(s, language, face, spacing, upper);
        self.stats.shaping_ms += (clock() - start) * 1000.0;
        shape
    }

    // A pin's title and detail in their looks; a detail no font draws is left out.
    fn captions(
        &mut self,
        text: &mut Text,
        looks: &[Arc<Title>],
        pin: &Pin,
        zoom: f32,
    ) -> Result<Vec<Caption>, Shape> {
        let mut captions = Vec::with_capacity(looks.len());
        for (look, s) in looks.iter().zip(pin.texts()) {
            if look.size.at(zoom) <= 0.0 {
                continue;
            }
            match self.shape(text, s, None, look.face, VENUE_SPACING, false) {
                Shape::Ready(shaped) => captions.push(Caption {
                    block: Block::new(vec![shaped]),
                    look: Arc::clone(look),
                    quiet: pin.quiet,
                }),
                Shape::Missing if !captions.is_empty() => {}
                not_ready => return Err(not_ready),
            }
        }
        Ok(captions)
    }

    // What a label still showing drew last.
    fn before(&self, key: &Key) -> Option<Vec<Caption>> {
        match self.states.get(key)? {
            State {
                shown: true,
                draw:
                    Draw {
                        form: Form::Under { captions, .. },
                        ..
                    },
                ..
            } => Some(captions.clone()),
            _ => None,
        }
    }

    fn ready<'g>(
        &mut self,
        text: &mut Text,
        queue: &wgpu::Queue,
        glyphs: impl Iterator<Item = &'g ShapedGlyph>,
    ) -> bool {
        let start = clock();
        let ready = glyphs
            .into_iter()
            .all(|g| text.glyph(queue, g.key).is_some());
        self.stats.glyphs_ms += (clock() - start) * 1000.0;
        ready
    }
}

fn icon_at(look: &LabelStyle, zoom: f32) -> Option<&IconLook> {
    look.icon
        .as_ref()
        .filter(|i| i.until.is_none_or(|u| zoom < u))
}

fn glyphs_of(shaped: &Shaped) -> impl Iterator<Item = &ShapedGlyph> {
    shaped.lines.iter().flat_map(|l| &l.glyphs)
}

fn point_boxes(
    at: [f64; 2],
    px: f64,
    pad: f64,
    block: [f64; 2],
    icon: Option<[f64; 2]>,
    side: Side,
) -> (Option<Rect>, Option<Rect>) {
    let [x, y] = at;
    let [bw, bh] = block;
    let text = |left: f64, top: f64| (bw > 0.0).then_some([left, top, left + bw, top + bh]);
    let Some([iw, ih]) = icon else {
        let shift = match side {
            Side::Below => bh + pad,
            Side::Above => -(bh + pad),
            Side::Centre | Side::Right | Side::Left => 0.0,
        };
        return (text(x - bw / 2.0, y - bh / 2.0 + shift), None);
    };
    let icon = [x - iw / 2.0, y - ih / 2.0, x + iw / 2.0, y + ih / 2.0];
    let gap = GAP * px;
    let text = match side {
        Side::Right => text(icon[2] + gap, y - bh / 2.0),
        Side::Left => text(icon[0] - gap - bw, y - bh / 2.0),
        Side::Below => text(x - bw / 2.0, icon[3] + gap),
        Side::Above => text(x - bw / 2.0, icon[1] - gap - bh),
        Side::Centre => text(x - bw / 2.0, y - bh / 2.0),
    };
    (text, Some(icon))
}

#[expect(clippy::too_many_arguments)]
fn upright(
    out: &mut Vec<GlyphInstance>,
    text: &mut Text,
    queue: &wgpu::Queue,
    parts: &[Arc<Shaped>],
    corner: [f64; 2],
    width: f64,
    align: Align,
    px: f64,
    paint: &Paint,
) -> bool {
    let mut top = corner[1];
    for row in rows(parts) {
        let free = width - f64::from(row.width) * px;
        let left = corner[0]
            + match align {
                Align::Start => 0.0,
                Align::Centre => free / 2.0,
                Align::End => free,
            };
        for (k, &(line, line_top)) in row.lines.iter().enumerate() {
            let right = left + (k + 1) as f64 * f64::from(LINE) * px;
            for g in &line.glyphs {
                let Some(a) = text.glyph(queue, g.key) else {
                    return false;
                };
                if a.size[0] <= 0.0 || a.size[1] <= 0.0 {
                    continue;
                }
                let x = f64::from(g.x + a.offset[0]) * px;
                let y = f64::from(g.y - line_top + a.offset[1]) * px;
                let (w, h) = (f64::from(a.size[0]) * px, f64::from(a.size[1]) * px);
                let (origin, across, down) = match row.vertical {
                    false => ([left + x, top + y], [w, 0.0], [0.0, h]),
                    true => ([right - y, top + x], [0.0, w], [-h, 0.0]),
                };
                out.push(GlyphInstance {
                    origin: origin.map(|v| v as f32),
                    x: across.map(|v| v as f32),
                    y: down.map(|v| v as f32),
                    rect: a.rect,
                    layer: a.layer,
                    fill: paint.fill,
                    halo: paint.halo,
                    halo_width: paint.halo_width,
                    opacity: paint.opacity,
                });
            }
        }
        top += f64::from(row.height) * px;
    }
    true
}

fn lay_path(
    view: &View,
    path: &[Vec3],
    anchor: usize,
    shaped: &Shaped,
    px: f64,
    strict: bool,
) -> Option<Vec<Laid>> {
    let line = shaped.lines.first()?;
    let screen = path
        .iter()
        .map(|p| view.project_point(*p))
        .collect::<Option<Vec<_>>>()?;
    path::lay(&screen, anchor, line, px, strict)
}

fn along(
    out: &mut Vec<GlyphInstance>,
    text: &mut Text,
    queue: &wgpu::Queue,
    shaped: &Shaped,
    laid: &[Laid],
    px: f64,
    paint: &Paint,
) -> bool {
    let Some(line) = shaped.lines.first() else {
        return true;
    };
    let middle = f64::from(shaped.height) / 2.0;
    for (g, l) in line.glyphs.iter().zip(laid) {
        let Some(a) = text.glyph(queue, g.key) else {
            return false;
        };
        if a.size[0] <= 0.0 || a.size[1] <= 0.0 {
            continue;
        }
        let (sin, cos) = l.angle.sin_cos();
        let dx = f64::from(a.offset[0] - g.advance / 2.0) * px;
        let dy = (f64::from(g.y + a.offset[1]) - middle) * px;
        let (w, h) = (f64::from(a.size[0]) * px, f64::from(a.size[1]) * px);
        out.push(GlyphInstance {
            origin: [
                (l.at[0] + cos * dx - sin * dy) as f32,
                (l.at[1] + sin * dx + cos * dy) as f32,
            ],
            x: [(cos * w) as f32, (sin * w) as f32],
            y: [(-sin * h) as f32, (cos * h) as f32],
            rect: a.rect,
            layer: a.layer,
            fill: paint.fill,
            halo: paint.halo,
            halo_width: paint.halo_width,
            opacity: paint.opacity,
        });
    }
    true
}

// Each caption shown at this zoom, its em in device pixels and its box, down from the point `under` a pin.
fn stack(
    captions: &[Caption],
    zoom: f32,
    scale: f64,
    under: [f64; 2],
) -> impl Iterator<Item = (&Caption, f64, Rect)> {
    let [x, mut top] = under;
    captions.iter().filter_map(move |c| {
        let px = f64::from(c.look.size.at(zoom)) * scale;
        if px <= 0.0 {
            return None;
        }
        let [w, h] = c.block.size(px);
        top += f64::from(c.look.padding.at(zoom)) * scale;
        let r = [x - w / 2.0, top, x + w / 2.0, top + h];
        top += h;
        Some((c, px, r))
    })
}

#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
fn clock() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
fn clock() -> f64 {
    0.0
}
