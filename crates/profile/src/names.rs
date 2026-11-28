use crate::profile::Layer;
use crate::source::Attribute;

// Tessera's limit: a candidate's language is a byte, 255 meaning unknown.
const MAX_LANGUAGES: usize = 255;

// A tag in Overture's form: a language of 2 or 3 lowercase letters, then an optional script of 4 letters
// (`Hans`) and an optional region of 2 capitals or 3 digits (`BR`, `419`).
pub(crate) fn check(languages: &[String]) -> Result<(), String> {
    if languages.len() > MAX_LANGUAGES {
        return Err(format!(
            "languages lists {}; a tileset carries at most {}",
            languages.len(),
            MAX_LANGUAGES
        ));
    }
    for (i, tag) in languages.iter().enumerate() {
        if !is_tag(tag) {
            return Err(format!(
                "languages: {tag:?} is not a tag: a language of 2 or 3 lowercase letters, then an optional script as in zh-Hans and an optional region as in pt-BR"
            ));
        }
        if languages[..i].contains(tag) {
            return Err(format!("languages: {tag:?} is listed twice"));
        }
    }
    Ok(())
}

fn is_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or("");
    if !(2..=3).contains(&language.len()) || !language.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    let script = |p: &str| {
        let b = p.as_bytes();
        b.len() == 4 && b[0].is_ascii_uppercase() && b[1..].iter().all(u8::is_ascii_lowercase)
    };
    let region = |p: &str| {
        let b = p.as_bytes();
        (b.len() == 2 && b.iter().all(u8::is_ascii_uppercase))
            || (b.len() == 3 && b.iter().all(u8::is_ascii_digit))
    };
    let rest: Vec<&str> = parts.collect();
    match rest[..] {
        [] => true,
        [a] => script(a) || region(a),
        [a, b] => script(a) && region(b),
        _ => false,
    }
}

// A label layer's name in each language, after its local name: Overture's name for the tag, else for the tag
// less its last part.
pub(crate) fn expand(layer: &mut Layer, languages: &[String]) {
    if layer.labels.is_none() {
        return;
    }
    let at = layer
        .attributes
        .iter()
        .position(|(n, _)| n == Layer::NAME)
        .expect("a label layer has a name");
    if languages.is_empty() {
        return;
    }
    let local = layer.attributes[at].1.expr.clone();
    let common = |tag: &str| format!("squash_spaces(names.common['{tag}'])");
    let generated = languages
        .iter()
        .map(|tag| {
            let expr = match tag.rsplit_once('-') {
                Some((parent, _)) => format!("{} ?? {}", common(tag), common(parent)),
                None => common(tag),
            };
            (format!("name:{tag}"), expr)
        })
        .chain([("name_script".to_owned(), format!("script({local})"))])
        .map(|(name, expr)| (name, Attribute { expr, ty: None }))
        .collect::<Vec<_>>();
    layer.attributes.splice(at + 1..at + 1, generated);
}
