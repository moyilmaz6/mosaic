use kiln_core::{Pos, project_pos};
use kiln_geom::holds_point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Point,
    Line,
    Polygon,
}

impl Shape {
    fn code(self) -> i32 {
        match self {
            Shape::Point => 1,
            Shape::Line => 3,
            Shape::Polygon => 5,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Shape::Point => "Point",
            Shape::Line => "PolyLine",
            Shape::Polygon => "Polygon",
        }
    }
}

// The records of a Shapefile of one shape type and the named fields of its dBase table, read from memory.
pub(crate) struct Shapefile<'a> {
    shp: &'a [u8],
    dbf: &'a [u8],
    shape: Shape,
    len: usize,
    header: usize,
    record: usize,
    fields: Vec<Field>,
}

struct Field {
    name: String,
    offset: usize,
    width: usize,
    numeric: bool,
}

// One record: its number (1 to len), its fields' values in the order asked, and its shape.
pub(crate) struct Record<'a> {
    pub number: u32,
    values: Vec<Value<'a>>,
    // A Point record's (lon, lat), or a PolyLine or Polygon record's part starts and point bytes.
    point: (f64, f64),
    parts: &'a [u8],
    points: &'a [u8],
    // A Polygon record's rings polygon by polygon, each outer ring first, and where each polygon's run starts.
    rings: Vec<u32>,
    starts: Vec<u32>,
}

#[derive(Clone, Copy)]
enum Value<'a> {
    Blank,
    Text(&'a str),
    Number(f64),
}

const SHP_HEADER: usize = 100;
const POINT_LEN: usize = 20;
const POLYGON_HEAD: usize = 44;
const DBF_HEADER: usize = 32;
const DESCRIPTOR: usize = 32;

