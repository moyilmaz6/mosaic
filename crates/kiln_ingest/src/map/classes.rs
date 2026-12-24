use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::Int32Type;
use arrow_array::{Array, ArrayRef, DictionaryArray, StringArray};

use crate::filter::ClassFilter;

pub(super) struct Classes<'a> {
    subtype: Option<Dict<'a>>,
    class: Option<Dict<'a>>,
    width: usize,
    filter: Option<&'a ClassFilter>,
}

struct Dict<'a> {
    keys: &'a DictionaryArray<Int32Type>,
    values: &'a StringArray,
}

impl<'a> Dict<'a> {
    pub(super) fn new(column: Option<&'a ArrayRef>) -> Option<Option<Dict<'a>>> {
        let Some(column) = column else {
            return Some(None);
        };
        let keys = column.as_dictionary_opt::<Int32Type>()?;
        let values = keys.values().as_string_opt::<i32>()?;
        Some(Some(Dict { keys, values }))
    }

    // 0 for null, key + 1 otherwise.
    #[inline]
    fn slot(&self, row: usize) -> usize {
        if self.keys.is_null(row) {
            return 0;
        }
        let key = self.keys.keys().value(row) as usize;
        if self.values.is_null(key) { 0 } else { key + 1 }
    }

    fn value(&self, slot: usize) -> Option<&'a [u8]> {
        (slot > 0).then(|| self.values.value(slot - 1).as_bytes())
    }
}

impl<'a> Classes<'a> {
    pub(super) fn new(
        subtype: Option<&'a ArrayRef>,
        class: Option<&'a ArrayRef>,
        filter: Option<&'a ClassFilter>,
        table: &mut Vec<u16>,
        kept: &mut Vec<Option<bool>>,
        dicts: &mut Option<[Option<ArrayRef>; 2]>,
    ) -> Option<Classes<'a>> {
        let (subtype, class) = (Dict::new(subtype)?, Dict::new(class)?);
        let size = |d: &Option<Dict>| d.as_ref().map_or(1, |d| d.values.len() + 1);
        let width = size(&class);
        let now = [&subtype, &class].map(|d| d.as_ref().map(|d| Arc::clone(d.keys.values())));
        let same = dicts.as_ref().is_some_and(|was| {
            was.iter().zip(&now).all(|pair| match pair {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            })
        });
        if !same {
            table.clear();
            table.resize(size(&subtype) * width, u16::MAX);
            kept.clear();
            if filter.is_some() {
                kept.resize(table.len(), None);
            }
            *dicts = Some(now);
        }
        Some(Classes {
            subtype,
            class,
            width,
            filter,
        })
    }

    #[inline]
    pub(super) fn keeps(&self, row: usize, kept: &mut [Option<bool>]) -> bool {
        let Some(filter) = self.filter else {
            return true;
        };
        let slot = |d: &Option<Dict>| d.as_ref().map_or(0, |d| d.slot(row));
        let (s, c) = (slot(&self.subtype), slot(&self.class));
        *kept[s * self.width + c].get_or_insert_with(|| {
            let value = |d: &Option<Dict<'a>>, slot| d.as_ref().and_then(|d| d.value(slot));
            filter.keep(value(&self.class, c), value(&self.subtype, s))
        })
    }

    pub(super) fn code(
        &self,
        row: usize,
        table: &mut [u16],
        dict: &mut crate::chunk::ClassDict,
    ) -> Option<u16> {
        let slot = |d: &Option<Dict>| d.as_ref().map_or(0, |d| d.slot(row));
        let (s, c) = (slot(&self.subtype), slot(&self.class));
        let code = &mut table[s * self.width + c];
        if *code == u16::MAX {
            let value = |d: &Option<Dict<'a>>, slot| d.as_ref().and_then(|d| d.value(slot));
            *code = dict.code([value(&self.subtype, s), value(&self.class, c)])?;
        }
        Some(*code)
    }
}
