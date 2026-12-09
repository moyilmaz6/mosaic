use kiln_core::{
    BASE_LEVEL, DataType, DatasetId, Frame, GRID_STEPS, GeomKind, GersId, GridRect, GridXY, Node,
    Pos, WorldXY, project_pos, tiebreak,
};
use kiln_geom::{TileGrid, winding_step};
use kiln_profile::Models;
use kiln_store::{DatasetView, PartRole, PieceRow, Store};
use tessera::{ModelLayer, ModelRow, SIZE_ONE};

use crate::labels::on_tile;
use crate::points::turn_steps;
use crate::rule::EXTENT;
use crate::unit::{Probe, tile_frame};

// A model of `[[model]]`, keyed by `tiebreak(at)` so a node's rows are one key range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlacedRow {
    pub key: u64,
    pub at: Pos,
    pub turn: u16,
    pub model: u32,
    pub size: u16,
    pub min_zoom: u8,
}

// A model standing on buildings: the ids of every building it replaces.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Replace {
    pub model: String,
    pub at: [f64; 2],
    pub buildings: Vec<GersId>,
}

// The models layer: its rows in key order, and the buildings they stand on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub layer: u16,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub rows: Vec<PlacedRow>,
    pub replaces: Vec<Replace>,
    // The replaced buildings' ids in `GersId` Display form, sorted, each once.
    pub replaced: Vec<String>,
}

pub(crate) fn find(models: &Models, store: &Store, layer: u16) -> Placed {
    let buildings = store.dataset(DatasetId::new(DataType::Building, GeomKind::Polygon));
    let mut rows = Vec::with_capacity(models.placed.len());
    let mut replaces = Vec::new();
    for p in &models.placed {
        let mut at = project_pos(p.at[0], p.at[1]);
        at[0] = at[0].min(GRID_STEPS - 1);
        rows.push(PlacedRow {
            key: tiebreak(at),
            at,
            turn: turn_steps(p.turn),
            model: p.model,
            size: (p.size * f64::from(SIZE_ONE)).round() as u16,
            min_zoom: p.min_zoom,
        });
        let ids = buildings
            .as_ref()
            .map_or_else(Vec::new, |b| covering(b, at));
        if !ids.is_empty() {
            replaces.push(Replace {
                model: models.classes[p.model as usize].clone(),
                at: p.at,
                buildings: ids,
            });
        }
    }
    rows.sort_unstable_by_key(|r| (r.key, r.model, r.turn, r.size));
    let mut replaced: Vec<String> = replaces
        .iter()
        .flat_map(|r| r.buildings.iter().map(GersId::to_string))
        .collect();
    replaced.sort_unstable();
    replaced.dedup();
    Placed {
        layer,
        min_zoom: models.min_zoom,
        max_zoom: models.max_zoom,
        rows,
        replaces,
        replaced,
    }
}

impl Placed {
    pub fn at(&self, z: u8) -> bool {
        self.min_zoom <= z && z <= self.max_zoom
    }

    pub fn rows_in(&self, node: Node) -> &[PlacedRow] {
        let s = 2 * (31 - u32::from(node.z));
        let h = node.hilbert();
        let (lo, hi) = (h << s, (h + 1) << s);
        let start = self.rows.partition_point(|r| r.key < lo);
        let end = self.rows.partition_point(|r| r.key < hi);
        &self.rows[start..end]
    }

    pub fn unit(&self, tile: Node) -> Option<ModelLayer> {
        let frame = tile_frame(tile);
        let grid = TileGrid::new(tile, frame, EXTENT);
        let mut rows: Vec<ModelRow> = self
            .rows_in(tile)
            .iter()
            .filter(|r| r.min_zoom <= tile.z)
            .map(|r| {
                let p = frame.to_grid(WorldXY::from(r.at));
                ModelRow {
                    at: on_tile(grid.point(p)).map(|v| v as u16),
                    turn: r.turn,
                    model: r.model,
                    size: r.size,
                }
            })
            .collect();
        if rows.is_empty() {
            return None;
        }
        rows.sort_unstable_by_key(|r| (r.model, r.at[1], r.at[0], r.turn, r.size));
        Some(ModelLayer {
            layer: self.layer,
            rows,
        })
    }
}

