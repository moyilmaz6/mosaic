// The polygons of a Shapefile of shape type 5 and one text field of its dBase table, read from memory.
pub(crate) struct Shapefile<'a> {
    shp: &'a [u8],
    dbf: &'a [u8],
    len: usize,
    header: usize,
    record: usize,
    field: (usize, usize),
}

// One record: its number from 1, its trimmed field value, and its closed (lon, lat) rings, the outer one first.
pub(crate) struct Record<'a> {
    pub number: u32,
    pub value: &'a str,
    parts: &'a [u8],
    points: &'a [u8],
}

const SHP_HEADER: usize = 100;
const POLYGON: i32 = 5;
const POLYGON_HEAD: usize = 44;

impl<'a> Shapefile<'a> {
    pub fn open(shp: &'a [u8], dbf: &'a [u8], field: &str) -> Result<Shapefile<'a>, String> {
        if shp.len() < SHP_HEADER {
            return Err(format!(
                ".shp: {} bytes, shorter than its header",
                shp.len()
            ));
        }
        let code = be(shp, 0);
        if code != 9994 {
            return Err(format!(".shp: file code {code}, not 9994"));
        }
        let version = le(shp, 28);
        if version != 1000 {
            return Err(format!(".shp: version {version}, not 1000"));
        }
        let shape = le(shp, 32);
        if shape != POLYGON {
            return Err(format!(".shp: shape type {shape}, not {POLYGON} (Polygon)"));
        }
        let length = i64::from(be(shp, 24)) * 2;
        if length != shp.len() as i64 {
            return Err(format!(
                ".shp: the header says {length} bytes, the file has {}",
                shp.len()
            ));
        }
        let mut len = 0;
        let mut at = SHP_HEADER;
        while at < shp.len() {
            len += 1;
            at = content(shp, at, len)?.end;
        }

        if dbf.len() < 32 {
            return Err(format!(
                ".dbf: {} bytes, shorter than its header",
                dbf.len()
            ));
        }
        if dbf[0] != 3 {
            return Err(format!(".dbf: version byte {}, not 3 (dBase III)", dbf[0]));
        }
        let count = u32::from_le_bytes(dbf[4..8].try_into().expect("4 bytes")) as usize;
        if count != len {
            return Err(format!(".dbf: {count} records, the .shp has {len}"));
        }
        let header = usize::from(u16::from_le_bytes([dbf[8], dbf[9]]));
        let record = usize::from(u16::from_le_bytes([dbf[10], dbf[11]]));
        if header < 33 {
            return Err(format!(
                ".dbf: a {header} byte header, too short for a field"
            ));
        }
        if header > dbf.len() || record == 0 || dbf.len() - header < count * record {
            return Err(format!(
                ".dbf: {count} records of {record} bytes after a {header} byte header do not fit in {} bytes",
                dbf.len()
            ));
        }
        let mut offset = 1;
        let mut found = None;
        for d in dbf[32..header].as_chunks::<32>().0 {
            if d[0] == 0x0D {
                break;
            }
            let name = &d[..11];
            let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(11)];
            let width = usize::from(d[16]);
            if name == field.as_bytes() && d[11] == b'C' {
                found = Some((offset, width));
            }
            offset += width;
        }
        let field = found.ok_or_else(|| format!(".dbf: no text (C) field {field:?}"))?;
        if field.0 + field.1 > record {
            return Err(format!(".dbf: field runs past its {record} byte record"));
        }
        Ok(Shapefile {
            shp,
            dbf,
            len,
            header,
            record,
            field,
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn records(&self) -> impl Iterator<Item = Result<Record<'a>, String>> + '_ {
        let mut at = SHP_HEADER;
        let mut number = 0;
        std::iter::from_fn(move || {
            if at >= self.shp.len() {
                return None;
            }
            number += 1;
            let next = content(self.shp, at, number).and_then(|c| {
                at = c.end;
                self.record(&self.shp[c], number)
            });
            if next.is_err() {
                at = self.shp.len();
            }
            Some(next)
        })
    }

    fn record(&self, c: &'a [u8], number: usize) -> Result<Record<'a>, String> {
        let bad = |message: String| format!(".shp record {number}: {message}");
        let shape = le(c, 0);
        if shape != POLYGON {
            return Err(bad(format!("shape type {shape}, not {POLYGON} (Polygon)")));
        }
        if c.len() < POLYGON_HEAD {
            return Err(bad(format!("{} bytes, shorter than a polygon", c.len())));
        }
        let (parts, points) = (le(c, 36), le(c, 40));
        if parts <= 0 {
            return Err(bad("no part".to_owned()));
        }
        let (parts, points) = (parts as usize, points.max(0) as usize);
        let need = POLYGON_HEAD + 4 * parts + 16 * points;
        if need != c.len() {
            return Err(bad(format!(
                "{parts} parts and {points} points take {need} bytes, the record has {}",
                c.len()
            )));
        }
        let record = Record {
            number: number as u32,
            value: "",
            parts: &c[POLYGON_HEAD..POLYGON_HEAD + 4 * parts],
            points: &c[POLYGON_HEAD + 4 * parts..],
        };
        let mut end = points;
        for k in (0..parts).rev() {
            let start = le(record.parts, 4 * k);
            if start < 0 || start as usize >= end || (k == 0 && start != 0) {
                return Err(bad(format!(
                    "part {k} starts at {start}, not ascending from 0 within {points} points"
                )));
            }
            end = start as usize;
        }
        for (k, ring) in record.rings().enumerate() {
            let n = ring.len();
            let mut ring = ring.peekable();
            let first = *ring.peek().expect("a part has a point");
            if n < 4 {
                return Err(bad(format!("ring {k} has {n} points, under 4")));
            }
            let (mut last, mut twice) = (first, 0.0);
            for (x, y) in ring {
                if !x.is_finite() || !y.is_finite() {
                    return Err(bad(format!("ring {k} has a point at ({x}, {y})")));
                }
                twice += (last.0 - first.0) * (y - first.1) - (x - first.0) * (last.1 - first.1);
                last = (x, y);
            }
            if last != first {
                return Err(bad(format!("ring {k} is not closed")));
            }
            if k > 0 && twice < 0.0 {
                return Err(bad(format!("ring {k} is clockwise, a second outer ring")));
            }
        }
        let row = &self.dbf[self.header + (number - 1) * self.record..][..self.record];
        if row[0] != b' ' {
            return Err(format!(".dbf record {number}: deleted"));
        }
        let (offset, width) = self.field;
        let value = std::str::from_utf8(&row[offset..offset + width])
            .map_err(|e| format!(".dbf record {number}: {e}"))?;
        Ok(Record {
            value: value.trim_matches([' ', '\0']),
            ..record
        })
    }
}

impl Record<'_> {
    pub fn rings(&self) -> impl Iterator<Item = impl ExactSizeIterator<Item = (f64, f64)>> + '_ {
        let parts = self.parts.len() / 4;
        let points = self.points.len() / 16;
        (0..parts).map(move |k| {
            let start = le(self.parts, 4 * k) as usize;
            let end = if k + 1 < parts {
                le(self.parts, 4 * (k + 1)) as usize
            } else {
                points
            };
            self.points[16 * start..16 * end]
                .as_chunks::<16>()
                .0
                .iter()
                .map(|p| {
                    let f = |i: usize| f64::from_le_bytes(*p[i..].first_chunk().expect("8 bytes"));
                    (f(0), f(8))
                })
        })
    }
}