impl<'a> Shapefile<'a> {
    // `fields` match the table's names ignoring ASCII case; each must exist and be of type C or N.
    pub fn open(
        shp: &'a [u8],
        dbf: &'a [u8],
        shape: Shape,
        fields: &[&str],
    ) -> Result<Shapefile<'a>, String> {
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
        let ty = le(shp, 32);
        if ty != shape.code() {
            return Err(format!(
                ".shp: shape type {ty}, not {} ({})",
                shape.code(),
                shape.name()
            ));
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

        if dbf.len() < DBF_HEADER {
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
        if header < DBF_HEADER + 1 {
            return Err(format!(
                ".dbf: a {header} byte header, too short for a field"
            ));
        }
        let fits = count
            .checked_mul(record)
            .is_some_and(|rows| header <= dbf.len() && rows <= dbf.len() - header);
        if record == 0 || !fits {
            return Err(format!(
                ".dbf: {count} records of {record} bytes after a {header} byte header do not fit in {} bytes",
                dbf.len()
            ));
        }
        let mut offset = 1;
        let mut found: Vec<Option<Field>> = fields.iter().map(|_| None).collect();
        for d in dbf[DBF_HEADER..header].as_chunks::<DESCRIPTOR>().0 {
            if d[0] == 0x0D {
                break;
            }
            let name = &d[..11];
            let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(11)];
            let width = usize::from(d[16]);
            for (want, slot) in fields.iter().zip(&mut found) {
                if !name.eq_ignore_ascii_case(want.as_bytes()) {
                    continue;
                }
                let numeric = match d[11] {
                    b'C' => false,
                    b'N' => true,
                    other => {
                        return Err(format!(
                            ".dbf: field {want:?} is of type {:?}, not C or N",
                            char::from(other)
                        ));
                    }
                };
                if offset + width > record {
                    return Err(format!(
                        ".dbf: field {want:?} runs past its {record} byte record"
                    ));
                }
                *slot = Some(Field {
                    name: (*want).to_owned(),
                    offset,
                    width,
                    numeric,
                });
            }
            offset += width;
        }
        let fields = fields
            .iter()
            .zip(found)
            .map(|(want, f)| f.ok_or_else(|| format!(".dbf: no field {want:?}")))
            .collect::<Result<_, _>>()?;
        Ok(Shapefile {
            shp,
            dbf,
            shape,
            len,
            header,
            record,
            fields,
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
        let ty = le(c, 0);
        if ty != self.shape.code() {
            return Err(bad(format!(
                "shape type {ty}, not {} ({})",
                self.shape.code(),
                self.shape.name()
            )));
        }
        let mut record = Record {
            number: number as u32,
            values: Vec::with_capacity(self.fields.len()),
            point: (0.0, 0.0),
            parts: &[],
            points: &[],
            rings: Vec::new(),
            starts: Vec::new(),
        };
        match self.shape {
            Shape::Point => {
                if c.len() != POINT_LEN {
                    return Err(bad(format!("{} bytes, not a point's {POINT_LEN}", c.len())));
                }
                let (x, y) = (f64_at(c, 4), f64_at(c, 12));
                if !x.is_finite() || !y.is_finite() {
                    return Err(bad(format!("a point at ({x}, {y})")));
                }
                record.point = (x, y);
            }
            Shape::Line => parts(c, &mut record).map_err(bad)?,
            Shape::Polygon => polygon(c, &mut record).map_err(bad)?,
        }
        let row = &self.dbf[self.header + (number - 1) * self.record..][..self.record];
        if row[0] != b' ' {
            return Err(format!(".dbf record {number}: deleted"));
        }
        for field in &self.fields {
            let bad = |message: String| format!(".dbf record {number}: {}: {message}", field.name);
            let raw = std::str::from_utf8(&row[field.offset..field.offset + field.width])
                .map_err(|e| bad(e.to_string()))?
                .trim_matches([' ', '\0']);
            record.values.push(match (raw.is_empty(), field.numeric) {
                (true, _) => Value::Blank,
                (false, false) => Value::Text(raw),
                (false, true) => match raw.parse::<f64>() {
                    Ok(n) if n.is_finite() => Value::Number(n),
                    _ => return Err(bad(format!("{raw:?} is not a number"))),
                },
            });
        }
        Ok(record)
    }
}

// Checks a PolyLine record's parts into `record`: each at least 2 finite points.
fn parts<'a>(c: &'a [u8], record: &mut Record<'a>) -> Result<(), String> {
    spans(c, record)?;
    for k in 0..record.parts.len() / 4 {
        let mut line = record.ring(k);
        let n = line.len();
        if n < 2 {
            return Err(format!("part {k} has {n} points, under 2"));
        }
        if let Some((x, y)) = line.find(|(x, y)| !x.is_finite() || !y.is_finite()) {
            return Err(format!("part {k} has a point at ({x}, {y})"));
        }
    }
    Ok(())
}

// Checks a Polygon record's parts and rings into `record`: the first and each later clockwise ring start a polygon,
// any other is a hole of the smallest one holding its first vertex, else of the one before it.
fn polygon<'a>(c: &'a [u8], record: &mut Record<'a>) -> Result<(), String> {
    let parts = spans(c, record)?;
    let mut outers: Vec<(u32, f64)> = Vec::new();
    let mut holes: Vec<(u32, usize)> = Vec::new();
    for k in 0..parts {
        let ring = record.ring(k);
        let n = ring.len();
        if n < 4 {
            return Err(format!("ring {k} has {n} points, under 4"));
        }
        let mut ring = ring.peekable();
        let first = *ring.peek().expect("a part has a point");
        let (mut last, mut twice) = (first, 0.0);
        for (x, y) in ring {
            if !x.is_finite() || !y.is_finite() {
                return Err(format!("ring {k} has a point at ({x}, {y})"));
            }
            twice += (last.0 - first.0) * (y - first.1) - (x - first.0) * (last.1 - first.1);
            last = (x, y);
        }
        if last != first {
            return Err(format!("ring {k} is not closed"));
        }
        match k == 0 || twice < 0.0 {
            true => outers.push((k as u32, twice.abs())),
            false => holes.push((k as u32, outers.len() - 1)),
        }
    }
    if outers.len() > 1 && !holes.is_empty() {
        let mut xy: Vec<Pos> = Vec::new();
        let ends: Vec<usize> = outers
            .iter()
            .map(|&(k, _)| {
                xy.extend(record.ring(k as usize).map(|(x, y)| project_pos(x, y)));
                xy.len()
            })
            .collect();
        for (k, owner) in &mut holes {
            let (x, y) = record.ring(*k as usize).next().expect("a ring has points");
            let p = project_pos(x, y);
            let held = (0..outers.len()).filter(|&o| {
                let ring = &xy[if o == 0 { 0 } else { ends[o - 1] }..ends[o]];
                holds_point(ring, &[ring.len() as u32], p)
            });
            if let Some(o) = held.min_by(|&a, &b| outers[a].1.total_cmp(&outers[b].1)) {
                *owner = o;
            }
        }
    }
    for (o, &(k, _)) in outers.iter().enumerate() {
        record.starts.push(record.rings.len() as u32);
        record.rings.push(k);
        record
            .rings
            .extend(holes.iter().filter(|h| h.1 == o).map(|h| h.0));
    }
    Ok(())
}

