# Step 1: exact tile edges in Kiln

A working design for the open item in `plans/step1.md`: Italy and the world fail `check_seams`.
`plans/tessera.md` principle 4 ("Exact at the edges") is the decision it serves. It trades Efficiency for Accuracy;
MOY agreed to the table below on 27 November 2026, with the size cost to be measured and reported.

## Agreed by MOY

| Trade-off | Effect of this design, against today |
| --- | --- |
| Efficiency | A tile edge carries one corner per crossing of the stored shape, not of the simplified one: more corners and sub-pixel slivers at low zoom. Expected a few percent of tile size; measured before it is accepted. The store grows by nothing per piece |
| Performance | A tile reads only its own cells: 1 instead of 9 at zoom 13, 4 instead of 16 at zoom 12, 16 instead of 36 at zoom 11. No second join, no fallback unions. Ingest gains one small sweep. Stores are re-ingested once |
| Accuracy | Neighbouring tiles agree exactly, the date line included, by construction. Near a tile edge a simplified line may stray up to about twice the tolerance (0.2 px) instead of once |
| Elegance | One rule replaces about half of `clip.rs` and the held, stored, complete and two-world-copy logic for polygons |

## Why the patches were not enough

Read from the code at `dd21ec2`.

- The store keeps each polygon ring once, with a keep zoom per vertex (`crates/geom/src/keep.rs`), cut into pieces per
  zoom-13 cell (`crates/geom/src/cut.rs`), each piece carrying the kept neighbours outside its cell. A tile joins the
  pieces of its read window into kept chains (`join_part`, `crates/bake/src/chain.rs`) for its zoom.
- The simplified ring's chords cross tile edges. So which side of a tile's border is covered is a property of the
  whole simplified ring, and a tile sees only part of it. Every step in `close_in` (`crates/geom/src/clip.rs`)
  guesses it: closing open chains on the read-cell rect (`close_open`), taking the background from a ring's
  orientation (`beyond`, `outermost`), checking the result at one probe point, and using the stored ring's winding
  for the simplified one (`square_inside`).
- Cause A (whole-tile fills, such as 8/134/92 water): `close_open` links chains that cross themselves at the
  read-cell edge and winds a ring twice.
- Cause B (a tile with no forest where its neighbours have it, such as 7/68/45): the background is taken from one
  closed ring's orientation and the interior records (`held`) are ignored.
- The date line (0/0/0 against itself at 1728): nothing pins a vertex that lies on the world edge, so the two halves
  of a split polygon can drop different corners there at low zoom. Not confirmed from data.
- The rounding rules already in the tree are right and stay: `TileGrid::shape_point`, `union`'s `keep`, and
  `Square.keep` in `clip_cell`. They are one rule: rounding never moves a point onto or across a tile edge.

## The design

On every tile edge, coverage is that of the stored polygon, read just inside the tile, and the crossing points are
the stored polygon's own. Simplification happens only between a tile's edges, so it cannot change an edge.

- A tile's geometry for one ring is the stored ring inside the closed tile, reduced to its kept vertices plus forced
  points: every crossing of the tile edge, every stored vertex on the edge, and, between two consecutive points on
  one edge line whose stored path leaves that line, the farthest stored vertex of that path.
- The reference winding of a feature just inside the tile's north-west corner comes from the store: a winding number
  per piece at its cell's corner, and interior records per ring.
- The clip then closes chains by counting: walking the border clockwise, an exit adds one and an entry takes one
  away, starting from the reference. Where every stretch is 0 or 1 the chains link as today. Otherwise the pieces
  are emitted as signed rings and the existing repair by union (winding above zero) resolves them.

## Changes

### `crates/geom`: winding (new `winding.rs`)

- `winding_at(p, rings) -> i32`: the winding at the point just inside `p` (x + ε, y + ε²). Counts ±1 for each
  segment with `(a.y <= p.y) != (b.y <= p.y)` and `x_at(p.y) <= p.x`, in exact i128; +1 inside an outer ring
  (`area2 > 0`).
