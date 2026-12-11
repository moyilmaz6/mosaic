use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("unknown dataset {0:?}")]
    Dataset(String),
    #[error("bad GERS id {0:?}")]
    GersId(String),
    #[error("bad bbox {0:?}, expected minlon,minlat,maxlon,maxlat")]
    Bbox(String),
    #[error("bad zoom range {0:?}, expected A..B")]
    Zooms(String),
}

// Overture's types but Connector, which is never ingested; Daylight's land cover; Natural Earth's polygons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DataType {
    Address,
    Bathymetry,
    Building,
    BuildingPart,
    Division,
    DivisionArea,
    DivisionBoundary,
    Infrastructure,
    Land,
    LandCover,
    LandUse,
    Place,
    Segment,
    Water,
    DaylightLandcover,
    NaturalEarth,
}

impl DataType {
    pub const ALL: [DataType; 16] = [
        DataType::Address,
        DataType::Bathymetry,
        DataType::Building,
        DataType::BuildingPart,
        DataType::Division,
        DataType::DivisionArea,
        DataType::DivisionBoundary,
        DataType::Infrastructure,
        DataType::Land,
        DataType::LandCover,
        DataType::LandUse,
        DataType::Place,
        DataType::Segment,
        DataType::Water,
        DataType::DaylightLandcover,
        DataType::NaturalEarth,
    ];

    // The Overture `type=` partition name; Daylight's and Natural Earth's own names otherwise.
    pub fn name(self) -> &'static str {
        match self {
            DataType::Address => "address",
            DataType::Bathymetry => "bathymetry",
            DataType::Building => "building",
            DataType::BuildingPart => "building_part",
            DataType::Division => "division",
            DataType::DivisionArea => "division_area",
            DataType::DivisionBoundary => "division_boundary",
            DataType::Infrastructure => "infrastructure",
            DataType::Land => "land",
            DataType::LandCover => "land_cover",
            DataType::LandUse => "land_use",
            DataType::Place => "place",
            DataType::Segment => "segment",
            DataType::Water => "water",
            DataType::DaylightLandcover => "daylight_landcover",
            DataType::NaturalEarth => "natural_earth",
        }
    }

    // The Overture `theme=` partition name; `daylight` and `natural_earth` for the other sources.
    pub fn theme(self) -> &'static str {
        match self {
            DataType::Address => "addresses",
            DataType::Building | DataType::BuildingPart => "buildings",
            DataType::Division | DataType::DivisionArea | DataType::DivisionBoundary => "divisions",
            DataType::Place => "places",
            DataType::Segment => "transportation",
            DataType::Bathymetry
            | DataType::Infrastructure
            | DataType::Land
            | DataType::LandCover
            | DataType::LandUse
            | DataType::Water => "base",
            DataType::DaylightLandcover => "daylight",
            DataType::NaturalEarth => "natural_earth",
        }
    }

    pub fn is_overture(self) -> bool {
        !matches!(self, DataType::DaylightLandcover | DataType::NaturalEarth)
    }

    pub fn data_source(self) -> DataSource {
        match self {
            DataType::DaylightLandcover => DataSource::Daylight,
            DataType::NaturalEarth => DataSource::NaturalEarth,
            _ => DataSource::Overture,
        }
    }
}

// A provider whose data a bake may use; the profile's `credits` key, in the archive's credit order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSource {
    Overture,
    TerrainTiles,
    NaturalEarth,
    Daylight,
    KoppenGeiger,
}

impl DataSource {
    pub fn name(self) -> &'static str {
        match self {
            DataSource::Overture => "overture",
            DataSource::TerrainTiles => "terrain_tiles",
            DataSource::NaturalEarth => "natural_earth",
            DataSource::Daylight => "daylight",
            DataSource::KoppenGeiger => "koppen_geiger",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GeomKind {
    Point,
    Line,
    Polygon,
}

impl GeomKind {
    pub fn name(self) -> &'static str {
        match self {
            GeomKind::Point => "point",
            GeomKind::Line => "line",
            GeomKind::Polygon => "polygon",
        }
    }
}

// What a dataset holds: the source rows, or one derived row per source feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    Native,
    // One anchor point per polygon feature, with its row and area.
    Label,
    // One centre line per matched stretch of a divided road, with one side's row and the stretch's length.
    Centre,
}

impl Role {
    // The id suffix; None for native rows.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Role::Native => None,
            Role::Label => Some("label"),
            Role::Centre => Some("centre"),
        }
    }
}

// Centre-line columns: the zoom a stretch draws its two sides from, and the mean gap between them.
pub const SPLIT_ZOOM: &str = "split_zoom";
pub const GAP_M: &str = "gap_m";

// Every dataset's per-feature Mercator scale, 1 / cos(lat), at its tiebreak position.
pub const MERCATOR_SCALE: &str = "mercator_scale";

// Every feature's Köppen–Geiger climate at its tiebreak position, one of `KOPPEN`.
pub const CLIMATE: &str = "climate";

// Every feature's regional ground height above sea level in whole metres: the `ALTITUDE_ZOOM` elevation pixel under its tiebreak position, not the ground under the exact point.
pub const ALTITUDE: &str = "altitude_m";

// The Köppen–Geiger symbols in the legend order of Beck et al. (2023): class k is `KOPPEN[k - 1]`.
pub const KOPPEN: [&str; 30] = [
    "Af", "Am", "Aw", "BWh", "BWk", "BSh", "BSk", "Csa", "Csb", "Csc", "Cwa", "Cwb", "Cwc", "Cfa",
    "Cfb", "Cfc", "Dsa", "Dsb", "Dsc", "Dsd", "Dwa", "Dwb", "Dwc", "Dwd", "Dfa", "Dfb", "Dfc",
    "Dfd", "ET", "EF",
];

