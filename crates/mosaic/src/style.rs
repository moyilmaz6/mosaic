use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use tessera::{Kind, Manifest};

#[derive(Debug, thiserror::Error)]
pub enum StyleError {
    #[error("{0}")]
    Toml(#[from] toml::de::Error),
    #[error("colour {name} is in [colours.{has}] but not in [colours.{lacks}]")]
    OneSet {
        name: String,
        has: &'static str,
        lacks: &'static str,
    },
    #[error("\"hidden\" hides a class; it is never a colour name")]
    HiddenName,
    #[error("{at}: colour {name} is not in the colour sets")]
    NoColour { at: String, name: String },
    #[error("{at}: {rule}")]
    Value { at: String, rule: &'static str },
    #[error("layer {0} is in the style twice")]
    Twice(String),
    #[error("layer {0} needs exactly one of [layer.fill] and [layer.line]")]
    Paint(String),
    #[error("the tileset's layer {0} is not in the style")]
    MissingLayer(String),
    #[error("layer {layer} holds {holds}; the style gives it [layer.{gives}]")]
    Kind {
        layer: String,
        holds: &'static str,
        gives: &'static str,
    },
    #[error("layer {layer}: class {class} has no look")]
    MissingClass { layer: String, class: String },
    #[error(
        "layer {layer}: class {class} is a view class; the style names its base and _disputed classes"
    )]
    ViewClass { layer: String, class: String },
}

pub(crate) type Rgb = [f32; 3];

// A value by zoom: ascending stops, linear between them, held beyond the ends.
#[derive(Clone, Debug)]
pub(crate) struct Stops<T>(Vec<(f32, T)>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Round,
    Butt,
    Square,
}

#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub width: Stops<f32>,
    pub colour: Stops<usize>,
    pub edge: Option<(Stops<f32>, Stops<usize>)>,
    pub dash: Option<[Stops<f32>; 2]>,
    pub end: End,
}

#[derive(Debug)]
pub(crate) enum Paint {
    Fill(Vec<Stops<usize>>),
    Line(Vec<Line>),
}

#[derive(Debug)]
pub(crate) struct StyleLayer {
    name: String,
    // Class name to its entry in `paint`; `None` is hidden.
    classes: BTreeMap<String, Option<usize>>,
    pub paint: Paint,
}

#[derive(Debug)]
pub(crate) struct Style {
    day: Vec<Rgb>,
    night: Vec<Rgb>,
    pub space: Stops<usize>,
    pub globe: Stops<usize>,
    pub north_cap: Stops<usize>,
    pub south_cap: Stops<usize>,
    pub layers: Vec<StyleLayer>,
}