// Checks the part starts and point count of a PolyLine or Polygon record into `record`; returns the part count.
fn spans<'a>(c: &'a [u8], record: &mut Record<'a>) -> Result<usize, String> {
    if c.len() < POLYGON_HEAD {
        return Err(format!("{} bytes, shorter than its header", c.len()));
    }
    let (parts, points) = (le(c, 36), le(c, 40));
    if parts <= 0 {
        return Err("no part".to_owned());
    }
    let (parts, points) = (parts as usize, points.max(0) as usize);
    let need = POLYGON_HEAD as u64 + 4 * parts as u64 + 16 * points as u64;
    if need != c.len() as u64 {
        return Err(format!(
            "{parts} parts and {points} points take {need} bytes, the record has {}",
            c.len()
        ));
    }
    record.parts = &c[POLYGON_HEAD..POLYGON_HEAD + 4 * parts];
    record.points = &c[POLYGON_HEAD + 4 * parts..];
    let mut end = points;
    for k in (0..parts).rev() {
        let start = le(record.parts, 4 * k);
        if start < 0 || start as usize >= end || (k == 0 && start != 0) {
            return Err(format!(
                "part {k} starts at {start}, not ascending from 0 within {points} points"
            ));
        }
        end = start as usize;
    }
    Ok(parts)
}

impl Record<'_> {
    // A field's text; None when blank.
    pub fn text(&self, field: usize) -> Option<&str> {
        match self.values[field] {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    // An N field's number; None when blank.
    pub fn number(&self, field: usize) -> Option<f64> {
        match self.values[field] {
            Value::Number(n) => Some(n),
            _ => None,
        }
    }

    // A Point record's (lon, lat).
    pub fn point(&self) -> (f64, f64) {
        self.point
    }

    // A Polygon record's polygons in file order: each a run of rings, the first its outer ring, each ring a
    // closed run of (lon, lat).
    pub fn polygons(
        &self,
    ) -> impl Iterator<Item = impl Iterator<Item = impl ExactSizeIterator<Item = (f64, f64)>>> + '_
    {
        (0..self.starts.len()).map(move |p| {
            let start = self.starts[p] as usize;
            let end = self
                .starts
                .get(p + 1)
                .map_or(self.rings.len(), |&s| s as usize);
            self.rings[start..end]
                .iter()
                .map(|&k| self.ring(k as usize))
        })
    }

    // A PolyLine record's parts in file order, each a run of (lon, lat).
    pub fn lines(&self) -> impl Iterator<Item = impl ExactSizeIterator<Item = (f64, f64)>> + '_ {
        (0..self.parts.len() / 4).map(|k| self.ring(k))
    }

    fn ring(&self, k: usize) -> impl ExactSizeIterator<Item = (f64, f64)> + '_ {
        let parts = self.parts.len() / 4;
        let start = le(self.parts, 4 * k) as usize;
        let end = if k + 1 < parts {
            le(self.parts, 4 * (k + 1)) as usize
        } else {
            self.points.len() / 16
        };
        self.points[16 * start..16 * end]
            .as_chunks::<16>()
            .0
            .iter()
            .map(|p| (f64_at(p, 0), f64_at(p, 8)))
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

fn f64_at(b: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(*b[at..].first_chunk().expect("8 bytes"))
}

#[cfg(test)]
mod tests {
    use super::{Shape, Shapefile};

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
        let file = Shapefile::open(shp, dbf, Shape::Polygon, &["NAME"])?;
        file.records()
            .map(|r| r.map(|r| r.text(0).unwrap_or_default().to_owned()))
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
