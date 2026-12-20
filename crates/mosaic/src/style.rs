use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use serde::Deserialize;
use tessera::{Kind, Manifest};
use unicode_script::Script;

use crate::globe::{MAX_LAT, world_x, world_y};
use crate::text::{FaceSpec, Spacing};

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
    #[error(
        "layer {0} needs exactly one of [layer.fill], [layer.line], [layer.label], [layer.relief], [layer.volume] and [layer.model]"
    )]
    Paint(String),
    #[error(
        "layer {0} is a fill, line or relief layer after a volume or model layer; raised layers draw last"
    )]
    Raised(String),
    #[error("{at}: {name:?} is not a file name ending in .glb, in models/")]
    ModelFile { at: String, name: String },
    #[error("the style has no [light]")]
    NoLight,
    #[error("the style has no [atmosphere] with a colour and a width")]
    NoAtmosphere,
    #[error("the style has no [haze] with a colour and a strength")]
    NoHaze,
    #[error("face {face}: {code} is not an ISO 15924 script code")]
    Script { face: String, code: String },
    #[error("face {face}: script {code} has an empty chain")]
    Chain { face: String, code: String },
    #[error("face {face}: {name:?} is not a file name in fonts/")]
    FontFile { face: String, name: String },
    #[error("{at}: font {name} is not a face in [fonts]")]
    NoFace { at: String, name: String },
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

// The files a look's style names: in fonts/, models/ and icons/, each icon as <name>@<n>x.png for n from 1 to 3.
#[derive(Debug, Default)]
pub struct LookFiles {
    pub fonts: Vec<String>,
    pub models: Vec<String>,
    pub icons: Vec<String>,
}

// A style as the map takes it, bound to `manifest` when given, and the files it names.
pub fn look_files(text: &str, manifest: Option<&Manifest>) -> Result<LookFiles, StyleError> {
    let style = Style::parse(text)?;
    if let Some(manifest) = manifest {
        style.bind(manifest)?;
    }
    let (mut fonts, mut models, mut icons) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for face in &style.faces {
        for (_, chain) in &face.scripts {
            fonts.extend(chain.iter().cloned());
        }
    }
    for layer in &style.layers {
        match &layer.paint {
            Paint::Model(looks) => models.extend(looks.iter().map(|m| m.file.clone())),
            Paint::Label(entries) => icons.extend(
                entries
                    .iter()
                    .filter_map(|e| Some(e.icon.as_ref()?.name.clone())),
            ),
            _ => {}
        }
    }
    models.extend(style.landmarks.iter().map(|l| l.file.clone()));
    Ok(LookFiles {
        fonts: fonts.into_iter().collect(),
        models: models.into_iter().collect(),
        icons: icons.into_iter().collect(),
    })
}

pub(crate) type Rgb = [f32; 3];

// A value by zoom: ascending stops, linear between them, held beyond the ends.
#[derive(Clone, Debug)]
pub(crate) struct Stops<T>(pub(crate) Vec<(f32, T)>);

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
    pub under_landmark: bool,
}

// A colour by zoom as its day and night values, without the colour sets; it flips at light 0.5.
#[derive(Clone, Debug)]
pub(crate) struct Tone(Stops<[Rgb; 2]>);

#[derive(Debug)]
pub(crate) struct Outline {
    pub width: Stops<f32>,
    pub colour: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Name,
    Code,
}

#[derive(Debug)]
pub(crate) struct IconLook {
    pub name: String,
    pub tint: Option<Tone>,
    pub until: Option<f32>,
}

#[derive(Debug)]
pub(crate) struct LabelStyle {
    pub face: usize,
    pub size: Stops<f32>,
    pub colour: Tone,
    pub outline: Option<Outline>,
    pub text: Vec<Part>,
    pub priority: Stops<f32>,
    pub padding: Stops<f32>,
    pub repeat: Stops<f32>,
    pub icon: Option<IconLook>,
    pub upper: bool,
    pub under_landmark: bool,
    tracking: Stops<f32>,
    wrap: Option<Stops<f32>>,
}