// A style layer bound to the tileset's layer of the same name.
pub(crate) struct Binding {
    pub layer: usize,
    pub style: usize,
    // Per manifest class, its entry in the style layer's paint; `None` is hidden, and always for a view class.
    pub classes: Vec<Option<usize>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    colours: Sets,
    space: Named,
    globe: Named,
    north_cap: Named,
    south_cap: Named,
    #[serde(default)]
    layer: Vec<LayerFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sets {
    day: BTreeMap<String, Hex>,
    night: BTreeMap<String, Hex>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerFile {
    name: String,
    fill: Option<BTreeMap<String, Hideable<Named>>>,
    line: Option<BTreeMap<String, Hideable<LineFile>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineFile {
    width: Num,
    colour: Named,
    end: End,
    edge: Option<EdgeFile>,
    dash: Option<[Num; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EdgeFile {
    width: Num,
    colour: Named,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "String")]
struct Hex(Rgb);

#[derive(Deserialize)]
#[serde(try_from = "toml::Value")]
struct Num(Stops<f32>);

#[derive(Deserialize)]
#[serde(try_from = "toml::Value")]
struct Named(Stops<String>);

#[derive(Deserialize)]
#[serde(
    try_from = "toml::Value",
    bound = "T: TryFrom<toml::Value, Error = String>"
)]
enum Hideable<T> {
    Hidden,
    Shown(T),
}

impl<'de> Deserialize<'de> for End {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<End, D::Error> {
        match String::deserialize(d)?.as_str() {
            "round" => Ok(End::Round),
            "butt" => Ok(End::Butt),
            "square" => Ok(End::Square),
            other => Err(serde::de::Error::custom(format!(
                "end {other:?} is none of \"round\", \"butt\" and \"square\""
            ))),
        }
    }
}

impl Style {
    pub(crate) fn parse(text: &str) -> Result<Style, StyleError> {
        let file: File = toml::from_str(text)?;
        let Sets { day, night } = file.colours;
        for (has, lacks, a, b) in [
            ("day", "night", &day, &night),
            ("night", "day", &night, &day),
        ] {
            if let Some(name) = a.keys().find(|n| !b.contains_key(*n)) {
                return Err(StyleError::OneSet {
                    name: name.clone(),
                    has,
                    lacks,
                });
            }
        }
        if day.contains_key("hidden") {
            return Err(StyleError::HiddenName);
        }
        let names = Names(day.keys().collect());
        let mut seen = HashSet::new();
        let mut layers = Vec::with_capacity(file.layer.len());
        for l in file.layer {
            if !seen.insert(l.name.clone()) {
                return Err(StyleError::Twice(l.name));
            }
            let name = l.name;
            let (classes, paint) = match (l.fill, l.line) {
                (Some(fill), None) => {
                    let (classes, out) = entries(&name, fill, |at, c| names.stops(at, c))?;
                    (classes, Paint::Fill(out))
                }
                (None, Some(line)) => {
                    let (classes, out) = entries(&name, line, |at, f| Line::new(at, f, &names))?;
                    (classes, Paint::Line(out))
                }
                _ => return Err(StyleError::Paint(name)),
            };
            layers.push(StyleLayer {
                name,
                classes,
                paint,
            });
        }
        let top = |field: &'static str| move || field.to_owned();
        Ok(Style {
            day: day.values().map(|h| h.0).collect(),
            night: night.values().map(|h| h.0).collect(),
            space: names.stops(&top("space"), file.space)?,
            globe: names.stops(&top("globe"), file.globe)?,
            north_cap: names.stops(&top("north_cap"), file.north_cap)?,
            south_cap: names.stops(&top("south_cap"), file.south_cap)?,
            layers,
        })
    }

    pub(crate) fn bind(&self, manifest: &Manifest) -> Result<Vec<Binding>, StyleError> {
        if let Some(missing) = manifest
            .layers
            .iter()
            .find(|info| !self.layers.iter().any(|l| l.name == info.name))
        {
            return Err(StyleError::MissingLayer(missing.name.clone()));
        }
        let mut out = Vec::new();
        for (style, sl) in self.layers.iter().enumerate() {
            let Some(layer) = manifest.layers.iter().position(|l| l.name == sl.name) else {
                continue;
            };
            let info = &manifest.layers[layer];
            let gives = match sl.paint {
                Paint::Fill(_) => Kind::Shapes,
                Paint::Line(_) => Kind::Lines,
            };
            if gives != info.kind {
                let word = |k| match k {
                    Kind::Shapes => ("shapes", "fill"),
                    Kind::Lines => ("lines", "line"),
                    Kind::Labels => ("labels", "label"),
                };
                return Err(StyleError::Kind {
                    layer: info.name.clone(),
                    holds: word(info.kind).0,
                    gives: word(gives).1,
                });
            }
            if let Some(class) = sl.classes.keys().find(|c| info.disputed.contains_key(*c)) {
                return Err(StyleError::ViewClass {
                    layer: info.name.clone(),
                    class: class.clone(),
                });
            }
            let classes = info
                .classes
                .iter()
                .map(|class| {
                    if info.disputed.contains_key(class) {
                        return Ok(None);
                    }
                    sl.classes
                        .get(class)
                        .copied()
                        .ok_or_else(|| StyleError::MissingClass {
                            layer: info.name.clone(),
                            class: class.clone(),
                        })
                })
                .collect::<Result<_, _>>()?;
            out.push(Binding {
                layer,
                style,
                classes,
            });
        }
        Ok(out)
    }

    // Every colour of the sets in authored values, day times `light` plus night times (1 - `light`).
    pub(crate) fn blend(&self, light: f32) -> Vec<Rgb> {
        self.day
            .iter()
            .zip(&self.night)
            .map(|(d, n)| [0, 1, 2].map(|i| d[i] * light + n[i] * (1.0 - light)))
            .collect()
    }
}

struct Names<'a>(Vec<&'a String>);

impl Names<'_> {
    fn stops(&self, at: &dyn Fn() -> String, named: Named) -> Result<Stops<usize>, StyleError> {
        let out = named
            .0
            .0
            .into_iter()
            .map(|(z, name)| match self.0.binary_search(&&name) {
                Ok(i) => Ok((z, i)),
                Err(_) => Err(StyleError::NoColour { at: at(), name }),
            })
            .collect::<Result<_, _>>()?;
        Ok(Stops(out))
    }
}

