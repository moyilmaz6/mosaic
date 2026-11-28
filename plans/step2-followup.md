# Step 2: follow-up

The one Follow-up pass for build step 2, after the review of `7bf1434..54a1ab3`. MOY approved every fix and all
five tests on 27 November 2026, and the rule that a store is current by its version. It serves `plans/step2.md`.

## Agreed by MOY

| Trade-off | A store is current when its version matches |
| --- | --- |
| Efficiency | None |
| Performance | No re-ingest after a code change: about 3.5 minutes saved per build on `world-land` |
| Accuracy | Rests on bumping the store version whenever what ingest writes changes; a missed bump would bake from a stale store |
| Elegance | One rule: the version number says what a store is |

## Fixes

Line numbers are at `54a1ab3`.

1. A run of kept vertices that snaps to one grid point keeps the along of the first vertex the tile happens to see
   (`crates/bake/src/line.rs:637-646`, in `spans` → `emit`). Two tiles whose chains start the run at different
   vertices then disagree on the crossing's along at their shared edge, and the bake stops on `SeamError::Line`.
   Reachable where both sides of a hairpin are kept within one grid step of each other and the run straddles a
   piece boundary. The along of a collapsed point must depend only on the run, never on where a tile's chain
   starts: the segment that leaves the point takes the along of the run's last vertex, the segment that arrives
   takes the first's, or an equal rule both tiles share.
2. Border views: every country code named in any perspective of the layer's source rows gets a table, shown row
   or not (`crates/bake/src/views.rs:70-81`; the comment at `:30` already says so).
3. `mosaic shot` exits with an error when any `Report::Gpu` was raised (`crates/mosaic_cli/src/main.rs`). The
   core's GPU error list (`crates/mosaic/src/gpu.rs:98-112`) keeps a bounded number of distinct messages.
4. Corners: `check_corner` runs on every corner inside the store's extent, the ones inside a block included
   (`crates/bake/src/seams.rs`, `Block::corners`).
5. A store is current when its format version and its ingest inputs match; the build id no longer decides it
   (where `crates/cli` and `crates/ingest` decide whether to re-ingest). Every change to what ingest writes bumps
   the store `VERSION`. The bake's stamp keeps the build id.
6. Dead code, removed: the counters `LinesJoined` and `LinesDroppedShort` (`crates/core/src/counts.rs:118-119`);
   `Merge::lines()` and `LineMerge` (`crates/profile/src/source.rs:216-221`); one of each pair of equal counters
   at `crates/bake/src/line.rs:193-196` (`FeaturesOut` and `LineSpansOut`, `VerticesOut` and `LineVerticesOut`).
7. Hidden misses: `tuples.binary_search(&t).unwrap_or(0)` (`crates/bake/src/line.rs:631`) and
   `shard.views.get(..).unwrap_or(0)` (`:593`). A miss that cannot happen is an invariant, stated as one; a real
   default is written so it reads as one.
8. Comments: one line at an API boundary whose behaviour is not clear from the code; the rest of the roughly 115
   comment lines the step added go (`line.rs`, `clip.rs` on `clip_line` and `split_cells`, `views.rs`,
   `seams.rs`, `rule.rs`, `types.rs`, `profile.rs`, `bind.rs`, `crates/mosaic/src/map.rs`).

## Tests

Each carries one line saying why it exists.

1. Extend `neighbouring_tiles_agree_exactly_with_no_excuse` (`crates/bake/src/unit.rs`) with line strokes over 3 by
   3 tiles: a segment along an edge, a line through a corner, a hairpin that collapses on snap across a piece
   boundary (fix 1), a class change at an edge. `check_seam` and `check_corner` pass and along agrees.
2. Extend `every_vertex_is_in_one_piece_and_staircases_fall_outward` (`crates/geom/src/cut.rs`): a staircase copy
   carries its source vertex's along.
3. `border_view_tables_follow_the_view_rule` (`crates/bake/src/views.rs`): the tables are what a viewer reads by
   name. Class names, `_disputed` always present, the country set of fix 2, the refusal past 256 classes.
4. `manifest_refuses_bad_view_tables` (`crates/tessera/src/manifest.rs`): the manifest is the contract between
   Kiln and Mosaic. A view naming an unknown class, a table missing a view class, a view target that is itself a
   view class, more than 256 classes.
5. `style_refuses_every_gap_by_name` (`crates/mosaic/src/style.rs`): a style's refusals are the design loop's
   only feedback. Every refusal names its layer and class or field.

## As closed

All eight fixes and five tests are in. The world, Rome's region and Rome bake with `check_seams` on; line counts,
points and seams are the same as before, and the renders are identical.

- Fix 1 needed one more rule than written: wherever a collapsed point is itself drawn, as a line's end, it takes
  the along of its run's last vertex. Every tile that draws the point sees the whole run, so tiles agree when the
  point lies on an edge. The hairpin case failed before the fix and passes with it.
- Fix 4: corners checked went from 4,800 to 5,588 on the world and from 22,987 to 23,703 on Rome's region.
- Fix 5: after a rebuild with no change to ingest, `rome.toml` skips the ingest and takes 1.9 s. The build id used
  to cover the code of the eight store crates, their dependencies and the toolchain. So the store `VERSION` is
  also bumped when a dependency or toolchain change could alter what ingest writes.
- Test 5 found that a refusal raised while TOML parses a class entry gives the line and the entry's table, not the
  layer's name. Left as it is; the test pins what those refusals do name.

## Verification

- Mac: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo clippy -p mosaic_web --target wasm32-unknown-unknown -- -D warnings`, `cargo test --workspace`,
  `tools/viewer/build.sh`.
- Server, once, after the code has stopped changing: copy the tree as `plans/step2.md` "Where it runs" says, then
  bake `world.toml`, `rome-region.toml` and `rome.toml` with `check_seams` on, one at a time. Then build again
  with no change to ingest and bake `rome.toml` once more: it must not re-ingest.
- Report: pass or fail, corners checked before and after fix 4, archive bytes and bake time against the current
  reports.
