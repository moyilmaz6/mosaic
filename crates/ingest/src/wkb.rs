use kiln_core::{Bbox, GeomKind, Pos, project_pos};

// One decoded WKB geometry projected to the grid: rings and lines without consecutive repeats, points one each.
#[derive(Debug)]
pub(crate) struct Wkb {
    pub xy: Vec<Pos>,
    // The end of each ring or line in `xy`, and of each polygon in `rings`.
    pub rings: Vec<u32>,
    pub polygons: Vec<u32>,
    pub coords: u64,
    lon: [f64; 2],
    lat: [f64; 2],
    kind: Option<GeomKind>,
}

impl Default for Wkb {
    fn default() -> Wkb {
        Wkb {
            xy: Vec::new(),
            rings: Vec::new(),
            polygons: Vec::new(),
            coords: 0,
            lon: [f64::MAX, f64::MIN],
            lat: [f64::MAX, f64::MIN],
            kind: None,
        }
    }
}

impl Wkb {
    // None for anything but finite (Multi)Point, (Multi)LineString and (Multi)Polygon.
    pub fn decode(&mut self, mut wkb: &[u8]) -> Option<GeomKind> {
        self.clear();
        self.geometry(&mut wkb, None)?;
        if wkb.is_empty() { self.kind } else { None }
    }

    // Polygons, each of rings of finite (lon, lat), the first its outer ring; longitude is held to the world's edges.
    pub fn polygons<P, R>(&mut self, polygons: impl Iterator<Item = P>)
    where
        P: Iterator<Item = R>,
        R: Iterator<Item = (f64, f64)>,
    {
        self.clear();
        for rings in polygons {
            for ring in rings {
                let start = self.xy.len();
                for (lon, lat) in ring {
                    self.coords += 1;
                    self.point(start, lon.clamp(-180.0, 180.0), lat);
                }
                self.rings.push(self.xy.len() as u32);
            }
            self.polygons.push(self.rings.len() as u32);
        }
        self.kind = Some(GeomKind::Polygon);
    }

    // Lines of finite (lon, lat); longitude is held to the world's edges.
    pub fn lines<L>(&mut self, lines: impl Iterator<Item = L>)
    where
        L: Iterator<Item = (f64, f64)>,
    {
        self.clear();
        for line in lines {
            let start = self.xy.len();
            for (lon, lat) in line {
                self.coords += 1;
                self.point(start, lon.clamp(-180.0, 180.0), lat);
            }
            self.rings.push(self.xy.len() as u32);
        }
        self.kind = Some(GeomKind::Line);
    }

    fn clear(&mut self) {
        self.xy.clear();
        self.rings.clear();
        self.polygons.clear();
        self.coords = 0;
        self.lon = [f64::MAX, f64::MIN];
        self.lat = [f64::MAX, f64::MIN];
        self.kind = None;
    }

    #[inline]
    fn point(&mut self, ring: usize, x: f64, y: f64) {
        self.lon = [self.lon[0].min(x), self.lon[1].max(x)];
        self.lat = [self.lat[0].min(y), self.lat[1].max(y)];
        let p = project_pos(x, y);
        if self.xy.len() == ring || self.xy.last() != Some(&p) {
            self.xy.push(p);
        }
    }

    // The kind a WKB geometry claims in its header, read without decoding it.
    pub fn kind(wkb: &[u8]) -> Option<GeomKind> {
        let (&order, rest) = wkb.split_first()?;
        let code = *rest.first_chunk::<4>()?;
        let code = match order {
            0 => u32::from_be_bytes(code),
            1 => u32::from_le_bytes(code),
            _ => return None,
        };
        base_kind((code & 0x0fff_ffff) % 1000)
    }

    // Ring or line k.
    #[inline]
    pub fn part(&self, k: usize) -> &[Pos] {
        let start = if k == 0 { 0 } else { self.rings[k - 1] };
        &self.xy[start as usize..self.rings[k] as usize]
    }

    pub fn intersects(&self, bbox: &Bbox) -> bool {
        self.lon[0] <= bbox.max_lon
            && self.lon[1] >= bbox.min_lon
            && self.lat[0] <= bbox.max_lat
            && self.lat[1] >= bbox.min_lat
    }

    fn geometry(&mut self, input: &mut &[u8], expect: Option<u32>) -> Option<()> {
        let little = match take::<1>(input)? {
            [0] => false,
            [1] => true,
            _ => return None,
        };
        let mut code = read_u32(input, little)?;
        let mut dims = 2;
        if code & 0x2000_0000 != 0 {
            read_u32(input, little)?;
        }
        dims += usize::from(code & 0x8000_0000 != 0) + usize::from(code & 0x4000_0000 != 0);
        code &= 0x0fff_ffff;
        dims += match code / 1000 {
            1 | 2 => 1,
            3 => 2,
            _ => 0,
        };
        let base = code % 1000;
        if expect.is_some_and(|e| e != base) {
            return None;
        }
        let kind = base_kind(base)?;
        if self.kind.is_some_and(|k| k != kind) {
            return None;
        }
        self.kind = Some(kind);
        match base {
            1 => self.coords(input, little, dims, 1),
            2 => {
                let n = read_u32(input, little)? as usize;
                self.coords(input, little, dims, n)?;
                self.rings.push(self.xy.len() as u32);
                Some(())
            }
            3 => {
                let rings = read_u32(input, little)?;
                for _ in 0..rings {
                    let n = read_u32(input, little)? as usize;
                    self.coords(input, little, dims, n)?;
                    self.rings.push(self.xy.len() as u32);
                }
                self.polygons.push(self.rings.len() as u32);
                Some(())
            }
            _ => {
                let n = read_u32(input, little)?;
                (0..n).try_for_each(|_| self.geometry(input, Some(base - 3)))
            }
        }
    }

    fn coords(&mut self, input: &mut &[u8], little: bool, dims: usize, n: usize) -> Option<()> {
        let size = n.checked_mul(dims * 8)?;
        let block = input.split_off(..size)?;
        self.coords += n as u64;
        match dims {
            2 => self.points::<16>(block, little),
            3 => self.points::<24>(block, little),
            4 => self.points::<32>(block, little),
            5 => self.points::<40>(block, little),
            _ => self.points::<48>(block, little),
        }
    }

    fn points<const STRIDE: usize>(&mut self, block: &[u8], little: bool) -> Option<()> {
        let ring = self.xy.len();
        let (points, _) = block.as_chunks::<STRIDE>();
        for point in points {
            let f = |at: usize| {
                let b = *point[at..].first_chunk::<8>()?;
                Some(if little {
                    f64::from_le_bytes(b)
                } else {
                    f64::from_be_bytes(b)
                })
            };
            let (x, y) = (f(0)?, f(8)?);
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            self.point(ring, x, y);
        }
        Some(())
    }
}

fn base_kind(base: u32) -> Option<GeomKind> {
    match base {
        1 | 4 => Some(GeomKind::Point),
        2 | 5 => Some(GeomKind::Line),
        3 | 6 => Some(GeomKind::Polygon),
        _ => None,
    }
}

fn take<const N: usize>(input: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = input.split_first_chunk::<N>()?;
    *input = rest;
    Some(*head)
}

fn read_u32(input: &mut &[u8], little: bool) -> Option<u32> {
    let b = take::<4>(input)?;
    Some(if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    })
}
