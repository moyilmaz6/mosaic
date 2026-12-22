use mosaic::{Bubble, Curve, Glow, GlowStop, Image, Marker, MarkerShape, Pin};

// Per marker in `numbers`: lon, lat, size (NaN: its own), heading (NaN: none), radius, outline width, fill, outline (0xRRGGBBAA), flags.
pub const MARKER_NUMBERS: usize = 9;
// Flags: the shape in the low two bits (0 image, 1 model, 2 circle), then 4 in metres, 8 glides.
pub const MARKER_METRES: u32 = 4;
pub const MARKER_GLIDES: u32 = 8;
// Per glow in `numbers`: lon, lat, size, brightness, colour (0xRRGGBBAA).
pub const GLOW_NUMBERS: usize = 5;
// Per pin in `flags`.
pub const PIN_GROUPS: u8 = 1;
pub const PIN_QUIET: u8 = 2;

// A curve as `Feel` writes one, five numbers, or none for no numbers.
pub fn curve_from_numbers(numbers: &[f64]) -> Result<Option<Curve>, String> {
    match <[f64; 5]>::try_from(numbers) {
        _ if numbers.is_empty() => Ok(None),
        Ok(n) => Curve::from_numbers(n)
            .map(Some)
            .ok_or_else(|| format!("camera: the curve {n:?} is not a curve")),
        Err(_) => Err(format!(
            "camera: a curve is five numbers, not {}",
            numbers.len()
        )),
    }
}

// Splits UTF-8 at its end offsets; every byte belongs to exactly one string.
pub fn split(bytes: &[u8], ends: &[u32]) -> Result<Vec<String>, String> {
    let mut start = 0;
    let mut out = Vec::with_capacity(ends.len());
    for &end in ends {
        let end = end as usize;
        let Some(part) = bytes.get(start..end) else {
            return Err(format!(
                "the string ends go back or past the {} bytes",
                bytes.len()
            ));
        };
        out.push(String::from_utf8_lossy(part).into_owned());
        start = end;
    }
    match bytes.len() - start {
        0 => Ok(out),
        extra => Err(format!("{extra} bytes follow the last string")),
    }
}

pub fn text_len(ends: &[u32]) -> usize {
    ends.last().map_or(0, |&end| end as usize)
}

pub fn pixels_len(sizes: &[u32]) -> Result<usize, String> {
    sizes
        .as_chunks::<2>()
        .0
        .iter()
        .try_fold(0usize, |sum, &[w, h]| sum.checked_add(bytes_of(w, h)?))
        .ok_or_else(|| "images: their sizes overflow".to_owned())
}

// `count` images: names with their ends, sizes, anchors, margins (top, left, bottom, right in points), widths in points (NaN: its own pixels), then every image's pixels in turn.
#[allow(clippy::too_many_arguments)]
pub fn images_from_columns(
    count: usize,
    names: &[u8],
    name_ends: &[u32],
    sizes: &[u32],
    anchors: &[f32],
    margins: &[f32],
    widths: &[f32],
    pixels: &[u8],
) -> Result<Vec<(String, Image)>, String> {
    let names = split(names, name_ends).map_err(|e| format!("images: {e}"))?;
    let pairs = count.checked_mul(2);
    if names.len() != count
        || Some(sizes.len()) != pairs
        || Some(anchors.len()) != pairs
        || Some(margins.len()) != count.checked_mul(4)
        || widths.len() != count
    {
        return Err(format!(
            "images: {count} images, but {} names, {} sizes, {} anchors, {} margins and {} widths",
            names.len(),
            sizes.len() / 2,
            anchors.len() / 2,
            margins.len() / 4,
            widths.len()
        ));
    }
    let mut start = 0usize;
    let mut images = Vec::with_capacity(count);
    for ((((name, &[width, height]), &anchor), &margin), &size) in names
        .into_iter()
        .zip(sizes.as_chunks::<2>().0)
        .zip(anchors.as_chunks::<2>().0)
        .zip(margins.as_chunks::<4>().0)
        .zip(widths)
    {
        let Some(end) = bytes_of(width, height).and_then(|len| start.checked_add(len)) else {
            return Err(format!("images: {name:?}: {width} by {height} overflows"));
        };
        let Some(own) = pixels.get(start..end) else {
            return Err(format!(
                "images: {name:?}: the pixels end at byte {}, before {end}",
                pixels.len()
            ));
        };
        images.push((
            name,
            Image {
                width,
                height,
                pixels: own.to_vec(),
                anchor,
                margin,
                size: Some(size).filter(|s| !s.is_nan()),
            },
        ));
        start = end;
    }
    match pixels.len() - start {
        0 => Ok(images),
        extra => Err(format!("images: {extra} bytes follow the last image")),
    }
}