// The buildings whose smallest outer ring holding `at` is the smallest of all such rings; all stored vertices count.
fn covering(buildings: &DatasetView<'_>, at: Pos) -> Vec<GersId> {
    let cell = Node::at(BASE_LEVEL, WorldXY::from(at));
    let h = cell.hilbert();
    let p = GridXY {
        x: at[0] as i32,
        y: at[1] as i32,
    };
    let corner = GridXY {
        x: (cell.x << 15) as i32,
        y: (cell.y << 15) as i32,
    };
    let probe = Probe::at(
        Frame { x: 0, y: 0 },
        GridRect {
            min_x: p.x,
            min_y: p.y,
            max_x: p.x + 1,
            max_y: p.y + 1,
        },
        i64::from(cell.x),
        cell.y,
    );
    let mut found: Vec<(f64, GersId)> = Vec::new();
    let mut hits: Vec<(u32, u32, usize)> = Vec::new();
    for view in &buildings.shards {
        for i in view.cell_span(h..h + 1) {
            let c = view.cell(i);
            hits.clear();
            for (k, piece) in c.pieces.iter().enumerate() {
                let outer =
                    view.parts(piece.feature)[piece.part as usize].role() == PartRole::Outer;
                let apart = piece.flags & PieceRow::WHOLE != 0 && !probe.meets(c.bbox[k]);
                if outer && !apart {
                    hits.push((piece.feature, piece.part, k));
                }
            }
            hits.sort_unstable();
            for ring in hits.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
                let (f, part, first) = ring[0];
                let w = i32::from(c.pieces[first].corner);
                let segments = ring
                    .iter()
                    .flat_map(|&(_, _, k)| probe.piece(&c, k).segments(true));
                if winding_step(w, corner, p, segments) > 0 {
                    let size = view.parts(f)[part as usize].size;
                    found.push((size, view.feature(f).id()));
                }
            }
        }
        for l in 0..=BASE_LEVEL {
            let first = cell.ancestor(l).hilbert() << (2 * u32::from(BASE_LEVEL - l));
            let (keys, rows) = view.interiors(first..first + 1);
            for (&key, row) in keys.iter().zip(rows) {
                let part = &view.parts(row.feature)[row.part as usize];
                if key & 0xff == u64::from(l) && part.role() == PartRole::Outer && row.winding > 0 {
                    found.push((part.size, view.feature(row.feature).id()));
                }
            }
        }
    }
    let Some(least) = found.iter().map(|f| f.0).min_by(f64::total_cmp) else {
        return Vec::new();
    };
    let mut ids: Vec<GersId> = found
        .into_iter()
        .filter(|f| f.0 == least)
        .map(|f| f.1)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    // A node's rows are exactly the rows whose point `Node::at` puts in it.
    #[test]
    fn rows_in_match_node_at() {
        let spots = [
            (12.4922, 41.8902),
            (12.4935, 41.8915),
            (-73.9857, 40.7484),
            (139.7454, 35.6586),
            (0.0, 0.0),
            (-179.99, -84.0),
        ];
        let mut rows: Vec<PlacedRow> = spots
            .iter()
            .map(|&(lon, lat)| {
                let at = project_pos(lon, lat);
                PlacedRow {
                    key: tiebreak(at),
                    at,
                    turn: 0,
                    model: 0,
                    size: 64,
                    min_zoom: 0,
                }
            })
            .collect();
        rows.sort_unstable_by_key(|r| r.key);
        let placed = Placed {
            layer: 0,
            min_zoom: 0,
            max_zoom: 30,
            rows,
            replaces: Vec::new(),
            replaced: Vec::new(),
        };
        for z in [0, 1, 5, 13, 15, 17, 22, 30] {
            for r in &placed.rows {
                let node = Node::at(z, WorldXY::from(r.at));
                let expected: Vec<&PlacedRow> = placed
                    .rows
                    .iter()
                    .filter(|o| Node::at(z, WorldXY::from(o.at)) == node)
                    .collect();
                let got: Vec<&PlacedRow> = placed.rows_in(node).iter().collect();
                assert_eq!(got, expected, "zoom {z}");
            }
        }
    }

    // A turn is stored in 1/65536 turns, wrapped into one turn; not finite is north.
    #[test]
    fn turn_steps_values() {
        assert_eq!(turn_steps(0.0), 0);
        assert_eq!(turn_steps(90.0), 16384);
        assert_eq!(turn_steps(180.0), 32768);
        assert_eq!(turn_steps(360.0), 0);
        assert_eq!(turn_steps(-90.0), 49152);
        assert_eq!(turn_steps(45.0), 8192);
        assert_eq!(turn_steps(359.999), 0);
        assert_eq!(turn_steps(f64::NAN), 0);
        assert_eq!(turn_steps(f64::INFINITY), 0);
    }
}
