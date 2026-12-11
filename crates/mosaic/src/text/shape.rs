use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

use harfrust::{
    Buffer, BufferFlags, Direction, Language, Script as Shaping, ShapeOptions, ShaperFont, Tag,
};
use unicode_bidi::ParagraphBidiInfo;
use unicode_script::{Script, UnicodeScript};

use super::fonts::{Fonts, Pick};
use super::{GlyphKey, Shaped, ShapedGlyph, ShapedLine, Spacing};

const CAPACITY: usize = 4096;
pub(crate) const LINE: f32 = 1.2;
const ASCENT: f32 = 0.9;
const SAMPLE: usize = 32;
const TRACKED: [[u8; 4]; 3] = [*b"Latn", *b"Grek", *b"Cyrl"];

pub(crate) struct Item {
    range: Range<usize>,
    script: [u8; 4],
    font: u16,
    level: u8,
}

pub(crate) enum Itemized {
    Ready(Vec<Item>),
    Waiting,
    Missing([u8; 4]),
    // Symbols no font draws, and the marks on them: the text shows without the characters at `at`.
    Undrawn { at: Vec<usize>, symbols: Vec<char> },
}

struct Char {
    at: usize,
    c: char,
    script: [u8; 4],
    inherited: bool,
    symbol: bool,
}

fn real(script: Script) -> bool {
    !matches!(script, Script::Common | Script::Inherited | Script::Unknown)
}

fn tag(script: Script) -> [u8; 4] {
    script.as_iso15924_tag().to_be_bytes()
}

fn chars(text: &str) -> Vec<Char> {
    let mut out: Vec<Char> = text
        .char_indices()
        .map(|(at, c)| {
            let script = c.script();
            Char {
                at,
                c,
                script: tag(script),
                inherited: script == Script::Inherited,
                symbol: matches!(script, Script::Common | Script::Unknown)
                    && !c.is_alphanumeric()
                    && !c.is_whitespace(),
            }
        })
        .collect();
    let first = text
        .chars()
        .map(|c| c.script())
        .find(|s| real(*s))
        .map_or(*b"Latn", tag);
    let mut run = first;
    for ch in &mut out {
        if real(ch.c.script()) {
            run = ch.script;
        } else {
            ch.script = run;
        }
    }
    out
}

pub(crate) fn itemize(
    fonts: &mut Fonts,
    text: &str,
    levels: &[unicode_bidi::Level],
    language: Option<&str>,
    face: usize,
) -> Itemized {
    let chars = chars(text);
    let mut items: Vec<Item> = Vec::new();
    let (mut waiting, mut missing) = (false, None);
    let (mut at, mut symbols) = (Vec::new(), Vec::new());
    let mut undrawn = false;
    let mut previous: Option<u16> = None;
    for (i, ch) in chars.iter().enumerate() {
        if ch.inherited && undrawn {
            at.push(ch.at);
            continue;
        }
        undrawn = false;
        let picked = match (ch.inherited, previous) {
            (true, Some(font)) => Pick::Font(font),
            _ => {
                let sample = || {
                    chars
                        .iter()
                        .filter(|o| o.script == ch.script)
                        .map(|o| o.c)
                        .take(SAMPLE)
                        .collect()
                };
                fonts.pick(face, ch.script, language, ch.c, &sample)
            }
        };
        let font = match picked {
            Pick::Font(font) => font,
            Pick::Wait => {
                waiting = true;
                continue;
            }
            Pick::None if ch.symbol => {
                at.push(ch.at);
                symbols.push(ch.c);
                undrawn = true;
                continue;
            }
            Pick::None => {
                missing.get_or_insert(ch.script);
                continue;
            }
        };
        previous = Some(font);
        let end = chars.get(i + 1).map_or(text.len(), |n| n.at);
        let level = levels[ch.at].number();
        match items.last_mut() {
            Some(item)
                if item.font == font
                    && item.script == ch.script
                    && item.level == level
                    && item.range.end == ch.at =>
            {
                item.range.end = end;
            }
            _ => items.push(Item {
                range: ch.at..end,
                script: ch.script,
                font,
                level,
            }),
        }
    }
    match (missing, waiting) {
        (Some(script), _) => Itemized::Missing(script),
        (None, true) => Itemized::Waiting,
        (None, false) if !at.is_empty() => Itemized::Undrawn { at, symbols },
        (None, false) => Itemized::Ready(items),
    }
}

