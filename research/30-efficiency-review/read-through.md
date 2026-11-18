# Kiln read-through: red flags

Body line numbers below ("report line N") refer to lines of this file.

## Totals
- Files read: 76 `.rs` files (19,929 lines), plus the workspace Cargo.toml, 10 crate Cargo.tomls and 2 `crates/settings/defaults/*.toml` (816 lines). About 20,745 lines in all.
- Notes: 307. By size: L 32, M 113, S 162.
- By category: repeat-work 63, alloc 61, per-item 42, algorithm 25, layout 23, idiom 20, arithmetic 19, io 19, parallel 18, contract 11, bug 4, dead 2.

## Patterns
1. String-keyed lookups per item (about 26 notes): attribute paths, column names and layer names are resolved by string or BTreeMap on every feature, row or unit, not compiled to indices once. Examples: crates/store/src/attrs.rs:325, crates/store/src/reader.rs:527, crates/bake/src/select.rs:26.
2. Fresh buffers per call (about 43 notes): Vecs, HashMaps and hashers are allocated per part, feature, unit or cell instead of living in thread scratch. Examples: crates/store/src/hash.rs:20, crates/geom/src/union.rs (Work::default per call), crates/mlt/src/encode.rs:40.
3. Owned decode and repeated encoding (about 39 notes): records and attributes become owned structs and Strings, and are encoded more than once or copied with `to_vec`. Examples: crates/ingest/src/runs.rs:75, crates/ingest/src/records.rs:242, crates/ingest/src/map.rs:639.
4. Owned String clones on the hot path (about 28 notes): class outputs, attribute values and names are cloned per feature, span or unit. Examples: crates/bake/src/select.rs:52, crates/bake/src/unit.rs:582, crates/ingest/src/strokes.rs:269.
5. Repeated hashing (about 25 notes): feature rows re-hashed in every cell, unit keys rebuilt from per-cell hashes on every warm bake, fill bytes re-hashed. Examples: crates/store/src/hash.rs:99, crates/bake/src/cache.rs:24, crates/pmtiles/src/item.rs:195.
6. Single-threaded sinks, barriers and passes (about 19 notes). Examples: crates/store/src/writer.rs:208, crates/ingest/src/map.rs:150, crates/pmtiles/src/join.rs:24.
7. i128 on the common path (about 18 notes), where i64 or a fast inside test suffices. Examples: crates/geom/src/snap.rs:109, crates/geom/src/clip.rs:97, crates/geom/src/union.rs:718.
8. Extra writes, rewrites and work files that are never deleted (about 18 notes). Examples: crates/ingest/src/merge.rs:235, crates/store/src/writer.rs:469, crates/bake/src/run.rs:83.
9. `Counters` BTreeMap per item, unit or stroke, merged by string key (about 12 notes). Examples: crates/core/src/report.rs:9, crates/bake/src/item.rs:32, crates/ingest/src/strokes.rs:500.
10. WorldXY widened to 16 B, with inverse conversions (about 10 notes). Examples: crates/core/src/world.rs:9, crates/store/src/writer.rs:397, crates/ingest/src/derive.rs:301.
11. Wide, dense attribute storage that no profile reads (about 8 notes). Examples: crates/settings/defaults/ingest.toml:51, crates/store/src/attrs.rs:147.
12. Repeated index scans and quadtree walks from the root (about 7 notes). Examples: crates/bake/src/read.rs:102, crates/bake/src/plan.rs:82, crates/bake/src/item.rs:97.

## Top 20
1. No release profile (LTO, codegen-units=1, panic=abort): cheap and affects every cross-crate hot call. Report line 56.
2. `AttrTable::get` finds columns by linear string search on every call. Report line 198.
3. `FeatureView` does a BTreeMap lookup per accessor. Report line 214.
4. Bake resolves attribute paths by string per feature. Compile them to column indices; this also covers rule.rs:73. Report line 398.
5. Ingest `each_unit` runs lock-step windows into a sequential sink. Report line 273.
6. `StoreWriter` is a single-threaded sink with per-value puts. Report line 224.
7. Merge split/ask/answer rewrites and re-sorts every piece. Report line 334.
8. `Sorter::push` encodes every record twice. Report line 300.
9. Spilled chunks are merged into a fresh run file, then merged again by the consumer. Report line 301.
10. Source attribute decode is row-at-a-time with name lookups and dynamic downcasts. Report line 253.
11. Default attribute lists are far wider than the profile reads. Report line 110.
12. Dense null attribute columns. Report line 197.
13. Feature rows are re-hashed in every cell that references them. Report line 205.
14. `Feed::new` allocates 128 KiB per cell hash. Report line 204.
15. Derive `copy_base` rewrites the whole base. Report line 225.
16. Snap does an i128 multiply and divide per output coordinate. Report line 160.
17. Clip `chord` uses i128 for every segment with no inside fast path. Report line 148.
18. `interior_nodes` runs on every polygon with no early bbox exit. Report line 143.
19. BUILD_ID hashes every source file, so any edit turns the next bake cold. This costs the most in the design loop. Report line 523.
20. Bake evaluates features before their presence and geometry checks; this also covers the per-feature String and Vec allocations at report line 396. Report line 444.

## Not read
- Nothing skipped. Every `.rs` file under crates/ and every listed TOML was read in full. Test modules inside files were read but not noted, as instructed (crates/bake/src/cache.rs:43-182, crates/pmtiles/src/join.rs:505-611 and others).
- PLAN.md and files outside crates/ were not read. They were out of scope.

---


## Workspace

### Cargo.toml
- [M] [idiom] Cargo.toml:1 — no `[profile.release]` at all: default codegen-units=16, no LTO, panic=unwind, debug-assertions off; cross-crate hot calls (Node::hilbert, KeepZoom::present, Frame::to_grid, store readers, geom kernels) stay un-inlined across 8 crates; add `lto = "fat"` (or thin), `codegen-units = 1`, `panic = "abort"` for bins.
- [S] [idiom] Cargo.toml:35 — `parquet` with `snap` and `zstd` features: only needed if Overture files use them (they do use zstd/snappy); keep, but check `arrow-array` is not pulling the full arrow umbrella.
- [S] [dead] Cargo.toml:42 — `bytes` workspace dependency: check it is used (likely only for parquet ChunkReader); otherwise drop. (unconfirmed)

## kiln_core

### crates/core/Cargo.toml
- [S] [idiom] crates/core/Cargo.toml:12 — core depends on `serde_json` only for `report::finish`; pulls JSON into every crate; fine, but report could live in cli.

### crates/core/src/lib.rs, hash.rs, extent.rs, resources.rs
- nothing to note (lib.rs, hash.rs, extent.rs).
- [S] [idiom] crates/core/src/resources.rs:21 — `physical / (2 << 20)` = half of RAM in MB as default budget, expressed obscurely; and the whole budget is a single number shared by all passes (see uses). Write as `/ 2 / (1 << 20)`.

### crates/core/src/keep.rs
- [S] [idiom] crates/core/src/keep.rs:44 — `present`, `from_zoom` etc. are tiny cross-crate functions without `#[inline]` and the workspace has no LTO; `present` is called per vertex in bake/derive. Add `#[inline]` or enable LTO.
- [S] [arithmetic] crates/core/src/keep.rs:32 — `from_area` does sqrt + log2 + ceil per part; fine per part, but `24.0 - log2(sqrt(a)/f)` = `24 - 0.5*log2(a) + log2(f)`: precompute log2(floor) once per run when called per part in derive.

