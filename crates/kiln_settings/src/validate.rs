use std::collections::BTreeMap;

use kiln_core::{DatasetId, GeomKind, Role, Simplify};

use crate::{CentreSettings, IngestSettings};

const MAX_ZOOM: u8 = 30;

fn zoom(key: &str, z: u8) -> Result<(), String> {
    if z > MAX_ZOOM {
        return Err(format!("{key} = {z} is above the maximum zoom {MAX_ZOOM}"));
    }
    Ok(())
}

// Checks that need more than the TOML shape; the message names the key.
pub(crate) fn ingest(settings: &IngestSettings) -> Result<(), String> {
    let limits = &settings.limits;
    zoom("limits.max_zoom", limits.max_zoom)?;
    zoom("limits.stroke_join_level", limits.stroke_join_level)?;
    if settings.store.shard_bytes == 0 {
        return Err("store.shard_bytes must be above 0".to_owned());
    }
    let prefer = &settings.disputes.prefer;
    for (i, code) in prefer.iter().enumerate() {
        if code.len() != 2 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(format!(
                "disputes.prefer: {code:?} is not an ISO 3166-1 alpha-2 code (two uppercase letters)"
            ));
        }
        if prefer[..i].contains(code) {
            return Err(format!("disputes.prefer: {code:?} is listed twice"));
        }
    }
    if let Some(id) = limits
        .shared_stretches
        .iter()
        .find(|id| id.role != Role::Native)
    {
        return Err(format!(
            "limits.shared_stretches: {id} is derived, not a source dataset"
        ));
    }
    for (id, ds) in &settings.datasets {
        if id.role != Role::Native {
            return Err(format!(
                "dataset.\"{id}\": a derived dataset is enabled by `label` or `centre` on its source"
            ));
        }
        if ds.label && id.label().is_none() {
            return Err(format!(
                "dataset.\"{id}\".label: only polygon datasets have label points"
            ));
        }
        if ds.label_only && !ds.label {
            return Err(format!("dataset.\"{id}\".label_only: needs `label = true`"));
        }
        if ds.on_land && id.kind != GeomKind::Polygon {
            return Err(format!(
                "dataset.\"{id}\".on_land: only polygon datasets are cut to land"
            ));
        }
        if ds.simplify == Simplify::Vw && id.kind == GeomKind::Point {
            return Err(format!(
                "dataset.\"{id}\".simplify: point datasets have no vertices to simplify"
            ));
        }
        if let Some(centre) = &ds.centre {
            centre_lines(id, centre)?;
        }
    }
    let mut keys = BTreeMap::new();
    for (id, ds) in &settings.datasets {
        if let Some((other, first)) = keys.insert(id.ty, (id, &ds.key))
            && *first != ds.key
        {
            return Err(format!(
                "dataset.\"{id}\".key = {} differs from dataset.\"{other}\".key = {first}; datasets of one type share their key",
                ds.key
            ));
        }
    }
    Ok(())
}

fn centre_lines(id: &DatasetId, centre: &CentreSettings) -> Result<(), String> {
    let key = format!("dataset.\"{id}\".centre");
    if id.centre().is_none() {
        return Err(format!("{key}: only line datasets have centre lines"));
    }
    if centre.classes.is_empty() {
        return Err(format!("{key}.classes: name at least one class"));
    }
    let positive = |name: &str, m: f64| {
        if m.is_finite() && m > 0.0 {
            Ok(())
        } else {
            Err(format!(
                "{key}.{name} = {m} must be a positive number of metres"
            ))
        }
    };
    for (class, &gap) in &centre.classes {
        positive(&format!("classes.{class}"), gap)?;
    }
    positive("min_run_m", centre.min_run_m)
}