// `count` pins as columns; an empty picture name, title, detail or accessibility label means the pin has none; `scales` 1 draws a picture at its size; `flags` as `PIN_GROUPS` and `PIN_QUIET`; `smaller` holds every pin's names in turn, `smaller_counts` of them each.
#[allow(clippy::too_many_arguments)]
pub fn pins_from_columns(
    count: usize,
    ids: &[u8],
    id_ends: &[u32],
    lon: &[f64],
    lat: &[f64],
    images: &[u8],
    image_ends: &[u32],
    pictures: &[u8],
    picture_ends: &[u32],
    titles: &[u8],
    title_ends: &[u32],
    details: &[u8],
    detail_ends: &[u32],
    importance: &[f32],
    scales: &[f32],
    flags: &[u8],
    labels: &[u8],
    label_ends: &[u32],
    smaller: &[u8],
    smaller_ends: &[u32],
    smaller_counts: &[u32],
) -> Result<Vec<Pin>, String> {
    let text = |bytes, ends| split(bytes, ends).map_err(|e| format!("pins: {e}"));
    let (ids, images, pictures, titles, details, labels, smaller) = (
        text(ids, id_ends)?,
        text(images, image_ends)?,
        text(pictures, picture_ends)?,
        text(titles, title_ends)?,
        text(details, detail_ends)?,
        text(labels, label_ends)?,
        text(smaller, smaller_ends)?,
    );
    let lens = [
        ids.len(),
        lon.len(),
        lat.len(),
        images.len(),
        pictures.len(),
        titles.len(),
        details.len(),
        importance.len(),
        scales.len(),
        flags.len(),
        labels.len(),
        smaller_counts.len(),
    ];
    if lens.iter().any(|&len| len != count) {
        return Err(format!(
            "pins: {count} pins, but columns of {lens:?} for ids, lon, lat, images, pictures, titles, details, importance, scales, flags, labels and smaller counts"
        ));
    }
    let named: usize = smaller_counts.iter().map(|&n| n as usize).sum();
    if named != smaller.len() {
        return Err(format!(
            "pins: the counts add to {named} smaller images, but {} are named",
            smaller.len()
        ));
    }
    let control = |text: &String| text.chars().any(char::is_control);
    if let Some(id) = ids.iter().find(|id| control(id)) {
        return Err(format!("pins: the id {id:?} has a control character"));
    }
    for (what, texts) in [("title", &titles), ("detail", &details)] {
        if let Some(i) = texts.iter().position(control) {
            return Err(format!(
                "pins: the {what} of pin {:?} has a control character",
                ids[i]
            ));
        }
    }
    let mut smaller = smaller.into_iter();
    let pins = ids
        .into_iter()
        .zip(images)
        .zip(pictures)
        .zip(titles.into_iter().zip(details))
        .zip(lon.iter().zip(lat))
        .zip(importance.iter().zip(scales).zip(flags).zip(labels))
        .zip(smaller_counts)
        .map(
            |(
                (
                    ((((id, image), picture), (title, detail)), (&lon, &lat)),
                    (((&importance, &scale), &flags), label),
                ),
                &count,
            )| {
                Pin {
                    id,
                    lon,
                    lat,
                    image,
                    picture: Some(picture).filter(|p| !p.is_empty()),
                    title: Some(title).filter(|t| !t.is_empty()),
                    detail: Some(detail).filter(|d| !d.is_empty()),
                    quiet: flags & PIN_QUIET != 0,
                    importance,
                    accessibility_label: Some(label).filter(|l| !l.is_empty()),
                    scale,
                    groups: flags & PIN_GROUPS != 0,
                    smaller: smaller.by_ref().take(count as usize).collect(),
                }
            },
        )
        .collect();
    Ok(pins)
}

