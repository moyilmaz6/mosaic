# Step 1: follow-up

The one Follow-up pass for build step 1, after the review of `4995be9..86d1aa6`. MOY approved every item here on
27 November 2026: the edge-check rule and the date-line rule (with the table below), all review fixes, and all
eight tests. It serves `plans/step1.md` and `plans/step1-edges.md`.

## Agreed by MOY

| Trade-off | Effect of the edge-check and date-line rules |
| --- | --- |
| Efficiency | A handful of sub-pixel island halves kept at zooms 0 and 1; expected under 0.01% of tile bytes, measured |
| Performance | One re-ingest of both stores; bake time unchanged |
| Accuracy | The date line is exact by construction; the checker can no longer hide a real gap |
| Elegance | One rule at ingest; the checker's excuse carries a side per stretch |

## Rules

### The date line

- Cause: Overture splits a polygon at ±180 into separate rings. Kiln sizes each ring on its own
  (`crates/ingest/src/map.rs`, `polygon_feature`, `KeepZoom::from_area(ring.size, ..)`), so one half can fall
  under `min_size_px` while the other stays.
- Rule: a ring with a stored segment on the world edge (two consecutive stored vertices both at x = 0 or both at
  x = `GRID_STEPS`) is never dropped by size. Its holes follow it as today.
- The world edge is an edge like any other: the excuse below applies there too, and its stretches are counted apart
  from interior ones. See "Found while closing".

### The seam excuse

- Each on-edge stretch a tile records carries the side the stored polygon's interior lies on (from the stored
  ring's direction along the edge).
- On such a stretch, per layer and class: every side a stored boundary faces must be covered there; a side no
  stored boundary faces is not compared. Where boundaries face both sides the stretch is compared as any other.
- Everything else on a seam is compared exactly as before. `tessera::check_seam` stays unchanged.

## Fixes

Line numbers are at `86d1aa6`.

1. Seam excuse too broad: `crates/bake/src/seams.rs:299-398` (`excused`, `strip`), fed from
   `crates/bake/src/unit.rs:881-894` (`keep_edges`) and `crates/bake/src/chain.rs:333`. Build the two rules above.
2. Reference winding from interior records is parity, not signed: `crates/geom/src/interior.rs:137-145`,
   `crates/ingest/src/map.rs:345` on, `crates/bake/src/unit.rs:1475-1483`. Store a signed winding per interior
   node (`i8`, as `PieceRow.corner`; nodes only where it is not zero) and add that value instead of the role sign.
