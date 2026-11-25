use crate::profile::Layer;
use crate::source::Attribute;

pub(crate) fn check(languages: &[String]) -> Result<(), String> {
    for (i, lang) in languages.iter().enumerate() {
        if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(format!(
                "languages: {lang:?} is not a language code of 2 or 3 lowercase letters"
            ));
        }
        if languages[..i].contains(lang) {
            return Err(format!("languages: {lang:?} is listed twice"));
        }
    }
    if !languages.is_empty() && !languages.iter().any(|l| l == "en") {
        return Err(
            "languages must list en: name:en is the column every other language falls back to"
                .to_owned(),
        );
    }
    Ok(())
}

// For `name = "L"`: the let `L_en` the app shows in English, then `name:<lang>` per language and `name_script`.
pub(crate) fn expand(
    layer: &mut Layer,
    languages: &[String],
    shared: &[(String, String)],
    translit: bool,
) -> Result<(), String> {
    if languages.is_empty() {
        return Ok(());
    }
    let Some(at) = layer.attributes.iter().position(|(n, _)| n == "name") else {
        return Ok(());
    };
    let is_let = |name: &str| layer.lets.iter().chain(shared).any(|(n, _)| n == name);
    let local = layer.attributes[at].1.expr.trim().to_owned();
    if !is_let(&local) {
        return Err(r#"languages: attribute name must read a let, as in name = "name"; move its expression into [layer.let]"#.to_owned());
    }
    let en = format!("{local}_en");
    if is_let(&en) {
        return Err(format!("languages generates let {en}; rename yours"));
    }
    let columns: Vec<String> = languages
        .iter()
        .map(|l| format!("name:{l}"))
        .chain(["name_script".to_owned()])
        .collect();
    if let Some((taken, _)) = layer.attributes.iter().find(|(n, _)| columns.contains(n)) {
        return Err(format!(
            "languages generates attribute {taken}; remove yours"
        ));
    }
    let common = |lang: &str| format!("squash_spaces(names.common['{lang}'])");
    let fallback = if translit {
        format!(" ?? transliterate({local}, country)")
    } else {
        String::new()
    };
    let english = format!(
        "has({local}) ? {}{fallback} ?? {local} : null",
        common("en")
    );
    let generated = languages
        .iter()
        .map(|l| match l.as_str() {
            "en" => format!("nullif({en}, {local})"),
            l => format!("has({local}) ? nullif({}, {en}) : null", common(l)),
        })
        .chain([format!("script({local})")])
        .zip(columns)
        .map(|(expr, name)| (name, Attribute { expr, ty: None }));
    layer.attributes.splice(at + 1..at + 1, generated);
    layer.lets.insert(0, (en, english));
    Ok(())
}
