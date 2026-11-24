use std::collections::BTreeMap;

use kiln_core::Role;

use crate::{ClassFilter, IngestSettings};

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
                "dataset.\"{id}\": a derived dataset is enabled by `label = true` on its source"
            ));
        }
        if ds.label && id.label().is_none() {
            return Err(format!(
                "dataset.\"{id}\".label: only polygon datasets have label points"
            ));
        }
        if let Some(source) = &ds.filter {
            ClassFilter::compile(*id, source)
                .map_err(|e| format!("dataset.\"{id}\".where: {e}"))?;
        }
    }
    // A type's files are read once for all its datasets, with one column read as the class.
    let mut class_from = BTreeMap::new();
    for (id, ds) in &settings.datasets {
        let Some(path) = ds.class_from.as_deref() else {
            continue;
        };
        if let Some((other, first)) = class_from.insert(id.ty, (id, path))
            && first != path
        {
            return Err(format!(
                "dataset.\"{id}\".class_from = {path:?} differs from dataset.\"{other}\".class_from = {first:?}"
            ));
        }
    }
    Ok(())
}
