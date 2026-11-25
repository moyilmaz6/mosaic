use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ops::Range;

use crate::eval::Scratch;
use crate::func::{Function, Param, Signature};
use crate::{Type, Value, script};

const MAX_KEY: usize = 8;

// Where a key may match: anywhere, only at a word start, or only where it ends a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Anywhere,
    Initial,
    Final,
}

impl Position {
    fn section(self) -> &'static str {
        match self {
            Position::Anywhere => "map",
            Position::Initial => "initial",
            Position::Final => "final",
        }
    }

    // At equal key length: initial, then final, then anywhere.
    fn rank(self) -> u8 {
        match self {
            Position::Initial => 0,
            Position::Final => 1,
            Position::Anywhere => 2,
        }
    }
}

// `transliterate(text, country)`: null where a non-Latin letter has no rule in the country's table.
#[derive(Debug, PartialEq)]
pub struct Transliteration {
    tables: Vec<Table>,
    // Upper-case ISO 3166-1 alpha-2 codes, sorted, with the index of their table.
    countries: Vec<(Box<[u8]>, u32)>,
}

#[derive(Debug, PartialEq)]
struct Table {
    // Each key's first character, sorted, with the range of its rules.
    starts: Vec<(char, u32, u32)>,
    // By first character, then key length descending, then initial, final, anywhere.
    rules: Vec<Rule>,
    // The characters with a one-character letter key in `map`, sorted.
    letters: Box<[char]>,
}

#[derive(Debug, PartialEq)]
struct Rule {
    rest: Box<[char]>,
    to: Box<str>,
    at: Position,
}

type Key<'a> = (Vec<char>, Position, &'a str);

impl Transliteration {
    // Rules as (table, position, key, value); an error names its entry, as `tables.bg.map."щ": ...`.
    pub fn new<'a>(
        rules: impl IntoIterator<Item = (&'a str, Position, &'a str, &'a str)>,
        countries: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Transliteration, String> {
        let mut tables: BTreeMap<&str, Vec<Key<'a>>> = BTreeMap::new();
        for (table, at, from, to) in rules {
            let entry = || format!("tables.{table}.{}.{from:?}", at.section());
            let key: Vec<char> = from.chars().collect();
            check_key(&key, at, to).map_err(|e| format!("{}: {e}", entry()))?;
            let keys = tables.entry(table).or_default();
            if keys.iter().any(|(k, a, _)| *k == key && *a == at) {
                return Err(format!("{}: is defined twice", entry()));
            }
            keys.push((key, at, to));
        }
        let names: Vec<&str> = tables.keys().copied().collect();
        let mut codes: Vec<(Box<[u8]>, u32)> = Vec::new();
        for (code, table) in countries {
            let entry = format!("countries.{code}");
            if code.len() != 2 || !code.bytes().all(|b| b.is_ascii_alphabetic()) {
                return Err(format!(
                    "{entry}: a country is an ISO 3166-1 alpha-2 code of two letters"
                ));
            }
            let Ok(index) = names.binary_search(&table) else {
                return Err(format!("{entry}: there is no table {table:?}"));
            };
            let upper: Box<[u8]> = code.to_ascii_uppercase().into_bytes().into();
            if codes.iter().any(|(c, _)| *c == upper) {
                return Err(format!("{entry}: is defined twice"));
            }
            codes.push((upper, index as u32));
        }
        codes.sort();
        Ok(Transliteration {
            tables: tables.into_values().map(Table::new).collect(),
            countries: codes,
        })
    }

    fn apply<'a>(&self, text: &'a [u8], code: &[u8], scratch: &'a Scratch) -> Value<'a> {
        let [a, b] = code else {
            return Value::Null;
        };
        let code = [a.to_ascii_uppercase(), b.to_ascii_uppercase()];
        let Ok(at) = self
            .countries
            .binary_search_by(|(c, _)| c[..].cmp(&code[..]))
        else {
            return Value::Null;
        };
        if text.is_ascii() {
            return Value::Str(text);
        }
        let Ok(text) = std::str::from_utf8(text) else {
            return Value::Null;
        };
        let table = &self.tables[self.countries[at].1 as usize];
        let mut ok = false;
        let out = scratch.write(|out| ok = table.write(text, out));
        if ok { Value::Str(out) } else { Value::Null }
    }
}

impl Function for Transliteration {
    fn name(&self) -> &str {
        "transliterate"
    }

    fn signature(&self) -> Signature {
        Signature {
            params: vec![Param::Type(Type::Str); 2],
            variadic: false,
            returns: Param::Type(Type::Str),
        }
    }

    fn call<'a>(&self, args: &[Value<'a>], scratch: &'a Scratch) -> Value<'a> {
        match *args {
            [Value::Str(text), Value::Str(code)] => self.apply(text, code, scratch),
            _ => Value::Null,
        }
    }
}

fn check_key(key: &[char], at: Position, to: &str) -> Result<(), &'static str> {
    if !(1..=MAX_KEY).contains(&key.len()) {
        return Err("a key is 1 to 8 characters");
    }
    if key
        .iter()
        .copied()
        .chain(to.chars())
        .any(char::is_uppercase)
    {
        return Err("keys and values are lowercase");
    }
    if key.iter().all(|c| c.is_alphabetic()) {
        return Ok(());
    }
    match (key, at) {
        ([_], Position::Anywhere) => Ok(()),
        ([_], _) => Err("a key of one non-letter belongs in map"),
        _ => Err("a key is all letters or one non-letter"),
    }
}

