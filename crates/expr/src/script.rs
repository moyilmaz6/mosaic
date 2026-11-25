// A port of Planetiler's `dominantScript` and `scriptMatchesCountry` with an in-house table.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Arabic,
    Cjk,
    Cyrillic,
    Greek,
    Hebrew,
    Devanagari,
    Latin,
}

// Tie order as in the Java port: Arabic, CJK, Cyrillic, Greek, Hebrew, Devanagari.
const COUNTED: [Script; 6] = [
    Script::Arabic,
    Script::Cjk,
    Script::Cyrillic,
    Script::Greek,
    Script::Hebrew,
    Script::Devanagari,
];

pub(crate) fn script_ok(name: &[u8], country: &[u8]) -> bool {
    let Some(script) = dominant(name) else {
        return true;
    };
    let [a, b] = country else {
        return true;
    };
    match expected([a.to_ascii_uppercase(), b.to_ascii_uppercase()]) {
        Some(e) => e == script,
        None => true,
    }
}

fn dominant(name: &[u8]) -> Option<Script> {
    let mut counts = [0u32; 6];
    let mut other = 0u32;
    for chunk in name.utf8_chunks() {
        for c in chunk.valid().chars() {
            let cp = u32::from(c);
            let block = match cp {
                0x0600..=0x06FF => Some(0),
                0x4E00..=0x9FFF | 0x3040..=0x30FF => Some(1),
                0x0400..=0x04FF => Some(2),
                0x0370..=0x03FF => Some(3),
                0x0590..=0x05FF => Some(4),
                0x0900..=0x097F => Some(5),
                _ => None,
            };
            match block {
                Some(i) if block_letter(cp) => counts[i] += 1,
                Some(_) => {}
                None if is_letter(c) => other += 1,
                None => {}
            }
        }
    }
    let max = counts.iter().copied().max().unwrap_or(0);
    if max == 0 || max <= other {
        return None;
    }
    counts.iter().position(|&n| n == max).map(|i| COUNTED[i])
}

// Java's Character.isLetter (general category L) inside the six counted blocks.
fn block_letter(cp: u32) -> bool {
    matches!(cp,
        0x0370..=0x0374 | 0x0376..=0x0377 | 0x037A..=0x037D | 0x037F | 0x0386
        | 0x0388..=0x038A | 0x038C | 0x038E..=0x03A1 | 0x03A3..=0x03F5 | 0x03F7..=0x03FF
        | 0x0400..=0x0481 | 0x048A..=0x04FF
        | 0x05D0..=0x05EA | 0x05EF..=0x05F2
        | 0x0620..=0x064A | 0x066E..=0x066F | 0x0671..=0x06D3 | 0x06D5 | 0x06E5..=0x06E6
        | 0x06EE..=0x06EF | 0x06FA..=0x06FC | 0x06FF
        | 0x0904..=0x0939 | 0x093D | 0x0950 | 0x0958..=0x0961 | 0x0971..=0x097F
        | 0x3041..=0x3096 | 0x309D..=0x309F | 0x30A1..=0x30FA | 0x30FC..=0x30FF
        | 0x4E00..=0x9FFF)
}

// Category L elsewhere, approximated as Alphabetic minus letter numbers, circled and squared
// letters and U+0345; other combining marks of the Alphabetic property still count.
fn is_letter(c: char) -> bool {
    c.is_alphabetic()
        && !matches!(u32::from(c),
            0x0345
            | 0x16EE..=0x16F0 | 0x2160..=0x2182 | 0x2185..=0x2188 | 0x3007 | 0x3021..=0x3029
            | 0x3038..=0x303A | 0xA6E6..=0xA6EF | 0x10140..=0x10174 | 0x10341 | 0x1034A
            | 0x103D1..=0x103D5 | 0x12400..=0x1246E
            | 0x24B6..=0x24E9 | 0x1F130..=0x1F149 | 0x1F150..=0x1F169 | 0x1F170..=0x1F189)
}

