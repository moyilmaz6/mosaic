#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("manifest: {0}")]
    Manifest(#[from] serde_json::Error),
    #[error("manifest grid is {found}, expected {expected}")]
    ManifestGrid { found: u32, expected: u32 },
    #[error(
        "manifest layer {layer}: {classes} classes (at most 256 outside a model layer) and zooms {min_zoom} to {max_zoom}"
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
    #[error(
        "manifest layer {layer}: spacing_px {spacing_px} is only for label layers, from 1 to 768"
    )]
    ManifestSpacing { layer: String, spacing_px: u16 },
    #[error(
        "manifest layer {layer}: cells {cells:?}, which a relief layer needs as a power of two up to 256, with no classes, and no other layer has"
    )]
    ManifestCells { layer: String, cells: Option<u16> },
    #[error("manifest has {found} languages (at most 255)")]
    ManifestLanguages { found: usize },
    #[error("manifest credit {text:?} with link {link:?}: needs a text and an https link")]
    ManifestCredit { text: String, link: String },
    #[error("bad tile mark")]
    Mark,
    #[error("map format {found}, but this version of Mosaic reads only format {expected}")]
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
    #[error("layer {layer}: candidate {candidate}: {fault}")]
    Label {
        layer: String,
        candidate: usize,
        fault: LabelFault,
    },
    #[error("layer {layer}: corner {corner}: {fault}")]
    Volume {
        layer: String,
        corner: usize,
        fault: VolumeFault,
    },
    #[error("layer {layer}: row {row}: {fault}")]
    Model {
        layer: String,
        row: usize,
        fault: ModelFault,
    },
}

// A triangle fault names the triangle's first corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VolumeFault {
    #[error("a triangle index is outside the corners")]
    Index,
    #[error("at ({x}, {y}), off the tile")]
    OffTile { x: u16, y: u16 },
    #[error("class {0}, outside the list")]
    Class(u16),
    #[error("base {base} is not below top {top}")]
    Height { base: u16, top: u16 },
    #[error("wall {0}, neither 0 nor 1")]
    Wall(u16),
    #[error("a wall on the last corner")]
    Last,
    #[error("a wall to a corner at the same place, or of another class, base or top")]
    WallEdge,
    #[error("a flat triangle, or one wound the other way")]
    Flat,
    #[error("a triangle whose corners differ in class, base or top")]
    Mixed,
    #[error("a wall that is not a directed edge of a roof triangle of its volume")]
    Outward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModelFault {
    #[error("at ({x}, {y}), off the tile")]
    OffTile { x: u16, y: u16 },
    #[error("model {0}, outside the list")]
    Model(u32),
    #[error("size {0}, outside 1 to 255")]
    Size(u16),
    #[error("not after the row before in model, y, x order")]
    Order,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LabelFault {
    #[error("{found} text columns, expected {expected}")]
    Columns { found: usize, expected: usize },
    #[error("{0} candidates, above the most a layer holds")]
    TooMany(usize),
    #[error("at ({x}, {y}), off the tile")]
    OffTile { x: i16, y: i16 },
    #[error("not after the candidate before it in rank, then id order")]
    Order,
    #[error("id {0} is used twice")]
    Duplicate(u64),
    #[error("a path of {0} point(s)")]
    PathLength(u16),
    #[error("path of {points} points runs past the {available} left")]
    PathRuns { points: u16, available: usize },
    #[error("paths hold {found} points, the candidates count {expected}")]
    PathTotal { found: usize, expected: usize },
    #[error("the anchor is not a point of its path")]
    Anchor,
    #[error("a path point equal to the one before")]
    Repeat,
    #[error("class {0}, outside the list")]
    Class(u8),
    #[error("language {0}, neither below the manifest's count nor unknown")]
    Language(u8),
    #[error("column {column}: {at} indices, {ends} ends")]
    ColumnCounts {
        column: usize,
        at: usize,
        ends: usize,
    },
    #[error("column {column}: index {index} is not above the one before, or not a candidate")]
    ColumnIndex { column: usize, index: u16 },
    #[error("the local name column does not hold every candidate")]
    LocalMissing,
    #[error("column {column}: ends are not rising, or do not end at the bytes' end")]
    Ends { column: usize },
    #[error("column {column}: an empty text")]
    Empty { column: usize },
    #[error("column {column}: a text that is not UTF-8")]
    Utf8 { column: usize },
    #[error("column {column}: a text with a control character")]
    Control { column: usize },
    #[error("column {column}: the same text as the local name")]
    SameAsLocal { column: usize },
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
    #[error(
        "layer {layer}: class {class} roofs cover the seam differently on the two tiles at {at}"
    )]
    Volume {
        layer: String,
        class: String,
        at: u16,
    },
    #[error(
        "layer {layer}: relief posts on the seam differ at {at}, or only one tile holds the layer"
    )]
    Relief { layer: u16, at: usize },
}
