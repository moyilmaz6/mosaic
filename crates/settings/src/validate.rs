use kiln_core::GeomKind;

use crate::{IngestSettings, Layer, Profile};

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

pub(crate) fn profile(profile: &Profile) -> Result<(), String> {
    zoom("max_zoom", profile.max_zoom)?;
    profile
        .layers
        .iter()
        .try_for_each(|l| layer(l).map_err(|e| format!("layer {:?}: {e}", l.name)))
}

fn layer(layer: &Layer) -> Result<(), String> {
    zoom("min_zoom", layer.min_zoom)?;
    zoom("max_zoom", layer.max_zoom)?;
    for z in layer.tolerance_px_at.keys() {
        zoom("tolerance_px_at", *z)?;
    }
    for z in layer.min_size_px_at.keys() {
        zoom("min_size_px_at", *z)?;
    }
    if let Some(grid) = &layer.label_grid {
        zoom("label_grid.max_zoom", grid.max_zoom)?;
        // A label cell is a quadtree node inside the tile: 256 / size_px must be a power of two.
        let size = grid.size_px;
        if !(1.0..=64.0).contains(&size) || size.fract() != 0.0 || !(size as u32).is_power_of_two()
        {
            return Err(format!(
                "label_grid.size_px = {size} must be a power of two from 1 to 64 (1, 2, 4, ..., 64)"
            ));
        }
    }
    for (i, class) in layer.classes.iter().enumerate() {
        let key = |k: &str| format!("class[{i}].{k}");
        if let Some(z) = class.min_zoom {
            zoom(&key("min_zoom"), z)?;
        }
        for (_, z) in class.min_zoom_by.iter().flat_map(|by| &by.steps) {
            zoom(&key("min_zoom_by"), *z)?;
        }
        for (_, z) in &class.min_zoom_by_area {
            zoom(&key("min_zoom_by_area"), *z)?;
        }
    }
    for (i, attr) in layer.attributes.iter().enumerate() {
        let key = |k: &str| format!("attribute[{i}].{k}");
        if let Some(z) = attr.min_zoom {
            zoom(&key("min_zoom"), z)?;
        }
        for (_, z) in &attr.min_zoom_by_area {
            zoom(&key("min_zoom_by_area"), *z)?;
        }
    }

    let kind = layer
        .datasets
        .first()
        .map(|d| d.kind)
        .ok_or("datasets is empty")?;
    if layer.datasets.iter().any(|d| d.kind != kind) {
        return Err("datasets must share one geometry kind".to_owned());
    }
    if layer.merge && kind != GeomKind::Polygon {
        return Err("merge is only for polygon layers".to_owned());
    }
    if layer.feature_ids && layer.merge {
        return Err("feature_ids is not allowed on a merged layer: one tile feature there is the union of several source features".to_owned());
    }
    if layer.feature_ids && kind == GeomKind::Line {
        return Err("feature_ids is not allowed in a line layer: one tile feature there is a span of a stroke joined from several source features".to_owned());
    }
    // A unit reads within one tile of its tile (the cut's margin), its square's centre lies farther
    // from the square's edge than the tolerance, and a hole too small to show is smaller than a tile.
    let at = |base: f64, map: &std::collections::BTreeMap<u8, f64>| {
        std::iter::once(base)
            .chain(map.values().copied())
            .collect::<Vec<_>>()
    };
    let caps = [
        ("buffer_px", vec![layer.buffer_px], 128.0),
        (
            "tolerance_px",
            at(layer.tolerance_px, &layer.tolerance_px_at),
            60.0,
        ),
        (
            "min_size_px",
            at(layer.min_size_px, &layer.min_size_px_at),
            240.0,
        ),
        (
            "label_grid.size_px",
            layer.label_grid.iter().map(|g| g.size_px).collect(),
            64.0,
        ),
    ];
    for (key, values, cap) in caps {
        if let Some(v) = values.into_iter().find(|&v| v > cap) {
            return Err(format!("{key} = {v} must be at most {cap}"));
        }
    }
    if kind == GeomKind::Line {
        for (i, class) in layer.classes.iter().enumerate() {
            let used = [
                ("match", class.matches.is_some()),
                ("min_zoom_by", class.min_zoom_by.is_some()),
                ("min_zoom_by_area", !class.min_zoom_by_area.is_empty()),
                ("area_m2", class.area_m2.is_some()),
                ("require", !class.require.is_empty()),
            ];
            if let Some((name, _)) = used.iter().find(|(_, used)| *used) {
                return Err(format!("class[{i}].{name} is not allowed in a line layer"));
            }
        }
        if let Some(i) = layer
            .attributes
            .iter()
            .position(|a| !a.min_zoom_by_area.is_empty())
        {
            return Err(format!(
                "attribute[{i}].min_zoom_by_area is not allowed in a line layer"
            ));
        }
    }
    Ok(())
}
