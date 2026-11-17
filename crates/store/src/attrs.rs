use std::path::{Path, PathBuf};

use kiln_settings::AttrKind;

use crate::columns::{BitCol, ColId, Column, Sink, bit};
use crate::rows::{StrList, StrMap, Value, str_at};
use crate::{AttrValue, Result};

#[derive(Clone, Copy)]
enum Storage {
    Bool,
    Int,
    Float,
    Str,
    List,
    Map,
}

fn storage(kind: AttrKind) -> Storage {
    match kind {
        AttrKind::Bool => Storage::Bool,
        AttrKind::Int | AttrKind::RulesInt => Storage::Int,
        AttrKind::Float => Storage::Float,
        AttrKind::String | AttrKind::RulesString => Storage::Str,
        AttrKind::StringList | AttrKind::Flags => Storage::List,
        AttrKind::StringMap => Storage::Map,
    }
}

fn col_path(dir: &Path, field: &str, ext: &str) -> PathBuf {
    dir.join(format!("{field}.{ext}"))
}

struct StrCol {
    off: ColId,
    bytes: ColId,
    pos: u64,
}

impl StrCol {
    fn open(sink: &mut Sink, dir: &Path, field: &str) -> Result<StrCol> {
        let off = sink.open(col_path(dir, field, "str.off.u64"))?;
        let bytes = sink.open(col_path(dir, field, "str.bytes"))?;
        sink.put(off, 0u64);
        Ok(StrCol { off, bytes, pos: 0 })
    }

    fn push(&mut self, sink: &mut Sink, s: &str) {
        sink.put_bytes(self.bytes, s.as_bytes());
        self.pos += s.len() as u64;
        sink.put(self.off, self.pos);
    }
}

struct ListCol {
    list_off: ColId,
    strs: StrCol,
    count: u64,
}

impl ListCol {
    fn open(sink: &mut Sink, dir: &Path, field: &str) -> Result<ListCol> {
        let list_off = sink.open(col_path(dir, field, "list.off.u64"))?;
        sink.put(list_off, 0u64);
        Ok(ListCol {
            list_off,
            strs: StrCol::open(sink, dir, field)?,
            count: 0,
        })
    }

    fn close_row(&mut self, sink: &mut Sink) {
        sink.put(self.list_off, self.count);
    }
}

enum AttrCol {
    Bool { valid: BitCol, val: BitCol },
    Int { valid: BitCol, val: ColId },
    Float { valid: BitCol, val: ColId },
    Str { valid: BitCol, strs: StrCol },
    List { valid: BitCol, list: ListCol },
    Map { valid: BitCol, list: ListCol },
}

// Writes one row of every attribute column of a table.
pub(crate) struct AttrWriter {
    fields: Vec<(String, AttrCol)>,
}

impl AttrWriter {
    pub(crate) fn open(
        sink: &mut Sink,
        dir: &Path,
        fields: &[(String, AttrKind)],
    ) -> Result<AttrWriter> {
        let mut out = Vec::with_capacity(fields.len());
        for (field, kind) in fields {
            let valid = BitCol::open(sink, col_path(dir, field, "valid.bits"))?;
            let col = match storage(*kind) {
                Storage::Bool => AttrCol::Bool {
                    valid,
                    val: BitCol::open(sink, col_path(dir, field, "bool.bits"))?,
                },
                Storage::Int => AttrCol::Int {
                    valid,
                    val: sink.open(col_path(dir, field, "i64"))?,
                },
                Storage::Float => AttrCol::Float {
                    valid,
                    val: sink.open(col_path(dir, field, "f64"))?,
                },
                Storage::Str => AttrCol::Str {
                    valid,
                    strs: StrCol::open(sink, dir, field)?,
                },
                Storage::List => AttrCol::List {
                    valid,
                    list: ListCol::open(sink, dir, field)?,
                },
                Storage::Map => AttrCol::Map {
                    valid,
                    list: ListCol::open(sink, dir, field)?,
                },
            };
            out.push((field.clone(), col));
        }
        Ok(AttrWriter { fields: out })
    }

    pub(crate) fn push(&mut self, sink: &mut Sink, values: &[Option<AttrValue>]) {
        assert_eq!(values.len(), self.fields.len(), "attribute count mismatch");
        for ((field, col), value) in self.fields.iter_mut().zip(values) {
            let mismatch = || -> ! { panic!("attribute {field}: value does not match its kind") };
            match col {
                AttrCol::Bool { valid, val } => {
                    valid.push(sink, value.is_some());
                    val.push(
                        sink,
                        match value {
                            None => false,
                            Some(AttrValue::Bool(b)) => *b,
                            Some(_) => mismatch(),
                        },
                    );
                }
                AttrCol::Int { valid, val } => {
                    valid.push(sink, value.is_some());
                    sink.put(
                        *val,
                        match value {
                            None => 0i64,
                            Some(AttrValue::Int(v)) => *v,
                            Some(_) => mismatch(),
                        },
                    );
                }
                AttrCol::Float { valid, val } => {
                    valid.push(sink, value.is_some());
                    sink.put(
                        *val,
                        match value {
                            None => 0f64,
                            Some(AttrValue::Float(v)) => *v,
                            Some(_) => mismatch(),
                        },
                    );
                }
                AttrCol::Str { valid, strs } => {
                    valid.push(sink, value.is_some());
                    strs.push(
                        sink,
                        match value {
                            None => "",
                            Some(AttrValue::Str(s)) => s,
                            Some(_) => mismatch(),
                        },
                    );
                }
                AttrCol::List { valid, list } => {
                    valid.push(sink, value.is_some());
                    match value {
                        None => {}
                        Some(AttrValue::StrList(items)) => {
                            for s in items {
                                list.strs.push(sink, s);
                            }
                            list.count += items.len() as u64;
                        }
                        Some(_) => mismatch(),
                    }
                    list.close_row(sink);
                }
                AttrCol::Map { valid, list } => {
                    valid.push(sink, value.is_some());
                    match value {
                        None => {}
                        Some(AttrValue::StrMap(entries)) => {
                            for (k, v) in entries {
                                list.strs.push(sink, k);
                                list.strs.push(sink, v);
                            }
                            list.count += 2 * entries.len() as u64;
                        }
                        Some(_) => mismatch(),
                    }
                    list.close_row(sink);
                }
            }
        }
    }

