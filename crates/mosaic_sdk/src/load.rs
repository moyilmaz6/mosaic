use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use mosaic::{FontData, Image, LookFile, Map, Part, Range, ReportKind, Wanted};

const IN_FLIGHT: usize = 8;
const LONGEST_WAIT: f64 = 32.0;
const ICON_SIDE: u32 = 512;

// One fetch: the whole file at `url` or only `range`; `fresh` revalidates; `if_range` is sent as `If-Range`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch {
    pub id: u64,
    pub url: String,
    pub range: Option<Range>,
    pub fresh: bool,
    pub if_range: Option<String>,
}

// The archive's strong ETag, from the answer to its first range; a hosted archive without one is refused. A tile set has none.
#[derive(Default)]
enum Tag {
    #[default]
    Unknown,
    Absent,
    Held(String),
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Item {
    Tile(Part),
    Look(File),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum File {
    Style,
    Font(LookFile),
    Icon(LookFile),
    Model(LookFile),
}

struct Wait {
    failures: i32,
    until: Option<f64>,
}

#[derive(Default)]
pub(crate) struct Load {
    tiles: Option<String>,
    look: Option<String>,
    style: Option<u64>,
    icon_scale: u32,
    next: u64,
    flying: Vec<(u64, Item)>,
    queue: Vec<File>,
    waits: HashMap<Item, Wait>,
    refused: HashSet<Item>,
    cancelled: Vec<u64>,
    tag: Tag,
    tiles_failing: bool,
    look_failing: bool,
    reports: Vec<(ReportKind, String)>,
}

impl Load {
    pub(crate) fn new(scale: f32) -> Load {
        let mut load = Load::default();
        load.set_scale(scale);
        load
    }

    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.icon_scale = (mosaic::points(scale).round() as u32).clamp(1, 3);
    }

    // A URL ending in "/" is a tile set, any other an archive.
    pub(crate) fn set_tiles(&mut self, map: &mut Map, url: Option<&str>) {
        match url.is_some_and(|url| url.ends_with('/')) {
            true => map.reset_tile_set(),
            false => map.reset_archive(),
        }
        self.drop_where(|item| matches!(item, Item::Tile(_)));
        self.tiles = url.map(str::to_owned);
        self.tag = Tag::Unknown;
        self.tiles_failing = false;
    }

    pub(crate) fn set_look(&mut self, url: Option<&str>) {
        self.drop_where(|item| matches!(item, Item::Look(_)));
        self.look = url.map(|url| match url.ends_with('/') {
            true => url.to_owned(),
            false => format!("{url}/"),
        });
        self.style = None;
        self.queue.clear();
        if self.look.is_some() {
            self.queue.push(File::Style);
        }
        self.look_failing = false;
    }

    // An ask for a look this loader did not deliver the style of is left unanswered.
    pub(crate) fn ask(&mut self, map: &mut Map, file: File) {
        match self.look {
            None => answer_missing(map, &file),
            Some(_) if file.generation() == self.style => self.queue.push(file),
            Some(_) => {}
        }
    }

    pub(crate) fn fetches(&mut self, map: &mut Map, now: f64) -> Vec<Fetch> {
        let wanted = match (&self.tiles, &self.tag) {
            (None, _) | (_, Tag::Refused) => Wanted::default(),
            (Some(_), _) => map.wanted(),
        };
        let listed: HashSet<Part> = wanted.parts.iter().copied().collect();
        let cancelled = &mut self.cancelled;
        self.flying.retain(|(id, item)| match item {
            Item::Tile(part) if !listed.contains(part) => {
                cancelled.push(*id);
                false
            }
            _ => true,
        });
        self.waits
            .retain(|item, _| !matches!(item, Item::Tile(part) if !listed.contains(part)));

        let (mut structure, mut tiles) = (Vec::new(), Vec::new());
        for (at, part) in wanted.parts.into_iter().enumerate() {
            let item = Item::Tile(part);
            if matches!(part, Part::Range(Range { len: 0, .. })) {
                map.deliver(part, &[]);
            } else if self.due(&item, now) && !self.flying.iter().any(|(_, i)| *i == item) {
                match at < wanted.structure {
                    true => structure.push(item),
                    false => tiles.push(item),
                }
            }
        }
        let mut out = Vec::new();
        self.send_looks(&mut out, now, IN_FLIGHT, |file| *file == File::Style);
        self.send_tiles(&mut out, structure);
        let share = match tiles.is_empty() {
            true => IN_FLIGHT,
            false => IN_FLIGHT / 2,
        };
        self.send_looks(&mut out, now, share, |_| true);
        self.send_tiles(&mut out, tiles);
        out
    }

    fn send_tiles(&mut self, out: &mut Vec<Fetch>, items: Vec<Item>) {
        let free = IN_FLIGHT.saturating_sub(self.flying.len());
        for item in items.into_iter().take(free) {
            out.push(self.send(item));
        }
    }

    pub(crate) fn cancels(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.cancelled)
    }