#[derive(Debug)]
pub(crate) struct Title {
    pub face: usize,
    pub size: Stops<f32>,
    pub colour: Tone,
    // For a pin that is quiet; none: `colour`.
    quiet: Option<Tone>,
    pub outline: Option<Outline>,
    pub padding: Stops<f32>,
}

#[derive(Debug)]
pub(crate) enum Paint {
    Fill(Vec<Stops<usize>>),
    Line(Vec<Line>),
    Label(Vec<Arc<LabelStyle>>),
    Relief(ReliefLook),
    Volume(Vec<VolumeLook>),
    Model(Vec<ModelLook>),
}

#[derive(Debug)]
pub(crate) struct ReliefLook {
    pub strength: Stops<f32>,
    pub depth: Stops<usize>,
}

#[derive(Debug)]
pub(crate) struct AtmosphereLook {
    pub colour: Stops<usize>,
    pub width: Stops<f32>,
}

#[derive(Debug)]
pub(crate) struct HazeLook {
    pub colour: Stops<usize>,
    pub strength: Stops<f32>,
}

#[derive(Debug)]
pub(crate) struct CloudsLook {
    pub colour: Stops<usize>,
    pub strength: Stops<f32>,
}

#[derive(Debug)]
pub(crate) struct VolumeLook {
    pub roof: Stops<usize>,
    pub wall: Stops<usize>,
}

#[derive(Debug)]
pub(crate) struct ModelLook {
    pub file: String,
    pub tint: Stops<usize>,
    pub floodlight: Option<Stops<usize>>,
}

// A landmark model placed by the look: `turn` clockwise from north in 1/65,536 of a turn, `size` in 1/64.
#[derive(Debug)]
pub(crate) struct LandmarkLook {
    pub file: String,
    pub at: [f64; 2],
    // `at` in the world steps of `TileKey::origin`.
    pub world: [u32; 2],
    pub turn: u16,
    pub size: u16,
    pub from: f32,
    pub tint: Stops<usize>,
    pub floodlight: Option<Stops<usize>>,
}

#[derive(Debug)]
pub(crate) struct LightLook {
    pub azimuth: Stops<f32>,
    pub elevation: Stops<f32>,
    pub shadow: Stops<f32>,
    pub landmark_shadow: Stops<f32>,
    pub occlusion: Stops<f32>,
    pub sun: Stops<usize>,
    pub sky: Stops<usize>,
}

#[derive(Debug)]
pub(crate) struct StyleLayer {
    name: String,
    classes: BTreeMap<String, Option<usize>>,
    pub paint: Paint,
    pub shadows_from: Option<f32>,
}

#[derive(Debug)]
pub(crate) struct Style {
    day: Vec<Rgb>,
    night: Vec<Rgb>,
    pub space: Stops<usize>,
    pub stars: Option<Stops<usize>>,
    pub atmosphere: AtmosphereLook,
    pub haze: HazeLook,
    pub clouds: Option<CloudsLook>,
    pub globe: Stops<usize>,
    pub north_cap: Stops<usize>,
    pub south_cap: Stops<usize>,
    pub layers: Vec<StyleLayer>,
    pub landmarks: Vec<LandmarkLook>,
    pub faces: Vec<FaceSpec>,
    // The look of a pin's title, then of its detail; none when the style has no title.
    pub titles: Vec<Arc<Title>>,
    pub light: LightLook,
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
    stars: Hideable<Named>,
    globe: Named,
    north_cap: Named,
    south_cap: Named,
    #[serde(default)]
    fonts: BTreeMap<String, FaceFile>,
    pins: Option<PinsFile>,
    light: Option<LightFile>,
    atmosphere: Option<AtmosphereFile>,
    haze: Option<HazeFile>,
    clouds: Option<CloudsFile>,
    #[serde(default)]
    layer: Vec<LayerFile>,
    #[serde(default)]
    landmark: Vec<LandmarkFile>,
}

