use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use mosaic::{FontData, Image, Map, Range, Report, Wanted};

const IN_FLIGHT: usize = 8;
const LONGEST_WAIT: f64 = 32.0;
const ICON_SIDE: u32 = 512;

// One fetch for the platform: the whole file at `url`, or only `range` of it; `fresh` asks the server to revalidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch {
    pub id: u64,
    pub url: String,
    pub range: Option<Range>,
    pub fresh: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Item {
    Tile(Range),
    Look(File),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum File {
    Style,
    Font(String),
    Icon(String),
    Model(String),
}

struct Wait {
    failures: i32,
    until: Option<f64>,
}

#[derive(Default)]
pub(crate) struct Load {
    tiles: Option<String>,
    look: Option<String>,
    generation: u64,
    drawn: u64,
    icon_scale: u32,
    next: u64,
    flying: Vec<(u64, Item)>,
    queue: Vec<File>,
    waits: HashMap<Item, Wait>,
    refused: HashSet<Item>,
    cancelled: Vec<u64>,
    tiles_failing: bool,
    look_failing: bool,
    reports: Vec<String>,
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

    pub(crate) fn set_tiles(&mut self, url: Option<&str>) {
        self.drop_where(|item| matches!(item, Item::Tile(_)));
        self.tiles = url.map(str::to_owned);
        self.tiles_failing = false;
    }

    pub(crate) fn set_look(&mut self, url: Option<&str>) {
        self.drop_where(|item| matches!(item, Item::Look(_)));
        self.look = url.map(|url| match url.ends_with('/') {
            true => url.to_owned(),
            false => format!("{url}/"),
        });
        self.generation += 1;
        self.queue.clear();
        if self.look.is_some() {
            self.queue.push(File::Style);
        }
        self.look_failing = false;
    }

    pub(crate) fn ask(&mut self, map: &mut Map, file: File) {
        match self.look {
            None => answer_missing(map, &file),
            Some(_) if self.drawn == self.generation => self.queue.push(file),
            Some(_) => {}
        }
    }

    pub(crate) fn fetches(&mut self, map: &mut Map, now: f64) -> Vec<Fetch> {
        let wanted = match self.tiles {
            Some(_) => map.wanted(),
            None => Wanted::default(),
        };
        let listed: HashSet<Range> = wanted.ranges.iter().copied().collect();
        let cancelled = &mut self.cancelled;
        self.flying.retain(|(id, item)| match item {
            Item::Tile(range) if !listed.contains(range) => {
                cancelled.push(*id);
                false
            }
            _ => true,
        });
        self.waits
            .retain(|item, _| !matches!(item, Item::Tile(range) if !listed.contains(range)));

        let (mut structure, mut tiles) = (Vec::new(), Vec::new());
        for (at, range) in wanted.ranges.into_iter().enumerate() {
            let item = Item::Tile(range);
            if range.len == 0 {
                map.deliver(range, &[]);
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

    pub(crate) fn deliver(&mut self, map: &mut Map, id: u64, bytes: &[u8]) {
        let Some(item) = self.land(id) else {
            return;
        };
        self.waits.remove(&item);
        match item {
            Item::Tile(range) => {
                self.tiles_failing = false;
                map.deliver(range, bytes);
            }
            Item::Look(file) => {
                self.look_failing = false;
                self.answer(map, file, bytes);
            }
        }
    }

    pub(crate) fn fail(&mut self, map: &mut Map, id: u64, retry: bool, why: &str) {
        let Some(item) = self.land(id) else {
            return;
        };
        let failing = match item {
            Item::Tile(_) => &mut self.tiles_failing,
            Item::Look(_) => &mut self.look_failing,
        };
        if !std::mem::replace(failing, true) {
            let place = self.place(&item);
            self.reports.push(format!("{place}: {why}"));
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

    pub(crate) fn reports(&mut self) -> Vec<String> {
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
                Item::Tile(range) => Some(range),
                Item::Look(_) => None,
            },
            fresh: item == Item::Look(File::Style),
        };
        self.flying.push((fetch.id, item));
        fetch
    }

    fn land(&mut self, id: u64) -> Option<Item> {
        let at = self.flying.iter().position(|(i, _)| *i == id)?;
        Some(self.flying.remove(at).1)
    }

    fn url(&self, item: &Item) -> String {
        let look = self.look.as_deref().unwrap_or_default();
        match item {
            Item::Tile(_) => self.tiles.clone().unwrap_or_default(),
            Item::Look(File::Style) => format!("{look}style.toml"),
            Item::Look(File::Font(name)) => format!("{look}fonts/{}", segment(name)),
            Item::Look(File::Model(name)) => format!("{look}models/{}", segment(name)),
            Item::Look(File::Icon(name)) => {
                format!("{look}icons/{}@{}x.png", segment(name), self.icon_scale)
            }
        }
    }

    fn place(&self, item: &Item) -> String {
        match item {
            Item::Tile(range) => format!(
                "tiles {} bytes {}+{}",
                self.url(item),
                range.offset,
                range.len
            ),
            Item::Look(_) => format!("look {}", self.url(item)),
        }
    }

    fn answer(&mut self, map: &mut Map, file: File, bytes: &[u8]) {
        match file {
            File::Style => match std::str::from_utf8(bytes) {
                Ok(text) => match map.set_style(text) {
                    Ok(()) => self.drawn = self.generation,
                    Err(e) => self.reports.push(Report::Style(e).to_string()),
                },
                Err(_) => {
                    let place = self.place(&Item::Look(File::Style));
                    self.reports.push(format!("{place}: not UTF-8"));
                }
            },
            File::Font(name) => map.set_font(&name, Some(FontData::new(bytes.to_vec()))),
            File::Model(name) => map.set_model(&name, Some(bytes)),
            File::Icon(name) => match kiln_png::decode(bytes, ICON_SIDE) {
                Ok((width, height, pixels)) => map.set_icon(
                    &name,
                    Some(Image {
                        width,
                        height,
                        pixels,
                        anchor: [0.5, 0.5],
                    }),
                ),
                Err(why) => {
                    let place = self.place(&Item::Look(File::Icon(name.clone())));
                    self.reports.push(format!("{place}: {why}"));
                    map.set_icon(&name, None);
                }
            },
        }
    }
}

impl File {
    pub(crate) fn of(ask: mosaic::Ask) -> Result<File, mosaic::Ask> {
        match ask {
            mosaic::Ask::Font(name) => Ok(File::Font(name)),
            mosaic::Ask::Icon(name) => Ok(File::Icon(name)),
            mosaic::Ask::Model(name) => Ok(File::Model(name)),
            other => Err(other),
        }
    }
}

fn answer_missing(map: &mut Map, file: &File) {
    match file {
        File::Style => {}
        File::Font(name) => map.set_font(name, None),
        File::Icon(name) => map.set_icon(name, None),
        File::Model(name) => map.set_model(name, None),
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
