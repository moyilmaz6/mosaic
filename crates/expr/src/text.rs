use crate::Value;
use crate::eval::Scratch;

// Unicode lowercase per character, with no locale and no context (a final sigma stays σ).
// Invalid UTF-8 is lowercased as ASCII.
pub(crate) fn lower<'a>(raw: &'a [u8], scratch: &'a Scratch) -> &'a [u8] {
    match std::str::from_utf8(raw) {
        Ok(s) if !s.is_ascii() => scratch.write(|out| {
            let mut buf = [0; 4];
            for c in s.chars().flat_map(char::to_lowercase) {
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }),
        _ if !raw.iter().any(u8::is_ascii_uppercase) => raw,
        _ => scratch.write(|out| out.extend(raw.iter().map(u8::to_ascii_lowercase))),
    }
}

// The bytes before, or after, the first `sep`; null when `sep` is empty or absent or that side is empty.
pub(crate) fn split_at_first<'a>(raw: &'a [u8], sep: &[u8], before: bool) -> Value<'a> {
    let Some(at) = raw.windows(sep.len().max(1)).position(|w| w == sep) else {
        return Value::Null;
    };
    let side = if before {
        &raw[..at]
    } else {
        &raw[at + sep.len()..]
    };
    if sep.is_empty() || side.is_empty() {
        Value::Null
    } else {
        Value::Str(side)
    }
}

#[inline]
fn separator(c: char) -> bool {
    c.is_whitespace() || c.is_control()
}

// The words joined by one space, splitting on Unicode whitespace and control characters; null
// when none is left. Invalid UTF-8 passes through unchanged.
pub(crate) fn squash_spaces<'a>(raw: &'a [u8], scratch: &'a Scratch) -> Value<'a> {
    let out = scratch.write(|out| match std::str::from_utf8(raw) {
        Ok(s) => {
            for word in s.split(separator).filter(|w| !w.is_empty()) {
                if !out.is_empty() {
                    out.push(b' ');
                }
                out.extend_from_slice(word.as_bytes());
            }
        }
        Err(_) => out.extend_from_slice(raw),
    });
    if out.is_empty() {
        Value::Null
    } else {
        Value::Str(out)
    }
}

// Java's `\s`: ASCII whitespace including vertical tab.
#[inline]
fn java_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

const EM_DASH: [u8; 3] = [0xE2, 0x80, 0x94];
const EN_DASH: [u8; 3] = [0xE2, 0x80, 0x93];

// Planetiler's name cleanup: drop `\s*\[[^\]]*\]` groups and a trailing `\s*[-—–]\s*$`, collapse
// `\s{2,}` to one space and trim; null when the result is empty, contains `=` or `http` (any
// case), or has two or more commas.
pub(crate) fn clean_name<'a>(raw: &'a [u8], scratch: &'a Scratch) -> Value<'a> {
    let mut ok = false;
    let out = scratch.write(|out| ok = clean_into(raw, out));
    if ok { Value::Str(out) } else { Value::Null }
}

fn clean_into(raw: &[u8], out: &mut Vec<u8>) -> bool {
    strip_brackets(raw, out);
    strip_trailing_dash(out);
    collapse_spaces(out);
    let end = out.iter().rposition(|&b| b > b' ').map_or(0, |i| i + 1);
    out.truncate(end);
    let start = out.iter().position(|&b| b > b' ').unwrap_or(out.len());
    out.drain(..start);
    !(out.is_empty()
        || out.contains(&b'=')
        || out.windows(4).any(|w| w.eq_ignore_ascii_case(b"http"))
        || out.iter().filter(|&&b| b == b',').count() >= 2)
}

fn strip_brackets(s: &[u8], out: &mut Vec<u8>) {
    let last_close = s.iter().rposition(|&b| b == b']');
    let mut i = 0;
    while i < s.len() {
        if !java_space(s[i]) && s[i] != b'[' {
            out.push(s[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < s.len() && java_space(s[j]) {
            j += 1;
        }
        if j < s.len()
            && s[j] == b'['
            && let Some(last) = last_close
            && j < last
        {
            let close = j + 1 + s[j + 1..].iter().position(|&b| b == b']').unwrap_or(0);
            i = close + 1;
            continue;
        }
        if j > i {
            out.extend_from_slice(&s[i..j]);
            i = j;
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
}

// The start of a match of `\s*[-—–]\s*` that ends at `end`.
fn dash_before(s: &[u8], end: usize) -> Option<usize> {
    let mut i = end;
    while i > 0 && java_space(s[i - 1]) {
        i -= 1;
    }
    let dash = if i >= 1 && s[i - 1] == b'-' {
        i - 1
    } else if i >= 3 && (s[i - 3..i] == EM_DASH || s[i - 3..i] == EN_DASH) {
        i - 3
    } else {
        return None;
    };
    let mut start = dash;
    while start > 0 && java_space(s[start - 1]) {
        start -= 1;
    }
    Some(start)
}

// Java's `$` also matches before a final line terminator; the ASCII ones are inside `\s*`.
fn strip_trailing_dash(s: &mut Vec<u8>) {
    let n = s.len();
    if let Some(start) = dash_before(s, n) {
        s.truncate(start);
        return;
    }
    let terminator = if s.ends_with(&[0xC2, 0x85]) {
        2
    } else if s.ends_with(&[0xE2, 0x80, 0xA8]) || s.ends_with(&[0xE2, 0x80, 0xA9]) {
        3
    } else {
        return;
    };
    if let Some(start) = dash_before(s, n - terminator) {
        s.drain(start..n - terminator);
    }
}

fn collapse_spaces(s: &mut Vec<u8>) {
    let n = s.len();
    let (mut r, mut w) = (0, 0);
    while r < n {
        if java_space(s[r]) {
            let mut e = r;
            while e < n && java_space(s[e]) {
                e += 1;
            }
            s[w] = if e - r >= 2 { b' ' } else { s[r] };
            w += 1;
            r = e;
        } else {
            s[w] = s[r];
            w += 1;
            r += 1;
        }
    }
    s.truncate(w);
}
