use crate::IngestSettings;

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
    zoom("store.low_levels", settings.store.low_levels)?;
    zoom("limits.max_zoom", limits.max_zoom)?;
    zoom("limits.thinning_ceiling", limits.thinning_ceiling)?;
    zoom("limits.stroke_join_level", limits.stroke_join_level)?;
    for (key, z) in &limits.earliest_zoom {
        zoom(&format!("limits.earliest_zoom.{key}"), *z)?;
    }
    if settings.store.shard_bytes == 0 {
        return Err("store.shard_bytes must be above 0".to_owned());
    }
    if limits.thinning_ceiling <= settings.store.low_levels {
        return Err("limits.thinning_ceiling must be above store.low_levels".to_owned());
    }
    Ok(())
}
