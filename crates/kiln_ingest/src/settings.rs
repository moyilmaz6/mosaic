use std::path::Path;

use kiln_core::{DataType, DatasetId, GAP_M, SPLIT_ZOOM};
use kiln_expr::Type;
use kiln_overture::LogicalSchema;
use kiln_settings::{AttrKind, DatasetSettings, IngestSettings, SettingsError};

use crate::filter::ClassFilter;
use crate::{Result, filter};

// The tuple fields a centre line dataset derives, after its source's.
pub(crate) const SPLIT: (&str, AttrKind) = (SPLIT_ZOOM, AttrKind::Int);
pub(crate) const GAP: (&str, AttrKind) = (GAP_M, AttrKind::Float);

// None = the embedded default; keys, `where` and centre classes checked against the Overture vocabulary.
pub fn load_settings(path: Option<&Path>) -> Result<IngestSettings, SettingsError> {
    IngestSettings::load_with(path, |settings| {
        for (&id, ds) in &settings.datasets {
            let schema = filter::keyed(id, ds)?;
            if let Some(source) = &ds.filter {
                ClassFilter::compile(schema, source)
                    .map_err(|e| format!("dataset.\"{id}\".where: {e}"))?;
            }
            if let Some(centre) = &ds.centre {
                let key = format!("dataset.\"{id}\".centre");
                if schema.spec().divided.is_none() {
                    return Err(format!(
                        "{key}: {} has no one-way rules to pair the sides of a road by",
                        schema.spec().name
                    ));
                }
                for class in centre.classes.keys() {
                    schema
                        .check("class", class)
                        .map_err(|e| format!("{key}.classes: {e}"))?;
                }
                let listed = ds.attributes.iter().chain(&ds.range_attributes);
                if let Some(a) = listed
                    .map(|a| a.path.as_str())
                    .find(|p| [SPLIT_ZOOM, GAP_M].contains(p))
                {
                    return Err(format!(
                        "dataset.\"{id}\": `{a}` is derived for centre lines, not read from the source"
                    ));
                }
            }
            for a in ds.attributes.iter().chain(&ds.range_attributes) {
                let ty = match a.kind.stored() {
                    AttrKind::Bool => Type::Bool,
                    AttrKind::Int => Type::Int,
                    AttrKind::Float => Type::Float,
                    AttrKind::StringList => Type::StrList,
                    AttrKind::StringMap => Type::StrMap,
                    _ => Type::Str,
                };
                kiln_overture::check_column(schema.spec(), &a.path, ty)
                    .map_err(|e| format!("dataset.\"{id}\": {e}"))?;
            }
            check_ancestors(id, ds, schema)?;
            if ds.label && id.ty == DataType::DaylightLandcover {
                return Err(format!(
                    "dataset.\"{id}\".label: {} has no label points",
                    id.ty.name()
                ));
            }
            if ds.label_only && id.ty.is_overture() {
                return Err(format!(
                    "dataset.\"{id}\".label_only: {} stores its label points with its polygons",
                    id.ty.name()
                ));
            }
        }
        Ok(())
    })
}

fn check_ancestors(
    id: DatasetId,
    ds: &DatasetSettings,
    schema: LogicalSchema,
) -> Result<(), String> {
    let spec = schema.spec();
    let own = kiln_overture::ancestors(spec);
    if let Some(a) = ds.ancestors.iter().find(|a| !own.contains(&a.as_str())) {
        let hint = if spec.columns.iter().any(|c| c.path == a) {
            format!("{} has its own `{a}`; list it in `attributes`", spec.name)
        } else if own.is_empty() {
            format!("{} has no ancestors", spec.name)
        } else {
            format!("{} has {}", spec.name, own.join(", "))
        };
        return Err(format!(
            "dataset.\"{id}\".ancestors: `{a}` is not an ancestor: {hint}"
        ));
    }
    let places = kiln_overture::ne_place(spec);
    if let Some(a) = ds
        .natural_earth
        .iter()
        .find(|a| places.iter().all(|(p, _)| p != a))
    {
        let hint = if places.is_empty() {
            format!("{} has none", spec.name)
        } else {
            let names: Vec<&str> = places.iter().map(|(p, _)| *p).collect();
            format!("{} has {}", spec.name, names.join(", "))
        };
        return Err(format!(
            "dataset.\"{id}\".natural_earth: `{a}` is not a Natural Earth column: {hint}"
        ));
    }
    let attributes = ds.attributes.iter().chain(&ds.range_attributes);
    let names = schema
        .key()
        .map(|k| ("the key", k))
        .into_iter()
        .chain(attributes.map(|a| ("attributes", a.path.as_str())))
        .chain(ds.ancestors.iter().map(|a| ("ancestors", a.as_str())))
        .chain(
            ds.natural_earth
                .iter()
                .map(|a| ("natural_earth", a.as_str())),
        );
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for (group, name) in names {
        let clash = seen.iter().find(|&&(g, n)| {
            n == name && (g != group || matches!(g, "ancestors" | "natural_earth"))
        });
        if let Some(&(first, _)) = clash {
            let clash = match (first, group) {
                ("attributes", "ancestors") => "is in both attributes and ancestors; drop it from attributes, as an ancestor it holds the chosen hierarchy's value".to_owned(),
                _ if first == group => format!("is listed twice in {group}"),
                _ => format!("is in both {first} and {group}"),
            };
            return Err(format!("dataset.\"{id}\": `{name}` {clash}"));
        }
        seen.push((group, name));
    }
    Ok(())
}