    // `tag` is the answer's ETag, if it has one.
    pub(crate) fn deliver(&mut self, map: &mut Map, id: u64, bytes: &[u8], tag: Option<&str>) {
        let Some(item) = self.land(id) else {
            return;
        };
        if let Item::Tile(Part::Range(_)) = item {
            let tag = tag.filter(|t| !t.starts_with("W/"));
            let local = self
                .tiles
                .as_deref()
                .is_some_and(|url| url.starts_with("file:"));
            match (&self.tag, tag) {
                (Tag::Unknown, Some(tag)) => self.tag = Tag::Held(tag.to_owned()),
                (Tag::Unknown, None) if local => self.tag = Tag::Absent,
                (Tag::Unknown, None) => {
                    self.tag = Tag::Refused;
                    let place = self.place(&item);
                    let why = "the server sends no strong ETag, so a replaced archive could not be told; a web \
                               page also needs it exposed by CORS";
                    return self
                        .reports
                        .push((ReportKind::Tiles, format!("{place}: {why}")));
                }
                (Tag::Held(held), Some(tag)) if tag != held => return self.restart(map),
                _ => {}
            }
        }
        self.waits.remove(&item);
        match item {
            Item::Tile(part) => {
                self.tiles_failing = false;
                map.deliver(part, bytes);
            }
            Item::Look(file) => {
                self.look_failing = false;
                self.answer(map, file, bytes);
            }
        }
    }

    pub(crate) fn fail(&mut self, map: &mut Map, id: u64, retry: bool, why: &str) {
        if let Some(item) = self.land(id) {
            self.failed(map, item, retry, why);
        }
    }

    // A tile set's tile the host does not have is empty; anything else missing fails for good.
    pub(crate) fn missing(&mut self, map: &mut Map, id: u64, why: &str) {
        let Some(item) = self.land(id) else {
            return;
        };
        match item {
            Item::Tile(part @ Part::Tile { .. }) => {
                self.waits.remove(&item);
                self.tiles_failing = false;
                map.deliver(part, &[]);
            }
            _ => self.failed(map, item, false, why),
        }
    }

    pub(crate) fn whole(&mut self, map: &mut Map, id: u64) {
        let Some(item) = self.land(id) else {
            return;
        };
        match (&item, &self.tag) {
            (Item::Tile(Part::Range(_)), Tag::Held(_)) => self.restart(map),
            _ => self.failed(
                map,
                item,
                false,
                "the server answered a range with the whole file",
            ),
        }
    }

    fn restart(&mut self, map: &mut Map) {
        let tiles = self.tiles.take();
        let url = tiles.as_deref().unwrap_or_default();
        self.reports.push((
            ReportKind::Tiles,
            format!("tiles {url}: the archive changed on the server, so it starts again"),
        ));
        self.set_tiles(map, tiles.as_deref());
    }

    fn failed(&mut self, map: &mut Map, item: Item, retry: bool, why: &str) {
        let failing = match item {
            Item::Tile(_) => &mut self.tiles_failing,
            Item::Look(_) => &mut self.look_failing,
        };
        if !std::mem::replace(failing, true) {
            let place = self.place(&item);
            self.reports.push((item.kind(), format!("{place}: {why}")));
        }
        if retry {
            let wait = self.waits.entry(item.clone()).or_insert(Wait {
                failures: 0,
                until: None,
            });
            wait.failures += 1;
            wait.until = None;
            if let Item::Look(file) = item {
                self.queue.push(file);
            }
        } else {
            self.waits.remove(&item);
            match item {
                Item::Tile(_) => {
                    self.refused.insert(item);
                }
                Item::Look(file) => answer_missing(map, &file),
            }
        }
    }

    pub(crate) fn stamp(&mut self, now: f64) {
        for wait in self.waits.values_mut() {
            wait.until
                .get_or_insert(now + 2f64.powi(wait.failures - 1).min(LONGEST_WAIT));
        }
    }

    pub(crate) fn wake_at(&self, now: f64) -> Option<f64> {
        self.waits
            .values()
            .filter_map(|w| match w.until {
                None => Some(now),
                Some(until) => (until > now).then_some(until),
            })
            .min_by(f64::total_cmp)
    }

    pub(crate) fn reports(&mut self) -> Vec<(ReportKind, String)> {
        std::mem::take(&mut self.reports)
    }

    fn drop_where(&mut self, old: impl Fn(&Item) -> bool) {
        let cancelled = &mut self.cancelled;
        self.flying.retain(|(id, item)| {
            let gone = old(item);
            if gone {
                cancelled.push(*id);
            }
            !gone
        });
        self.waits.retain(|item, _| !old(item));
        self.refused.retain(|item| !old(item));
    }

    fn send_looks(
        &mut self,
        out: &mut Vec<Fetch>,
        now: f64,
        most: usize,
        pick: impl Fn(&File) -> bool,
    ) {
        let mut looks = self
            .flying
            .iter()
            .filter(|(_, item)| matches!(item, Item::Look(_)))
            .count();
        let mut at = 0;
        while at < self.queue.len() && looks < most && self.flying.len() < IN_FLIGHT {
            let item = Item::Look(self.queue[at].clone());
            if pick(&self.queue[at]) && self.due(&item, now) {
                self.queue.remove(at);
                out.push(self.send(item));
                looks += 1;
            } else {
                at += 1;
            }
        }
    }