fn expected(code: [u8; 2]) -> Option<Script> {
    Some(match &code {
        b"SA" | b"AE" | b"EG" | b"DZ" | b"MA" | b"TN" | b"LY" | b"IQ" | b"JO" | b"KW" | b"LB"
        | b"OM" | b"QA" | b"SY" | b"YE" | b"BH" | b"SD" | b"MR" | b"PS" => Script::Arabic,
        b"CN" | b"JP" | b"TW" | b"HK" | b"MO" | b"SG" => Script::Cjk,
        b"RU" | b"UA" | b"BY" | b"BG" | b"RS" | b"MK" | b"KZ" | b"KG" | b"MN" | b"TJ" => {
            Script::Cyrillic
        }
        b"GR" | b"CY" => Script::Greek,
        b"IL" => Script::Hebrew,
        b"IN" | b"NP" => Script::Devanagari,
        b"FR" | b"DE" | b"IT" | b"ES" | b"PT" | b"NL" | b"BE" | b"LU" | b"AT" | b"CH" | b"IE"
        | b"GB" | b"DK" | b"SE" | b"NO" | b"FI" | b"IS" | b"PL" | b"CZ" | b"SK" | b"HU" | b"SI"
        | b"HR" | b"BA" | b"AL" | b"RO" | b"MD" | b"LT" | b"LV" | b"EE" | b"MT" | b"TR" | b"AZ"
        | b"US" | b"CA" | b"MX" | b"BR" | b"AR" | b"CL" | b"CO" | b"PE" | b"UY" | b"PY" | b"BO"
        | b"EC" | b"VE" | b"CR" | b"PA" | b"GT" | b"HN" | b"SV" | b"NI" | b"DO" | b"CU" | b"AU"
        | b"NZ" | b"ZA" | b"NG" | b"KE" | b"GH" | b"TZ" | b"UG" | b"ZM" | b"ZW" | b"BW" | b"NA"
        | b"MZ" | b"AO" | b"CI" | b"SN" | b"CM" | b"VN" | b"ID" | b"MY" | b"PH" | b"TL" => {
            Script::Latin
        }
        _ => return None,
    })
}

// The writing systems `script()` names, in tie order, by their Unicode blocks' first and last code points.
const WRITINGS: [(&str, &[(u32, u32)]); 13] = [
    (
        "Latin",
        &[
            (0x0000, 0x024F),
            (0x1E00, 0x1EFF),
            (0x2C60, 0x2C7F),
            (0xA720, 0xA7FF),
        ],
    ),
    ("Greek", &[(0x0370, 0x03FF), (0x1F00, 0x1FFF)]),
    (
        "Cyrillic",
        &[
            (0x0400, 0x052F),
            (0x1C80, 0x1C8F),
            (0x2DE0, 0x2DFF),
            (0xA640, 0xA69F),
        ],
    ),
    ("Armenian", &[(0x0530, 0x058F)]),
    ("Georgian", &[(0x10A0, 0x10FF), (0x1C90, 0x1CBF)]),
    ("Hebrew", &[(0x0590, 0x05FF)]),
    (
        "Arabic",
        &[
            (0x0600, 0x06FF),
            (0x0750, 0x077F),
            (0x08A0, 0x08FF),
            (0xFB50, 0xFDFF),
            (0xFE70, 0xFEFF),
        ],
    ),
    ("Devanagari", &[(0x0900, 0x097F)]),
    ("Thai", &[(0x0E00, 0x0E7F)]),
    (
        "Hangul",
        &[(0x1100, 0x11FF), (0x3130, 0x318F), (0xAC00, 0xD7AF)],
    ),
    ("Hiragana", &[(0x3040, 0x309F)]),
    (
        "Katakana",
        &[(0x30A0, 0x30FF), (0x31F0, 0x31FF), (0xFF66, 0xFF9F)],
    ),
    (
        "Han",
        &[
            (0x3400, 0x4DBF),
            (0x4E00, 0x9FFF),
            (0xF900, 0xFAFF),
            (0x20000, 0x3134F),
        ],
    ),
];

// The index in `WRITINGS` of a letter's writing system; None for other characters.
pub(crate) fn classify(c: char) -> Option<usize> {
    if !c.is_alphabetic() {
        return None;
    }
    let cp = u32::from(c);
    WRITINGS
        .iter()
        .position(|(_, blocks)| blocks.iter().any(|&(lo, hi)| (lo..=hi).contains(&cp)))
}

pub(crate) fn is_latin(c: char) -> bool {
    classify(c).is_some_and(|i| WRITINGS[i].0 == "Latin")
}

// The writing system of most of the letters, ties by `WRITINGS` order; None when no letter has one.
pub(crate) fn script_name(text: &[u8]) -> Option<&'static str> {
    let mut counts = [0u32; WRITINGS.len()];
    for chunk in text.utf8_chunks() {
        for i in chunk.valid().chars().filter_map(classify) {
            counts[i] += 1;
        }
    }
    let max = counts.iter().copied().max().filter(|&n| n > 0)?;
    counts.iter().position(|&n| n == max).map(|i| WRITINGS[i].0)
}
