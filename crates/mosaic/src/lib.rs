// Draws Tessera tiles on one sphere; the host hands it the device, the bytes and the style.

use std::sync::atomic::{AtomicU64, Ordering};

mod camera;
mod change;
mod crowd;
mod feel;
mod globe;
mod glows;
mod gpu;
mod groups;
mod labels;
mod landmarks;
mod light;
mod look;
mod map;
mod markers;
mod model;
mod pictures;
mod pins;
mod relief;
mod source;
mod style;
mod text;
mod vec;
#[cfg(target_arch = "wasm32")]
mod wire;
mod work;

pub use camera::{Bounds, Camera, Limits, Region, View, points};
pub use feel::{Curve, Ease, Feel, TILT_STOPS, TiltStop, Tilts};
pub use globe::TileKey;
pub use glows::{Glow, GlowError, GlowStop};
pub use labels::Stats;
pub use map::{Accessed, Accessible, Map, Raised};
pub use markers::{Marker, MarkerError, MarkerShape};
pub use model::{ModelError, check_model};
pub use pins::{Bubble, Image, Picked, Pin, PinError};
pub use source::{Part, Range, Wanted};
pub use style::{LookFiles, StyleError, look_files};
pub use tessera::Credit;
pub use text::{Ask, DeviceAsk, DeviceFont, FaceInfo, FontData, LookFile, covers, faces};
#[cfg(target_arch = "wasm32")]
pub use work::{HostJob, HostWorker};

// What a report is about, so an app tells a tile failure from a bad pin without reading text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReportKind {
    Tiles,
    Look,
    View,
    Languages,
    Camera,
    Pins,
    Markers,
    Glows,
    Gpu,
    Map,
}

impl ReportKind {
    pub fn name(self) -> &'static str {
        match self {
            ReportKind::Tiles => "tiles",
            ReportKind::Look => "look",
            ReportKind::View => "view",
            ReportKind::Languages => "languages",
            ReportKind::Camera => "camera",
            ReportKind::Pins => "pins",
            ReportKind::Markers => "markers",
            ReportKind::Glows => "glows",
            ReportKind::Gpu => "gpu",
            ReportKind::Map => "map",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Report {
    #[error("archive: {0}")]
    Archive(String),
    #[error("style: {0}")]
    Style(StyleError),
    #[error("view {0}: the tileset has no table for it, so no view is drawn")]
    View(String),
    #[error("tile {}/{}/{}: {error}", key.z, key.x, key.y)]
    Tile { key: TileKey, error: String },
    #[error("gpu: {0}")]
    Gpu(String),
    #[error("pins: {0}")]
    Pins(PinError),
    // A missing font, a font that is not one, a script no font draws, a missing icon.
    #[error("text: {0}")]
    Text(String),
    // A missing model file or one outside the read subset: its name, then why.
    #[error("model {0}")]
    Model(String),
    #[error("camera: {0}")]
    Camera(String),
    #[error("markers: {0}")]
    Markers(MarkerError),
    #[error("glows: {0}")]
    Glows(GlowError),
    #[error("map: {0}")]
    Map(String),
}

impl Report {
    pub fn kind(&self) -> ReportKind {
        match self {
            Report::Archive(_) | Report::Tile { .. } => ReportKind::Tiles,
            Report::Style(_) | Report::Text(_) | Report::Model(_) => ReportKind::Look,
            Report::View(_) => ReportKind::View,
            Report::Gpu(_) => ReportKind::Gpu,
            Report::Pins(_) => ReportKind::Pins,
            Report::Camera(_) => ReportKind::Camera,
            Report::Markers(_) => ReportKind::Markers,
            Report::Glows(_) => ReportKind::Glows,
            Report::Map(_) => ReportKind::Map,
        }
    }
}

// Unique in the process, so a reply to an ask of an older archive, look or map is never taken.
pub(crate) fn generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// WebGL2's limits and no optional features, but the adapter's largest 2D texture.
pub fn device_descriptor(adapter: &wgpu::Limits) -> wgpu::DeviceDescriptor<'static> {
    let floor = wgpu::Limits::downlevel_webgl2_defaults();
    wgpu::DeviceDescriptor {
        label: Some("mosaic"),
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: adapter.max_texture_dimension_2d,
            ..floor
        },
        ..Default::default()
    }
}