type Entries<T> = (BTreeMap<String, Option<usize>>, Vec<T>);

fn entries<F, T>(
    layer: &str,
    file: BTreeMap<String, Hideable<F>>,
    mut make: impl FnMut(&dyn Fn() -> String, F) -> Result<T, StyleError>,
) -> Result<Entries<T>, StyleError> {
    let (mut classes, mut out) = (BTreeMap::new(), Vec::new());
    for (class, entry) in file {
        let slot = match entry {
            Hideable::Hidden => None,
            Hideable::Shown(f) => {
                out.push(make(&|| format!("layer {layer}, class {class}"), f)?);
                Some(out.len() - 1)
            }
        };
        classes.insert(class, slot);
    }
    Ok((classes, out))
}

impl Line {
    fn new(at: &dyn Fn() -> String, file: LineFile, names: &Names) -> Result<Line, StyleError> {
        let bad = |rule| StyleError::Value { at: at(), rule };
        let width = file.width.0;
        if width.any(|w| w < 0.0) {
            return Err(bad("a width is never below 0"));
        }
        let edge = match file.edge {
            Some(e) => {
                if e.width.0.any(|w| w < 0.0) {
                    return Err(bad("an edge width is never below 0"));
                }
                Some((e.width.0, names.stops(at, e.colour)?))
            }
            None => None,
        };
        let dash = match file.dash {
            Some([on, off]) => {
                if on.0.any(|v| v <= 0.0) {
                    return Err(bad("a dash is always above 0"));
                }
                if off.0.any(|v| v < 0.0) {
                    return Err(bad("a dash gap is never below 0"));
                }
                Some([on.0, off.0])
            }
            None => None,
        };
        Ok(Line {
            width,
            colour: names.stops(at, file.colour)?,
            edge,
            dash,
            end: file.end,
        })
    }
}

impl Stops<f32> {
    pub(crate) fn at(&self, zoom: f32) -> f32 {
        self.eval(zoom, |&v| v, |a, b, t| a + (b - a) * t)
    }

    fn any(&self, f: impl Fn(f32) -> bool) -> bool {
        self.0.iter().any(|&(_, v)| f(v))
    }
}

impl Stops<usize> {
    pub(crate) fn colour(&self, zoom: f32, colours: &[Rgb]) -> Rgb {
        self.eval(
            zoom,
            |&i| colours[i],
            |a, b, t| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t),
        )
    }
}

impl<T> Stops<T> {
    fn eval<V>(&self, zoom: f32, value: impl Fn(&T) -> V, lerp: impl Fn(V, V, f32) -> V) -> V {
        let next = self.0.partition_point(|(z, _)| *z <= zoom);
        match (next.checked_sub(1).map(|i| &self.0[i]), self.0.get(next)) {
            (Some((z0, a)), Some((z1, b))) => lerp(value(a), value(b), (zoom - z0) / (z1 - z0)),
            (Some((_, a)), None) | (None, Some((_, a))) => value(a),
            (None, None) => unreachable!("stops are never empty"),
        }
    }
}

