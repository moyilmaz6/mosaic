use std::str::FromStr;

use crate::dataset::ParseError;

// Lon/lat degrees; FromStr form "minlon,minlat,maxlon,maxlat".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bbox {
    pub min_lon: f64,
    pub min_lat: f64,
    pub max_lon: f64,
    pub max_lat: f64,
}

impl FromStr for Bbox {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Bbox, ParseError> {
        let err = || ParseError::Bbox(s.to_owned());
        let v: Vec<f64> = s
            .split(',')
            .map(|p| p.trim().parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| err())?;
        let [min_lon, min_lat, max_lon, max_lat] = v[..] else {
            return Err(err());
        };
        let ok = (-180.0..=180.0).contains(&min_lon)
            && (-180.0..=180.0).contains(&max_lon)
            && (-90.0..=90.0).contains(&min_lat)
            && (-90.0..=90.0).contains(&max_lat)
            && min_lat < max_lat
            && min_lon < max_lon;
        if !ok {
            return Err(err());
        }
        Ok(Bbox {
            min_lon,
            min_lat,
            max_lon,
            max_lat,
        })
    }
}

// Inclusive zoom range; FromStr form "A..B".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ZoomRange {
    pub min: u8,
    pub max: u8,
}

impl ZoomRange {
    pub fn contains(self, z: u8) -> bool {
        self.min <= z && z <= self.max
    }
}

impl FromStr for ZoomRange {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<ZoomRange, ParseError> {
        let err = || ParseError::Zooms(s.to_owned());
        let (a, b) = s.split_once("..").ok_or_else(err)?;
        let min: u8 = a.trim().parse().map_err(|_| err())?;
        let max: u8 = b.trim().parse().map_err(|_| err())?;
        if min > max || max > 30 {
            return Err(err());
        }
        Ok(ZoomRange { min, max })
    }
}