impl Table {
    fn new(mut keys: Vec<Key<'_>>) -> Table {
        keys.sort_unstable_by(|a, b| {
            (a.0[0], Reverse(a.0.len()), a.1.rank(), &a.0).cmp(&(
                b.0[0],
                Reverse(b.0.len()),
                b.1.rank(),
                &b.0,
            ))
        });
        let letters = keys
            .iter()
            .filter(|(k, at, _)| *at == Position::Anywhere && k.len() == 1 && k[0].is_alphabetic())
            .map(|(k, ..)| k[0])
            .collect();
        let mut starts: Vec<(char, u32, u32)> = Vec::new();
        let mut rules = Vec::with_capacity(keys.len());
        for (i, (key, at, to)) in keys.into_iter().enumerate() {
            let i = i as u32;
            match starts.last_mut() {
                Some((c, _, end)) if *c == key[0] => *end = i + 1,
                _ => starts.push((key[0], i, i + 1)),
            }
            rules.push(Rule {
                rest: key[1..].into(),
                to: to.into(),
                at,
            });
        }
        Table {
            starts,
            rules,
            letters,
        }
    }

    // False when a letter outside the Latin script has no rule here.
    fn write(&self, s: &str, out: &mut Vec<u8>) -> bool {
        let mut i = 0;
        while let Some(c) = s[i..].chars().next() {
            if let Some((rule, end)) = self.find(s, i, c) {
                emit(s, i..end, &rule.to, out);
                i = end;
                continue;
            }
            if c.is_alphabetic() && !script::is_latin(c) {
                return false;
            }
            out.extend_from_slice(&s.as_bytes()[i..i + c.len_utf8()]);
            i += c.len_utf8();
        }
        true
    }

    // The first rule matching at byte `i`, whose first character is `c`, with the byte its match ends at.
    fn find(&self, s: &str, i: usize, c: char) -> Option<(&Rule, usize)> {
        let (lo, hi) = self.rules_of(c)?;
        if !c.is_alphabetic() && !self.joins(s, i, c) {
            return None;
        }
        let after = i + c.len_utf8();
        self.rules[lo..hi].iter().find_map(|rule| {
            let end = follows(s, after, &rule.rest)?;
            let fits = match rule.at {
                Position::Anywhere => true,
                Position::Initial => self.starts_word(s, i),
                Position::Final => self.ends_word(s, end),
            };
            fits.then_some((rule, end))
        })
    }

    fn rules_of(&self, c: char) -> Option<(usize, usize)> {
        let at = self
            .starts
            .binary_search_by_key(&fold(c), |&(first, ..)| first)
            .ok()?;
        let (_, lo, hi) = self.starts[at];
        Some((lo as usize, hi as usize))
    }

    fn letter(&self, c: char) -> bool {
        self.letters.binary_search(&fold(c)).is_ok()
    }

    // The non-letter `c` at byte `i` sits between two table letters.
    fn joins(&self, s: &str, i: usize, c: char) -> bool {
        let before = s[..i].chars().next_back();
        let after = s[i + c.len_utf8()..].chars().next();
        before.is_some_and(|b| self.letter(b)) && after.is_some_and(|a| self.letter(a))
    }

    // A letter, or a non-letter key joining two table letters.
    fn in_word(&self, s: &str, i: usize, c: char) -> bool {
        c.is_alphabetic() || (self.rules_of(c).is_some() && self.joins(s, i, c))
    }

    fn starts_word(&self, s: &str, i: usize) -> bool {
        s[..i]
            .chars()
            .next_back()
            .is_none_or(|b| !self.in_word(s, i - b.len_utf8(), b))
    }

    fn ends_word(&self, s: &str, end: usize) -> bool {
        s[end..]
            .chars()
            .next()
            .is_none_or(|a| !self.in_word(s, end, a))
    }
}

// The byte after `rest` read from `from`, compared lowercased.
fn follows(s: &str, from: usize, rest: &[char]) -> Option<usize> {
    let mut chars = s[from..].chars();
    let mut end = from;
    for &want in rest {
        let c = chars.next().filter(|&c| fold(c) == want)?;
        end += c.len_utf8();
    }
    Some(end)
}

// `to` in all caps, title case or lower case, as the matched text and its neighbours are cased.
fn emit(s: &str, matched: Range<usize>, to: &str, out: &mut Vec<u8>) {
    let text = &s[matched.clone()];
    let mut chars = text.chars();
    let first_upper = chars.next().is_some_and(char::is_uppercase);
    let longer = chars.next().is_some();
    let all_upper = first_upper && text.chars().all(char::is_uppercase);
    let neighbour = s[..matched.start]
        .chars()
        .next_back()
        .into_iter()
        .chain(s[matched.end..].chars().next())
        .any(char::is_uppercase);
    if all_upper && (longer || neighbour) {
        put(out, to.chars().flat_map(char::to_uppercase));
    } else if first_upper {
        let mut rest = to.chars();
        let first = rest.next();
        put(
            out,
            first.into_iter().flat_map(char::to_uppercase).chain(rest),
        );
    } else {
        out.extend_from_slice(to.as_bytes());
    }
}

fn put(out: &mut Vec<u8>, chars: impl Iterator<Item = char>) {
    let mut buf = [0; 4];
    for c in chars {
        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
    }
}

// The one-character lower case of `c`, or `c` where lower-casing gives several characters.
fn fold(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}