- `corner_windings(ring, piece cells, level, out: &mut Vec<i8>)`: the same value at each cell's north-west corner,
  by a row sweep: the ring's crossings of each row line sorted by `ceil(x_at)`, then prefix sums.
- `winding_step(w, from, to, segments) -> i32`: carries the winding along a horizontal-then-vertical path, for tiles
  deeper than zoom 13.
- All three use the same predicates as the clip.

### `crates/geom/src/clip.rs`

- New contract: `clip_close(kept, rect, w: i32, s, out)`. Chains lie inside the closed rect; open chains start and
  end on its border; closed chains may touch it; `w` is the feature's winding just inside the rect's north-west
  corner. Output: one feature, the region with winding above zero inside the rect.
- Keep `region`, `trace`, `first_entry`, `order`, `link`, `emit`, `seal`, `locate`, and
  `Square::{inside, crossing, cut, past, free, walk}`.
- Corner rule: an event exactly at position 0 belongs at the end of the walk; an event exactly at a corner belongs
  to its vertical edge.
- If a stretch's count leaves {0, 1}: close each fragment clockwise from its exit to its own entry, add |c| copies
  of the rect (reversed when c < 0) where c is the first stretch's winding less the closures covering it, add the
  candidate rings, emit as one feature and leave it to `repair`.
- `clip_cell(kept, cell, tile, w, ...)` keeps `Square.keep`.
- Remove `close_open`, `winding`, `ray`, `wound`, `Square::{clamp_ring, corners_passed, at, probe, clamp}`,
  `Scratch::{gap, square_inside, outermost}`, `Cand::min_first`, the `complete`, `held` and `stored` parameters, and
  `ClipScratch.{stored, chains, open}`.

### `crates/geom/src/curve.rs`

`cut_cells` takes each cell's `w` from `winding_at` on the feature's closed tile rings; the `stored` closures and
`grow` go.

### `crates/bake/src/chain.rs`

- New `tile_part(n, piece, ring, square, t, out, pin)`: the contract in "The design" above. It links pieces at
  `KeepZoom::MAX` with the existing `head` / `tail`, streams the stored vertices, and emits only kept or forced
  ones. Forced points are pinned for `smooth`. At zoom 13 and above, segment tests are needed only in the tile's
  border cells and at link breaks.
- A small public edge helper in geom, such as `TileSquare`: `segment(a, b)` gives inside or outside and the
  canonical enter and leave points (along an edge counts as outside); `edge_lines(p)` gives which of the four edge
  lines `p` lies on.
- `join_part` stays for lines.

### `crates/bake/src/unit.rs`, `bind.rs`

- A polygon rule's read region is the tile itself: margin 0, no smooth margin. Lines are unchanged.
- `reference(feature pieces, interiors, present, tile) -> i32`: the sum over present rings of the piece's `corner`
  where the ring has a piece in the reference cell, else the ring's sign where one of its interior records covers
  the cell. The reference cell is the tile's north-west zoom-13 cell, or below zoom 13 the cell holding the tile,
  then `winding_step` inside it.
- `general` and `local_feature` become: select, `tile_part` per present ring, `reference`, skip when there are no
  chains and `w <= 0`, smooth, `clip_close`, `finish`.
- Remove `At.complete`, `At.single_copy` and every two-copy branch, `Extent`, `held`, the `stored` closures, and the
  zero-area rule in `common` (zero area is collapsed). `apart` and the wide-box skips stay.
- A union that fails becomes a bake error naming the tile, not a silent drop.
- A shape layer with `gap` is already refused at load; it stays refused.

### Ingest and store

- `crates/store/src/format.rs`: `PieceRow.corner: i8` takes the first padding byte; `InteriorRow.part` means any
  ring; `VERSION` = 5. `view.rs` exposes the field.
- `crates/ingest/src/map.rs`: interior nodes per ring, with a box per ring; `Shaper::part` fills `corner` for closed
  parts with `corner_windings` on the stored ring.
- `crates/ingest/src/write.rs` copies `corner`; `crates/ingest/src/check.rs` hashes it.
- Last, after the bakes pass: `cut` emits only the immediate neighbour for rings (lines unchanged), since polygons
  no longer need the wider kept neighbours.

## Build order

