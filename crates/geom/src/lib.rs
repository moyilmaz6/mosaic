// Ingest works on grid-step Pos; the bake on GridXY in the unit's frame; output is i32 tile coordinates.

mod clip;
mod cluster;
mod curve;
mod cut;
mod dp;
mod gap;
mod interior;
mod keep;
mod label;
mod smooth;
mod snap;
mod sweep;
mod tri;
mod types;
mod union;
mod valid;
mod vw;
mod winding;

pub use clip::{ClipScratch, Span, TileSquare, clip_close, clip_lines};
pub use cluster::{ClusterScratch, clusters};
pub use curve::{CellScratch, cut_cells};
pub use cut::{CutPiece, CutScratch, Part, cut, walk};
pub use gap::{Gap, GapScratch, close_gaps};
pub use interior::{InteriorScratch, holds_cell, interior_nodes};
pub use keep::{KeepRule, KeepScratch, keep_zooms};
pub use label::{LabelScratch, holds_point, label_anchor};
pub use smooth::{SmoothScratch, smooth};
pub use snap::{TileGrid, reduce_ring, snap, snap_lines, snap_xy};
pub use tri::{TriScratch, triangulate};
pub use types::{Chain, Chains, Lines, RingGroups, Rings};
pub use union::{Status, UnionScratch, union};
pub use valid::{ValidScratch, feature_valid, is_valid};
pub use winding::{WindingScratch, corner_windings, winding_at, winding_step};