### crates/core/src/dataset.rs
- [S] [layout] crates/core/src/dataset.rs:200 — `ClassKey { Option<String>, Option<String> }`: two heap strings per class key; if it is carried per feature/line record in ingest (WholeFeature, LineRec), that is two allocations per feature; carry ClassCode instead once the dictionary is known. (unconfirmed)
- [S] [per-item] crates/core/src/dataset.rs:166 — GersId::from_str collects a `String` per id; if ids are parsed from strings per row in map this is one alloc per feature; parse hex into u128 directly skipping dashes. (unconfirmed: check map's id decode)

### crates/core/src/node.rs
- [M] [algorithm] crates/core/src/node.rs:28 — `hilbert()` is a bit-at-a-time loop of z iterations with branches; it is used for every tiebreak (z31: 31 iterations), every sort key, cell key and tile id; a 2-bit/4-bit LUT state-machine version is 4-8x faster. Also no `#[inline]` and no LTO.
- [M] [repeat-work] crates/core/src/node.rs:98 — `children()` computes `hilbert()` of the parent then runs `from_hilbert` (another z-iteration loop) four times; the bake descent calls this per node; children in Hilbert order can be computed from the parent's orientation state in O(1) (carry the curve state in the descent).
- [S] [algorithm] crates/core/src/node.rs:79 — `from_tile_id` loops per zoom subtracting; fine (z<=30) but could use leading_zeros.
- [S] [idiom] crates/core/src/node.rs:5 — `Node` has no `Ord`/`PartialOrd`; callers that sort nodes must sort by a computed `hilbert()` key, recomputing it in each comparator. (unconfirmed: see sort sites)

### crates/core/src/report.rs
- [M] [per-item] crates/core/src/report.rs:9 — `Counters = BTreeMap<&'static str, u64>` is the per-unit/per-item return type (2.7 `compute_unit -> (Unit, Counters)`); each unit allocates BTree nodes and does string comparisons for every increment; use a fixed struct/array of u64 indexed by an enum, merged by addition.
- [S] [alloc] crates/core/src/report.rs:62 — `add_counters` does `(*name).to_owned()` for every entry on every call even when the key exists (entry API needs an owned key); key state.counters by `&'static str` instead.
- [S] [idiom] crates/core/src/report.rs:45 — `Run::build()` takes a mutex for an immutable value; store `build` outside the Mutex. Also `Run` is `Arc<Mutex>` while 2.1 says `&mut Run` is passed: the lock is only cheap if add_counters is not called per unit. (unconfirmed)
- [S] [bug] crates/core/src/report.rs:112 — peak_rss is the process high-water mark, so every stage after the biggest reports the same value; documented in PLAN, but `cores` and `cpu_s` from getrusage(RUSAGE_SELF) include other concurrently open stages (stages are opened while Run is passed on, nested guards double count).

### crates/core/src/world.rs
- [M] [layout] crates/core/src/world.rs:9 — `WorldXY { x: u64, y: u32 }` is 16 bytes (4 bytes padding, x needs only 33 bits); every `Vec<WorldXY>` in ingest (WholeFeature parts, cut input, SegmentRec in memory) is 2x the 8 B a grid vertex needs; store grid steps as `[u32; 2]` (x in 0..=2^28 fits u32) in the ingest working form and convert only at the edges.
- [S] [arithmetic] crates/core/src/world.rs:40 — `lat.tan().asinh()` per vertex: two transcendental calls; `ln(tan(pi/4 + lat/2))` or `atanh(sin(lat))` is one trig + one log; minor but per input vertex.
- [S] [arithmetic] crates/core/src/world.rs:48 — `grid_point` divides by `step` (f64 division) twice per vertex; multiply by 1/16 (exact power of two) instead.
- [S] [idiom] crates/core/src/world.rs:99 — `to_grid`/`to_world`/`rect` are the per-vertex rebase used across crates with no `#[inline]` and no LTO.

## kiln_settings

### crates/settings/Cargo.toml, src/lib.rs
- nothing to note.

### crates/settings/src/ingest.rs
- [S] [alloc] crates/settings/src/ingest.rs:65 — `earliest_zoom_for` builds 3-4 `String`s (to_string + 2 format!) and a Vec on every call; if derive calls it per feature/part it is several allocations per feature; precompute a `(ds, ClassCode) -> u8` table once per dataset. (unconfirmed: caller frequency)
- [S] [idiom] crates/settings/src/ingest.rs:94 — `tuple_fields` clones every path String into a fresh Vec per call; return an iterator or compute once. (unconfirmed: caller frequency)
- [S] [algorithm] crates/settings/src/ingest.rs:29 — `dataset_code` is a linear position scan over the BTreeMap; fine if called once per dataset, a hot-path cost if per record. (unconfirmed)

### crates/settings/src/profile.rs, validate.rs
- [S] [idiom] crates/settings/src/profile.rs:131 — `Scalar` untagged enum with `Str(String)`; `AttrMatch.values: Vec<Scalar>` matched per feature with linear scan and string compare; pre-resolve to the class dictionary / a set at rule build. (unconfirmed: see bake rule.rs)
- validate.rs: nothing to note.

### crates/settings/defaults/ingest.toml
- [L] [layout] crates/settings/defaults/ingest.toml:51 — attribute lists are "wide" by design: building.polygon stores 19 attributes (default profile reads 2: height, min_height), place.point 21 (incl. websites, socials, emails, phones, addresses.*) for a profile that reads taxonomy.primary and the name; every dataset stores `names.common` (a string_map) and several `source_tags`. On 28.6 M Turkey buildings and all places this is decode, sort-record, merge and store bytes for columns no tile reads; the owner wants "only build what we need": default to the profile's paths (or validate the profile against a lean list) and keep wide lists opt-in.
- [M] [layout] crates/settings/defaults/ingest.toml:123 — segment.line carries names.primary + names.common + version as *range tuple* fields; `version` and the names.common map vary per segment, so they defeat tuple dedup and break stroke ranges into many ranges (one per source segment) even where the profile only shows a cleaned name; drop `version`/`names.common` from line tuples by default.
- [S] [contract] crates/settings/defaults/ingest.toml:33 — `building.polygon` earliest_zoom 13 with low_levels 8: buildings still go through derive's level filter per part for levels 0..8 only to be discarded; derive could skip a dataset whose earliest_zoom > P outright. (unconfirmed: see derive)

### crates/settings/defaults/profile.toml
- [M] [repeat-work] crates/settings/defaults/profile.toml:148 — `roads` and `transit` are two layers over the same dataset `segment.line`; every z>=8 tile reads, rebases, selects and assembles the segment cells twice (and civic_landmarks/transit_stations both read all of `place.point` with 64 px buffers); sharing one read per (tile, dataset) across layers would halve that. (unconfirmed: see bake unit/read)
- [S] [per-item] crates/settings/defaults/profile.toml:348 — `match = { attr = "taxonomy.primary", in = [..] }` over all place.point features per unit: a string attribute fetch + linear compare per feature per unit; at ingest the class could be resolved once. (unconfirmed)

## kiln_geom

### crates/geom/Cargo.toml, src/lib.rs
- nothing to note.

### crates/geom/src/types.rs
- [M] [layout] crates/geom/src/types.rs:23 — `PieceSink.xy: Vec<WorldXY>` (16 B each with padding) is the cut's output buffer for every piece vertex in map/shape/strokes/derive; it then becomes a PieceRec on disk; holding u32 grid steps (8 B) halves the buffer and the copy.
- [S] [layout] crates/geom/src/types.rs:41 — `CutPiece.node: Node` (z,x,y = 12 B) per piece while all pieces of one cut share `grid`; store only (x,y) or the hilbert key the sort needs.
- [S] [layout] crates/geom/src/types.rs:87 — `Rings` holds three levels of `Vec<Range<u32>>` (8 B per ring/polygon/feature) where offsets `Vec<u32>` (n+1) suffice; LayerColumns (mlt) wants exactly offsets, so a conversion pass happens later. (see mlt/assemble)

### crates/geom/src/dp.rs
- [M] [alloc] crates/geom/src/dp.rs:22 — `dp_keep` allocates `anchors`, `seq` and `stack` Vecs per call, i.e. per part in map/shape/strokes (tens of millions of parts on Turkey); take a reusable scratch.
- [M] [arithmetic] crates/geom/src/dp.rs:105 — the farthest-point key is u128 for every vertex at every recursion level (i128 cross, u128 squares, u128 multiply by `scale` for end cases); Cost rule 9 "plain integers first": compare `|cross|` in i64 (fits: |px*dy| < 2^57) for the interior case and only go wide for end cases/ties.
- [M] [repeat-work] crates/geom/src/dp.rs:89 — `grid(i)` (two shifts + casts through `xy[seq[i]]`, an indirect index) is recomputed for every vertex at every recursion level; copy the stretch once into a contiguous `Vec<(i64,i64)>` grid buffer and recurse on that.
- [S] [algorithm] crates/geom/src/dp.rs:68 — full DP hierarchy (no cutoff) is O(n^2) worst case on long smooth rings (coastlines, country borders with 10^5 vertices); no guard; consider a cutoff at the finest tolerance (vertices below it get NEVER without further splitting). (unconfirmed impact)
- [S] [repeat-work] crates/geom/src/dp.rs:59 — the canonical-direction test compares the whole reversed sequence lexicographically (an O(n) pass of indirect loads) per stretch; comparing the two end points first decides almost always.

### crates/geom/src/cut.rs
- [M] [alloc] crates/geom/src/cut.rs:23 — `cut` allocates `prev`/`next` (`Vec<i32>` of 3n for rings), plus a `stack` Vec inside each `nearest_smaller`, plus `cells` and `stair` Vecs, per part; buffers belong in a scratch passed in (or in PieceSink).
- [S] [algorithm] crates/geom/src/cut.rs:17 — rings are processed over three laps (3n positions) to make staircase windows plain ranges: 3x memory and 3x stack passes for every ring; two laps (or modular indexing) suffice.
- [S] [repeat-work] crates/geom/src/cut.rs:12 — `cell(i)` (a `Node::at` with `% n`) is recomputed for the same vertex in the start search, in the run scan (line 37) and again as `c` for the next run; compute the cell of each vertex once into a buffer.
- [S] [arithmetic] crates/geom/src/cut.rs:155 — `walk` multiplies in i128 at every cell step; at the z13 cut grid (and every level grid ≥ z1 with segment deltas < 2^32) i64 does not overflow only when gap*d < 2^63: true for z ≥ 2; use i64 there.
- [S] [contract] crates/geom/src/cut.rs:104 — `left as u16`, `right as u16`: a staircase longer than 65535 vertices silently truncates (possible on huge coastline rings at a low level); no check. (unconfirmed reachability)

### crates/geom/src/interior.rs
- [L] [per-item] crates/geom/src/interior.rs:7 — `interior_nodes` runs for every polygon (28.6 M Turkey buildings): walks every boundary segment at `max_level`, builds+sorts a Morton `touched` Vec, builds `Crossings` (3 passes over all segments, i128 division per row crossing, `starts` + `fill` clone + `xs` allocations) and descends from the root through ~13 levels with a binary search per node; a polygon whose bbox does not span at least two cells on both axes at max_level can never hold a maximal node — return before any of this (one bbox test), and start the descent at the common ancestor of the bbox, not the root.
- [M] [alloc] crates/geom/src/interior.rs:21 — `touched`, `cells`, `stack`, `starts`, `fill`, `xs` are fresh Vecs per polygon; take a scratch.
- [S] [arithmetic] crates/geom/src/interior.rs:95 — i128 multiply + `div_euclid` per row crossing; i64 fits (dy, dx < 2^33, row offset < 2^32 → product < 2^65: no) — keep i128 only when |dx| ≥ 2^31, else i64.

### crates/geom/src/clip.rs
- [L] [arithmetic] crates/geom/src/clip.rs:97 — `chord` (Liang–Barsky on rationals) runs for every segment of every chain at every zoom with up to 8 i128 multiplies (`less`) and the 4-side loop, even when both ends lie strictly inside the open square (the overwhelmingly common case at high zooms); add the fast path "both ends inside → Chord{None,None}" and a chain/feature bbox test (wholly inside → copy; wholly outside → skip) before per-segment work.
- [M] [repeat-work] crates/geom/src/clip.rs:380 — for closed chains `first_entry` calls `sq.inside` (full chord) on segments up to the first entry, then `trace` recomputes chord for the same segments; and for a ring wholly inside it runs chord on all n segments only to conclude "no crossing"; a bbox-in-square test answers it.
- [M] [alloc] crates/geom/src/clip.rs:562 — `emit` collects `outers: Vec<u32>` per call (per feature per unit); use a scratch Vec in `Scratch` like the others.
- [M] [algorithm] crates/geom/src/clip.rs:568 — hole ownership is O(holes × outers) with a `locate` (O(ring)) per candidate after the bbox filter; with land-cover/water features having hundreds of holes and many outers per tile it is quadratic; sort outers by bbox / use the union's below-scan.
- [M] [algorithm] crates/geom/src/clip.rs:558 — `order.sort_by` compares whole ring slices lexicographically (rings were rotated to their min vertex in `seal`) — the comparator can walk long rings on equal prefixes; compare `(first vertex, area)` cached keys.
- [M] [repeat-work] crates/geom/src/clip.rs:510 — `square_inside` re-traces *all stored chains* of the feature over the `complete` rectangle (`stored.region` + `close`) for every tile where no kept chain crosses the square: interior tiles of oceans/land/countries at every zoom redo O(stored vertices in region) work only to read a winding; the answer for a square well inside a feature could be taken from an interior record or computed once per (feature, read set).
- [S] [arithmetic] crates/geom/src/clip.rs:271 — `less` multiplies in i128; inputs are i64 grid deltas < 2^32 within a tile frame, so products < 2^64 do not fit i64 but fit u64/i128 only rarely — check magnitude once per square (frame grid at z ≥ 1 gives |d| < 2^29) and use i64.
- [S] [arithmetic] crates/geom/src/clip.rs:282 — `locate` uses `% n` per edge and doubles coordinates per edge; fine, but called per hole per outer (above).
- [S] [idiom] crates/geom/src/clip.rs:12 — scratch is a `thread_local!` `RefCell` borrowed per call while the rest of the bake passes an explicit `Scratch`; two scratch mechanisms; pass it explicitly.
- [S] [repeat-work] crates/geom/src/clip.rs:620 — `seal` computes area (i128, `% n`), a min-rotation and a bbox fold: three passes per ring; one fused pass.

### crates/geom/src/snap.rs
- [L] [arithmetic] crates/geom/src/snap.rs:109 — `TileGrid::axis` does an i128 multiply and an i128 `div_euclid` for **every output coordinate of every unit** (2 per vertex); with `size = 2^(32-z)` a power of two and `extent` 4096 it is `(world * extent + size/2) >> (32 - z)` in i64 (world < 2^35, ×2^13 < 2^48), or a single arithmetic shift when extent is a power of two; i128 division is ~20-40 ns, likely a large share of the 17 ns/vertex kernel and the 10 µs/feature.
- [S] [repeat-work] crates/geom/src/snap.rs:148 — `reduce` rotates every ring to its min vertex after clip's `seal` already rotated it (rotation needed again only if the min changed, which snap can do; but `area2` in i128 is also recomputed per ring here after clip computed it).
- [S] [arithmetic] crates/geom/src/snap.rs:24 — `area2` i128 per vertex on tile coordinates (|v| < 2^14): i64 is exact.

### crates/geom/src/valid.rs
- [M] [alloc] crates/geom/src/valid.rs:10 — `is_valid` allocates `segs` and `active` Vecs per call; union calls it per group and the bake per feature (repair path); take scratch.
- [M] [arithmetic] crates/geom/src/valid.rs:179 — `cross`, `dot`, `orient`, `area2` all in i128 on post-snap tile coordinates (|v| < 2^14 with buffer); i64 is exact; every validity check pays i128 multiplies per pair.
- [M] [algorithm] crates/geom/src/valid.rs:76 — sweep sorts by min_x then keeps an unsorted `active` list scanned linearly per segment: O(n·k) with k the x-overlap set; for long horizontal-ish ring edges (tile-boundary edges from clip_close span the whole tile) k ≈ n → quadratic on big polygons; sort active by y or use the union's grid.
- [S] [layout] crates/geom/src/valid.rs:19 — `Seg` stores prev/a/b/next + 7 u32 (60 B) per segment, built for every segment of every checked feature; prev/next are only needed on a Touch; store indices.
- [S] [repeat-work] crates/geom/src/valid.rs:51 — winding/area recomputed here although clip `seal` and snap `reduce` already computed each ring's area.

### crates/geom/src/union.rs
- [M] [alloc] crates/geom/src/union.rs:16 — `Work::default()` per `union` call: ~27 Vecs (and two Grids, a Rings) freshly allocated and grown per unit; keep `Work` in the per-thread Scratch.
- [L] [arithmetic] crates/geom/src/union.rs:718 — every geometric primitive (`sub`, `cross`, `orient`, `along`, `angle`, `passes`, loop `area`) is i128 although union runs on snapped tile coordinates (|v| < 2^14 incl. buffer, PLAN 4.3 E): i64 (even i32 deltas with i64 products) is exact; union is the land-cover/water merge hot path.
- [M] [repeat-work] crates/geom/src/union.rs:25 — `is_valid(&work.one)` re-validates every union result (an O(n·k) sweep with i128) although the union is built to be valid; keep it as a debug assertion or run it only when the noding hit MAX_ROUNDS / a fallback path.
- [M] [algorithm] crates/geom/src/union.rs:186 — splits sorted with a comparator that recomputes `along` (i128 dot) per comparison; and `graph` sorts half-edges with `angle` (i128 cross) per comparison; precompute keys.
- [S] [algorithm] crates/geom/src/union.rs:157 — hot-pixel `snap` tests every segment against every hot point (all segment ends + splits) in its covered grid cells: with long segments over a dense grid this is O(segments × hot points in bbox).
- [S] [algorithm] crates/geom/src/union.rs:310 — `below` scans every grid row from 0 to p's row in one column per component start and per hole `holder`; fine per call, but per hole it is O(rows × items).
- [S] [arithmetic] crates/geom/src/union.rs:809 — `Grid::axis` does an i64 division per call, called per covered cell per segment; precompute a shift (make `size` a power of two).
- [S] [per-item] crates/geom/src/union.rs:22 — counters incremented through `BTreeMap::entry(&str)` per dropped group (see core Counters).

## kiln_store

### crates/store/Cargo.toml, src/lib.rs
- [S] [idiom] crates/store/Cargo.toml:14 — store depends on rayon only for `finish`'s parallel cell hashing; fine. Nothing else.

### crates/store/src/rows.rs
- [M] [per-item] crates/store/src/rows.rs:80 — `str_at` runs `std::str::from_utf8` (full UTF-8 validation) on **every string read**: every attribute fetch in the bake (names, classes, matches, spans) and every string hashed in `cell_hash`; validate once per heap at open (or hand out `&[u8]`, since MLT writes bytes anyway).
- [S] [alloc] crates/store/src/rows.rs:64 — `Value::to_attr` allocates owned Strings/Vecs; used by cut per attribute per feature. (see cut.rs)
- [S] [layout] crates/store/src/rows.rs:31 — `PartRow.size: f64` carried in every part row though only derive needs it (2.5: excluded from the hash).

### crates/store/src/columns.rs
- [M] [per-item] crates/store/src/columns.rs:141 — `Sink::put` is one `BufWriter::write_all` call (with error check, bounds and memcpy) per scalar value: the writer emits ~25 tiny writes per piece/feature row across ~40 open column files; batch per cell/feature into typed Vec buffers and write slices.
- [S] [layout] crates/store/src/columns.rs:124 — 64 KiB BufWriter per column file × (index 9 + per dataset ~25 + 2-4 per attribute) files open at once; fine for memory, but every flush is a separate small write syscall per file: hundreds of files written round-robin, poor sequential I/O.
- [S] [idiom] crates/store/src/columns.rs:70 — `open_or_absent` uses `path.exists()` then `open`: two syscalls; open and match NotFound.

### crates/store/src/attrs.rs
- [L] [layout] crates/store/src/attrs.rs:147 — every attribute column is dense: a null Int/Float still writes 8 bytes, a null Str still writes an 8-byte offset, a null list a list offset; with the wide default lists (19 building attrs, most null) on 28.6 M buildings this is several GB of zeros (likely a big part of the 12 GB Turkey store); store sparse (valid bits + values only for non-null rows, rank via popcount) or drop unused attributes.
- [L] [per-item] crates/store/src/attrs.rs:325 — `AttrTable::get(path, row)` finds the column by **linear string comparison over all field names** on every call, and `FeatureView::attr`/`TupleView::attr` use it per feature per attribute per unit; resolve paths to column indices once at rule build and call `get_at`.
- [M] [alloc] crates/store/src/attrs.rs:131 — the writer takes `&[Option<AttrValue>]` (owned `String`/`Vec<String>`/`Vec<(String,String)>`): every attribute value of every feature is heap-allocated upstream just to be copied into the sink; accept borrowed values (`Value<'_>`) or raw bytes from the record.
- [S] [layout] crates/store/src/attrs.rs:42 — string offsets are u64 per row (PLAN 6 notes it): 8 B per row per string column even for null rows.
- [S] [per-item] crates/store/src/attrs.rs:134 — a `mismatch` closure and a match per value per row; fine, but `assert_eq!` on value count per row.

### crates/store/src/hash.rs
- [L] [alloc] crates/store/src/hash.rs:20 — `Feed::new()` allocates a 128 KiB buffer **per cell** (`cell_hash` is called for every index row, millions of cells), most cells hashing a few hundred bytes; keep one Feed per rayon thread (map_init) and reset it.
- [L] [repeat-work] crates/store/src/hash.rs:99 — `hash_feature` re-hashes the entire referenced feature row (class strings, facts, every attribute incl. string maps; for lines every range and every tuple's attributes) **in every cell that references it**: a long stroke or a big polygon in 100s of cells (and again per level) is hashed 100s of times; hash each feature row once into a per-feature u128 column (parallel) and feed that into cell hashes (would change hash bytes: one-time format change, keys change once).
- [M] [repeat-work] crates/store/src/hash.rs:93 — `hash_class` (manifest BTreeMap lookup + Vec index + two length-prefixed strings) runs per piece and per feature; precompute per-(dataset, class code) hash bytes once.
- [M] [parallel] crates/store/src/hash.rs:205 — `build_tree` is sequential over all cells with a `Vec<Vec<_>>` per level, a sort per level and a fresh `Hasher` per node; parallelize per level (nodes are independent given the child level).
- [S] [per-item] crates/store/src/hash.rs:149 — `self.ds[&ds]` BTreeMap lookup per cell; index by code.

### crates/store/src/manifest.rs
- nothing to note (read once).

### crates/store/src/reader.rs
- [L] [per-item] crates/store/src/reader.rs:527 — every `FeatureView` accessor (`id`, `class`, `tiebreak`, `part`, `attr`, ...) does `self.store.ds[&self.ds]`, a **BTreeMap lookup by DatasetId per field access**; the bake calls these per piece/feature/attribute; make `FeatureView` hold `&DsTables` (resolved once per unit/dataset) and index by code elsewhere (`Store.ds` should be a `Vec` by code).
- [M] [per-item] crates/store/src/reader.rs:592 — `TupleView::attr` = BTreeMap lookup + linear string search per span per field (see attrs.rs:325).
- [M] [algorithm] crates/store/src/reader.rs:343 — cell rows are ordered (read_level, level, hilbert, dataset), so a `CellRange` of one dataset scans the interleaved rows of **all** datasets and skips by `dataset != code`; with 10 datasets a read touches ~10x the index rows; order the index (read_level, dataset, level, hilbert) or keep a per-dataset index.
- [S] [repeat-work] crates/store/src/reader.rs:347 — `ix.node(i)` runs `Node::from_hilbert` (z-iteration loop) per cell per read; and `CellEntry` does it again in `cells()`; callers often only need hilbert.
- [S] [repeat-work] crates/store/src/reader.rs:382 — `keep` copied element-wise through `KeepZoom(k)` map, and `index` copied, into Batch per read: cheap memcpys, but the bake could borrow these straight from the mmap (only xy needs the rebase).
- [S] [algorithm] crates/store/src/reader.rs:77 — `lower_bound` binary search compares tuples across three separate mmapped columns (3 cache misses per probe); a single packed u64 key column (rl:4|level:5|hilbert:...) would be one.
- [S] [idiom] crates/store/src/reader.rs:166 — `attr_fields` clones a whole `DatasetSettings` (all specs) just to call `tuple_fields`.
- [S] [layout] crates/store/src/reader.rs:26 — index has a `vertex_count.u64` column not in PLAN 2.5's layout; harmless, but u64 for a per-cell vertex count.

### crates/store/src/writer.rs
- [L] [parallel] crates/store/src/writer.rs:208 — `StoreWriter` is a single-threaded sink: merge writes every feature row and every cell (all pieces, all vertices of the store) through one `&mut self` with per-value `put`s; at 12 GB of store this sequential tail is a large share of ingest wall time; let writers build per-cell/per-chunk column buffers in parallel and only append slices sequentially (or write disjoint pre-sized file regions in parallel).
- [L] [io] crates/store/src/writer.rs:469 — derive (`levels`) rewrites the **entire base** (all read-level-13 piece/vertex/interior columns, i.e. most of the store bytes) into `.levels` via `copy_base` and then renames, because base and low levels share one set of column files; every derive re-run copies ~the whole store; keep low levels in their own files so derive writes only levels 0..P.
- [M] [repeat-work] crates/store/src/writer.rs:567 — `finish` re-opens the store and hashes **every** cell, including all unchanged base cells in derive; for base cells whose referenced part keeps did not change, the old `index/hash.u128` value could be reused.
- [M] [io] crates/store/src/writer.rs:276 — derive `std::fs::copy`s every part/keep.i16 column then edits via MmapMut by random part writes; fine, but combined with copy_base the derive writes the store twice over.
- [M] [alloc] crates/store/src/writer.rs:507 — `copy_base` collects the whole shifted `piece_vertex_start` column of each dataset into a Vec (8 B × all base pieces; hundreds of MB on a country) instead of streaming in chunks.
- [M] [per-item] crates/store/src/writer.rs:380 — `part_keep` per part: two BTreeMap lookups (`levels.old.ds[&ds]`, `keeps.get_mut(&ds)`) plus a `bytemuck::cast_slice_mut` of the whole map per call; resolve per dataset once and take a slice of keeps per feature.
- [M] [layout] crates/store/src/writer.rs:397 — `cell` takes `&[WorldXY]` (16 B per vertex) and converts to u32 grid steps in scratch buffers; the producers (cut, merge, derive) could hand over u32 grid steps directly (they read them from u32 records in the first place: inverse conversions on both sides).
- [S] [repeat-work] crates/store/src/writer.rs:413 — `key.node.hilbert()` recomputed per cell although the caller sorted by it.
- [S] [per-item] crates/store/src/writer.rs:409 — `self.ds.get_mut(&key.ds)` BTreeMap per cell, `rows(ds)` per feature and per tuple; index by code.
- [M] [alloc] crates/store/src/writer.rs:698 — `FeatureIn { parts: Vec, ranges: Vec, attrs: Vec<Option<AttrValue>> }` forces 3+ heap allocations (+ one per string value) per feature row on the caller; accept slices / borrowed values.
- [S] [repeat-work] crates/store/src/writer.rs:583 — tree nodes iterated three times into three Vecs then written; one pass.
- [S] [io] crates/store/src/writer.rs:607 — `dir_bytes` walks every store directory after finish (hundreds of files); counts are known from the writer.

### crates/store/src/cut.rs
- [M] [repeat-work] crates/store/src/cut.rs:37 — `cut` reads every kept cell twice (`walk` once to mark features, once to copy), each read rebasing vertices; then converts the grid xy back to world via `to_world` for `StoreWriter::cell`, which shifts them back to u32 grid steps: read → rebase → to_world → >>4, four conversions of the same u32.
- [M] [parallel] crates/store/src/cut.rs:26 — the whole cut is sequential (feature copy, tuple copy, cell walk).
- [M] [per-item] crates/store/src/cut.rs:113 — per kept feature: `f.attr(path)` (BTreeMap + linear name search, see reader) and `Value::to_attr` (owned strings) per attribute, plus Vec allocations for parts/ranges/attrs.
- [S] [algorithm] crates/store/src/cut.rs:253 — high levels are walked in Hilbert chunks of 4096 with one `store.read` per dataset per chunk even for empty chunks; for a planet cut at z13 the kept range spans millions of chunk × dataset calls; iterate the index rows in range instead.
- [S] [per-item] crates/store/src/cut.rs:126 — `kept[&ds]` BTreeMap + binary search per piece to renumber.
- [S] [algorithm] crates/store/src/cut.rs:322 — `Bits::ones` tests 64 bits per word with a filter; use trailing_zeros iteration.

## kiln_ingest

### crates/ingest/Cargo.toml, src/lib.rs
- [M] [contract] crates/ingest/src/lib.rs:149 — `run` never removes the work directory after the last pass (and no pass is seen deleting its consumed inputs here), against cost rule "work files ... are gone when ingest ends" — matches the 21 GB left behind on Turkey; delete each run file once its consumer pass finishes, and the dir at the end. (confirm in merge/derive)
- [S] [idiom] crates/ingest/src/lib.rs:166 — every pass is run inside one rayon pool via `install`, but `IngestCtx::dataset_code` (linear scan of the settings BTreeMap) is called per feature from map/shape; precompute a code table.
- [S] [dead] crates/ingest/Cargo.toml:10 — `blake3` dependency in ingest: check use (tuple hash in merge?). (unconfirmed)

### crates/ingest/src/source.rs
- [L] [per-item] crates/ingest/src/source.rs:507 — attribute decode is row-at-a-time over Arrow columns: per row × per attribute, `descend` does `column_by_name` (linear name search in the struct) per path step, `int_at`/`float_at`/`str_at` try up to 8 dynamic downcasts (`as_primitive_opt::<T>` chain, string/large-string/view/dictionary) per value; resolve each path to a concrete typed array once per batch and iterate rows over it.
- [L] [alloc] crates/ingest/src/source.rs:522 — every decoded string becomes an owned `String` (`to_owned`), every string list a `Vec<String>`, every map a `Vec<(String,String)>` (two allocations per entry): with the default wide attribute lists (names.common maps on every row, source_tags) this is several allocations per feature row before the record is serialized to bytes; encode straight from the Arrow slices into the record byte buffer.
- [M] [repeat-work] crates/ingest/src/source.rs:410 — dictionary-encoded strings are resolved per row through `int_at` on keys then `str_at` on values (with null checks and downcasts each time); class/subtype (dictionary columns in Overture) should map dict keys → ClassCode once per batch.
- [S] [per-item] crates/ingest/src/source.rs:682 — WKB `points` reads each f64 through `take::<8>` with an Option per coordinate after already checking the total length; read the whole coordinate block with `chunks_exact` without per-value checks.
- [S] [repeat-work] crates/ingest/src/source.rs:602 — `decode` makes a second pass over all coordinates for `is_finite`, and `intersects` a third pass for the bbox; fold into the decode loop.
- [S] [io] crates/ingest/src/source.rs:317 — `OpenFile::read` opens a new file handle (and for remote a new HttpFile) per row group; fine, but each projected column chunk becomes a separate `get_bytes` (one HTTP range request per column chunk per row group for remote).
- [S] [per-item] crates/ingest/src/source.rs:263 — `overlaps` finds stats columns by building `column_path().string()` (allocates) for each column, 4 times per row group.
- [S] [alloc] crates/ingest/src/source.rs:158 — `Strokes::step` builds a new `group` Vec and `out` Vec per join cell (check path only).

### crates/ingest/src/remote.rs
- [M] [io] crates/ingest/src/remote.rs:198 — `HttpFile::reader` (used by parquet's `get_read`) requests `bytes=start-` (to the end of the file) and reads only what it needs, leaving the server streaming the rest; give it a bounded range.
- [S] [io] crates/ingest/src/remote.rs:178 — every `get_bytes` is a separate synchronous range request: one round trip per column chunk; coalesce adjacent column chunks of a row group into one request (parquet's async reader does this).
- [S] [bug] crates/ingest/src/remote.rs:147 — the retry treats every non-4xx error (including errors in the middle of reading a body) the same; 5xx and transport errors are retried, but `read_to_vec` failures after `fetch` are not retried at all.

### crates/ingest/src/plan.rs
- [M] [contract] crates/ingest/src/plan.rs:226 — `scan` decodes the `subtype` and `class` columns of every planned row group to build the class dictionary, and `map` decodes them again per row: two decodes of the same bytes (cost rule "one decode"), and for a remote source two downloads; take the dictionary from column-chunk dictionary pages / statistics, or let map build class codes and remap at merge.
- [S] [alloc] crates/ingest/src/plan.rs:237 — per batch a `HashSet<(Option<&str>, Option<&str>)>` hashed with SipHash per row; a dictionary-page read would avoid the row loop entirely.
- [S] [parallel] crates/ingest/src/plan.rs:232 — row groups of one file are scanned sequentially inside the per-file parallel map: a few huge files (Overture building files are large) serialize the scan.

### crates/ingest/src/map.rs
- [L] [parallel] crates/ingest/src/map.rs:150 — `each_unit` processes row groups in lock-step windows of 2×threads: all workers wait for the slowest row group of the window, then the single-threaded `sink` pushes every record of the window into the sorters while all workers are idle; use a pipelined channel (workers keep producing, an ordered collector consumes) or push into per-thread sorter shards.
- [L] [alloc] crates/ingest/src/map.rs:639 — `cut_feature` builds a `PieceRec` per piece with `sink.xy[r].to_vec()` and `sink.keep[r].to_vec()` (two allocations per piece), plus a `Vec<PieceRec>`, `Vec<InteriorRec>`, a `FeatureRec` with `Vec<PartRow>`, and a `Counters` BTreeMap per feature, only for the records to be serialized to bytes by the sorter; serialize directly from `PieceSink` into the sorter's byte buffer.
- [L] [per-item] crates/ingest/src/map.rs:299 — per row per attribute `batch.column_by_name(&a.root)` (linear search over the batch schema by string) then `attr_value`; resolve the root columns once per batch.
- [M] [alloc] crates/ingest/src/map.rs:293 — `ClassKey { subtype: String, class: String }` allocated per row and then `plan.class_code` binary-searches the class list with String comparisons per feature; map the dictionary/string to a ClassCode with a per-batch cache.
- [M] [alloc] crates/ingest/src/map.rs:272 — `s.parse::<GersId>()` allocates a `String` per row (see core dataset.rs:166).
- [M] [arithmetic] crates/ingest/src/map.rs:496 — `ring_area_m2` allocates a Vec per ring and runs `unproject` (sinh + atan) + tan per vertex and tan + atan2 per edge: ~5 transcendental calls per stored vertex, on coordinates that were just projected *from* lon/lat (inverse work); compute area_m2 from the lon/lat the WKB gave (before projecting) in the same loop, or skip it for datasets no profile filters by area.
- [M] [repeat-work] crates/ingest/src/map.rs:463 — `part_size` (an i128 shoelace over the ring) is computed in `keep_feature` (543) and again in `cut_feature` (655), and `signed_area2` already ran in `ring_xy` (436) for orientation: three area passes per ring; compute once and carry it in WholePart.
- [M] [algorithm] crates/ingest/src/map.rs:526 — `keep_feature` filters *all* junction marks for every part (`marks.iter().filter(|m| m.part == p)`): O(parts × marks); multipolygons with thousands of parts (land, water) go quadratic; marks are sorted by part, so slice by part with one pointer.
- [M] [per-item] crates/ingest/src/map.rs:271 — `bump(&mut out.counters, "features.read", 1)` is a BTreeMap `entry` per row; count with local integers and add once per batch (same for every bump in this file and `Cut.counters` per feature at 600-626, merged entry by entry at 725).
- [M] [alloc] crates/ingest/src/map.rs:334 — multi-part lines clone `values` and `ranged` (deep copies of attribute strings) per part.
- [M] [layout] crates/ingest/src/map.rs:309 — every ring/line/point gets its own `Vec<WorldXY>` (16 B/vertex) plus a `vertex_keep` Vec; a point feature carries `Vec<WholePart>` of one `Vec` of one vertex, runs `dp_keep` (3 Vec allocations) and `cut` (prev/next arrays) — heavy machinery per point for millions of place points; give points a direct path.
- [S] [per-item] crates/ingest/src/map.rs:50 — `ctx.dataset_code(wf.ds)` (linear scan) and `class_code` (binary search with String compares) per feature inside the parallel map.
- [S] [alloc] crates/ingest/src/map.rs:42 — `m.whole.into_iter().partition(...)` allocates two Vecs per unit; then `cuts` collects all features' records of a row group into memory before the sink sees them.
- [S] [arithmetic] crates/ingest/src/map.rs:444 — `signed_area2` in i128 per vertex; relative coordinates of a ring within one z13 cell fit i64 products; use i64 with an i128 fallback for rings spanning > 2^31 units.
- [M] [contract] crates/ingest/src/map.rs:836 — shared datasets write each whole feature (all vertices, attributes) to a `whole.<ds>.run` work file that shape reads back, and then shape writes the pieces: each shared feature's geometry is written to disk twice before the store (cost rule "one write"); the whole run exists only because junctions are needed before DP. (design-level; flag)
- [S] [alloc] crates/ingest/src/map.rs:829 — `WholeSink::push` allocates a `rows` Vec per unit and does a BTreeMap lookup per whole feature and per ring.

### crates/ingest/src/records.rs
- [L] [alloc] crates/ingest/src/records.rs:242 — every `decode` materializes owned structs: `Vec<WorldXY>` per part/piece (via per-element `get_point`), `Vec<KeepZoom>`, `Vec<u32>`, a `String` per attribute string (`to_vec` + UTF-8 re-validation of bytes we wrote ourselves), `Vec<(String,String)>` per map; all run readers (merge reads every piece, feature, line and whole record) pay several allocations per record; give consumers borrowed views over the raw bytes (zero-copy `&[u8]` cursors) and bulk-copy coordinate arrays.
- [M] [layout] crates/ingest/src/records.rs:335 — `PieceRec` byte form has a ~64 B fixed header (ds, level, hilbert u64, class, tiebreak u64, id u128, source_part, part, offset, left, right, three u32 lengths) per piece, plus the 4 B length prefix from RunWriter; a typical building piece has ~6 vertices (60 B of xy+keep): the header doubles the piece work files; tiebreak/id/class/source_part are feature-level facts repeated per piece (carry a u64 feature sequence number instead and join at merge).
- [M] [layout] crates/ingest/src/records.rs:293 — `SegmentRec` is 49 B on disk (+4 B length prefix) with a 16 B GersId per segment; PLAN 4.3 F budgets ~28 B; partner detection needs only a dataset-local feature number (already present as `feature`) — drop `id` or replace by a u32 rank; in memory the struct is ~72 B (two 16 B WorldXY + u128).
- [M] [per-item] crates/ingest/src/records.rs:686 — `get_xy`/`get_keeps`/index decode element-by-element through `take::<N>` with an EOF check each; the count is known, so check once and convert with `chunks_exact`.
- [S] [layout] crates/ingest/src/records.rs:215 — `WholeFeature` stores the class as two strings in the run (and decode allocates them), then shape converts back to a ClassCode by binary search; store the ClassCode.
- [S] [per-item] crates/ingest/src/records.rs:579 — `put_ds` does a linear `position` over `OvertureType::ALL` per record.
- [S] [idiom] crates/ingest/src/records.rs:82 — `PieceRec` derives `Ord` over all fields including `xy`/`keep`/`index` Vecs: equal-key comparisons fall through to Vec comparisons; only the key fields matter.

### crates/ingest/src/runs.rs
- [L] [repeat-work] crates/ingest/src/runs.rs:75 — `Sorter::push` **encodes every record just to measure its size and throws the bytes away**, keeps the owned struct, and encodes it again in `write_sorted`; every sorted record is serialized twice. Keep the encoded bytes in an arena with a fixed-width key prefix and sort `(key, offset)` pairs (no owned structs, no second encode).
- [L] [io] crates/ingest/src/runs.rs:107 — `finish` with spilled chunks k-way-merges them into one new run file (decode every record, re-encode, rewrite all bytes), and the consumer (merge) then k-way-merges the per-pass runs again: spilled records are written to disk twice and read twice before the store (cost rule "one write"); hand the chunk list to the consumer and merge once.
- [M] [bug] crates/ingest/src/runs.rs:78 — the memory budget counts encoded bytes + `size_of::<R>()`, but the in-memory record holds `Vec<WorldXY>` (16 B per vertex vs 8 B encoded), Strings with allocator overhead, etc.: real heap use is 2-3x the counted budget, so peak RSS is not bounded by `--memory-mb`.
- [M] [parallel] crates/ingest/src/runs.rs:96 — `spill` (parallel sort, then a sequential encode + write of the whole chunk) runs inline in the single-threaded sink of map/shape/strokes, stalling the producer pipeline for the whole spill; spill on a background thread with double buffering.
- [M] [algorithm] crates/ingest/src/runs.rs:253 — `Merged` keeps whole owned records (PieceRec with three Vecs) in a `BinaryHeap<Reverse<(R, usize)>>`, moving and comparing full structs with derived `Ord`; heap of (key, source) with records parked per source is cheaper; and a loser tree halves comparisons.
- [M] [alloc] crates/ingest/src/runs.rs:205 — `RunReader::refill` copies each record into `raw` with a `read_exact` per record (two syscall-free but per-record buffer calls) then decodes into a fresh `Vec<io::Result<R>>` per 256 KiB batch; mmap the run file and decode slices in place.
- [M] [parallel] crates/ingest/src/runs.rs:210 — parallel decode in 256 KiB batches: each batch is a rayon fork/join (and the consumer waits for the whole batch) — fine for big records, but for 20-30 B records (JunctionMark, RingRec, SegmentRec) the overhead of the join barrier is comparable to the decode work; prefetch the next batch while the consumer works.
- [S] [bug] crates/ingest/src/runs.rs:259 — `Merged::open` silently treats a missing run file as empty (`filter(|p| p.exists())`): a lost or never-written pass output (e.g. `--from-pass` misuse) yields a store with features silently missing instead of an error.
- [S] [io] crates/ingest/src/runs.rs:162 — `RunWriter::push` writes a 4 B length prefix per record; record lengths for fixed-size records (SegmentRec, JunctionMark, InteriorRec, RingRec, PartnerRec) are constant: 8-15% of those files is length prefix.

### crates/ingest/src/shared.rs
- [L] [parallel] crates/ingest/src/shared.rs:43 — the whole `shared` pass is single-threaded: one sequential scan of the sorted segment run, a group Vec per segment, partner hashing, a second external sort of PartnerRec, and a sequential ring walk (cost rule "every pass parallel"); split the sorted run into ranges at group boundaries and process ranges in parallel.
- [M] [per-item] crates/ingest/src/shared.rs:125 — a fresh `blake3::Hasher` + finalize per partnered segment (cost rule: no hash call per item); a partner set of 1-2 ids can be represented exactly (the other id itself, or a sorted pair hashed cheaply/XOR-folded).
- [M] [alloc] crates/ingest/src/shared.rs:118 — `partners` allocates and sorts an `ids` Vec for every segment group, including the ~all groups of size 1 (no partner); return early when `group.len() < 2`.
- [M] [repeat-work] crates/ingest/src/shared.rs:68 — PartnerRec records get a second external sort (by feature, part, index) after the segment sort, plus a third per-ring pass over `rings.<ds>.run`; for each ring the partner set per vertex is a `Vec<Option<u128>>` (24 B per vertex).
- [S] [algorithm] crates/ingest/src/shared.rs:49 — group equality compares `(ds, a, b)` tuples of `WorldXY` (16 B each) per segment.

### crates/ingest/src/shape.rs
- [M] [parallel] crates/ingest/src/shape.rs:26 — batches of 4 M vertices are read sequentially (decode, marks per feature), processed in parallel, then pushed sequentially into the sorters: three barriers per batch with idle cores at each; pipeline them.
- [M] [repeat-work] crates/ingest/src/shape.rs:44 — `class_code` binary-searches the class dictionary with String compares per whole feature, because the whole run stored the class as strings (records.rs:215).
- [S] [alloc] crates/ingest/src/shape.rs:63 — `marks_of` allocates a Vec per feature even when the feature has no marks (the common case).

### crates/ingest/src/strokes.rs
- [M] [parallel] crates/ingest/src/strokes.rs:39 — strokes are built one z8 join cell at a time: sequential group read, `cell_strokes` (inner par_iter), parallel cut, then sequential push; every cell is a full barrier, and small cells use a fraction of the cores; process several cells concurrently with an ordered sink.
- [L] [alloc] crates/ingest/src/strokes.rs:269 — `tuple` deep-clones every whole-line attribute (`rec.attrs.get(i).cloned()`, incl. names.common maps) and the ranged value for **every range of every line**, then `stroke` (414) clones the values again for every stroke range, then merge hashes and dedups them; tuples should be interned (hash once per distinct tuple) and referenced by index.
- [M] [repeat-work] crates/ingest/src/strokes.rs:447 — `stroke` converts the line's `ClassCode` back to a `ClassKey` (two String clones) for the WholeFeature, and `run` (55) converts it back to a `ClassCode` with `class_code` (binary search, string compares): inverse conversions per stroke.
- [M] [arithmetic] crates/ingest/src/strokes.rs:469 — `length_m` unprojects both ends of every segment (each vertex twice: sinh+atan each) and does sin²/cos/cos/asin per segment: ~8 transcendental calls per stroke vertex; unproject each vertex once and reuse cos(lat).
- [M] [alloc] crates/ingest/src/strokes.rs:553 — `cut_stroke` copies `xy`, `keep` and `index` of every piece into three new Vecs (`to_vec`) for a PieceRec that is immediately serialized (as map.rs:639).
- [S] [alloc] crates/ingest/src/strokes.rs:129 — `Line::new` allocates `fractions`, `extents`, `starts`, `ranges` and the new xy Vec per source line; `insert_boundaries` always copies xy even with no fractions.
- [S] [arithmetic] crates/ingest/src/strokes.rs:348 — `straightness` widens to i128 to compute a dot product that is then converted to f64; i64/f64 suffice.
- [S] [repeat-work] crates/ingest/src/strokes.rs:563 — `part_size` recomputes the planar stroke length right after keep_feature computed it (keep_feature also calls part_size).
- [S] [per-item] crates/ingest/src/strokes.rs:500 — a `Counters` BTreeMap per stroke merged per stroke into the pass counters.

### crates/ingest/src/merge.rs
- [L] [io] crates/ingest/src/merge.rs:235 — `split` k-way-merges the piece (and interior) runs of the three passes, then **rewrites every piece** into a per-dataset run, pushes an `Ask` per piece into an external sorter (sorted by owner: a second sort of a per-piece record), `rows` emits an `Answer` per piece into another external sorter (sorted by seq: a third), and the cell loop reads the per-dataset run and the answers back: per piece that is ≥3 extra writes, 2 extra sorts and 3 extra reads on top of map's sorter (cost rules one write / one sort). The join exists only to turn (tiebreak, id, source_part) into a feature row number: compute row numbers from the (much smaller) sorted feature key list held in memory (or as a sorted mmapped key column) and binary-search it while streaming pieces in cell order.
- [L] [repeat-work] crates/ingest/src/merge.rs:389 — the feature runs are merged and fully decoded twice: once in `tuples` (only to collect line ranges, but every polygon/point FeatureRec with all its attributes is decoded and dropped) and again in `rows`; split line features from the start, or do both in one pass.
- [L] [parallel] crates/ingest/src/merge.rs:85 — the cell write loop is sequential: for every cell, every dataset's `head()` is polled and each record decoded, copied into `CellBuf`, then written through the single-threaded `StoreWriter` (see store writer.rs:208); `rows` is also one sequential stream over all features.
- [L] [contract] crates/ingest/src/merge.rs:23 — merge never deletes `merge/` (per-dataset piece/interior runs, asks, answers, tuple-uses, tuple-answers) nor the consumed pass runs (`pieces.*.run`, `features.*.run`, `lines.run`, `segments.run`, `whole.*.run`, `partners.run`, …): these are the 21 GB of work files left after a Turkey ingest; remove each input once consumed.
- [M] [per-item] crates/ingest/src/merge.rs:481 — `hash_values` creates a blake3 hasher per range (millions of ranges), and `TupleUse` carries the full owned `values` through an external sort (strings sorted and rewritten twice); intern tuples in strokes instead.
- [M] [alloc] crates/ingest/src/merge.rs:555 — `Owned::take` allocates a fresh `Vec<(R, FeatureRef)>` per (cell, dataset) and the main loop calls `head()` on every dataset for every cell (O(cells × datasets) polling); `CellBuf::piece` copies the decoded `Vec<WorldXY>` (16 B/vertex) that `StoreWriter::cell` then shifts back to u32.
- [S] [repeat-work] crates/ingest/src/merge.rs:114 — `Node::from_hilbert(level, hilbert)` per cell, and `StoreWriter::cell` recomputes `hilbert()` from it.
- [S] [algorithm] crates/ingest/src/merge.rs:263 — duplicate detection `prev == rec` uses the derived `PartialEq` of PieceRec, comparing whole vertex Vecs for every consecutive pair; equal keys are rare, compare the key first (derive does, but it still copies).
- [S] [per-item] crates/ingest/src/merge.rs:415 — dataset lookup by `datasets.iter().find` per tuple group.
- [S] [idiom] crates/ingest/src/merge.rs:537 — every single-file read goes through `Merged` (a BinaryHeap of one) instead of a plain RunReader.

### crates/ingest/src/derive.rs
- [L] [per-item] crates/ingest/src/derive.rs:386 — `filter` calls `boundary` for **every vertex not present at the level** of line datasets (at low levels that is most vertices): each call builds a `FeatureView` (BTreeMap lookup) and binary-searches the feature's ranges through `view.range(mid)` (more BTreeMap lookups per probe); and `filter` runs again at every level in `stitch`. Precompute a per-strand boundary bitmask (or the sorted range starts) once when the strand is built.
- [L] [alloc] crates/ingest/src/derive.rs:301 — `base_strands` allocates `xy` (re-widened to 16 B WorldXY via `to_world`), `vkeep` and `index` Vecs for **every base piece of every reaching dataset**, and only afterwards tests `s.present(self.low)` and drops most of them; test presence (part keep, earliest) first, then filter while copying.
- [M] [parallel] crates/ingest/src/derive.rs:149 — `part_keeps` is a sequential loop over every part of every feature (FeatureView BTreeMap lookups per part, `writer.part_keep` two BTreeMap lookups + cast per part); a parallel pass over the part_size column writing into the keep column slice.
- [M] [parallel] crates/ingest/src/derive.rs:169 — `thin` walks every z13 cell of the point datasets sequentially, reading each cell, doing `view.attr(path)` (linear name search) per rank path per point and a `Box<[f64]>` allocation per candidate.
- [M] [repeat-work] crates/ingest/src/derive.rs:227 — `levels` scans the whole base index once to find the tops, then again per top (`each_cell` over the span); `each_cell` turns every index row into a Node (`from_hilbert`) only to call `.hilbert()` on it again (inverse work).
- [M] [parallel] crates/ingest/src/derive.rs:262 — per top (z P cell) the base cells are processed in parallel but `stitch` of the top and every coarser level (Pyramid) run sequentially on one thread between tops: a barrier per top.
- [M] [io] crates/ingest/src/derive.rs:748 — every level cell's strands are encoded into `level-<l>.run` work files and decoded back in `write`, then copied into Scratch and written to the store: each level vertex goes through a work file before the store.
- [M] [repeat-work] crates/ingest/src/derive.rs:406 — `write` runs `each_cell` over the whole base index for every (r, l) pair with l ≤ r ≤ P (45 scans for P = 8) only to find cells with interiors, and re-reads each interior cell's records once per read level r ≥ l.
- [M] [alloc] crates/ingest/src/derive.rs:515 — `join` allocates `heads: Vec<bool>`, `slots: Vec<Option<Strand>>` and `split_off` per part group per level cell; `stitch` allocates `out` and `group` per cell.
- [S] [algorithm] crates/ingest/src/derive.rs:451 — `here.contains(&i)` linear search per dataset per cell; and `Node::from_hilbert(l, h)` recomputed inside the dataset loop (454) for each dataset.
- [S] [per-item] crates/ingest/src/derive.rs:469 — three `counters.entry(&str)` BTreeMap updates per (cell, dataset).
- [S] [repeat-work] crates/ingest/src/derive.rs:35 — the store is opened twice (once inside `StoreWriter::levels`, once here): every column mmapped twice.
- [S] [algorithm] crates/ingest/src/derive.rs:913 — thinning lists insert candidates with `Vec::insert` at a partition point (O(K) shift) and `close` re-sorts the whole merged parent list with `sort_by(better)` (comparing rank slices) per group per level; a K-way merge of already sorted children is enough.
- [S] [repeat-work] crates/ingest/src/derive.rs:572 — `present` recomputes `KeepZoom::threshold(l, 1.0)` (log2 + floor) per strand per call.

## kiln_bake

### crates/bake/src/lib.rs
- [S] [idiom] crates/bake/src/lib.rs — `Scratch` holds only a Batch; the per-unit Vecs (attrs, ranges, feature buffers) are allocated afresh instead of living here; widen Scratch to own every per-unit buffer and clear between units. (unconfirmed)

### crates/bake/src/run.rs
- [M] [io] crates/bake/src/run.rs:83 — each item writes its tile bytes to a work file, then the join copies all of them into the archive: every tile byte is written twice; stream item outputs straight into the join (ordered channel) or have items write in-place regions. (unconfirmed)
- [S] [repeat-work] crates/bake/src/run.rs:109 — `layer_reports(&Archive::open(..))` re-opens and re-reads the just-written archive for reporting; gather layer stats from the item counters during the join.
- [S] [repeat-work] crates/bake/src/run.rs:197 — `Node::from_tile_id(tile_id)` per entry only to get z; carry z alongside the id.
- [S] [contract] crates/bake/src/run.rs:68 — `Archive::open(&opts.out).ok()` turns a corrupt or unreadable previous archive into "no cache" silently; distinguish NotFound from other errors.
- [S] [io] crates/bake/src/run.rs:83 — `is_done` stats a work file per item; list the work dir once into a set.
- [S] [repeat-work] crates/bake/src/run.rs — the profile is read and parsed twice (once for rules, once for the report/ctx). (unconfirmed)

### crates/bake/src/plan.rs
- [M] [repeat-work] crates/bake/src/plan.rs:82 — `estimate` scans the store index per node and per dataset with fresh ranges; the same scans repeat in `busy` (155) and again from item.rs `descend`; compute per-node feature counts once in one index pass (a prefix-sum per level over hilbert) and answer both by range lookups.
- [S] [alloc] crates/bake/src/plan.rs:176 — `ranges()` returns a new Vec per call; take `&mut Vec` scratch.

### crates/bake/src/item.rs
- [M] [parallel] crates/bake/src/item.rs:17 — work is done in batches of 512 runs with a barrier and then sequential writer pushes; cores idle at each barrier tail and during the push; use a bounded ordered channel so encoding and writing overlap.
- [M] [repeat-work] crates/bake/src/item.rs:112-113 — every unit runs `read_set` and `key_of` (hashing the cell hashes) before the cache lookup; for a fully cached archive this is the whole cost; key the cache by the Merkle node hash of the tile region so a hit costs one lookup. (unconfirmed)
- [M] [alloc] crates/bake/src/item.rs:32,110 — a `Tile` and a `Counters` BTreeMap per tile plus per-unit counters merged through `merge_counters` (62); use a fixed-index counter array per worker summed once per item.
- [M] [repeat-work] crates/bake/src/item.rs:97 — `descend` calls `busy()` per node per zoom, each a fresh index scan (see plan.rs:155); precompute.
- [S] [repeat-work] crates/bake/src/item.rs:36 — `Node::from_hilbert(z, node.hilbert() << ..)` inverse round trip (hilbert bit-loop both ways) to find the first descendant; shift the stored hilbert directly and keep (z, h) pairs.
- [S] [alloc] crates/bake/src/item.rs:27 — `Zoom::new(ctx, z)` per item per zoom rebuilds per-zoom rule state; build once per zoom in ctx.
- [S] [alloc] crates/bake/src/item.rs:42 — `tile.units()` allocates a Vec per tile.
- [M] [per-item] crates/bake/src/item.rs — cache lookups are keyed by (tile_id, layer name String); intern layers as indices. (unconfirmed, see cache.rs)

### crates/bake/src/read.rs
- [M] [algorithm] crates/bake/src/read.rs:102-104 — for each level first_level..=read_level `hilbert_ranges` walks the quadtree from `Node::root()`, calling `children()` (4× from_hilbert) per node; up to 14 root walks per unit per dataset; walk once and emit ranges for all levels on the way down, or compute ranges arithmetically from the rect at each level.
- [S] [alloc] crates/bake/src/read.rs:95 — `ranges` Vec allocated per `read_set` call; move to scratch.
- [M] [repeat-work] crates/bake/src/read.rs:85,136 — `read_set` runs once in item.rs for the cache key and again when the unit is read; keep the CellRead set from the key step. (unconfirmed, check unit.rs)
- [S] [repeat-work] crates/bake/src/read.rs:35,87 — `read_region` and `read_level` recomputed by `complete_rect` and `read_set` for the same tile.
- [S] [io] crates/bake/src/read.rs:136 — one `store.read` per level × dataset × world copy; merge into one call over sorted cells.

### crates/bake/src/select.rs
- [L] [alloc] crates/bake/src/select.rs:52 — `class.out.clone()` allocates a String per output feature; intern class outputs (index or Arc<str>).
- [L] [alloc] crates/bake/src/select.rs:48 — a fresh `Vec<Option<OutValue>>` per feature per unit; reuse a flat arena of attrs in UnitFeatures.
- [L] [per-item] crates/bake/src/select.rs:26,34,54 — `f.attr(path)` resolves attribute paths by string per feature (store AttrTable linear search + FeatureView BTreeMap); resolve paths to column indices once per rule × dataset.
- [S] [per-item] crates/bake/src/select.rs — `id`, `tiebreak`, `area_m2` are separate BTreeMap lookups per feature. (unconfirmed)
- [M] [repeat-work] crates/bake/src/select.rs — the same feature is re-evaluated (filters, class, attrs) in every tile and at every zoom it appears; cache evaluation per (feature, rule) for the item or evaluate once per feature per zoom range.

### crates/bake/src/rule.rs
- [L] [per-item] crates/bake/src/rule.rs:73 — `Source::Path(String)` kept as a string and resolved per feature; compile to a column index at rule load.
- [S] [per-item] crates/bake/src/rule.rs:269 — attribute match scalars compared as strings per feature; pre-type them against the column type.
- [M] [alloc] crates/bake/src/rule.rs — class `out` strings stored as String and cloned per feature (see select.rs:52); store as interned index.

### crates/bake/src/functions.rs
- [M] [alloc] crates/bake/src/functions.rs:103-111 — `name()` splits, collects a Vec and joins per feature/tuple; scan once and only allocate when whitespace normalisation changes the string (Cow).
- [S] [alloc] crates/bake/src/functions.rs:133 — constant strings like "bridge" returned as `to_owned()` per feature; use `&'static str` / interned values.
- [S] [repeat-work] crates/bake/src/functions.rs:145 — `script_ok` recomputes `name()`.

### crates/bake/src/features.rs
- [M] [alloc] crates/bake/src/features.rs:25-40 — `out_value` allocates per value: `Str` → `to_owned`, lists/maps → serde_json `to_string` per element plus `format!` and `join`; borrow strings from the store for the unit lifetime and write list/map JSON into one reused buffer.
- [S] [layout] crates/bake/src/features.rs — `OutFeature` owns an attrs Vec; per-feature heap allocation and clone cost (see spans.rs:91).

### crates/bake/src/spans.rs
- [M] [alloc] crates/bake/src/spans.rs:43-45,61 — `project` allocates a Vec<Option<OutValue>> (with owned strings) per range per part just to compare with the previous span; compare tuple ids or field values in place and allocate only on a new span.
- [M] [alloc] crates/bake/src/spans.rs:91-93 — `base.clone()` (attrs Vec and owned strings) per span, then clones each value again; build the span feature by moving `values` into a template.
- [S] [algorithm] crates/bake/src/spans.rs:74-79 — `skip_while` over `part.kept` from its start for every span: O(spans × kept); `partition_point` to the start.
- [S] [per-item] crates/bake/src/spans.rs:103 — `tuple.attr(path)` string lookup per range; resolve once to an index.
- [S] [repeat-work] crates/bake/src/spans.rs:52 — `feature.range(r + 1)` decoded per iteration on top of `feature.range(r)`; carry the previous range.

### crates/bake/src/points.rs
- [M] [repeat-work] crates/bake/src/points.rs:28-33 — `cell()` (i64 shift, f64 divide, floor) recomputed in every sort comparison and again in `chunk_by`; compute keys once into a Vec and sort indices by (key, layer_order).
- [S] [alloc] crates/bake/src/points.rs:17,27,39 — `keep`, `order` and a new points Vec per unit; reuse scratch, compact in place.

### crates/bake/src/order.rs
- [S] [per-item] crates/bake/src/order.rs:13,36 — sort keys compare owned Strings via the full `cmp_value` match per comparison; when sort attrs are class-like strings, intern to ranks first.

### crates/bake/src/assemble.rs
- [M] [layout] crates/bake/src/assemble.rs:12-25,85 — `Entry` is ~48 B with padding (u8, u64, bool, i64, u32, u32, bool, u32, u32) and is sorted per unit with a derived lexicographic Ord over 9 fields; pack the sort fields into one u128 (ds|feature|interior|copy-index|part|offset|!inside) plus a u32 payload and sort by key; the copy fits in a few bits as an index into `copies`.
- [S] [repeat-work] crates/bake/src/assemble.rs:45-85 — entries are rebuilt and re-sorted per unit although the store already holds pieces sorted by (feature, part, offset) per cell; a k-way merge of the per-cell runs replaces the full sort. (unconfirmed: per-cell order not checked here)
- [S] [alloc] crates/bake/src/assemble.rs:151 — `links: Vec<bool>` allocated per part; reuse a scratch Vec in Joined.
- [S] [repeat-work] crates/bake/src/assemble.rs:138-157 — `head(piece(i+1))` and `tail(piece(i))` each re-run linear keep scans; for a ring every piece's head is computed once as successor and its staircases are scanned again in `emit` (214, 232).

### crates/bake/src/merge.rs
- [M] [repeat-work] crates/bake/src/merge.rs:46-52 — every singleton group is copied into `one` and checked with `is_valid` (i128 sweep, see geom valid); most stored polygons were already valid at ingest; carry a "valid at this snap" bit or skip the check when the tile snap could not change the ring (no collapsed vertices).
- [M] [per-item] crates/bake/src/merge.rs:19-24 — sort compares whole attr vectors (owned Strings) per comparison and `chunk_by` compares them again; hash each attrs Vec once (or intern values to u32) and sort by (hash, attrs).
- [S] [idiom] crates/bake/src/merge.rs:99-122 — `cmp_attrs`/`cmp_value` duplicate order.rs:22-47 with a different null rank and no I64/F64 cross compare; one shared comparator avoids the two orders drifting.
- [S] [alloc] crates/bake/src/merge.rs:42-44,63,77 — `Rings`, `RingGroups`, `slots`, `unioned` fresh per unit and `OutFeature` clone (attrs Vec) per output; reuse scratch.

### crates/bake/src/unit.rs
- [M] [repeat-work] crates/bake/src/unit.rs:226 — `read_unit` fills `Work.reads`, a second buffer from item.rs's `scratch.reads`, so the read set computed for the cache key (item.rs:112) is computed again for every miss. Correction to the read.rs:85 note: this confirms it. Pass the key step's CellRead set through.
- [M] [repeat-work] crates/bake/src/unit.rs:245-252 — `rule.evaluate` (class String clone, attrs Vec, string-path lookups) runs before the `present` part checks and before any geometry is joined; features whose parts are all absent at this zoom, or that clip to nothing, pay full evaluation. Evaluate only after the geometry contributes (just before the push at 301/341/354).
- [M] [repeat-work] crates/bake/src/unit.rs:278-279 — every polygon part is joined twice, once at `vertex_t` and once at `KeepZoom::MAX` into `stored`, and both are copied into `region` (282-296); the stored chains are only needed when clip_close has to decide whether the square lies inside; build them lazily on that path.
- [M] [alloc] crates/bake/src/unit.rs:316,394-407 — `span_fields` builds a Vec and clones each path String per line feature per unit; its result depends only on (rule, attr_active(area)); precompute per rule (one list per area threshold) at rule load.
- [S] [alloc] crates/bake/src/unit.rs:285 — vertices go Batch → Joined → PiecesInRegion → Rings: three copies per polygon vertex before clipping; let clip_close read the Joined chains in place.
- [S] [repeat-work] crates/bake/src/unit.rs:248-251 — `present` decodes `view.part(part)` and possibly `view.part(row.polygon)` per part; the same part rows are decoded again in `rings_apart` (375) and the hole branch (271).
- [M] [alloc] crates/bake/src/unit.rs:582-589 — `columns` clones every Str value (`s.clone()`) out of features that are dropped right after; take the features by value and move strings; also `rule.name.clone()` (500) and `a.name.clone()` (592) per unit — use Arc<str> or borrow.
- [S] [repeat-work] crates/bake/src/unit.rs:553-554 — `values.clone().all(is_none)` adds a pass per attribute before the collect; detect all-null during the collect.
- [S] [alloc] crates/bake/src/unit.rs:356 — `base.clone()` (attrs Vec, Strings) per point part.
- [S] [repeat-work] crates/bake/src/unit.rs:94 — point layers are already sorted by layer order inside `place` when a label grid applies, then sorted again here.
- [S] [alloc] crates/bake/src/unit.rs:493 — `is_fill` copies the ring with `to_vec` to sort it; compare against the 4 snapped corners without allocating (ring length must be 4 or 5 first).
- [S] [idiom] crates/bake/src/unit.rs:442 — `copy_feature` duplicates merge.rs:83.
- [S] [per-item] crates/bake/src/unit.rs:81 — counters keyed by `&'static str` through a BTreeMap per unit (see Counters pattern).

### crates/bake/src/cache.rs
- [M] [repeat-work] crates/bake/src/cache.rs:24-41 — on a warm re-bake every unit still runs `read_set` (root quadtree walks) and feeds 24 bytes per read cell into blake3 one small update at a time; a fully cached bake costs O(units × cells read). Key on the store's Merkle node hashes covering the read region (a few nodes per unit) and skip per-cell walks.
- [S] [arithmetic] crates/bake/src/cache.rs:33-34 — two tiny `update` calls per cell; blake3 is slow on small inputs; write (copy, hash) pairs into a stack buffer and update once per read.
- [S] [alloc] crates/bake/src/cache.rs:9 — `unit_key` allocates a reads Vec per call (used by check/tests). (unconfirmed caller set)

### crates/bake/src/watch.rs
- [M] [repeat-work] crates/bake/src/watch.rs:40 — each profile save runs a full `bake`: re-opens the store, re-plans, and recomputes every unit key of every layer although only the changed layers' rule hashes moved; diff the rule hashes and only revisit units of changed (layer, zoom) rules, copying the rest from the previous archive by range. (unconfirmed: bake internals re-open the store)
- [S] [contract] crates/bake/src/watch.rs:40 — the same `run` report is passed into every iteration; counters and layer reports may accumulate across bakes. (unconfirmed)

## kiln_mlt

### crates/mlt/Cargo.toml
- Nothing to note.

### crates/mlt/src/lib.rs
- [M] [layout] crates/mlt/src/lib.rs:49 — `AttrValues::Str(Vec<Option<String>>)` forces one owned String per feature per string column (bake/unit.rs:585 clones them) only for encode.rs:159 to hash them back into a dictionary; hand over a dictionary (`Vec<&str>` or interned ids) plus `Vec<Option<u32>>` codes.
- [S] [layout] crates/mlt/src/lib.rs:20 — `xy: Vec<[i32; 2]>` is a converted copy of the unit's `GridXY` buffers (bake/unit.rs:509-514); same layout, so borrow or take the GridXY Vec instead of copying every vertex.
- [S] [alloc] crates/mlt/src/lib.rs:14,39 — layer and attribute names are owned Strings cloned per unit; `Arc<str>` or `&'static`/borrowed names.

### crates/mlt/src/encode.rs
- [S] [alloc] crates/mlt/src/encode.rs:59 — `out.splice(start..start, prefix)` memmoves the whole layer frame to insert its length; encode the body into a reused buffer and append prefix + body, or reserve the max 5-byte varint and write it in place when the format allows a padded varint (it does not for minimal varints, so use the buffer).
- [S] [alloc] crates/mlt/src/encode.rs:40,72-99 — a fresh `buf` and 3-5 offset-diff Vecs (`diffs`, `single_or_multi`, `multi_counts`, a `types` Vec of one u32 per feature) per layer; stream the diffs straight into varints.
- [S] [alloc] crates/mlt/src/encode.rs:160-173 — a SipHash `HashMap`, `entries`, `codes` and `lengths` per string column per unit; with the dictionary built upstream (see lib.rs:49) these go away.
- [S] [alloc] crates/mlt/src/encode.rs:212,221 — `packed` and `rle` Vecs per bit stream (two per column); reuse buffers.
- [S] [repeat-work] crates/mlt/src/encode.rs:193-200 — `runs()` walks the values three times (lengths, values, count); collect run count in the first pass.

## kiln_pmtiles

### crates/pmtiles/Cargo.toml
- Nothing to note.

### crates/pmtiles/src/lib.rs
- [S] [layout] crates/pmtiles/src/lib.rs:50 — `VectorLayer.fields: Vec<(String, String)>` holds the type name as an owned String ("String" | "Number" | "Boolean"); use an enum. Cold path, minor.

### crates/pmtiles/src/archive.rs
- [M] [algorithm] crates/pmtiles/src/archive.rs:55-56 — `unit()` resolves the layer by a linear String search (`keys.layer_index`) then binary-searches the mmapped key rows, decoding a full 40-byte row per probe; bake asks in tile order, so a forward cursor per (item, layer) over the sorted rows replaces log N random page touches with a merge walk; pass the layer index, not the name.
- [S] [alloc] crates/pmtiles/src/archive.rs:148-157 — `entries()` allocates a Vec per leaf and a one-element `vec![*e]` per root entry.
- [S] [repeat-work] crates/pmtiles/src/archive.rs:84-88 — `tile()` decodes a whole leaf directory into a Vec per lookup. (unconfirmed: hot callers; check uses it)
- [S] [repeat-work] crates/pmtiles/src/archive.rs:105-110 — `check` decodes every leaf directory twice (validity loop, then `entries()`).

### crates/pmtiles/src/format.rs
- [S] [per-item] crates/pmtiles/src/format.rs:221-233 — `Records` yields one `Result<[u8; N]>` per record via `fill_buf` + `read_exact`; fine for the volumes here but a chunked slice iterator over the buffer would avoid two calls per record on the key and entry files (hundreds of millions of rows at planet scale). (unconfirmed volume)

### crates/pmtiles/src/item.rs
- [M] [io] crates/pmtiles/src/item.rs:98-125,162-166 — four files (data, keys, fills, entries) per item per zoom, each with `create_dir_all`, then four renames; with thousands of items × up to 15 zooms this is tens of thousands of creates/renames, and the data is copied again by join; one file per item (sections appended, a trailer with offsets) or writing straight to the archive cuts the metadata churn.
- [S] [repeat-work] crates/pmtiles/src/item.rs:195-199 — every fill tile re-hashes its unit bytes with blake3 even though a fill unit's bytes depend only on (layer, extent, zoom snap); cache the hash per (layer set, zoom) or pass it with the unit.
- [S] [io] crates/pmtiles/src/item.rs:171-172 — `is_done` is a stat per item per zoom (see bake run.rs:83).

### crates/pmtiles/src/keys.rs
- [S] [per-item] crates/pmtiles/src/keys.rs:138-141 — `layer_index` linear String compare per lookup; build a name → index map once, or have the caller hold indices.
- [S] [algorithm] crates/pmtiles/src/keys.rs:143-156 — binary search decodes whole rows (`row(mid)`) per probe; compare only (tile_id, layer) bytes, or use the cursor in archive.rs:55.

### crates/pmtiles/src/join.rs
- [M] [parallel] crates/pmtiles/src/join.rs:24-63 — the whole join is single-threaded: pass one, directories, then a userspace copy of every tile byte (`io::copy` through a 1 MiB BufWriter, 466-484); it runs after all bake workers finish, so all other cores idle for the archive-size copy. Overlap it with baking (items finish in order per zoom) or parallelise the copy with positioned writes (`write_at`) since all offsets are known after pass one.
- [M] [io] crates/pmtiles/src/join.rs:472-475 — `copy_ops` keeps only the last source file open; ops alternate between an item's `.data` and the `.fills` files of whichever item first held a fill blob, so ocean-heavy zooms reopen files per op; keep all sources open (or an fd cache) and use positioned reads.
- [S] [io] crates/pmtiles/src/join.rs:487-503 — key rows are written by the item, rewritten in pass one (offset to data region), then rewritten again by `write_keys` (offset + data_off): three writes of every key row; write once with data-region-relative offsets and store `data_off` in the key file header.
- [S] [io] crates/pmtiles/src/join.rs:340-390 — final entries go to a tmp file and are read back for directories; fine at planet scale but the leaf loop may re-read and re-encode all entries several times when the root is too large (doubling `size`); estimate size from count first.
- [S] [repeat-work] crates/pmtiles/src/join.rs:59 — `Archive::open(&part)?.check()` re-maps and re-walks the archive just written, and bake run.rs:109 opens it again for layer reports; check offsets during the write instead, or keep the check behind a flag.
- [S] [io] crates/pmtiles/src/join.rs:188-198,239-259 — per item per zoom: a stat, three opens, and a header scan of the fills file into a SipHash map; one file per item would collapse these.

## kiln (cli)

### crates/cli/Cargo.toml
- [M] [alloc] crates/cli/Cargo.toml — no global allocator is set; with the per-feature String/Vec churn noted throughout bake and ingest, the macOS system allocator under many threads is a measurable cost; a thread-caching allocator (mimalloc) is a one-line change. Removing the churn is the better fix; this is the stopgap.

### crates/cli/build.rs
- [M] [contract] crates/cli/build.rs:10,16-26 — BUILD_ID hashes every `.rs` under crates/, including kiln-check, tests and comments; it feeds every unit key (bake cache.rs:18), so any engine edit, even a test or the dev checker, turns the next bake fully cold; hash only the crates and modules that shape tile bytes, or use an explicit output-format version.

### crates/cli/src/main.rs
- [S] [contract] crates/cli/src/main.rs:183 — on error `f(&mut run)?` returns before `run.finish`, so a failed ingest or bake writes no report — the run that most needs timings loses them.

## kiln_check (dev-only, brief)

### crates/check/Cargo.toml
- Nothing to note.

### crates/check/src/main.rs
- Nothing to note.

### crates/check/src/same.rs
- [S] [per-item] crates/check/src/same.rs:131,204 — `tile_name(Node::from_tile_id(..))` formats a String for every run and every unit compared, not only on mismatch; build it inside the mismatch branches.

### crates/check/src/decode.rs
- [M] [repeat-work] crates/check/src/decode.rs:65-76 — for a run entry every tile id in the run is recomputed with `compute_unit` for every layer; a z14 ocean fill run spans millions of tiles; check one tile per run (the bytes are shared) and run single-threaded loop in parallel over runs.

### crates/check/src/exact.rs
- [S] [contract] crates/check/src/exact.rs:146-151,161 — only tiles touched by a whole feature's bbox are compared; a store feature with no whole-feature counterpart in an otherwise empty tile is never seen (the id map at 103-105 checks whole → store only).
- [S] [parallel] crates/check/src/exact.rs:64-81 — layers, zooms and tiles are checked on one thread; the per-tile work is independent.

### crates/check/src/union.rs
- [S] [parallel] crates/check/src/union.rs:58-88 — single-threaded over every item, tile and layer; a fresh `UnitInspect` (64-71) per unit; hoist and parallelise per item.