struct Glyph {
    id: u32,
    cluster: usize,
    advance: f32,
    space: f32,
    x: f32,
    y: f32,
}

pub(crate) fn layout(
    fonts: &Fonts,
    b: &mut Buffer,
    text: &str,
    bidi: &ParagraphBidiInfo,
    language: Option<&str>,
    items: &[Item],
    spacing: Spacing,
) -> Option<Shaped> {
    let language = language.and_then(Language::new);
    let ems = |thousandths: u16| f32::from(thousandths) / 1000.0;
    let tracking = ems(spacing.tracking);
    let mut shaped: Vec<Vec<Glyph>> = Vec::with_capacity(items.len());
    for item in items {
        let loaded = fonts.loaded(item.font)?;
        b.clear();
        for (i, c) in text[item.range.clone()].char_indices() {
            b.push(c as u32, (item.range.start + i) as u32);
        }
        b.set_pre_context(&text[..item.range.start]);
        b.set_post_context(&text[item.range.end..]);
        b.set_direction(match item.level % 2 {
            0 => Direction::LeftToRight,
            _ => Direction::RightToLeft,
        });
        b.set_script(Shaping::from_iso15924_tag(Tag::new(&item.script)));
        b.set_language(language.clone());
        let mut flags = BufferFlags::empty();
        if item.range.start == 0 {
            flags |= BufferFlags::BEGINNING_OF_TEXT;
        }
        if item.range.end == text.len() {
            flags |= BufferFlags::END_OF_TEXT;
        }
        b.set_flags(flags);
        harfrust::shape(&ShaperFont::new(&loaded.font), b, ShapeOptions::new()).ok()?;
        let em = 1.0 / loaded.upem;
        let space = match TRACKED.contains(&item.script) {
            true => tracking,
            false => 0.0,
        };
        let infos = b.glyph_infos();
        let glyphs = infos
            .iter()
            .zip(b.glyph_positions())
            .enumerate()
            .map(|(k, (info, pos))| Glyph {
                id: info.glyph_id,
                cluster: info.cluster as usize,
                advance: pos.x_advance as f32 * em,
                space: match infos.get(k + 1) {
                    Some(next) if next.cluster == info.cluster => 0.0,
                    _ => space,
                },
                x: pos.x_offset as f32 * em,
                y: -(pos.y_offset as f32) * em,
            })
            .collect();
        shaped.push(glyphs);
    }
    let width_of = |range: Range<usize>| -> f32 {
        shaped
            .iter()
            .flatten()
            .filter(|g| range.contains(&g.cluster))
            .map(|g| g.advance + g.space)
            .sum()
    };
    let lines = match spacing.wrap {
        Some(wrap) => break_lines(text, &width_of, ems(wrap)),
        None => whole(text),
    };
    let mut out = Vec::with_capacity(lines.len());
    for (n, line) in lines.into_iter().enumerate() {
        let baseline = n as f32 * LINE + ASCENT;
        let vertical = first_script(&text[line.clone()]) == Some(Script::Mongolian);
        let (levels, runs) = bidi.visual_runs(line);
        let mut glyphs: Vec<ShapedGlyph> = Vec::new();
        let (mut pen, mut trailing) = (0.0, 0.0);
        for run in runs {
            let rtl = levels[run.start].is_rtl();
            let mut order: Vec<usize> = (0..items.len())
                .filter(|&i| items[i].range.start < run.end && run.start < items[i].range.end)
                .collect();
            if rtl {
                order.reverse();
            }
            for i in order {
                for g in shaped[i].iter().filter(|g| run.contains(&g.cluster)) {
                    glyphs.push(ShapedGlyph {
                        key: GlyphKey {
                            font: items[i].font,
                            glyph: g.id,
                        },
                        x: pen + g.x,
                        y: baseline + g.y,
                        advance: g.advance + g.space,
                    });
                    pen += g.advance + g.space;
                    trailing = g.space;
                }
            }
        }
        if let Some(last) = glyphs.last_mut() {
            last.advance -= trailing;
            pen -= trailing;
        }
        out.push(ShapedLine {
            glyphs,
            width: pen,
            vertical,
        });
    }
    let width = out.iter().map(|l| l.width).fold(0.0, f32::max);
    let height = out.len() as f32 * LINE;
    Some(Shaped {
        lines: out,
        width,
        height,
    })
}

