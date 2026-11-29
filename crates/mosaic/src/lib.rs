// Draws Tessera tiles on one sphere; the host hands it the device, the bytes and the style.

mod camera;
mod globe;
mod gpu;
mod groups;
mod labels;
mod light;
mod look;
mod map;
mod model;
mod pictures;
mod pins;
mod relief;
mod source;
mod style;
mod text;
mod vec;

pub use camera::{Camera, MAX_TILT, MAX_ZOOM, View, max_tilt, points};
pub use globe::{MAX_LAT, TileKey};
pub use labels::Stats;
pub use map::{Map, Raised};
pub use pins::{Bubble, Image, Picked, Pin, PinError};
pub use source::Range;
pub use style::StyleError;
pub use text::{Ask, DeviceAsk, DeviceFont, FaceInfo, FontData, covers, faces};

#[derive(Debug, thiserror::Error)]
pub enum Report {
    #[error("archive: {0}")]
    Archive(String),
    #[error("style: {0}")]
    Style(StyleError),
    #[error("view {0}: the tileset has no table for it, so no view is drawn")]
    View(String),
    #[error("tile {}/{}/{}: {error}", key.z, key.x, key.y)]
    Tile { key: TileKey, error: tessera::Error },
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
}

pub fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// The device every host asks for: WebGL2's limits and no optional features, except the largest 2D texture, which is the adapter's.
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