// `count` markers: ids, image or model names (empty for a circle), accessibility labels (empty: none), `MARKER_NUMBERS` numbers each.
#[allow(clippy::too_many_arguments)]
pub fn markers_from_columns(
    count: usize,
    ids: &[u8],
    id_ends: &[u32],
    names: &[u8],
    name_ends: &[u32],
    labels: &[u8],
    label_ends: &[u32],
    numbers: &[f64],
) -> Result<Vec<Marker>, String> {
    let text = |bytes, ends| split(bytes, ends).map_err(|e| format!("markers: {e}"));
    let (ids, names, labels) = (
        text(ids, id_ends)?,
        text(names, name_ends)?,
        text(labels, label_ends)?,
    );
    let lens = [ids.len(), names.len(), labels.len()];
    if lens.iter().any(|&len| len != count)
        || Some(numbers.len()) != count.checked_mul(MARKER_NUMBERS)
    {
        return Err(format!(
            "markers: {count} markers, but columns of {lens:?} for ids, names and labels, and {} numbers",
            numbers.len()
        ));
    }
    let mut out = Vec::with_capacity(count);
    for (((id, name), label), n) in ids
        .into_iter()
        .zip(names)
        .zip(labels)
        .zip(numbers.as_chunks::<MARKER_NUMBERS>().0)
    {
        if id.chars().any(char::is_control) {
            return Err(format!("markers: the id {id:?} has a control character"));
        }
        let flags = n[8] as u32;
        let colour =
            |v| colour_of(v).ok_or_else(|| format!("markers: {id:?}: {v} is not a colour"));
        let shape = match flags & 3 {
            0 => MarkerShape::Image(name),
            1 => MarkerShape::Model(name),
            _ => MarkerShape::Circle {
                radius: n[4],
                fill: colour(n[6])?,
                outline: colour(n[7])?,
                outline_width: n[5],
            },
        };
        out.push(Marker {
            id,
            lon: n[0],
            lat: n[1],
            shape,
            size: Some(n[2]).filter(|s| !s.is_nan()),
            metres: flags & MARKER_METRES != 0,
            heading: Some(n[3]).filter(|h| !h.is_nan()),
            glides: flags & MARKER_GLIDES != 0,
            accessibility_label: Some(label).filter(|l| !l.is_empty()),
        });
    }
    Ok(out)
}

// `count` glows: ids, and `GLOW_NUMBERS` numbers each.
pub fn glows_from_columns(
    count: usize,
    ids: &[u8],
    id_ends: &[u32],
    numbers: &[f64],
) -> Result<Vec<Glow>, String> {
    let ids = split(ids, id_ends).map_err(|e| format!("glows: {e}"))?;
    if ids.len() != count || Some(numbers.len()) != count.checked_mul(GLOW_NUMBERS) {
        return Err(format!(
            "glows: {count} glows, but {} ids and {} numbers",
            ids.len(),
            numbers.len()
        ));
    }
    ids.into_iter()
        .zip(numbers.as_chunks::<GLOW_NUMBERS>().0)
        .map(|(id, &[lon, lat, size, brightness, colour])| {
            let colour = colour_of(colour)
                .ok_or_else(|| format!("glows: {id:?}: {colour} is not a colour"))?;
            Ok(Glow {
                id,
                lon,
                lat,
                colour,
                size,
                brightness,
            })
        })
        .collect()
}

// Zoom and scale pairs.
pub fn glow_scale_from_numbers(numbers: &[f64]) -> Result<Vec<GlowStop>, String> {
    match numbers.as_chunks::<2>() {
        (pairs, []) => Ok(pairs
            .iter()
            .map(|&[zoom, scale]| GlowStop { zoom, scale })
            .collect()),
        _ => Err(format!(
            "glows: a scale is zoom and scale pairs, not {} numbers",
            numbers.len()
        )),
    }
}

// Models by name: names with their ends, then each file's bytes with their ends.
pub fn models_from_columns(
    names: &[u8],
    name_ends: &[u32],
    bytes: &[u8],
    byte_ends: &[u32],
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let names = split(names, name_ends).map_err(|e| format!("models: {e}"))?;
    if names.len() != byte_ends.len() {
        return Err(format!(
            "models: {} names but {} files",
            names.len(),
            byte_ends.len()
        ));
    }
    let mut start = 0;
    let mut out = Vec::with_capacity(names.len());
    for (name, &end) in names.into_iter().zip(byte_ends) {
        let Some(file) = bytes.get(start..end as usize) else {
            return Err(format!("models: {name:?}: the bytes end before {end}"));
        };
        out.push((name, file.to_vec()));
        start = end as usize;
    }
    Ok(out)
}