// Written "segment.line" or "water.polygon.label"; `kind` is the source geometry, `geom()` what is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DatasetId {
    pub ty: DataType,
    pub kind: GeomKind,
    pub role: Role,
}

impl DatasetId {
    pub const fn new(ty: DataType, kind: GeomKind) -> DatasetId {
        DatasetId {
            ty,
            kind,
            role: Role::Native,
        }
    }

    // The label dataset derived from this polygon dataset; None for other kinds.
    pub fn label(self) -> Option<DatasetId> {
        (self.kind == GeomKind::Polygon).then_some(DatasetId {
            role: Role::Label,
            ..self.source()
        })
    }

    // The centre line dataset derived from this line dataset; None for other kinds.
    pub fn centre(self) -> Option<DatasetId> {
        (self.kind == GeomKind::Line).then_some(DatasetId {
            role: Role::Centre,
            ..self.source()
        })
    }

    // The native dataset whose rows this one is made from.
    pub fn source(self) -> DatasetId {
        DatasetId::new(self.ty, self.kind)
    }

    pub fn geom(self) -> GeomKind {
        match self.role {
            Role::Native | Role::Centre => self.kind,
            Role::Label => GeomKind::Point,
        }
    }

    // The name of the stored per-feature number: a polygon's area, a line stroke's or centre line's length.
    pub fn fact(self) -> Option<&'static str> {
        match self.kind {
            GeomKind::Polygon => Some("area_m2"),
            GeomKind::Line => Some("length_m"),
            GeomKind::Point => None,
        }
    }
}

impl fmt::Display for DatasetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.ty.name(), self.kind.name())?;
        match self.role.name() {
            Some(role) => write!(f, ".{role}"),
            None => Ok(()),
        }
    }
}

impl FromStr for DatasetId {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<DatasetId, ParseError> {
        let err = || ParseError::Dataset(s.to_owned());
        let mut names = s.split('.');
        let (ty, kind, role) = (names.next(), names.next(), names.next());
        if names.next().is_some() {
            return Err(err());
        }
        let ty = DataType::ALL
            .into_iter()
            .find(|t| Some(t.name()) == ty)
            .ok_or_else(err)?;
        let kind = [GeomKind::Point, GeomKind::Line, GeomKind::Polygon]
            .into_iter()
            .find(|k| Some(k.name()) == kind)
            .ok_or_else(err)?;
        let id = DatasetId::new(ty, kind);
        match role {
            None => Ok(id),
            Some(r) if Role::Label.name() == Some(r) => id.label().ok_or_else(err),
            Some(r) if Role::Centre.name() == Some(r) => id.centre().ok_or_else(err),
            Some(_) => Err(err()),
        }
    }
}

impl TryFrom<String> for DatasetId {
    type Error = ParseError;

    fn try_from(s: String) -> Result<DatasetId, ParseError> {
        s.parse()
    }
}

impl From<DatasetId> for String {
    fn from(id: DatasetId) -> String {
        id.to_string()
    }
}

const HEX: [u8; 256] = {
    let mut t = [0xFF; 256];
    let mut i = 0;
    while i < 10 {
        t[b'0' as usize + i] = i as u8;
        i += 1;
    }
    let mut i = 0;
    while i < 6 {
        t[b'a' as usize + i] = 10 + i as u8;
        t[b'A' as usize + i] = 10 + i as u8;
        i += 1;
    }
    t
};

// Overture UUID; FromStr ignores dashes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GersId(pub u128);

impl GersId {
    #[inline]
    pub fn parse(s: &[u8]) -> Option<GersId> {
        let packed = match s.len() {
            32 => s.as_array::<32>().copied(),
            36 if [8, 13, 18, 23].iter().all(|&i| s[i] == b'-') => {
                let mut d = [0; 32];
                d[..8].copy_from_slice(&s[..8]);
                d[8..12].copy_from_slice(&s[9..13]);
                d[12..16].copy_from_slice(&s[14..18]);
                d[16..20].copy_from_slice(&s[19..23]);
                d[20..].copy_from_slice(&s[24..]);
                Some(d)
            }
            _ => None,
        };
        if let Some(hex) = packed {
            let half = |h: &[u8]| {
                h.iter().fold((0u64, 0u8), |(v, bad), &b| {
                    let d = HEX[usize::from(b)];
                    (v << 4 | u64::from(d & 15), bad | d)
                })
            };
            let ((hi, a), (lo, b)) = (half(&hex[..16]), half(&hex[16..]));
            if (a | b) < 16 {
                return Some(GersId(u128::from(hi) << 64 | u128::from(lo)));
            }
        }
        let (mut v, mut digits) = (0u128, 0u32);
        for &b in s {
            let d = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                b'-' => continue,
                _ => return None,
            };
            digits += 1;
            if digits > 32 {
                return None;
            }
            v = v << 4 | u128::from(d);
        }
        (digits == 32).then_some(GersId(v))
    }
}

impl FromStr for GersId {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<GersId, ParseError> {
        GersId::parse(s.as_bytes()).ok_or_else(|| ParseError::GersId(s.to_owned()))
    }
}

impl fmt::Display for GersId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = self.0;
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
            v >> 96,
            (v >> 80) & 0xffff,
            (v >> 64) & 0xffff,
            (v >> 48) & 0xffff,
            v & 0xffff_ffff_ffff
        )
    }
}