fn first_script(text: &str) -> Option<Script> {
    text.chars().map(|c| c.script()).find(|s| real(*s))
}

fn cjk(c: char) -> bool {
    matches!(
        c.script(),
        Script::Han | Script::Hiragana | Script::Katakana
    )
}

fn break_lines(text: &str, width_of: &dyn Fn(Range<usize>) -> f32, wrap: f32) -> Vec<Range<usize>> {
    if text
        .chars()
        .any(|c| matches!(c.script(), Script::Thai | Script::Lao | Script::Khmer))
    {
        return whole(text);
    }
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    let mut last: Option<char> = None;
    for (at, c) in text.char_indices() {
        if c == ' ' {
            if start < at {
                words.push(start..at);
            }
            start = at + 1;
        } else if last.is_some_and(|l| cjk(l) && cjk(c)) && start < at {
            words.push(start..at);
            start = at;
        }
        last = Some(c);
    }
    if start < text.len() {
        words.push(start..text.len());
    }
    let Some(first) = words.first().cloned() else {
        return whole(text);
    };
    let mongolian = |r: &Range<usize>| first_script(&text[r.clone()]) == Some(Script::Mongolian);
    let mut width = width_of(first.clone());
    let mut lines = vec![first];
    for word in words.into_iter().skip(1) {
        let line = lines.last_mut().expect("one line at least");
        let joined = width_of(line.end..word.end);
        if width + joined > wrap || mongolian(line) != mongolian(&word) {
            width = width_of(word.clone());
            lines.push(word);
        } else {
            line.end = word.end;
            width += joined;
        }
    }
    lines
}

#[derive(Clone, PartialEq, Eq)]
struct Key {
    text: String,
    language: Option<String>,
    face: usize,
    spacing: Spacing,
    upper: bool,
}

type Borrowed<'a> = (&'a str, Option<&'a str>, usize, Spacing, bool);

trait Lookup {
    fn borrowed(&self) -> Borrowed<'_>;
}

impl Lookup for Key {
    fn borrowed(&self) -> Borrowed<'_> {
        (
            &self.text,
            self.language.as_deref(),
            self.face,
            self.spacing,
            self.upper,
        )
    }
}

impl Lookup for Borrowed<'_> {
    fn borrowed(&self) -> Borrowed<'_> {
        *self
    }
}

impl<'a> Borrow<dyn Lookup + 'a> for Key {
    fn borrow(&self) -> &(dyn Lookup + 'a) {
        self
    }
}

impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.borrowed().hash(h);
    }
}

impl Hash for dyn Lookup + '_ {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.borrowed().hash(h);
    }
}

impl PartialEq for dyn Lookup + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.borrowed() == other.borrowed()
    }
}

impl Eq for dyn Lookup + '_ {}

#[derive(Default)]
pub(crate) struct Cache {
    map: HashMap<Key, (Arc<Shaped>, u64)>,
    order: BTreeMap<u64, Key>,
    tick: u64,
}

impl Cache {
    pub fn get(
        &mut self,
        text: &str,
        language: Option<&str>,
        face: usize,
        spacing: Spacing,
        upper: bool,
    ) -> Option<Arc<Shaped>> {
        let key: Borrowed = (text, language, face, spacing, upper);
        let (shaped, used) = self.map.get_mut(&key as &dyn Lookup)?;
        self.tick += 1;
        *used = self.tick;
        Some(Arc::clone(shaped))
    }

    pub fn insert(
        &mut self,
        text: &str,
        language: Option<&str>,
        face: usize,
        spacing: Spacing,
        upper: bool,
        shaped: Arc<Shaped>,
    ) {
        let key = Key {
            text: text.to_owned(),
            language: language.map(str::to_owned),
            face,
            spacing,
            upper,
        };
        self.tick += 1;
        self.map.insert(key.clone(), (shaped, self.tick));
        self.order.insert(self.tick, key);
        while self.map.len() > CAPACITY {
            let Some((tick, oldest)) = self.order.pop_first() else {
                break;
            };
            match self.map.get(&oldest).map(|&(_, used)| used) {
                Some(used) if used != tick => {
                    self.order.insert(used, oldest);
                }
                _ => {
                    self.map.remove(&oldest);
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }
}

fn whole(text: &str) -> Vec<Range<usize>> {
    std::iter::once(0..text.len()).collect()
}