const STOPS: &str = "stops are [[zoom, value], ...], ascending by zoom";

fn stops<T>(
    value: toml::Value,
    one: impl Fn(toml::Value) -> Result<T, String>,
) -> Result<Stops<T>, String> {
    let toml::Value::Array(list) = value else {
        return Ok(Stops(vec![(0.0, one(value)?)]));
    };
    let mut out: Vec<(f32, T)> = Vec::with_capacity(list.len());
    for stop in list {
        let toml::Value::Array(pair) = stop else {
            return Err(STOPS.into());
        };
        let [zoom, v] = <[toml::Value; 2]>::try_from(pair).map_err(|_| STOPS)?;
        let zoom = number(zoom)?;
        if out.last().is_some_and(|(last, _)| zoom <= *last) {
            return Err(STOPS.into());
        }
        out.push((zoom, one(v)?));
    }
    if out.is_empty() {
        return Err(STOPS.into());
    }
    Ok(Stops(out))
}

fn number(value: toml::Value) -> Result<f32, String> {
    match value {
        toml::Value::Integer(i) => Ok(i as f32),
        toml::Value::Float(f) if f.is_finite() => Ok(f as f32),
        other => Err(format!("{other} is not a number")),
    }
}

fn name(value: toml::Value) -> Result<String, String> {
    match value {
        toml::Value::String(s) => Ok(s),
        other => Err(format!("{other} is not a colour name")),
    }
}

impl TryFrom<toml::Value> for Num {
    type Error = String;
    fn try_from(value: toml::Value) -> Result<Num, String> {
        stops(value, number).map(Num)
    }
}

impl TryFrom<toml::Value> for Named {
    type Error = String;
    fn try_from(value: toml::Value) -> Result<Named, String> {
        stops(value, name).map(Named)
    }
}

impl<T: TryFrom<toml::Value, Error = String>> TryFrom<toml::Value> for Hideable<T> {
    type Error = String;
    fn try_from(value: toml::Value) -> Result<Hideable<T>, String> {
        if value.as_str() == Some("hidden") {
            return Ok(Hideable::Hidden);
        }
        T::try_from(value).map(Hideable::Shown)
    }
}

impl TryFrom<toml::Value> for LineFile {
    type Error = String;
    fn try_from(value: toml::Value) -> Result<LineFile, String> {
        match value {
            toml::Value::Table(_) => value.try_into().map_err(|e: toml::de::Error| e.to_string()),
            other => Err(format!("{other} is neither a line table nor \"hidden\"")),
        }
    }
}

impl TryFrom<String> for Hex {
    type Error = String;
    fn try_from(text: String) -> Result<Hex, String> {
        hex(&text)
            .map(Hex)
            .ok_or_else(|| format!("{text:?} is not a colour \"#rrggbb\""))
    }
}

fn hex(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let at = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([at(0)?, at(2)?, at(4)?].map(|c| f32::from(c) / 255.0))
}

#[cfg(test)]
mod tests {
    use tessera::LayerInfo;

    use super::*;

    const VIEW: &str = "country|accepted_by|IN";

    const STYLE: &str = r##"space = "ink"
globe = "sea"
north_cap = "sea"
south_cap = "land"

[colours.day]
ink = "#000000"
sea = "#2040a0"
land = "#20a040"
road = "#ffffff"
border = "#808080"

[colours.night]
ink = "#000000"
sea = "#102050"
land = "#105020"
road = "#808080"
border = "#404040"

[[layer]]
name = "earth"
[layer.fill]
land = "land"

[[layer]]
name = "transport"
[layer.line]
rail = "hidden"
[layer.line.road]
width = [[6, 1.0], [15, 8.0]]
colour = "road"
end = "round"
edge = { width = 1.0, colour = "border" }
dash = [4.0, 2.0]

[[layer]]
name = "borders"
[layer.line]
country_disputed = "hidden"
[layer.line.country]
width = 1.0
colour = "border"
end = "butt"
"##;

