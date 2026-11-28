#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("manifest: {0}")]
    Manifest(#[from] serde_json::Error),
    #[error("manifest grid is {found}, expected {expected}")]
    ManifestGrid { found: u32, expected: u32 },
    #[error(
        "manifest layer {layer}: {classes} classes (at most 256) and zooms {min_zoom} to {max_zoom}"
    )]
    ManifestLayer {
        layer: String,
        classes: usize,
        min_zoom: u8,
        max_zoom: u8,
    },
    #[error("manifest layer {layer}: view class {class} is not in its class list")]
    ViewClass { layer: String, class: String },
    #[error(
        "manifest layer {layer}: view class {view} shows as {target}, which is not a plain class of the layer"
    )]
    ViewTarget {
        layer: String,
        view: String,
        target: String,
    },
    #[error("manifest view {country}: table for {layer}, which is not a layer with view classes")]
    ViewLayer { country: String, layer: String },
    #[error(
        "manifest view {country}, layer {layer}: {class} is either a view class with no entry or not a view class"
    )]
    ViewEntries {
        country: String,
        layer: String,
        class: String,
    },
    #[error(
        "manifest view {country}, layer {layer}: view class {view} shows as {target}, which is not a plain class of the layer"
    )]
    ViewShows {
        country: String,
        layer: String,
        view: String,
        target: String,
    },
    #[error("bad tile mark")]
    Mark,
    #[error("version {found}, expected {expected}")]
    Version { found: u32, expected: u32 },
    #[error("bake stamp {found}, manifest has {expected}")]
    Stamp { found: u64, expected: u64 },
    #[error("tile is cut short")]
    Truncated,
    #[error("deflate: {0}")]
    Inflate(#[from] std::io::Error),
    #[error("unpacked size {unpacked} is more than Deflate makes of {packed} bytes")]
    Oversize { unpacked: u32, packed: usize },
    #[error("unpacked size {found}, header says {expected}")]
    UnpackedSize { found: u64, expected: u32 },
    #[error("bytes left after the last layer")]
    Trailing,
    #[error("a count does not fit its width")]
    TooLarge,
    #[error("layer index {index} is not in the manifest, or not above the one before")]
    LayerIndex { index: u16 },
    #[error("layer {layer}: the tile's arrays are not of the manifest's kind")]
    Kind { layer: String },
    #[error("layer {layer}: corner, class and triangle counts disagree")]
    Counts { layer: String },
    #[error(
        "layer {layer}: triangle {triangle} uses corner {index}, outside the {corners} corners"
    )]
    IndexRange {
        layer: String,
        triangle: usize,
        index: u32,
        corners: usize,
    },
    #[error("layer {layer}: corner {corner} at ({x}, {y}) is off the grid")]
    OffGrid {
        layer: String,
        corner: usize,
        x: u16,
        y: u16,
    },
    #[error("layer {layer}: corner {corner} has class {class}, outside the list")]
    Class {
        layer: String,
        corner: usize,
        class: u32,
    },
    #[error("layer {layer}: triangle {triangle} has no area")]
    Flat { layer: String, triangle: usize },
    #[error("layer {layer}: triangle {triangle} is wound the wrong way")]
    Winding { layer: String, triangle: usize },
    #[error("layer {layer}: point {point}: {fault}")]
    Line {
        layer: String,
        point: usize,
        fault: LineFault,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LineFault {
    #[error("at ({x}, {y}), off the grid")]
    OffGrid { x: u16, y: u16 },
    #[error("class {0}, outside the list")]
    Class(u8),
    #[error("end bits {0:#04b} do not open, continue or close a line here")]
    Ends(u8),
    #[error("a line of one point")]
    Short,
    #[error("a cut at ({x}, {y}), off the tile border")]
    CutInside { x: u16, y: u16 },
    #[error("equal to the point before")]
    Repeat,
    #[error("along {along} is below the {before} before it")]
    Backwards { along: u32, before: u32 },
    #[error("class or level differs from the line's first point")]
    Mixed,
    #[error("level {level}, class {class} opens a line below the line before it")]
    Order { level: i16, class: u8 },
}

#[derive(Debug, thiserror::Error)]
pub enum SeamError {
    #[error("layer {layer}: an edge on the seam joins corners of two classes at {at}")]
    MixedClass { layer: String, at: u16 },
    #[error("layer {layer}: class {class} covers the seam differently on the two tiles at {at}")]
    Coverage {
        layer: String,
        class: String,
        at: u16,
    },
    #[error(
        "layer {layer}: a {class} line at level {level} with along {along} is cut at {at} on the seam on one tile only"
    )]
    Line {
        layer: String,
        class: String,
        level: i16,
        at: u16,
        along: u32,
    },
    #[error(
        "layer {layer}: a {class} line at level {level} with along {along} is cut at the corner with no partner"
    )]
    Corner {
        layer: String,
        class: String,
        level: i16,
        along: u32,
    },
}
