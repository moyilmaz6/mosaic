# Step 1: exact triangles

A working design for the last open item of build step 1: Italy stops on the area check of
`plans/step1-followup.md`. It replaces the ear-clipping triangulator with a sweep and drops the validity check on
every cell piece. Confirmed by MOY on 27 November 2026 with the measured numbers below.

| Trade-off | Effect against today |
| --- | --- |
| Efficiency | One more triangle and corner per straight-line vertex now used. These are rare (the union keeps them only where rings touch). Measured on the three bakes |
| Performance | The validity check on every cell piece goes (it cost Italy 11% of its bake); a union runs only where the sweep refuses a piece |
| Accuracy | Exact on every polygon it accepts; it refuses the rest instead of drawing them wrong. The T-junctions left by dropped straight-line vertices are gone |
| Elegance | One pass checks and triangulates; one path at every zoom; about 350 fewer lines |

## Why ear clipping was not enough

- Smallest case, from Italy 7/66/45 land cover: outer `[(6197,1460),(6181,1452),(6181,1448),(6210,1442)]`, holes
  `[(6193,1452),(6196,1453),(6200,1452),(6196,1452)]` and `[(6196,1452),(6198,1451),(6201,1451),(6198,1450)]`.
  The holes touch at (6196,1452), a straight-line vertex of the first. The triangles cover 515 against the
  polygon's 496 (doubled areas).
- Hole 1's bridge to the outer ring lies on the line of its own bottom edge. `filter` (`crates/geom/src/tri.rs:174`,
  called at `225-226`) then deletes the touch point, and hole 2's bridge search (`242-268`) builds a bridge of no
  width on an existing edge.
- Leaving `filter` out fixes this case and not others: ear clipping fails on a few in a hundred thousand union
  outputs, and its cases can only be fixed one at a time.
- Cutting triangles instead of polygons was measured at 2.1 to 3.2 times the triangles and still needs a repair.

## The design

One sweep either triangulates a polygon exactly or refuses it. Pieces it refuses are repaired by the existing
union and triangulated again.

- Events are the distinct points in (y, x) order. The edges touching a point, ending there or passing through it,
  form one run in the active list. An edge passing through a vertex is split there; no point is added.
- Refusal: along the active list the sides must alternate inside and outside. This catches crossings at a touch,
  winding 2, wrong winding, and a hole outside its outer ring. Newly adjacent edges are tested for a proper
  crossing or a straight-line overlap; equal angles at a point mean an overlap.
- Triangles: each inside gap keeps a frontier, its untriangulated upper boundary, whose inner vertices are all
  reflex or straight. A new vertex joins on its side and clips ears while the doubled area is above zero. Every
  vertex is used. No triangle is flat, and no vertex lies inside another triangle's edge.
- A working prototype with its experiments is at
  `/private/tmp/claude-501/-Users-moguzy--claude-spares-spare-l4xGpD/dfbe7c56-c902-435c-8253-a3d3caf64b58/scratchpad/tri-design/`
  (`src/sweep.rs`). It is a reference for the idea, not code to copy unread.

## Changes

### `crates/geom/src/tri.rs`

- `pub fn triangulate(xy: &[GridXY], rings: &[Range<u32>], s: &mut TriScratch, out: &mut Vec<u32>) -> bool`.
- `rings[0]` is the outer ring (doubled area above zero), then its holes. It appends triangles wound
  `(p1 - p0) x (p2 - p0) > 0` that use every distinct vertex, and returns true. Rings may touch at points, and a
  vertex may lie on an edge.
- It returns false and leaves `out` as it was when rings cross, overlap, or are wound or nested wrongly.
- The ear test, the z-order hash, hole bridging, `cure`, `split_run` and `filter` go.

### `crates/geom/src/curve.rs`

- `pub fn shape_triangles(rings: &Rings, f: usize, cells: u32, extent: i32, s: &mut CellScratch, out: &mut Vec<GridXY>) -> Result<u32, ShapeError>`
  writes three points per triangle and returns how many pieces needed a union.
- With `cells == 1` it triangulates the polygons as they are; otherwise it cuts into cells as today.
- Where `triangulate` returns false it runs `resolve` and triangulates again. A second false is
  `ShapeError::Union`. Triangles whose summed doubled area differs from the piece's is
  `ShapeError::Area { covered, area }`.
- `cut_cells` becomes private and loses `valid_or_empty` and both `feature_valid` calls. Its signed path through
  `resolve` stays.

### `crates/bake/src/unit.rs`

- `triangles()` makes one `shape_triangles` call per feature at every zoom, maps the errors to the existing union
  error and `BakeError::Triangles`, deduplicates corners from the points as today, and counts `cells.repaired`.
- `UnitScratch` loses `pieces` and `tri`.

## Tests

- `triangles_cover_the_polygon_area_exactly` keeps its name and reason. Its cases gain a square less random
  shapes (which gives touching holes) and the 7/66/45 case. On union output `triangulate` must return true and the
  boundary of the triangles must equal the boundary of the rings, which is stronger than the area. On random raw
  rings the same holds whenever it returns true.
- `neighbouring_tiles_agree_exactly_with_no_excuse` follows the new signature and asserts true.
- The other six are unchanged.

## Verification

- Mac: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `tools/viewer/build.sh`.
- Server, once the code has stopped changing: Rome, Italy and the world with `check_seams` on, one at a time.
- Report against `~/baseline-86d1aa6/` and against the bakes of `b931c99`: area failures (Italy has 14, wanted 0),
  `cells.repaired` per zoom (Italy has 4477), shapes thread time per zoom and bake time (Italy is at +59% and
  +11%), corners, triangles and archive bytes.

## Measured

Rome, Italy and the world bake with `check_seams` on and no area failure. Against commit `86d1aa6`:

| Job | Triangles | Archive bytes | Bake time | Pieces repaired |
| --- | --- | --- | --- | --- |
| Rome | 1,055,567 to 1,055,758 | 5,811,690 to 5,317,272 (-8.5%) | 1.4 s to 1.4 s | 20 |
| Italy | 77,763,044 to 77,776,144 (+0.017%) | 408,514,257 to 388,570,573 (-4.9%) | 100.6 s to 98.1 s | 623 |
| World | 2,033,773 to 2,033,640 | 8,849,324 to 9,056,845 (+2.3%) | 9.2 s to 7.5 s | 278 |

- Italy's time in shapes fell from 149.5 s to 109.1 s of thread time.
- The sweep refused only cell pieces at zoom 11 and below, each one also invalid by `feature_valid`: mostly spikes
  of no width that rounding leaves on a cell line. It refused no valid polygon.
- The archive sizes moved with the order of the triangles, which changes how well a tile compresses; the triangle
  counts barely moved.
- `triangulate` also refuses a ring wound the wrong way, which the contract implies.
- The frontier rule is tested by random cases, not proven.
