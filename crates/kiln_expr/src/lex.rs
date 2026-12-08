use std::ops::Range;

use crate::ExprError;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    Int(i64),
    Float(f64),
    Str(Vec<u8>),
    Ident,
    True,
    False,
    Null,
    In,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Dot,
    DotDot,
    DotDotEq,
    Bang,
    Minus,
    Plus,
    Star,
    Slash,
    Lt,
    Le,
    Gt,
    Ge,
    EqEq,
    Ne,
    AndAnd,
    OrOr,
    Coalesce,
    Question,
    Colon,
    Eof,
}

#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub tok: Tok,
    pub span: Range<usize>,
}

pub(crate) fn is_ident(s: &str) -> bool {
    let mut bytes = s.bytes();
    bytes
        .next()
        .is_some_and(|b| b == b'_' || b.is_ascii_alphabetic())
        && bytes.all(|b| b == b'_' || b.is_ascii_alphanumeric())
        && !matches!(s, "true" | "false" | "null" | "in")
}

fn ident_byte(b: u8) -> bool {
    b == b'_' || b.is_ascii_alphanumeric()
}

pub(crate) fn lex(src: &str) -> Result<Vec<Token>, ExprError> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        let tok = match c {
            b'0'..=b'9' => {
                let (tok, end) = number(src, i)?;
                i = end;
                tok
            }
            b'\'' | b'"' => {
                let (tok, end) = string(src, i)?;
                i = end;
                tok
            }
            c if c == b'_' || c.is_ascii_alphabetic() => {
                while i < b.len() && ident_byte(b[i]) {
                    i += 1;
                }
                match &src[start..i] {
                    "true" => Tok::True,
                    "false" => Tok::False,
                    "null" => Tok::Null,
                    "in" => Tok::In,
                    _ => Tok::Ident,
                }
            }
            _ => {
                let next = b.get(i + 1).copied();
                let (tok, len) = match (c, next) {
                    (b'.', Some(b'.')) if b.get(i + 2) == Some(&b'=') => (Tok::DotDotEq, 3),
                    (b'.', Some(b'.')) => (Tok::DotDot, 2),
                    (b'.', _) => (Tok::Dot, 1),
                    (b'(', _) => (Tok::LParen, 1),
                    (b')', _) => (Tok::RParen, 1),
                    (b'[', _) => (Tok::LBracket, 1),
                    (b']', _) => (Tok::RBracket, 1),
                    (b',', _) => (Tok::Comma, 1),
                    (b'!', Some(b'=')) => (Tok::Ne, 2),
                    (b'!', _) => (Tok::Bang, 1),
                    (b'-', _) => (Tok::Minus, 1),
                    (b'+', _) => (Tok::Plus, 1),
                    (b'*', _) => (Tok::Star, 1),
                    (b'/', _) => (Tok::Slash, 1),
                    (b'<', Some(b'=')) => (Tok::Le, 2),
                    (b'<', _) => (Tok::Lt, 1),
                    (b'>', Some(b'=')) => (Tok::Ge, 2),
                    (b'>', _) => (Tok::Gt, 1),
                    (b'=', Some(b'=')) => (Tok::EqEq, 2),
                    (b'&', Some(b'&')) => (Tok::AndAnd, 2),
                    (b'|', Some(b'|')) => (Tok::OrOr, 2),
                    (b'?', Some(b'?')) => (Tok::Coalesce, 2),
                    (b'?', _) => (Tok::Question, 1),
                    (b':', _) => (Tok::Colon, 1),
                    _ => {
                        let len = src[i..].chars().next().map_or(1, char::len_utf8);
                        let what = &src[i..i + len];
                        let message = match c {
                            b'=' => "unexpected `=`; compare with `==`".to_string(),
                            b'&' => "unexpected `&`; use `&&`".to_string(),
                            b'|' => "unexpected `|`; use `||`".to_string(),
                            _ => format!("unexpected character `{what}`"),
                        };
                        return Err(ExprError::new(i..i + len, message));
                    }
                };
                i += len;
                tok
            }
        };
        out.push(Token {
            tok,
            span: start..i,
        });
    }
    out.push(Token {
        tok: Tok::Eof,
        span: b.len()..b.len(),
    });
    Ok(out)
}

fn number(src: &str, start: usize) -> Result<(Tok, usize), ExprError> {
    let b = src.as_bytes();
    let digits = |mut i: usize| {
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
            i += 1;
        }
        i
    };
    let mut i = digits(start);
    let mut float = false;
    if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
        float = true;
        i = digits(i + 1);
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        if b.get(j).is_some_and(u8::is_ascii_digit) {
            float = true;
            i = digits(j);
        }
    }
    if b.get(i).is_some_and(|&c| ident_byte(c)) {
        let end = i + b[i..].iter().take_while(|&&c| ident_byte(c)).count();
        return Err(ExprError::new(start..end, "invalid number"));
    }
    let text: String = src[start..i].chars().filter(|&c| c != '_').collect();
    let tok = if float {
        match text.parse::<f64>() {
            Ok(v) if v.is_finite() => Tok::Float(v),
            _ => return Err(ExprError::new(start..i, "number out of range")),
        }
    } else {
        match text.parse::<i64>() {
            Ok(v) => Tok::Int(v),
            Err(_) => {
                return Err(ExprError::new(
                    start..i,
                    "integer out of range for a 64-bit integer",
                ));
            }
        }
    };
    Ok((tok, i))
}

fn string(src: &str, start: usize) -> Result<(Tok, usize), ExprError> {
    let b = src.as_bytes();
    let quote = b[start];
    let mut out = Vec::new();
    let mut i = start + 1;
    loop {
        let Some(&c) = b.get(i) else {
            return Err(ExprError::new(start..b.len(), "unterminated string"));
        };
        if c == quote {
            return Ok((Tok::Str(out), i + 1));
        }
        if c != b'\\' {
            out.push(c);
            i += 1;
            continue;
        }
        let esc = b.get(i + 1).copied();
        let simple = match esc {
            Some(b'n') => Some(b'\n'),
            Some(b't') => Some(b'\t'),
            Some(b'r') => Some(b'\r'),
            Some(b'0') => Some(0),
            Some(b'\\') => Some(b'\\'),
            Some(b'\'') => Some(b'\''),
            Some(b'"') => Some(b'"'),
            _ => None,
        };
        if let Some(byte) = simple {
            out.push(byte);
            i += 2;
            continue;
        }
        if esc == Some(b'u') && b.get(i + 2) == Some(&b'{') {
            let hex_start = i + 3;
            let close = b[hex_start..].iter().position(|&c| c == b'}');
            let ch = close.and_then(|n| {
                let hex = &src[hex_start..hex_start + n];
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            });
            if let (Some(n), Some(ch)) = (close, ch) {
                let mut buf = [0; 4];
                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                i = hex_start + n + 1;
                continue;
            }
        }
        let len = src[i + 1..].chars().next().map_or(0, char::len_utf8);
        return Err(ExprError::new(i..i + 1 + len, "unknown escape"));
    }
}