// An empty image means no bubble; otherwise the digits are ten names, for 0 to 9; an empty label is none.
pub fn bubble_from_columns(
    image: String,
    digits: &[u8],
    digit_ends: &[u32],
    label: String,
) -> Result<Option<Bubble>, String> {
    if image.is_empty() {
        return Ok(None);
    }
    let digits = split(digits, digit_ends).map_err(|e| format!("bubble: {e}"))?;
    let n = digits.len();
    let digits = <[String; 10]>::try_from(digits)
        .map_err(|_| format!("bubble: it needs ten digit names, not {n}"))?;
    Ok(Some(Bubble {
        image,
        digits,
        label: Some(label).filter(|l| !l.is_empty()),
    }))
}

// 0xRRGGBBAA.
fn colour_of(v: f64) -> Option<[u8; 4]> {
    let whole = v.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&v);
    whole.then(|| (v as u32).to_be_bytes())
}

fn bytes_of(width: u32, height: u32) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_refuse_bad_input_without_panicking() {
        assert!(split(b"abcdef", &[4, 2, 6]).is_err());
        assert!(split(b"abc", &[2, 9]).is_err());
        assert!(split(b"abcdef", &[2, 4]).is_err());
        assert_eq!(split(b"abcd", &[1, 1, 4]).unwrap(), ["a", "", "bcd"]);

        let one = [1u8; 4];
        assert!(
            images_from_columns(
                1,
                b"a",
                &[1],
                &[u32::MAX, u32::MAX],
                &[0.5; 2],
                &[0.0; 4],
                &[f32::NAN],
                &one
            )
            .is_err()
        );
        assert!(pixels_len(&[u32::MAX, u32::MAX, 1, 1]).is_err());
        assert!(
            images_from_columns(
                1,
                b"a",
                &[1],
                &[2, 2],
                &[0.5; 2],
                &[0.0; 4],
                &[f32::NAN],
                &one
            )
            .is_err()
        );
        assert!(
            images_from_columns(
                1,
                b"a",
                &[1],
                &[1, 1],
                &[0.5; 2],
                &[0.0; 4],
                &[f32::NAN],
                &[1; 8]
            )
            .is_err()
        );
        assert!(
            images_from_columns(
                2,
                b"a",
                &[1],
                &[1, 1],
                &[0.5; 2],
                &[0.0; 4],
                &[f32::NAN],
                &one
            )
            .is_err()
        );
        assert!(
            images_from_columns(
                1,
                b"a",
                &[1],
                &[1, 1, 1, 1],
                &[0.5; 2],
                &[0.0; 4],
                &[f32::NAN],
                &one
            )
            .is_err()
        );
        assert!(
            images_from_columns(1, b"a", &[1], &[1, 1], &[0.5], &[0.0; 4], &[f32::NAN], &one)
                .is_err()
        );
        assert!(images_from_columns(usize::MAX, b"", &[], &[], &[], &[], &[], &[]).is_err());
        assert_eq!(
            images_from_columns(
                1,
                b"a",
                &[1],
                &[1, 1],
                &[0.5; 2],
                &[0.0; 4],
                &[f32::NAN],
                &one
            )
            .unwrap()
            .len(),
            1
        );

        let pins = |count, lon: &[f64]| {
            pins_from_columns(
                count,
                b"ab",
                &[1, 2],
                lon,
                &[0.0; 2],
                b"kk",
                &[1, 2],
                b"",
                &[0, 0],
                b"",
                &[0, 0],
                b"",
                &[0, 0],
                &[1.0; 2],
                &[1.0; 2],
                &[1; 2],
                b"",
                &[0, 0],
                b"",
                &[],
                &[0, 0],
            )
        };
        assert!(pins(3, &[0.0; 2]).is_err());
        assert!(pins(2, &[0.0; 3]).is_err());
        assert!(
            pins_from_columns(
                1,
                b"a",
                &[1],
                &[0.0],
                &[0.0],
                b"k",
                &[2],
                b"",
                &[0],
                b"",
                &[0],
                b"",
                &[0],
                &[1.0],
                &[1.0],
                &[1],
                b"",
                &[0],
                b"",
                &[],
                &[0]
            )
            .is_err()
        );
        let pins = pins(2, &[0.0; 2]).unwrap();
        assert_eq!(pins.len(), 2);
        assert!(pins.iter().all(|p| p.picture.is_none()));

        assert!(bubble_from_columns("b".into(), b"0123", &[1, 2, 3, 4], String::new()).is_err());
        assert!(bubble_from_columns("b".into(), b"01", &[2, 1], String::new()).is_err());
        assert!(
            bubble_from_columns(String::new(), b"x", &[9], String::new())
                .unwrap()
                .is_none()
        );
    }
}
