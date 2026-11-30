use mosaic::{Bubble, Image, Marker, MarkerShape, Pin};

// Per marker in `numbers`: lon, lat, size (NaN: its own), heading, radius, outline width, then flags.
pub const MARKER_NUMBERS: usize = 7;
// Flags: the shape in the low two bits (0 image, 1 model, 2 circle), then 4 in metres, 8 glides.
pub const MARKER_METRES: u32 = 4;
pub const MARKER_GLIDES: u32 = 8;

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

// `count` images: names with their ends, sizes, anchors, then every image's pixels in turn.
pub fn images_from_columns(
    count: usize,
    names: &[u8],
    name_ends: &[u32],
    sizes: &[u32],
    anchors: &[f32],
    pixels: &[u8],
) -> Result<Vec<(String, Image)>, String> {
    let names = split(names, name_ends).map_err(|e| format!("images: {e}"))?;
    let pairs = count.checked_mul(2);
    if names.len() != count || Some(sizes.len()) != pairs || Some(anchors.len()) != pairs {
        return Err(format!(
            "images: {count} images, but {} names, {} sizes and {} anchors",
            names.len(),
            sizes.len() / 2,
            anchors.len() / 2
        ));
    }
    let mut start = 0usize;
    let mut images = Vec::with_capacity(count);
    for (name, (&[width, height], &anchor)) in names.into_iter().zip(
        sizes
            .as_chunks::<2>()
            .0
            .iter()
            .zip(anchors.as_chunks::<2>().0),
    ) {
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
            },
        ));
        start = end;
    }
    match pixels.len() - start {
        0 => Ok(images),
        extra => Err(format!("images: {extra} bytes follow the last image")),
    }
}

// `count` pins as columns; an empty picture name, title or accessibility label means the pin has none.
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
    importance: &[f32],
    labels: &[u8],
    label_ends: &[u32],
) -> Result<Vec<Pin>, String> {
    let text = |bytes, ends| split(bytes, ends).map_err(|e| format!("pins: {e}"));
    let (ids, images, pictures, titles, labels) = (
        text(ids, id_ends)?,
        text(images, image_ends)?,
        text(pictures, picture_ends)?,
        text(titles, title_ends)?,
        text(labels, label_ends)?,
    );
    let lens = [
        ids.len(),
        lon.len(),
        lat.len(),
        images.len(),
        pictures.len(),
        titles.len(),
        importance.len(),
        labels.len(),
    ];
    if lens.iter().any(|&len| len != count) {
        return Err(format!(
            "pins: {count} pins, but columns of {lens:?} for ids, lon, lat, images, pictures, titles, importance and labels"
        ));
    }
    let control = |text: &String| text.chars().any(char::is_control);
    if let Some(id) = ids.iter().find(|id| control(id)) {
        return Err(format!("pins: the id {id:?} has a control character"));
    }
    if let Some((i, _)) = titles.iter().enumerate().find(|(_, t)| control(t)) {
        return Err(format!(
            "pins: the title of pin {:?} has a control character",
            ids[i]
        ));
    }
    let pins = ids
        .into_iter()
        .zip(images)
        .zip(pictures)
        .zip(titles)
        .zip(lon.iter().zip(lat))
        .zip(importance.iter().zip(labels))
        .map(
            |(((((id, image), picture), title), (&lon, &lat)), (&importance, label))| Pin {
                id,
                lon,
                lat,
                image,
                picture: Some(picture).filter(|p| !p.is_empty()),
                title: Some(title).filter(|t| !t.is_empty()),
                importance,
                accessibility_label: Some(label).filter(|l| !l.is_empty()),
            },
        )
        .collect();
    Ok(pins)
}