    pub(crate) fn flush(&mut self, sink: &mut Sink) {
        for (_, col) in &mut self.fields {
            match col {
                AttrCol::Bool { valid, val } => {
                    valid.flush(sink);
                    val.flush(sink);
                }
                AttrCol::Int { valid, .. }
                | AttrCol::Float { valid, .. }
                | AttrCol::Str { valid, .. }
                | AttrCol::List { valid, .. }
                | AttrCol::Map { valid, .. } => valid.flush(sink),
            }
        }
    }
}

struct ListData {
    list_off: Column<u64>,
    off: Column<u64>,
    bytes: Column<u8>,
}

impl ListData {
    fn open(dir: &Path, field: &str) -> Result<ListData> {
        Ok(ListData {
            list_off: Column::open(&col_path(dir, field, "list.off.u64"))?,
            off: Column::open(&col_path(dir, field, "str.off.u64"))?,
            bytes: Column::open(&col_path(dir, field, "str.bytes"))?,
        })
    }

    fn row(&self, row: usize) -> (&[u8], &[u64]) {
        let list = self.list_off.as_slice();
        let (a, b) = (list[row] as usize, list[row + 1] as usize);
        (self.bytes.as_slice(), &self.off.as_slice()[a..=b])
    }
}

enum AttrData {
    Bool {
        valid: Column<u8>,
        val: Column<u8>,
    },
    Int {
        valid: Column<u8>,
        val: Column<i64>,
    },
    Float {
        valid: Column<u8>,
        val: Column<f64>,
    },
    Str {
        valid: Column<u8>,
        off: Column<u64>,
        bytes: Column<u8>,
    },
    List {
        valid: Column<u8>,
        data: ListData,
    },
    Map {
        valid: Column<u8>,
        data: ListData,
    },
}

pub(crate) struct AttrTable {
    fields: Vec<(String, AttrData)>,
}

impl AttrTable {
    pub(crate) fn open(dir: &Path, fields: &[(String, AttrKind)]) -> Result<AttrTable> {
        let mut out = Vec::with_capacity(fields.len());
        for (field, kind) in fields {
            let valid = Column::open(&col_path(dir, field, "valid.bits"))?;
            let data = match storage(*kind) {
                Storage::Bool => AttrData::Bool {
                    valid,
                    val: Column::open(&col_path(dir, field, "bool.bits"))?,
                },
                Storage::Int => AttrData::Int {
                    valid,
                    val: Column::open(&col_path(dir, field, "i64"))?,
                },
                Storage::Float => AttrData::Float {
                    valid,
                    val: Column::open(&col_path(dir, field, "f64"))?,
                },
                Storage::Str => AttrData::Str {
                    valid,
                    off: Column::open(&col_path(dir, field, "str.off.u64"))?,
                    bytes: Column::open(&col_path(dir, field, "str.bytes"))?,
                },
                Storage::List => AttrData::List {
                    valid,
                    data: ListData::open(dir, field)?,
                },
                Storage::Map => AttrData::Map {
                    valid,
                    data: ListData::open(dir, field)?,
                },
            };
            out.push((field.clone(), data));
        }
        Ok(AttrTable { fields: out })
    }

    pub(crate) fn len(&self) -> usize {
        self.fields.len()
    }

    pub(crate) fn get(&self, path: &str, row: usize) -> Option<Value<'_>> {
        let i = self
            .fields
            .iter()
            .position(|(name, _)| name == path)
            .unwrap_or_else(|| panic!("attribute {path} is not stored"));
        self.get_at(i, row)
    }

    pub(crate) fn get_at(&self, i: usize, row: usize) -> Option<Value<'_>> {
        match &self.fields[i].1 {
            AttrData::Bool { valid, val } => {
                bit(valid.as_slice(), row).then(|| Value::Bool(bit(val.as_slice(), row)))
            }
            AttrData::Int { valid, val } => {
                bit(valid.as_slice(), row).then(|| Value::Int(val.as_slice()[row]))
            }
            AttrData::Float { valid, val } => {
                bit(valid.as_slice(), row).then(|| Value::Float(val.as_slice()[row]))
            }
            AttrData::Str { valid, off, bytes } => bit(valid.as_slice(), row)
                .then(|| Value::Str(str_at(bytes.as_slice(), &off.as_slice()[row..=row + 1], 0))),
            AttrData::List { valid, data } => bit(valid.as_slice(), row).then(|| {
                let (heap, offsets) = data.row(row);
                Value::StrList(StrList::new(heap, offsets))
            }),
            AttrData::Map { valid, data } => bit(valid.as_slice(), row).then(|| {
                let (heap, offsets) = data.row(row);
                Value::StrMap(StrMap::new(heap, offsets))
            }),
        }
    }
}