    fn due(&self, item: &Item, now: f64) -> bool {
        !self.refused.contains(item)
            && self
                .waits
                .get(item)
                .is_none_or(|w| w.until.is_some_and(|until| until <= now))
    }

    fn send(&mut self, item: Item) -> Fetch {
        self.next += 1;
        let fetch = Fetch {
            id: self.next,
            url: self.url(&item),
            range: match item {
                Item::Tile(Part::Range(range)) => Some(range),
                _ => None,
            },
            fresh: item == Item::Look(File::Style),
            if_range: match (&item, &self.tag) {
                (Item::Tile(Part::Range(_)), Tag::Held(tag)) => Some(tag.clone()),
                _ => None,
            },
        };
        self.flying.push((fetch.id, item));
        fetch
    }

    fn land(&mut self, id: u64) -> Option<Item> {
        let at = self.flying.iter().position(|(i, _)| *i == id)?;
        Some(self.flying.remove(at).1)
    }

    fn url(&self, item: &Item) -> String {
        let tiles = self.tiles.as_deref().unwrap_or_default();
        let look = self.look.as_deref().unwrap_or_default();
        match item {
            Item::Tile(Part::Range(_)) => tiles.to_owned(),
            Item::Tile(Part::Manifest { .. }) => format!("{tiles}manifest.json"),
            Item::Tile(Part::Tile { key, .. }) => format!("{tiles}{}/{}/{}", key.z, key.x, key.y),
            Item::Look(File::Style) => format!("{look}style.toml"),
            Item::Look(File::Font(file)) => format!("{look}fonts/{}", segment(&file.name)),
            Item::Look(File::Model(file)) => format!("{look}models/{}", segment(&file.name)),
            Item::Look(File::Icon(file)) => {
                format!(
                    "{look}icons/{}@{}x.png",
                    segment(&file.name),
                    self.icon_scale
                )
            }
        }
    }

    fn place(&self, item: &Item) -> String {
        match item {
            Item::Tile(Part::Range(range)) => format!(
                "tiles {} bytes {}+{}",
                self.url(item),
                range.offset,
                range.len
            ),
            Item::Tile(_) => format!("tiles {}", self.url(item)),
            Item::Look(_) => format!("look {}", self.url(item)),
        }
    }

    fn answer(&mut self, map: &mut Map, file: File, bytes: &[u8]) {
        match file {
            File::Style => match std::str::from_utf8(bytes) {
                Ok(text) => {
                    let before = map.look_generation();
                    map.set_style(text);
                    if map.look_generation() != before {
                        self.style = Some(map.look_generation());
                    }
                }
                Err(_) => {
                    let place = self.place(&Item::Look(File::Style));
                    self.reports
                        .push((ReportKind::Look, format!("{place}: not UTF-8")));
                }
            },
            File::Font(file) => map.set_font(&file, Some(FontData::new(bytes.to_vec()))),
            File::Model(file) => map.set_model(&file, Some(bytes)),
            File::Icon(file) => match kiln_png::decode(bytes, ICON_SIDE) {
                Ok((width, height, pixels)) => map.set_icon(
                    &file,
                    Some(Image {
                        width,
                        height,
                        pixels,
                        anchor: [0.5, 0.5],
                        margin: [0.0; 4],
                        size: None,
                    }),
                ),
                Err(why) => {
                    let place = self.place(&Item::Look(File::Icon(file.clone())));
                    self.reports
                        .push((ReportKind::Look, format!("{place}: {why}")));
                    map.set_icon(&file, None);
                }
            },
        }
    }
}

impl Item {
    fn kind(&self) -> ReportKind {
        match self {
            Item::Tile(_) => ReportKind::Tiles,
            Item::Look(_) => ReportKind::Look,
        }
    }
}

impl File {
    pub(crate) fn of(ask: mosaic::Ask) -> Result<File, mosaic::Ask> {
        match ask {
            mosaic::Ask::Font(file) => Ok(File::Font(file)),
            mosaic::Ask::Icon(file) => Ok(File::Icon(file)),
            mosaic::Ask::Model(file) => Ok(File::Model(file)),
            other => Err(other),
        }
    }

    fn generation(&self) -> Option<u64> {
        match self {
            File::Style => None,
            File::Font(file) | File::Icon(file) | File::Model(file) => Some(file.generation),
        }
    }
}

fn answer_missing(map: &mut Map, file: &File) {
    match file {
        File::Style => {}
        File::Font(file) => map.set_font(file, None),
        File::Icon(file) => map.set_icon(file, None),
        File::Model(file) => map.set_model(file, None),
    }
}

fn segment(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            write!(out, "%{b:02X}").expect("writing to a string");
        }
    }
    out
}