// `count` markers: ids, their image or model names (empty for a circle), fill and outline colours as "#rrggbb" or
// "#rrggbbaa" (empty but for a circle), accessibility labels (empty: none), and `MARKER_NUMBERS` numbers each.
#[allow(clippy::too_many_arguments)]
pub fn markers_from_columns(
    count: usize,
    ids: &[u8],
    id_ends: &[u32],
    names: &[u8],
    name_ends: &[u32],
    fills: &[u8],
    fill_ends: &[u32],
    outlines: &[u8],
    outline_ends: &[u32],
    labels: &[u8],
    label_ends: &[u32],
    numbers: &[f64],
) -> Result<Vec<Marker>, String> {
    let text = |bytes, ends| split(bytes, ends).map_err(|e| format!("markers: {e}"));
    let (ids, names, fills, outlines, labels) = (
        text(ids, id_ends)?,
        text(names, name_ends)?,
        text(fills, fill_ends)?,
        text(outlines, outline_ends)?,
        text(labels, label_ends)?,
    );
    let lens = [
        ids.len(),
        names.len(),
        fills.len(),
        outlines.len(),
        labels.len(),
    ];
    if lens.iter().any(|&len| len != count)
        || Some(numbers.len()) != count.checked_mul(MARKER_NUMBERS)
    {
        return Err(format!(
            "markers: {count} markers, but columns of {lens:?} for ids, names, fills, outlines and labels, and {} numbers",
            numbers.len()
        ));
    }
    let mut out = Vec::with_capacity(count);
    for ((((id, name), (fill, outline)), label), n) in ids
        .into_iter()
        .zip(names)
        .zip(fills.into_iter().zip(outlines))
        .zip(labels)
        .zip(numbers.as_chunks::<MARKER_NUMBERS>().0)
    {
        if id.chars().any(char::is_control) {
            return Err(format!("markers: the id {id:?} has a control character"));
        }
        let flags = n[6] as u32;
        let colour = |text: &str| {
            colour(text)
                .ok_or_else(|| format!("markers: {id:?}: {text:?} is not #rrggbb or #rrggbbaa"))
        };
        let shape = match flags & 3 {
            0 => MarkerShape::Image(name),
            1 => MarkerShape::Model(name),
            _ => MarkerShape::Circle {
                radius: n[4],
                fill: colour(&fill)?,
                outline: colour(&outline)?,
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
            heading: n[3],
            glides: flags & MARKER_GLIDES != 0,
            accessibility_label: Some(label).filter(|l| !l.is_empty()),
        });
    }
    Ok(out)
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

fn colour(text: &str) -> Option<[u8; 4]> {
    let hex = text.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([
        byte(0)?,
        byte(2)?,
        byte(4)?,
        if hex.len() == 8 { byte(6)? } else { 255 },
    ])
}

// An empty image means no bubble; otherwise the digits are ten names, for 0 to 9.
pub fn bubble_from_columns(
    image: String,
    digits: &[u8],
    digit_ends: &[u32],
) -> Result<Option<Bubble>, String> {
    if image.is_empty() {
        return Ok(None);
    }
    let digits = split(digits, digit_ends).map_err(|e| format!("bubble: {e}"))?;
    let n = digits.len();
    let digits = <[String; 10]>::try_from(digits)
        .map_err(|_| format!("bubble: it needs ten digit names, not {n}"))?;
    Ok(Some(Bubble { image, digits }))
}

fn bytes_of(width: u32, height: u32) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The memory-safety contract at the Swift and Kotlin boundaries: bad columns are refused, never a panic.
    #[test]
    fn columns_refuse_bad_input_without_panicking() {
        assert!(split(b"abcdef", &[4, 2, 6]).is_err());
        assert!(split(b"abc", &[2, 9]).is_err());
        assert!(split(b"abcdef", &[2, 4]).is_err());
        assert_eq!(split(b"abcd", &[1, 1, 4]).unwrap(), ["a", "", "bcd"]);

        let one = [1u8; 4];
        assert!(
            images_from_columns(1, b"a", &[1], &[u32::MAX, u32::MAX], &[0.5; 2], &one).is_err()
        );
        assert!(pixels_len(&[u32::MAX, u32::MAX, 1, 1]).is_err());
        assert!(images_from_columns(1, b"a", &[1], &[2, 2], &[0.5; 2], &one).is_err());
        assert!(images_from_columns(1, b"a", &[1], &[1, 1], &[0.5; 2], &[1; 8]).is_err());
        assert!(images_from_columns(2, b"a", &[1], &[1, 1], &[0.5; 2], &one).is_err());
        assert!(images_from_columns(1, b"a", &[1], &[1, 1, 1, 1], &[0.5; 2], &one).is_err());
        assert!(images_from_columns(1, b"a", &[1], &[1, 1], &[0.5], &one).is_err());
        assert!(images_from_columns(usize::MAX, b"", &[], &[], &[], &[]).is_err());
        assert_eq!(
            images_from_columns(1, b"a", &[1], &[1, 1], &[0.5; 2], &one)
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
                &[1.0; 2],
                b"",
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
                &[1.0],
                b"",
                &[0]
            )
            .is_err()
        );
        let pins = pins(2, &[0.0; 2]).unwrap();
        assert_eq!(pins.len(), 2);
        assert!(pins.iter().all(|p| p.picture.is_none()));

        assert!(bubble_from_columns("b".into(), b"0123", &[1, 2, 3, 4]).is_err());
        assert!(bubble_from_columns("b".into(), b"01", &[2, 1]).is_err());
        assert!(
            bubble_from_columns(String::new(), b"x", &[9])
                .unwrap()
                .is_none()
        );
    }
}
