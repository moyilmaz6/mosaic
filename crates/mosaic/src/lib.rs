// Draws Tessera tiles on one sphere; the host hands it the device, the bytes and the style.

mod camera;
mod globe;
mod gpu;
mod map;
mod source;
mod style;
mod vec;

pub use camera::{Camera, MAX_ZOOM, View};
pub use globe::{MAX_LAT, TileKey};
pub use map::Map;
pub use source::Range;
pub use style::StyleError;

#[derive(Debug, thiserror::Error)]
pub enum Report {
    #[error("archive: {0}")]
    Archive(String),
    #[error("style: {0}")]
    Style(StyleError),
    #[error("tile {}/{}/{}: {error}", key.z, key.x, key.y)]
    Tile { key: TileKey, error: tessera::Error },
}

// The device every host asks for: WebGL2's limits and no optional features, on every backend.
pub fn device_descriptor() -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("mosaic"),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults(),
        ..Default::default()
    }
}
