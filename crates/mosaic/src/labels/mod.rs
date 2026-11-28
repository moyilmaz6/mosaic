mod place;

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use tessera::{GRID, LabelLayer, NO_LANGUAGE};

use crate::camera::{Camera, View};
use crate::globe::{TileKey, tile_point};
use crate::gpu::Gpu;
use crate::look::LabelLook;
use crate::pins::{Pins, Shown};
use crate::smoothstep;
use crate::style::{LabelStyle, Outline, Part, Stops, Title, Tone};
use crate::text::{GlyphInstance, GlyphKey, Shape, Shaped, Text};
use crate::vec::Vec3;
use place::{Grid, NO_OWNER, Rect, contains, grow};

const FADE: f64 = 0.25;
const EVERY: f64 = 0.25;
const MARGIN: f64 = 0.125;
const CELL: f64 = 64.0;

// Counts from the last placement pass, and work summed since the last call to `Map::stats`; times are 0 where the platform has no clock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub candidates: usize,
    pub shown: usize,
    pub glyphs: usize,
    pub shaping_ms: f64,
    pub glyphs_ms: f64,
    pub placing_ms: f64,
}

// One tile's label layer, with each candidate's place on the sphere.
pub(crate) struct TileLabels {
    layer: LabelLayer,
    places: Vec<Vec3>,
}

impl TileLabels {
    pub(crate) fn new(key: TileKey, layer: LabelLayer) -> TileLabels {
        let grid = f64::from(GRID);
        let places = layer
            .candidates
            .iter()
            .map(|c| {
                tile_point(
                    key.z,
                    f64::from(key.x) + f64::from(c.at[0]) / grid,
                    f64::from(key.y) + f64::from(c.at[1]) / grid,
                )
            })
            .collect();
        TileLabels { layer, places }
    }

    pub(crate) fn layer(&self) -> u16 {
        self.layer.layer
    }

    fn text(&self, column: usize, i: usize) -> Option<&str> {
        let texts = self.layer.texts.get(column)?;
        let j = texts.at.binary_search(&u16::try_from(i).ok()?).ok()?;
        std::str::from_utf8(texts.get(j)?).ok()
    }
}

// One label layer's look and its chosen tiles, deepest first.
pub(crate) struct Source<'a> {
    pub look: &'a LabelLook,
    pub tiles: Vec<(TileKey, &'a TileLabels)>,
}

pub(crate) struct Scene<'a> {
    pub view: &'a View,
    pub sources: Vec<Source<'a>>,
    // The manifest's languages, and the indices the app's order matched, most preferred first.
    pub languages: &'a [String],
    pub columns: &'a [usize],
    pub pins: &'a Pins,
    pub title: Option<&'a Arc<Title>>,
    pub light: f32,
}

impl<'a> Scene<'a> {
    fn key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        let camera = self.view.camera();
        camera.zoom.to_bits().hash(&mut h);
        camera.bearing.to_bits().hash(&mut h);
        for s in &self.sources {
            s.look.layer.hash(&mut h);
            for (key, _) in &s.tiles {
                key.hash(&mut h);
            }
        }
        for d in self.pins.drawn() {
            (d.pin, d.count, d.settled).hash(&mut h);
        }
        self.title.is_some().hash(&mut h);
        h.finish()
    }

    // The name in the first matched language that has one, else the local name, with the language to shape it in.
    fn name(&self, tile: &'a TileLabels, i: usize) -> (&'a str, Option<&'a str>) {
        for &c in self.columns {
            if let Some(text) = tile.text(1 + c, i) {
                return (text, Some(self.languages[c].as_str()));
            }
        }
        let local = tile.layer.candidates[i].local;
        let language = match local {
            NO_LANGUAGE => None,
            l => self.languages.get(usize::from(l)).map(String::as_str),
        };
        (tile.text(0, i).unwrap_or_default(), language)
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Map(usize, u64),
    Venue(String),
}

#[derive(Clone)]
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
}