1. The geom winding functions.
2. Ingest and store version 5.
3. The new `clip_close`, `clip_cell` and `cut_cells`.
4. `tile_part`.
5. `unit.rs` and `bind.rs`.
6. `fmt`, `clippy`, tests; the test `a_square_nothing_crosses_follows_the_stored_winding` follows the new signature.
7. Copy to the server, re-ingest `italy` and `world-land`, bake.
8. Trim the kept neighbours of rings.

## Verification

- First, Italy with `zooms = "7..9"`: the cause A and cause B tiles are there.
- Acceptance: Rome, Italy and the world bake with `check_seams` on.
- For MOY's table: corners out, triangles out, archive bytes and bake time per zoom, against commit `10090ca`
  baked with `check_seams = false`.
- A test to propose to MOY after review: random rings (valid, self-crossing, overlapping, with vertices on edges
  and corners) and random keep subsets over 3 by 3 tiles, through `tile_part`, `clip_close`, snap, repair,
  `triangulate` and `tessera::check_seam`; and `corner_windings` against a plain `winding_at`.

## Found while building

- A linked ring that simplification turns inside out was dropped as a hole. Rule: the linked result is used only
  when it is what the union at winding above zero would give; a ring linked from open chains with area at or below
  zero, or a hole lying in no outer, goes the signed way and is repaired by union. The same holds in `snap`: only
  flat rings are dropped, never a ring whose lobes cancel.
- `union`'s `Work::snap` cleared a crossing's own splits when `keep` moved the rounded point; it now keeps them.
  This was also behind the old silent drops after union.
- Overture data has boundaries lying exactly on tile edge lines (Italy's land cover, zoom 8). There the two sides
  really differ. Kiln's seam comparison excuses exactly those stretches, per layer and class, recorded by the tiles
  from the stored segments on the edge; everything else on the seam is compared as before. `tessera::check_seam` is
  unchanged. The bake counts the excused stretches.
- `clip.rs` built its rings one after another in one buffer and dropped a ring's first point when it equalled the
  previous ring's last. A ring's first point is now always kept (`extend_ring`).

## What stays inexact

- A data boundary lying exactly on a tile edge with different coverage on its two sides: coverage there really
  differs and the checker says so. A split polygon whose other half exists, such as at the date line, is fine.
- A union that fails in one tile. It stops the bake; it is not excluded by construction.

## Measured

Rome, Italy and the world bake with `check_seams` on. Against commit `10090ca` baked with the check off:

| Job | Corners | Archive bytes | Bake time |
| --- | --- | --- | --- |
| Rome | 1,169,308 to 1,173,256 (+0.34%) | 5,792,169 to 5,811,690 (+0.34%) | 1.43 s to 1.44 s |
| Italy | 78,783,419 to 79,284,000 (+0.64%) | 406,048,082 to 408,514,257 (+0.61%) | 97.5 s to 100.6 s |
| World | 1,556,002 to 1,562,713 (+0.43%) | 8,814,080 to 8,849,324 (+0.40%) | 11.0 s to 9.2 s |

- The cost sits at the lowest zooms of a layer: Italy zoom 5 +25.6%, zoom 7 +10.6% (land cover's first zoom),
  zooms 8 to 10 under 2%, zoom 11 +0.01%.
- Stores after the neighbour trim: `italy` 2980 MB to 2871 MB, `world-land` 5075 MB to 4346 MB.
- Excused seam steps: Italy 212 of 128,779,087, scattered single features, growing with zoom, so not a systematic
  cut in Overture's data. The world 188,009 of 73,719,808, nearly all on the date line.

## Settled with MOY

- The date line. The two halves of a polygon split at ±180 are separate stored rings, and each was dropped by size
  on its own at low zoom (0/0/0 against itself at 1728, half of Wrangel Island; 1/1/1 against 1/0/1 at Fiji). The
  excuse hid it. A ring split at the date line is no longer dropped by size, and the excuse never applies on the
  world edge: `plans/step1-followup.md`.
- The excuse compares the side a stored boundary faces, instead of skipping the stretch: the same file.
- The data behind cause B was not examined; its tiles bake clean.
