// Ingest works on grid-step Pos; the bake on GridXY in the unit's frame; output is i32 tile coordinates.

mod clip;
mod cut;
mod dp;
mod interior;
mod snap;
mod types;
mod union;
mod valid;

pub use clip::{clip_close, clip_lines};
pub use cut::{CutPiece, CutScratch, Part, cut};
pub use dp::{DpScratch, dp_keep};
pub use interior::{InteriorScratch, holds_cell, interior_nodes};
pub use snap::{snap, snap_lines, snap_xy};
pub use types::{Chain, Lines, PiecesInRegion, RingGroups, Rings};
pub use union::union;
pub use valid::is_valid;