struct Draw {
    place: Vec3,
    // A venue name: from its pin's place on screen to the bottom centre of the pin's picture.
    under: Option<[f64; 2]>,
    shaped: Arc<Shaped>,
    styled: Styled,
    pin: Option<String>,
}

struct State {
    shown: bool,
    from: f64,
    since: f64,
    draw: Draw,
}

impl State {
    fn level(&self, now: f64) -> f64 {
        let t = ((now - self.since) / FADE).max(0.0);
        match self.shown {
            true => (self.from + t).min(1.0),
            false => (self.from - t).max(0.0),
        }
    }

    fn turn(&mut self, shown: bool, now: f64) {
        if self.shown != shown {
            self.from = self.level(now);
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
    at: [f64; 2],
    look: &'a Arc<LabelStyle>,
}

#[derive(Default)]
pub(crate) struct Labels {
    states: HashMap<Key, State>,
    key: Option<u64>,
    camera: Option<Camera>,
    last: Option<f64>,
    due: bool,
    waiting: bool,
    fading: bool,
    taps: Vec<(Rect, String)>,
    known: HashSet<GlyphKey>,
    stats: Stats,
}

impl Labels {
    // Something placement reads changed: the next frame places again.
    pub(crate) fn invalidate(&mut self) {
        self.due = true;
    }

    // Another frame is wanted: a fade runs, a pass is due, or labels wait for this frame's budget; a wait on a font the host has not answered asks for none.
    pub(crate) fn busy(&self, fonts_asked: bool) -> bool {
        self.fading || self.due || (self.waiting && !fonts_asked)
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

    // The pin whose shown venue name the last frame drew at a point in device pixels.
    pub(crate) fn pick(&self, at: [f64; 2]) -> Option<String> {
        self.taps
            .iter()
            .rev()
            .find(|(r, _)| contains(*r, at))
            .map(|(_, id)| id.clone())
    }

    pub(crate) fn frame(
        &mut self,
        scene: &Scene,
        text: &mut Text,
        gpu: &Gpu,
        now: f64,
    ) -> Vec<GlyphInstance> {
        let key = scene.key();
        let camera = scene.view.camera();
        let moving = self.camera.is_some_and(|c| c != camera);
        self.camera = Some(camera);
        if self.key != Some(key) {
            self.due = true;
        }
        let rested = self.last.is_none_or(|last| now - last >= EVERY);
        if (self.due || self.waiting) && (!moving || rested) {
            self.pass(scene, text, gpu.queue(), now);
            self.key = Some(key);
        }
        self.draw(scene, text, gpu, now)
    }

    fn pass(&mut self, scene: &Scene, text: &mut Text, queue: &wgpu::Queue, now: f64) {
        let start = clock();
        let spent = self.stats.shaping_ms + self.stats.glyphs_ms;
        self.due = false;
        self.last = Some(now);
        let mut waiting = false;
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
        let mut placed: HashMap<Key, Draw> = HashMap::new();

        if let Some(title) = scene.title.filter(|t| t.size.at(zoom) > 0.0) {
            let px = f64::from(title.size.at(zoom)) * scale;
            let pad = f64::from(title.padding.at(zoom)) * scale;
            let mut venues: Vec<&Shown> = scene
                .pins
                .drawn()
                .iter()
                .filter(|d| d.settled && titled(scene.pins, d.pin).is_some())
                .collect();
            venues.sort_unstable_by_key(|d| scene.pins.rank(d.pin));
            for d in venues {
                let Some(name) = titled(scene.pins, d.pin) else {
                    continue;
                };
                let shaped = match self.shape(text, name, None, title.face) {
                    Shape::Ready(s) => s,
                    Shape::Waiting => {
                        waiting = true;
                        continue;
                    }
                    Shape::Missing => continue,
                };
                let (bw, bh) = (f64::from(shaped.width) * px, f64::from(shaped.height) * px);
                let cx = (d.rect[0] + d.rect[2]) / 2.0;
                let top = d.rect[3] + pad;
                let r = grow([cx - bw / 2.0, top, cx + bw / 2.0, top + bh], pad);
                if grid.hits(r, d.pin) {
                    continue;
                }
                if !self.ready(text, queue, &shaped) {
                    waiting = true;
                    continue;
                }
                grid.insert(r, NO_OWNER);
                let id = scene.pins.pin(d.pin).id.clone();
                placed.insert(
                    Key::Venue(id.clone()),
                    Draw {
                        place: scene.pins.place(d.pin),
                        under: Some([cx - d.at[0], d.rect[3] - d.at[1]]),
                        shaped,
                        styled: Styled::Title(Arc::clone(title)),
                        pin: Some(id),
                    },
                );
            }
        }

        let mut offers = Vec::new();
        let mut seen = HashSet::new();
        let mut candidates = 0;
        for (s, source) in scene.sources.iter().enumerate() {
            for &(_, tile) in &source.tiles {
                for (i, c) in tile.layer.candidates.iter().enumerate() {
                    candidates += 1;
                    let Some(look) = source.look.class(c.class) else {
                        continue;
                    };
                    if c.path != 0 || !look.text.contains(&Part::Name) || look.size.at(zoom) <= 0.0
                    {
                        continue;
                    }
                    let Some(at) = view.project_point(tile.places[i]) else {
                        continue;
                    };
                    if !contains(area, at) || !seen.insert((source.look.layer, c.id)) {
                        continue;
                    }
                    offers.push(Offer {
                        priority: look.priority.at(zoom),
                        rank: c.rank,
                        id: c.id,
                        source: s,
                        tile,
                        i,
                        at,
                        look,
                    });
                }
            }
        }
        offers.sort_by(|a, b| {
            b.priority
                .total_cmp(&a.priority)
                .then(a.rank.cmp(&b.rank))
                .then(a.id.cmp(&b.id))
        });
        let mut repeats: Vec<HashMap<&str, Vec<[f64; 2]>>> =
            (0..scene.sources.len()).map(|_| HashMap::new()).collect();
        for o in offers {
            let (name, language) = scene.name(o.tile, o.i);
            let shaped = match self.shape(text, name, language, o.look.face) {
                Shape::Ready(s) => s,
                Shape::Waiting => {
                    waiting = true;
                    continue;
                }
                Shape::Missing => continue,
            };
            let px = f64::from(o.look.size.at(zoom)) * scale;
            let pad = f64::from(o.look.padding.at(zoom)) * scale;
            let repeat = f64::from(o.look.repeat.at(zoom)) * scale;
            let (bw, bh) = (f64::from(shaped.width) * px, f64::from(shaped.height) * px);
            let [x, y] = o.at;
            let r = grow(
                [x - bw / 2.0, y - bh / 2.0, x + bw / 2.0, y + bh / 2.0],
                pad,
            );
            if grid.hits(r, NO_OWNER) {
                continue;
            }
            let near = repeats[o.source]
                .get(name)
                .is_some_and(|ps| ps.iter().any(|p| (p[0] - x).hypot(p[1] - y) < repeat));
            if near {
                continue;
            }
            if !self.ready(text, queue, &shaped) {
                waiting = true;
                continue;
            }
            grid.insert(r, NO_OWNER);
            repeats[o.source].entry(name).or_default().push(o.at);
            placed.insert(
                Key::Map(scene.sources[o.source].look.layer, o.id),
                Draw {
                    place: o.tile.places[o.i],
                    under: None,
                    shaped,
                    styled: Styled::Label(Arc::clone(o.look)),
                    pin: None,
                },
            );
        }

        self.stats.candidates = candidates;
        self.stats.shown = placed.len();
        for (key, state) in &mut self.states {
            if !placed.contains_key(key) {
                state.turn(false, now);
            }
        }
        for (key, draw) in placed {
            match self.states.entry(key) {
                Entry::Occupied(mut e) => {
                    let state = e.get_mut();
                    state.draw = draw;
                    state.turn(true, now);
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
        self.waiting = waiting;
        let work = self.stats.shaping_ms + self.stats.glyphs_ms - spent;
        self.stats.placing_ms += ((clock() - start) * 1000.0 - work).max(0.0);
    }

    fn draw(&mut self, scene: &Scene, text: &mut Text, gpu: &Gpu, now: f64) -> Vec<GlyphInstance> {
        let view = scene.view;
        let zoom = view.camera().zoom as f32;
        let scale = view.scale();
        let start = clock();
        self.states.retain(|_, s| s.shown || s.level(now) > 0.0);
        self.taps.clear();
        self.fading = false;
        let mut out = Vec::new();
        for state in self.states.values() {
            let level = state.level(now);
            self.fading |= match state.shown {
                true => level < 1.0,
                false => level > 0.0,
            };
            if level <= 0.0 {
                continue;
            }
            let d = &state.draw;
            let Some(at) = view.project_point(d.place) else {
                continue;
            };
            let s = &d.styled;
            let px = f64::from(s.size().at(zoom)) * scale;
            if px <= 0.0 {
                continue;
            }
            let (bw, bh) = (
                f64::from(d.shaped.width) * px,
                f64::from(d.shaped.height) * px,
            );
            let (cx, top) = match d.under {
                None => (at[0], at[1] - bh / 2.0),
                Some([dx, dy]) => (
                    at[0] + dx,
                    at[1] + dy + f64::from(s.padding().at(zoom)) * scale,
                ),
            };
            let (left, top) = ((cx - bw / 2.0).round(), top.round());
            let fill = gpu.colour(s.colour().at(zoom, scene.light));
            let (halo, halo_width) = match s.outline() {
                Some(o) => (
                    gpu.colour(o.colour.at(zoom, scene.light)),
                    o.width.at(zoom) * scale as f32,
                ),
                None => ([0.0; 4], 0.0),
            };
            let opacity = smoothstep(level) as f32;
            let first = out.len();
            let mut whole = true;
            'lines: for line in &d.shaped.lines {
                let lx = left + (bw - f64::from(line.width) * px) / 2.0;
                for g in &line.glyphs {
                    let Some(a) = text.glyph(gpu.queue(), g.key) else {
                        whole = false;
                        break 'lines;
                    };
                    if a.size[0] <= 0.0 || a.size[1] <= 0.0 {
                        continue;
                    }
                    out.push(GlyphInstance {
                        origin: [
                            (lx + f64::from(g.x + a.offset[0]) * px) as f32,
                            (top + f64::from(g.y + a.offset[1]) * px) as f32,
                        ],
                        x: [(f64::from(a.size[0]) * px) as f32, 0.0],
                        y: [0.0, (f64::from(a.size[1]) * px) as f32],
                        rect: a.rect,
                        layer: a.layer,
                        fill,
                        halo,
                        halo_width,
                        opacity,
                    });
                }
            }
            if !whole {
                out.truncate(first);
                continue;
            }
            if let Some(pin) = &d.pin {
                self.taps
                    .push(([left, top, left + bw, top + bh], pin.clone()));
            }
        }
        self.stats.glyphs_ms += (clock() - start) * 1000.0;
        out
    }

    fn shape(&mut self, text: &mut Text, s: &str, language: Option<&str>, face: usize) -> Shape {
        let start = clock();
        let shape = text.shape(s, language, face, true);
        self.stats.shaping_ms += (clock() - start) * 1000.0;
        shape
    }

    // Whether every glyph of the text has its image, making those it lacks within this frame's budget.
    fn ready(&mut self, text: &mut Text, queue: &wgpu::Queue, shaped: &Shaped) -> bool {
        let start = clock();
        let mut ready = true;
        for g in shaped.lines.iter().flat_map(|l| &l.glyphs) {
            if text.glyph(queue, g.key).is_none() {
                ready = false;
                break;
            }
            if self.known.insert(g.key) {
                self.stats.glyphs += 1;
            }
        }
        self.stats.glyphs_ms += (clock() - start) * 1000.0;
        ready
    }
}

fn titled(pins: &Pins, p: u32) -> Option<&str> {
    pins.pin(p).title.as_deref().filter(|t| !t.is_empty())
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