fn content(shp: &[u8], at: usize, number: usize) -> Result<std::ops::Range<usize>, String> {
    let bad = |message: String| format!(".shp record {number}: {message}");
    if shp.len() - at < 8 {
        return Err(bad("its header runs past the file's end".to_owned()));
    }
    let n = be(shp, at);
    if usize::try_from(n) != Ok(number) {
        return Err(bad(format!("numbered {n}, out of sequence")));
    }
    let length = be(shp, at + 4);
    let start = at + 8;
    let end = start as i64 + 2 * i64::from(length);
    if length < 2 || end > shp.len() as i64 {
        return Err(bad(format!(
            "{length} words of content run past the file's end"
        )));
    }
    Ok(start..end as usize)
}

fn be(b: &[u8], at: usize) -> i32 {
    i32::from_be_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn le(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

#[cfg(test)]
mod tests {
    use super::Shapefile;

    fn files() -> (Vec<u8>, Vec<u8>) {
        let ring = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)];
        let mut content = Vec::new();
        content.extend_from_slice(&5i32.to_le_bytes());
        content.extend_from_slice(&[0; 32]);
        content.extend_from_slice(&1i32.to_le_bytes());
        content.extend_from_slice(&(ring.len() as i32).to_le_bytes());
        content.extend_from_slice(&0i32.to_le_bytes());
        for (x, y) in ring {
            content.extend_from_slice(&f64::to_le_bytes(x));
            content.extend_from_slice(&f64::to_le_bytes(y));
        }
        let mut shp = vec![0; 100];
        shp[..4].copy_from_slice(&9994i32.to_be_bytes());
        shp[28..32].copy_from_slice(&1000i32.to_le_bytes());
        shp[32..36].copy_from_slice(&5i32.to_le_bytes());
        shp.extend_from_slice(&1i32.to_be_bytes());
        shp.extend_from_slice(&(content.len() as i32 / 2).to_be_bytes());
        shp.extend_from_slice(&content);
        let words = shp.len() as i32 / 2;
        shp[24..28].copy_from_slice(&words.to_be_bytes());

        let mut dbf = vec![0; 32];
        dbf[0] = 3;
        dbf[4..8].copy_from_slice(&1u32.to_le_bytes());
        dbf[8..10].copy_from_slice(&65u16.to_le_bytes());
        dbf[10..12].copy_from_slice(&5u16.to_le_bytes());
        let mut field = [0; 32];
        field[..4].copy_from_slice(b"NAME");
        field[11] = b'C';
        field[16] = 4;
        dbf.extend_from_slice(&field);
        dbf.push(0x0D);
        dbf.extend_from_slice(b" Rome");
        (shp, dbf)
    }

    fn read(shp: &[u8], dbf: &[u8]) -> Result<Vec<String>, String> {
        let file = Shapefile::open(shp, dbf, "NAME")?;
        file.records()
            .map(|r| r.map(|r| r.value.to_owned()))
            .collect()
    }

    // The Shapefile reader reads bytes from outside: a broken file is an error, never a panic.
    #[test]
    fn broken_files_are_errors() {
        let (shp, dbf) = files();
        assert_eq!(read(&shp, &dbf), Ok(vec!["Rome".to_owned()]));

        let mut no_header = dbf.clone();
        no_header[8..10].copy_from_slice(&0u16.to_le_bytes());
        assert!(read(&shp, &no_header).is_err());

        let mut part_past = shp.clone();
        part_past[152..156].copy_from_slice(&99i32.to_le_bytes());
        assert!(read(&part_past, &dbf).is_err());

        let mut too_many = shp.clone();
        too_many[148..152].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(read(&too_many, &dbf).is_err());

        let mut past_end = shp.clone();
        past_end[104..108].copy_from_slice(&1000i32.to_be_bytes());
        assert!(read(&past_end, &dbf).is_err());
    }
}