#[derive(Deserialize)]
#[serde(try_from = "toml::Table")]
struct FaceFile {
    weight: u16,
    italic: bool,
    scripts: Vec<(String, Vec<String>)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LightFile {
    azimuth: Num,
    elevation: Num,
    shadow: Num,
    landmark_shadow: Num,
    occlusion: Num,
    sun: Named,
    sky: Named,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AtmosphereFile {
    colour: Option<Named>,
    width: Option<Num>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HazeFile {
    colour: Option<Named>,
    strength: Option<Num>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloudsFile {
    colour: Named,
    strength: Num,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReliefFile {
    strength: Num,
    depth: Named,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VolumeFile {
    roof: Named,
    wall: Named,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelFile {
    file: String,
    tint: Named,
    floodlight: Option<Named>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LandmarkFile {
    file: String,
    at: [f64; 2],
    turn: f64,
    from: f32,
    tint: Named,
    floodlight: Option<Named>,
    size: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PinsFile {
    title: Option<TitleFile>,
    detail: Option<TitleFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleFile {
    font: String,
    size: Num,
    colour: Named,
    quiet: Option<Named>,
    outline: Option<EdgeFile>,
    padding: Num,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LabelFile {
    font: String,
    size: Num,
    colour: Named,
    outline: Option<EdgeFile>,
    text: Vec<Part>,
    priority: Num,
    padding: Num,
    repeat: Num,
    icon: Option<IconFile>,
    case: Option<String>,
    tracking: Option<Num>,
    wrap: Option<Num>,
    under_landmark: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IconFile {
    name: String,
    tint: Option<Named>,
    until: Option<f32>,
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
    label: Option<BTreeMap<String, Hideable<LabelFile>>>,
    relief: Option<ReliefFile>,
    volume: Option<BTreeMap<String, Hideable<VolumeFile>>>,
    model: Option<BTreeMap<String, Hideable<ModelFile>>>,
    shadows_from: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineFile {
    width: Num,
    colour: Named,
    end: End,
    edge: Option<EdgeFile>,
    dash: Option<[Num; 2]>,
    under_landmark: Option<String>,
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

impl<'de> Deserialize<'de> for Part {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Part, D::Error> {
        match String::deserialize(d)?.as_str() {
            "name" => Ok(Part::Name),
            "code" => Ok(Part::Code),
            other => Err(serde::de::Error::custom(format!(
                "text {other:?} is neither \"name\" nor \"code\""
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
        let names = Names {
            keys: day.keys().collect(),
            day: day.values().map(|h| h.0).collect(),
            night: night.values().map(|h| h.0).collect(),
        };
        let faces = file
            .fonts
            .into_iter()
            .map(|(name, f)| face(name, f))
            .collect::<Result<Vec<_>, _>>()?;
        let mut seen = HashSet::new();
        let mut layers = Vec::with_capacity(file.layer.len());
        for l in file.layer {
            if !seen.insert(l.name.clone()) {
                return Err(StyleError::Twice(l.name));
            }
            let name = l.name;
            let raised = layers
                .iter()
                .any(|s: &StyleLayer| matches!(s.paint, Paint::Volume(_) | Paint::Model(_)));
            if raised && (l.fill.is_some() || l.line.is_some() || l.relief.is_some()) {
                return Err(StyleError::Raised(name));
            }
            if let Some(zoom) = l.shadows_from {
                let at = format!("layer {name}");
                if !(0.0..=24.0).contains(&zoom) {
                    return Err(StyleError::Value {
                        at,
                        rule: "shadows_from is a zoom from 0 to 24",
                    });
                }
                if l.model.is_none() {
                    return Err(StyleError::Value {
                        at,
                        rule: "shadows_from is for a model layer",
                    });
                }
            }
            let (classes, paint) = match (l.fill, l.line, l.label, l.relief, l.volume, l.model) {
                (Some(fill), None, None, None, None, None) => {
                    let (classes, out) = entries(&name, fill, |at, c| names.stops(at, c))?;
                    (classes, Paint::Fill(out))
                }
                (None, Some(line), None, None, None, None) => {
                    let (classes, out) = entries(&name, line, |at, f| Line::new(at, f, &names))?;
                    (classes, Paint::Line(out))
                }
                (None, None, Some(label), None, None, None) => {
                    let (classes, out) = entries(&name, label, |at, f| {
                        LabelStyle::new(at, f, &names, &faces).map(Arc::new)
                    })?;
                    (classes, Paint::Label(out))
                }
                (None, None, None, Some(relief), None, None) => {
                    let at = || format!("layer {name}, [layer.relief]");
                    if relief.strength.0.any(|v| !(0.0..=1.0).contains(&v)) {
                        return Err(StyleError::Value {
                            at: at(),
                            rule: "a relief strength is from 0 to 1",
                        });
                    }
                    let look = ReliefLook {
                        strength: relief.strength.0,
                        depth: names.stops(&at, relief.depth)?,
                    };
                    (BTreeMap::new(), Paint::Relief(look))
                }
                (None, None, None, None, Some(volume), None) => {
                    let (classes, out) = entries(&name, volume, |at, f| {
                        Ok(VolumeLook {
                            roof: names.stops(at, f.roof)?,
                            wall: names.stops(at, f.wall)?,
                        })
                    })?;
                    (classes, Paint::Volume(out))
                }
                (None, None, None, None, None, Some(model)) => {
                    let (classes, out) = entries(&name, model, |at, f| {
                        Ok(ModelLook {
                            tint: names.stops(at, f.tint)?,
                            floodlight: f.floodlight.map(|n| names.stops(at, n)).transpose()?,
                            file: model_file(at, f.file)?,
                        })
                    })?;
                    (classes, Paint::Model(out))
                }
                _ => return Err(StyleError::Paint(name)),
            };
            layers.push(StyleLayer {
                name,
                classes,
                paint,
                shadows_from: l.shadows_from,
            });
        }
        let landmarks = file
            .landmark
            .into_iter()
            .enumerate()
            .map(|(i, f)| LandmarkLook::new(i, f, &names))
            .collect::<Result<_, _>>()?;
        let light = LightLook::new(file.light.ok_or(StyleError::NoLight)?, &names)?;
        let atmosphere = match file.atmosphere {
            Some(AtmosphereFile {
                colour: Some(colour),
                width: Some(width),
            }) => {
                if width.0.any(|v| !(0.0..=0.25).contains(&v)) {
                    return Err(StyleError::Value {
                        at: "[atmosphere]".to_owned(),
                        rule: "an atmosphere width is from 0 to 0.25",
                    });
                }
                AtmosphereLook {
                    colour: names.stops(&|| "[atmosphere]".to_owned(), colour)?,
                    width: width.0,
                }
            }
            _ => return Err(StyleError::NoAtmosphere),
        };
        let haze = match file.haze {
            Some(HazeFile {
                colour: Some(colour),
                strength: Some(strength),
            }) => {
                if strength.0.any(|v| !(0.0..=1.0).contains(&v)) {
                    return Err(StyleError::Value {
                        at: "[haze]".to_owned(),
                        rule: "a haze strength is from 0 to 1",
                    });
                }
                HazeLook {
                    colour: names.stops(&|| "[haze]".to_owned(), colour)?,
                    strength: strength.0,
                }
            }
            _ => return Err(StyleError::NoHaze),
        };
        let clouds = match file.clouds {
            Some(CloudsFile { colour, strength }) => {
                if strength.0.any(|v| !(0.0..=1.0).contains(&v)) {
                    return Err(StyleError::Value {
                        at: "[clouds]".to_owned(),
                        rule: "a cloud strength is from 0 to 1",
                    });
                }
                Some(CloudsLook {
                    colour: names.stops(&|| "[clouds]".to_owned(), colour)?,
                    strength: strength.0,
                })
            }
            None => None,
        };
        let stars = match file.stars {
            Hideable::Hidden => None,
            Hideable::Shown(named) => Some(names.stops(&|| "stars".to_owned(), named)?),
        };
        let pins = file.pins.unwrap_or_default();
        if pins.detail.is_some() && pins.title.is_none() {
            return Err(StyleError::Value {
                at: "[pins.detail]".to_owned(),
                rule: "a detail draws under a title, so it needs [pins.title]",
            });
        }
        let titles = [("[pins.title]", pins.title), ("[pins.detail]", pins.detail)]
            .into_iter()
            .filter_map(|(at, file)| {
                Some(Title::new(&|| at.to_owned(), file?, &names, &faces).map(Arc::new))
            })
            .collect::<Result<_, _>>()?;
        let top = |field: &'static str| move || field.to_owned();
        Ok(Style {
            space: names.stops(&top("space"), file.space)?,
            globe: names.stops(&top("globe"), file.globe)?,
            north_cap: names.stops(&top("north_cap"), file.north_cap)?,
            south_cap: names.stops(&top("south_cap"), file.south_cap)?,
            stars,
            atmosphere,
            haze,
            clouds,
            day: names.day,
            night: names.night,
            layers,
            landmarks,
            faces,
            titles,
            light,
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
                Paint::Label(_) => Kind::Labels,
                Paint::Relief(_) => Kind::Relief,
                Paint::Volume(_) => Kind::Volumes,
                Paint::Model(_) => Kind::Models,
            };
            if gives != info.kind {
                let word = |k| match k {
                    Kind::Shapes => ("shapes", "fill"),
                    Kind::Lines => ("lines", "line"),
                    Kind::Labels => ("labels", "label"),
                    Kind::Volumes => ("volumes", "volume"),
                    Kind::Models => ("models", "model"),
                    Kind::Relief => ("relief", "relief"),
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

struct Names<'a> {
    keys: Vec<&'a String>,
    day: Vec<Rgb>,
    night: Vec<Rgb>,
}

impl Names<'_> {
    fn stops(&self, at: &dyn Fn() -> String, named: Named) -> Result<Stops<usize>, StyleError> {
        let out = named
            .0
            .0
            .into_iter()
            .map(|(z, name)| match self.keys.binary_search(&&name) {
                Ok(i) => Ok((z, i)),
                Err(_) => Err(StyleError::NoColour { at: at(), name }),
            })
            .collect::<Result<_, _>>()?;
        Ok(Stops(out))
    }

    fn tone(&self, at: &dyn Fn() -> String, named: Named) -> Result<Tone, StyleError> {
        let Stops(stops) = self.stops(at, named)?;
        Ok(Tone(Stops(
            stops
                .into_iter()
                .map(|(z, i)| (z, [self.day[i], self.night[i]]))
                .collect(),
        )))
    }

    fn outline(
        &self,
        at: &dyn Fn() -> String,
        file: Option<EdgeFile>,
    ) -> Result<Option<Outline>, StyleError> {
        let Some(e) = file else {
            return Ok(None);
        };
        if e.width.0.any(|w| w < 0.0) {
            return Err(StyleError::Value {
                at: at(),
                rule: "an outline width is never below 0",
            });
        }
        Ok(Some(Outline {
            width: e.width.0,
            colour: self.tone(at, e.colour)?,
        }))
    }
}

fn face(name: String, file: FaceFile) -> Result<FaceSpec, StyleError> {
    if !(1..=1000).contains(&file.weight) {
        return Err(StyleError::Value {
            at: format!("face {name}"),
            rule: "a weight is from 1 to 1000",
        });
    }
    let mut scripts = Vec::with_capacity(file.scripts.len());
    for (code, chain) in file.scripts {
        let Some(script) = Script::from_short_name(&code) else {
            return Err(StyleError::Script { face: name, code });
        };
        if chain.is_empty() {
            return Err(StyleError::Chain { face: name, code });
        }
        if let Some(bad) = chain.iter().find(|n| !file_name(n)) {
            return Err(StyleError::FontFile {
                face: name,
                name: bad.clone(),
            });
        }
        scripts.push((script.as_iso15924_tag().to_be_bytes(), chain));
    }
    Ok(FaceSpec {
        name,
        weight: file.weight,
        italic: file.italic,
        scripts,
    })
}

fn model_file(at: &dyn Fn() -> String, name: String) -> Result<String, StyleError> {
    match name
        .strip_suffix(".glb")
        .is_some_and(|stem| file_name(stem) && !stem.is_empty())
    {
        true => Ok(name),
        false => Err(StyleError::ModelFile { at: at(), name }),
    }
}

fn file_name(name: &str) -> bool {
    !(name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']))
}

fn face_index(
    at: &dyn Fn() -> String,
    faces: &[FaceSpec],
    name: String,
) -> Result<usize, StyleError> {
    faces
        .iter()
        .position(|f| f.name == name)
        .ok_or_else(|| StyleError::NoFace { at: at(), name })
}

fn hidden_under_landmark(
    at: &dyn Fn() -> String,
    value: Option<String>,
) -> Result<bool, StyleError> {
    match value.as_deref() {
        None => Ok(false),
        Some("hidden") => Ok(true),
        Some(_) => Err(StyleError::Value {
            at: at(),
            rule: "under_landmark is only \"hidden\"",
        }),
    }
}

fn never_below_zero(
    at: &dyn Fn() -> String,
    value: Num,
    rule: &'static str,
) -> Result<Stops<f32>, StyleError> {
    match value.0.any(|v| v < 0.0) {
        true => Err(StyleError::Value { at: at(), rule }),
        false => Ok(value.0),
    }
}

impl LabelStyle {
    fn new(
        at: &dyn Fn() -> String,
        file: LabelFile,
        names: &Names,
        faces: &[FaceSpec],
    ) -> Result<LabelStyle, StyleError> {
        let bad = |rule| StyleError::Value { at: at(), rule };
        if file.text.is_empty() {
            return Err(bad("text names at least one of \"name\" and \"code\""));
        }
        if file
            .text
            .iter()
            .enumerate()
            .any(|(i, p)| file.text[..i].contains(p))
        {
            return Err(bad("text names each part once"));
        }
        let icon = match file.icon {
            Some(icon) if !file_name(&icon.name) => {
                return Err(bad(
                    "an icon's name is a file name in icons/, with no slash",
                ));
            }
            Some(icon) if icon.until.is_some_and(|z| !(0.0..=24.0).contains(&z)) => {
                return Err(bad("an icon's until is a zoom from 0 to 24"));
            }
            Some(icon) => Some(IconLook {
                tint: icon.tint.map(|t| names.tone(at, t)).transpose()?,
                name: icon.name,
                until: icon.until,
            }),
            None => None,
        };
        let upper = match file.case.as_deref() {
            None => false,
            Some("upper") => true,
            Some(_) => return Err(bad("case is \"upper\" or absent")),
        };
        let tracking = file.tracking.map_or(Stops(vec![(0.0, 0.0)]), |t| t.0);
        if tracking.any(|t| !(0.0..=0.5).contains(&t)) {
            return Err(bad("tracking is from 0 to 0.5 em"));
        }
        let wrap = file.wrap.map(|w| w.0);
        if wrap
            .as_ref()
            .is_some_and(|w| w.any(|w| !(2.0..=20.0).contains(&w)))
        {
            return Err(bad("wrap is from 2 to 20 em"));
        }
        Ok(LabelStyle {
            face: face_index(at, faces, file.font)?,
            size: never_below_zero(at, file.size, "a size is never below 0")?,
            colour: names.tone(at, file.colour)?,
            outline: names.outline(at, file.outline)?,
            text: file.text,
            priority: file.priority.0,
            padding: never_below_zero(at, file.padding, "padding is never below 0")?,
            repeat: never_below_zero(at, file.repeat, "repeat is never below 0")?,
            icon,
            upper,
            under_landmark: hidden_under_landmark(at, file.under_landmark)?,
            tracking,
            wrap,
        })
    }

    // Tracking and wrap at a zoom, in thousandths of an em.
    pub(crate) fn spacing(&self, zoom: f32) -> Spacing {
        let thousandths = |em: f32| (em * 1000.0).round() as u16;
        Spacing {
            tracking: thousandths(self.tracking.at(zoom)),
            wrap: self.wrap.as_ref().map(|w| thousandths(w.at(zoom))),
        }
    }
}

impl LandmarkLook {
    fn new(i: usize, file: LandmarkFile, names: &Names) -> Result<LandmarkLook, StyleError> {
        let at = || format!("landmark {} ({})", i + 1, file.file);
        let bad = |rule| StyleError::Value { at: at(), rule };
        let [lon, lat] = file.at;
        if !(-180.0..=180.0).contains(&lon) {
            return Err(bad("a longitude is from -180 to 180"));
        }
        if !(-MAX_LAT..=MAX_LAT).contains(&lat) {
            return Err(bad("a latitude is within the map's ±85.05 degrees"));
        }
        if !file.turn.is_finite() {
            return Err(bad("a turn is a finite number of degrees"));
        }
        let size = file.size.unwrap_or(1.0);
        if !(1.0 / 64.0..=255.0 / 64.0).contains(&size) {
            return Err(bad("a size is from 1/64 to 255/64"));
        }
        if !(0.0..=24.0).contains(&file.from) {
            return Err(bad("from is a zoom from 0 to 24"));
        }
        Ok(LandmarkLook {
            turn: (file.turn / 360.0 * 65_536.0).round().rem_euclid(65_536.0) as u16,
            size: (size * 64.0).round() as u16,
            from: file.from,
            at: file.at,
            world: [world_x(lon), world_y(lat)],
            tint: names.stops(&at, file.tint)?,
            floodlight: file.floodlight.map(|n| names.stops(&at, n)).transpose()?,
            file: model_file(&at, file.file.clone())?,
        })
    }
}

impl LightLook {
    fn new(file: LightFile, names: &Names) -> Result<LightLook, StyleError> {
        let range =
            |name: &str, value: Num, ok: &dyn Fn(f32) -> bool, rule: &'static str| match value
                .0
                .any(|v| !ok(v))
            {
                true => Err(StyleError::Value {
                    at: format!("[light] {name}"),
                    rule,
                }),
                false => Ok(value.0),
            };
        Ok(LightLook {
            azimuth: range(
                "azimuth",
                file.azimuth,
                &|v| (0.0..360.0).contains(&v),
                "an azimuth is from 0 to below 360 degrees",
            )?,
            elevation: range(
                "elevation",
                file.elevation,
                &|v| (10.0..=90.0).contains(&v),
                "an elevation is from 10 to 90 degrees",
            )?,
            shadow: range(
                "shadow",
                file.shadow,
                &|v| (0.0..=1.0).contains(&v),
                "a shadow is from 0 to 1",
            )?,
            landmark_shadow: range(
                "landmark_shadow",
                file.landmark_shadow,
                &|v| (0.0..=1.0).contains(&v),
                "a landmark shadow is from 0 to 1",
            )?,
            occlusion: range(
                "occlusion",
                file.occlusion,
                &|v| (0.0..=1.0).contains(&v),
                "an occlusion is from 0 to 1",
            )?,
            sun: names.stops(&|| "[light] sun".to_owned(), file.sun)?,
            sky: names.stops(&|| "[light] sky".to_owned(), file.sky)?,
        })
    }
}

impl Title {
    fn new(
        at: &dyn Fn() -> String,
        file: TitleFile,
        names: &Names,
        faces: &[FaceSpec],
    ) -> Result<Title, StyleError> {
        Ok(Title {
            face: face_index(at, faces, file.font)?,
            size: never_below_zero(at, file.size, "a size is never below 0")?,
            colour: names.tone(at, file.colour)?,
            quiet: file.quiet.map(|q| names.tone(at, q)).transpose()?,
            outline: names.outline(at, file.outline)?,
            padding: never_below_zero(at, file.padding, "padding is never below 0")?,
        })
    }

    pub(crate) fn tone(&self, quiet: bool) -> &Tone {
        self.quiet
            .as_ref()
            .filter(|_| quiet)
            .unwrap_or(&self.colour)
    }
}

impl Tone {
    // A label's colours do not blend: the day value from light 0.5 up, the night value below it.
    pub(crate) fn at(&self, zoom: f32, light: f32) -> Rgb {
        self.0.eval(
            zoom,
            |[d, n]: &[Rgb; 2]| if light >= 0.5 { *d } else { *n },
            |a, b, t| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t),
        )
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
            under_landmark: hidden_under_landmark(at, file.under_landmark)?,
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

impl TryFrom<toml::Value> for LabelFile {
    type Error = String;
    fn try_from(value: toml::Value) -> Result<LabelFile, String> {
        match value {
            toml::Value::Table(_) => value.try_into().map_err(|e: toml::de::Error| e.to_string()),
            other => Err(format!("{other} is neither a label table nor \"hidden\"")),
        }
    }
}

impl TryFrom<toml::Value> for VolumeFile {
    type Error = String;
    fn try_from(value: toml::Value) -> Result<VolumeFile, String> {
        match value {
            toml::Value::Table(_) => value.try_into().map_err(|e: toml::de::Error| e.to_string()),
            other => Err(format!("{other} is neither a volume table nor \"hidden\"")),
        }
    }
}

impl TryFrom<toml::Value> for ModelFile {
    type Error = String;
    fn try_from(value: toml::Value) -> Result<ModelFile, String> {
        match value {
            toml::Value::Table(_) => value.try_into().map_err(|e: toml::de::Error| e.to_string()),
            other => Err(format!("{other} is neither a model table nor \"hidden\"")),
        }
    }
}

impl TryFrom<toml::Table> for FaceFile {
    type Error = String;
    fn try_from(table: toml::Table) -> Result<FaceFile, String> {
        let (mut weight, mut italic, mut scripts) = (None, None, Vec::new());
        for (key, value) in table {
            match (key.as_str(), value) {
                ("weight", toml::Value::Integer(w)) => {
                    weight =
                        Some(u16::try_from(w).map_err(|_| format!("weight {w} is not a weight"))?);
                }
                ("weight", other) => return Err(format!("weight {other} is not a whole number")),
                ("italic", toml::Value::Boolean(b)) => italic = Some(b),
                ("italic", other) => {
                    return Err(format!("italic {other} is neither true nor false"));
                }
                (_, toml::Value::Array(list)) => {
                    let chain = list
                        .into_iter()
                        .map(|v| match v {
                            toml::Value::String(s) => Ok(s),
                            other => Err(format!("{key}: {other} is not a font file name")),
                        })
                        .collect::<Result<_, _>>()?;
                    scripts.push((key, chain));
                }
                (_, other) => return Err(format!("{key}: {other} is not a list of font files")),
            }
        }
        Ok(FaceFile {
            weight: weight.ok_or("a face needs a weight")?,
            italic: italic.ok_or("a face needs italic, true or false")?,
            scripts,
        })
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
stars = "ink"
globe = "sea"
north_cap = "sea"
south_cap = "land"

[light]
azimuth = 315.0
elevation = 50.0
shadow = 0.35
landmark_shadow = 0.25
occlusion = 0.6
sun = "sunlight"
sky = "skylight"

[atmosphere]
colour = "sea"
width = 0.025

[haze]
colour = "skylight"
strength = [[11, 0.0], [16, 0.5]]

[colours.day]
ink = "#000000"
sea = "#2040a0"
land = "#20a040"
road = "#ffffff"
border = "#808080"
sunlight = "#fff7ec"
skylight = "#e9f0fb"

[colours.night]
ink = "#000000"
sea = "#102050"
land = "#105020"
road = "#808080"
border = "#404040"
sunlight = "#dfe6f4"
skylight = "#c6d2ea"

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
            spacing_px: None,
            cells: None,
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
            (
                "[haze]\ncolour = \"skylight\"\nstrength = [[11, 0.0], [16, 0.5]]\n",
                "",
                &["[haze]"],
            ),
            (
                "[[11, 0.0], [16, 0.5]]",
                "[[11, 0.0], [16, 1.5]]",
                &["[haze]", "strength"],
            ),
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