3. Decoder allocation: `crates/tessera/src/codec.rs:92-102` and `crates/pmtiles/src/format.rs:253-260`. Refuse an
   unpacked size above 1032 times the packed length (Deflate's own limit); cap the gzip output the same way.
4. A ring that touches itself at its first shown vertex is dropped: `crates/bake/src/chain.rs:407-419`
   (`Emit::end`), `crates/geom/src/clip.rs:632-661`, `698-706`. A closed chain never ends in points equal to its
   first.
5. Triangulation can lose area unnoticed: `crates/geom/src/tri.rs:504-525`, `220-227`, `488-490`. In `triangles()`
   (`crates/bake/src/unit.rs:567-588`) the triangles' summed area must equal the polygon's (outer less holes),
   exactly, in whole numbers; a difference is a bake error naming the tile.
6. Bake stamp: `crates/bake/src/lib.rs:205-208`. Hash the build id and every bake option (zoom range, bbox) with
   the store root and profile, so two different bakes never share a stamp.
7. A failed fetch is never retried: `tools/viewer/index.html` (the three `catch` blocks),
   `crates/mosaic/src/source.rs`, `crates/mosaic/src/map.rs:151-163`, `371`. Add `Map::fail(range)`, exported by
   `mosaic_web`, that clears the ask and any loading tile for that range; the viewer calls it from each catch.
8. More than 256 classes: `crates/mosaic/src/gpu.rs:9`. `Manifest::from_json` refuses a layer with more than 256
   classes or with `min_zoom` above `max_zoom`; Kiln's profile refuses the same at load.
9. `packed_len`: `crates/bake/src/task.rs:190-192` becomes `10 + 8 * corners + 4 * indices`.
10. A fallback parent paints over its finished children: `crates/mosaic/src/map.rs:255-283` (`choose`). Within a
    layer, draw a fallback parent before its children.
11. Dead code, removed: `gap.rs`, `close_gaps`, `bind::gap`, `rule.gap`, the merge gap branch at
    `crates/bake/src/unit.rs:1194-1204`, `Merge::Polygons`, `rule.ids` and `feature_ids` for shapes, and
    `Map::waiting` if nothing calls it. `line.rs` and `points.rs` stay.
12. Comments: one line at an API boundary whose behaviour is not clear from the code; the rest of the roughly 180
    comment lines the step added go, the header block of `crates/mosaic/src/shader.wgsl` included.
13. Viewer: on the Rome page the archive gets repeated `HEAD` requests that end aborted (273 requests after a
    short load). Find the cause and fix it. WebGL2 pages showed only water for 10 to 25 s before land appeared;
    find the cause and report it with a timing before changing anything for it.

## Tests

Each carries one line saying why it exists.

1. `tessera_tile_golden_bytes_and_round_trip`: the byte layout is the contract between Kiln and Mosaic.
2. `decoder_refuses_every_malformed_tile_without_panicking`: a bad tile is skipped and reported, never a crash.
   Truncation; bad mark, version, stamp; size mismatch and oversize; huge counts; index overflow; trailing bytes;
   layers out of order; index out of range; position off the grid; class outside the list; flat or wrongly wound
   triangle.
3. `corner_windings_and_winding_step_agree_with_winding_at`: the exact predicate behind every tile's reference
   winding. Random rings with vertices and segments on cell lines and corners.
4. `neighbouring_tiles_agree_exactly_with_no_excuse`: seam exactness is the step's acceptance rule. Random rings
   (valid, self-crossing, overlapping, with vertices on edges and corners) and random keep subsets over 3 by 3
   tiles, through `tile_part`, `clip_close`, snap, repair, `triangulate` and `check_seam`.
5. `clip_close_fills_corner_events_as_winding_at_says`: the counting walk and the reference share one corner rule.
6. `interior_reference_equals_winding_at_for_self_overlapping_rings`: the windings the store writes are the ones
   the bake reads. A lobe of winding 2 and a figure-8 with a lobe of -1, each covering a whole zoom-13 cell.
7. `same_class_polygons_meeting_on_a_tile_edge_are_not_excused`: the excuse never hides a real seam mismatch.
8. `triangles_cover_the_polygon_area_exactly`: lost area passes every other check.

## To trace and report

- Whether one feature's pieces can be split across store shard rows (`settle` groups by source, shard and row).
- Antarctica at ±180 below about 84.35° south: the same size drop, or a true mismatch in Overture's data.

## Found while closing

- Overture's data disagrees with itself at ±180 in two places, with nothing dropped by size: Fiji's land polygon
  runs along the date line from 15.51° to 16.14° south on the +180 side only, and Antarctica's ring leaves the
  meridian by under a metre below 84.35° south on the -180 side. So the world edge cannot go unexcused; the
  faced-side rule covers it. Confirmed by MOY on 27 November 2026.
- `cut_cells` rounds crossings to the grid, which can push an edge past a nearby vertex and leave a cell piece
  that crosses itself (Italy 7/67/45, land cover); its triangles then overlap. The area check of fix 5 found it. A
  cell piece is checked with `feature_valid` and repaired by union when it fails, as a tile is after snap. Its
  cost in bake time is measured.
- A bake's manifest lists only the layers with a zoom in the bake, each range clamped to the bake's zooms.

## Verification

- Mac: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, and the browser build (`tools/viewer/build.sh`).
- Server, once, after the code has stopped changing: copy the tree as `plans/step1.md` "Where it runs" says; keep
  the current reports as the baseline; re-ingest both stores; bake Rome, Italy and the world with `check_seams`
  on. Failures are fixed in one pass before the bakes run again.
- Report against the baseline: corners, triangles, archive bytes, bake time, and the excused counters per zoom.
- If the world fails on the world edge at Antarctica, stop and report both sides' coverage and the stored
  vertices on ±180 there.