    fn manifest() -> Manifest {
        let layer = |name: &str, kind, classes: &[&str]| LayerInfo {
            name: name.to_owned(),
            kind,
            min_zoom: 0,
            max_zoom: 15,
            classes: classes.iter().map(|c| (*c).to_owned()).collect(),
            disputed: BTreeMap::new(),
        };
        let mut borders = layer(
            "borders",
            Kind::Lines,
            &["country", "country_disputed", VIEW],
        );
        borders
            .disputed
            .insert(VIEW.to_owned(), "country_disputed".to_owned());
        Manifest::new(
            1,
            vec![
                layer("earth", Kind::Shapes, &["land"]),
                layer("transport", Kind::Lines, &["road", "rail"]),
                borders,
            ],
        )
    }

    // A style's refusals are the design loop's only feedback.
    #[test]
    fn style_refuses_every_gap_by_name() {
        let manifest = manifest();
        let bound = |text: &str| Style::parse(text).and_then(|s| s.bind(&manifest).map(|_| ()));
        assert!(bound(STYLE).is_ok());
        let road = "layer transport, class road";
        let cases: &[(&str, &str, &[&str])] = &[
            ("rail = \"hidden\"\n", "", &["transport", "rail"]),
            (
                "country_disputed = \"hidden\"\n",
                "country_disputed = \"hidden\"\n\"country|accepted_by|IN\" = \"hidden\"\n",
                &["borders", VIEW],
            ),
            ("name = \"borders\"", "name = \"lakes\"", &["borders"]),
            (
                "[layer.fill]\nland = \"land\"",
                "[layer.line.land]\nwidth = 1.0\ncolour = \"land\"\nend = \"round\"",
                &["earth"],
            ),
            (
                "name = \"transport\"\n",
                "name = \"transport\"\n[layer.fill]\nroad = \"road\"\n",
                &["transport"],
            ),
            ("name = \"transport\"", "name = \"earth\"", &["earth"]),
            (
                "colour = \"road\"",
                "colour = \"tarmac\"",
                &[road, "tarmac"],
            ),
            (
                "edge = { width = 1.0, colour = \"border\" }",
                "edge = { width = 1.0, colour = \"kerb\" }",
                &[road, "kerb"],
            ),
            ("globe = \"sea\"", "globe = \"abyss\"", &["globe", "abyss"]),
            ("road = \"#808080\"\n", "", &["road", "night"]),
            (
                "ink = \"#000000\"\n",
                "hidden = \"#000000\"\n",
                &["\"hidden\""],
            ),
            (
                "[[6, 1.0], [15, 8.0]]",
                "[[6, 1.0], [15, -8.0]]",
                &[road, "width"],
            ),
            (
                "width = 1.0, colour",
                "width = -1.0, colour",
                &[road, "edge width"],
            ),
            ("dash = [4.0, 2.0]", "dash = [0.0, 2.0]", &[road, "dash"]),
            (
                "dash = [4.0, 2.0]",
                "dash = [4.0, -2.0]",
                &[road, "dash gap"],
            ),
            (
                "[[6, 1.0], [15, 8.0]]",
                "[[15, 1.0], [6, 8.0]]",
                &["[layer.line.road]", "`width`"],
            ),
            (
                "end = \"round\"",
                "end = \"pointy\"",
                &["[layer.line.road]", "`end`", "pointy"],
            ),
            (
                "colour = \"road\"",
                "colur = \"road\"",
                &["[layer.line.road]", "`colur`"],
            ),
            ("sea = \"#2040a0\"", "sea = \"blue\"", &["sea", "blue"]),
        ];
        for &(from, to, names) in cases {
            assert!(STYLE.contains(from), "{from:?}");
            let text = STYLE.replace(from, to);
            let refusal = bound(&text).expect_err(to).to_string();
            for name in names {
                assert!(refusal.contains(name), "{refusal:?} does not name {name:?}");
            }
        }
    }
}
