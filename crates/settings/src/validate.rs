use std::collections::BTreeMap;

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
    for (id, ds) in &settings.datasets {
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
