# 14 - Polygon repair, polygon merge and line merge: need, crates, trial, options

Tags: **[M]** measured here, **[S]** sourced (repository, crates.io, issue tracker; read 2026-11-16), **[R]** reasoned, **[X]** extrapolated (assumption stated). Throwaway trial: scratchpad `polyops/` (~990 lines Rust, raw logs `results_repair.txt`, `results_merge.txt`, `results_giant.txt`), C++ cross-check in `polyops-cpp/`, dependency probe in `deps_rubric/`. Machine as in 13 (M4, 10 cores), **loaded** (load average 7-18 throughout, another VM running): times are min (median) of 3 at 10 threads unless marked "1 thread".

## 0. Bottom line

1. **Our profile never merges buildings** (01 §2: buildings "no merge"). Planetiler's 10h42m z13 building merge belongs to the OpenMapTiles profile, not ours. Our merges are `mergeNearbyPolygons` on water, landuse, landcover, earth and `mergeLineStrings` on roads, waterways, transit [S 01].
2. **Repair is rare and cheap in our design.** Overture source polygons are almost all valid (4 of 1.79 M invalid at native precision). Quantizing plus integer DP makes 0.15% of z14 pieces invalid. **Naive clipping makes 5.6% of clipped pieces invalid**, so clipping, not snapping, is the main source [M]. A plain integer check finds them for **0.15 µs per piece**. i_overlay repairs every piece, even unconditionally, for **0.67 µs per piece** (1 thread, z15 Paris) [M].
3. **Buffer-union-unbuffer is the expensive operation, and it stays expensive in Rust.** At z14 it costs 2.9 s on one thread with i_overlay, against 0.30 s for plain union. The whole Paris clip+simplify kernel takes 0.48 s for all zooms [M, 13]. The cost is in buffering, not in JTS.
4. **Only i_overlay 9.2.0 produced valid output on every case**: 0 invalid outputs from 2.3 M repairs and about 4,300 merges, with no panics, and the same result for any input order or thread count. Clipper2 (the Rust port and the C++ original alike) leaves sub-unit crossings and drops small triangles. geo works in floating point and returns non-integer vertices [M].
5. **Recommendation: Option B** (§7). We own the hot path and the policy: integer validity check, bridge-free clipping, merge policy and line merge. i_overlay, pinned and vendored behind one narrow trait, does the rare repair and the union. An owned integer snap-rounding union is deferred until planet evidence asks for it.

## 1. What the map needs, and what the design can avoid

| Operation | Layers, zooms [S 01/06] | Result the map needs [R] | Avoidable by construction? |
|---|---|---|---|
| Validity after quantization (G6) | all polygons, every zoom | Rings with no crossings, no self-touch and no spikes. MVT 2.1 §4.3.4.4 forbids self-intersection and self-tangency. MapLibre's earcut tolerates more, but #1192 shows it is part of the contract | **Mostly.** Clip without bridges, check everything with a cheap integer test, repair the residue (§2) |
| Nearby-polygon merge (T5) | wa lu lc ea, all zooms incl. z15; minArea 1, minHole 1, minDist 0.5, buffer 0.5 px | Fewer features per tile; sub-pixel gaps between same-class polygons closed so no hairline seams show | **The policy is the owner's call.** Plain same-attribute union (tilemaker's way) is ~10x cheaper; buffer-union-unbuffer is needed only where gaps under 0.5 px actually show. Named landuse rarely merges (01 note 6) |
| Polygon union/dissolve | the same layers (the core of T5) | Overlapping or touching same-attribute pieces become one valid polygon | No. A robust overlay is needed whenever pieces overlap |
| Line merge (T4) | ro ww tr; minLength 0.5, tol 0.1, buffer 4 px | Chains joined end to end at nodes of degree 2; short stubs dropped | Not a geometry-robustness problem: graph work on exact integer endpoints, kept at extra precision (G7). **No crate offers it** (geo, i_overlay and Clipper2 have none) [S] |
| Anything else in 06 | none: buildings, borders and points are not merged; `mergeOverlappingPolygons` is unused | - | - |

**Where invalid pieces come from** [M] (Paris, polygon layers water+landcover+landuse+buildings, quantized to the zoom grid, integer DP 0.1 px, 4 px buffer; own exact checker; reasons are counted as the worst per piece):

| Stage | Pieces | Invalid | Main reasons |
|---|---|---|---|
| Source at native precision (z19 grid, no clip, no DP) | 1,789,044 | 4 (0.0002%) | crossings |
| z14 quantize + DP, no clip | 175,756 | 263 (0.15%) | self-touch, crossings (landuse, buildings) |
| z14 quantize + DP + naive Sutherland-Hodgman clip | 201,347 | 2,900 (1.44%); 2,671 of these among the 47,900 clipped pieces (5.6%) | collinear "bridges" along the tile edge (overlap, self-touch) |
| z13 / z15, same pipeline | 66,516 / 1,976,708 | 929 (1.40%) / 8,103 (0.41%) | as z14 |
| Giant sample, whole features, z10 / z13 | 40,547 / 52,221 | 1,654 (4.1%) / 185 (0.35%) | crossings in coastlines |

So: (a) clipping should not emit bridges. The slab clipper of 13 can cancel collinear opposite edges on each buffer line in one sorted pass, or mark clipped pieces for checking. This interacts with the owned kernel and is the biggest lever. (b) The remaining 0.15-0.4% come from snapping and DP and are not avoidable without topology-aware simplification, which costs more than repairing the rare case. **A general repair step stays, but only on the cold path: check everything, repair the few, drop and count on failure.**

**Why Planetiler is slow, and does it carry over?** [S 02, #439; R]
- Every polygon in every tile goes through JTS `isValid` on JTS objects; failures go through `buffer(0)` and then `GeometryPrecisionReducer` (snap-rounding noding), with a three-stage retry. The 25.4 M "snap_fix_input" events mean the *unsnapped* geometry was already invalid after clipping and simplifying in floating point. Our §1 table suggests most of these come from slicing. The maintainer's 2023 profile in #439: "about 45% of overall CPU time (20% for snap/fix, and 25% for buffer/unbuffer)". The parts that are JTS object churn and doubles do not carry over to integer columns; we measure checking at 0.15 µs per piece.
- The z13 building merge is buffer-union-unbuffer over groups of up to ~10 k buildings per tile. **The buffering cost does carry over:** on all Paris buildings at z13 (264 k pieces, 194 tiles), buffer-union-unbuffer costs 8.3 s on one thread with i_overlay and 4.1 s with Clipper2. Plain union costs 0.3 s at 10 threads [M]. We do not need this merge.

**Other tilers** [S]: tippecanoe cleans polygons with mapbox **wagyu** (integer Vatti union with positive fill), uses `snap_round`, and vendors **Clipper2** C++ for some clipping (`clip.cpp`). Merging is `--coalesce` (same attributes) or the `*-as-needed` drop and coalesce options; there is no buffer step. tilemaker merges with plain `union_many` (Boost.Geometry) under `combine_polygons_below`, merges lines with `combine_lines_below`, and by default repairs only polygons that simplification may have broken (`repair_polygons` is opt-in). **Neither uses buffer-union-unbuffer.**

## 2. Rust candidates [S: crates.io API, GitHub API, cargo tree, all 2026-11-16]

| Crate (version, date) | Ops | Numeric model | Maintainers / cadence | Open issues; correctness history | Adoption (recent dl, rev-deps) | Transitive deps (normal, macOS) | Licence; native? | Fit to flat integer columns |
|---|---|---|---|---|---|---|---|---|
| **i_overlay 9.2.0** (2026-11-15) + i_float 5, i_shape 5, i_tree 0.20, i_key_sort 0.12 | union/intersect/diff/xor, fill rules, "simplify" (repair), OGC extraction, integer outline/stroke offset, predicates, line clip | **i16/i32/i64 integer core**; crossings rounded to the grid with iterative snapping (not Hobby snap rounding); float API scales into it | 1 maintainer (NailxSharipov, 936 commits; next contributor 11); 133 releases since 2023-08; 6 majors in 2026 | 1 open. Recent fixes: #100 integer crossings snapped to endpoints bent segments outside both operands (fixed 2026-11-15, PR #103), #91 panic / wrong hole owner (2026-09), #88/#87 Frag panics and dropped region (2026-09), #61/#37 buffer index panic / infinite loop (2026-02/01) | 5.4 M (mostly through geo), 58 rev-deps | **6 crates** incl. self (libm); rayon optional | MIT OR Apache-2.0 (deps MIT); pure Rust; 77 `unsafe` | Good: `IntPoint<i32>`, `add_path_iter`, `FlatContoursBuffer`, `*_into` reuse APIs |
| **geo 0.33.1** (2026-04-20) | BooleanOps, `unary_union`, Buffer, `MakeValid` (constrained-Delaunay prepair), `Validation` | **f64**; booleans through **i_overlay 4.5.x** | georust org, ~8 active, release every 3-8 months | 136 open; #1628 asks to move to i_overlay 9 (4.5.2 panics "index out of bounds", fixed upstream); #1640 MakeValid snaps at a fixed 1e-4 | 5.5 M, 430 rev-deps | **42** | MIT OR Apache-2.0; pure Rust | Poor: f64 `Polygon` objects; outputs contain non-integer vertices |
| **clipper2-rust 1.2.0** (2026-09-18) | Clipper2 port: booleans, offset, rect clip, Minkowski | i64 integer Vatti, no snap rounding | 1 maintainer (MatterHackers; "created ... using Claude"); 6 releases since 2026-02 | 0 open; 457 tests, claims an exact match with C++ | 0.26 M, 7 rev-deps | 3 (num-traits, libm) | **BSL-1.0**; pure Rust | Good: `Paths64` = `Vec<Vec<Point64>>` |
| clipper2 0.6.1 / clipper2-sys 1.0.0 / geo-clipper 0.9.0 | bindings to C++ Clipper2 2.0.1 / Clipper1 | as above | 1 maintainer each | - | 0.09 M / small / 0.36 M | compiles vendored C++ | MIT/Apache, ISC; **native** | f64-scaled APIs |
| geos 11.3.1 (2026-09-30) | full GEOS (JTS port): OverlayNG, buffer, MakeValid, snap rounding | f64 + snap-rounding noder | georust; GEOS core team (LGPL) | 16 open (bindings) | 0.12 M | needs system libgeos (or a vendored C++ build) | MIT bindings, **LGPL-2.1** lib; **native** | f64 objects through FFI |
| cavalier_contours 0.9.0 | polyline offset with arcs | f64 | 1 maintainer | 11 open | 0.08 M | 5 | MIT/Apache | CAD-oriented, no booleans for us |
| geo-booleanop 0.3.2 (2020), geo-buffer 0.2.0 (2023), geo-validity-check 0.1.0 (2023), polygon_clipping 0.1.0 (2023) | Martinez / straight-skeleton buffer / checks | f64 | dormant | - | small | - | various | **Not serious: unmaintained** |

Published benchmarks [S]: iOverlay's own page compares against Clipper2 1.4.0 and Boost 1.86 (not JTS or GEOS) on synthetic checkerboards, and reports ~17-19x faster than Clipper2 at 8.4 M squares. Its benchmark versions are old (iOverlay 1.9) and the inputs are not GIS-shaped. No candidate publishes a comparison with JTS or GEOS on map data. Line counts [M]: i_overlay 27.6 k (overlay core ~12.8 k, offset `mesh` 8 k) plus 15.8 k in its four companions; clipper2-rust 13 k non-test; C++ Clipper2 9.9 k; geo `repair_polygon` 1.5 k and `validation` 1.8 k.

## 3. Trial on our data [M]

Pipeline per zoom: u32 world → zoom grid (round half up) → dedupe → integer DP (1.6 units, 1 at z15) → per-ring min-area drop → Sutherland-Hodgman clip to the 4 px buffered tile (deliberately naive, so it produces the bridges real slicers produce) → tile-local i32. Judges: (1) our own exact checker over the ring set (crossing, collinear overlap, self-touch, spike, degenerate; a single touch between different rings is allowed); (2) **geo `Validation`, run independently over i_overlay's OGC output with its hierarchy**. Every call runs under `catch_unwind`. Determinism: an output hash at 1 thread vs 10 threads, and with each group's input order reversed.

**Repair** (even-odd; "bad" = invalid inputs only, "all" = repair every piece unconditionally):

| Case | i_overlay OGC | i_overlay default | Clipper2 (Rust port) | geo MakeValid |
|---|---|---|---|---|
| z14 bad (2,900): invalid out / time | **0** / 4 ms | 33 self-touch / 4 ms | 202 invalid (25 cross) / 5 ms | 127 invalid (119 degenerate after rounding; 153 with non-integer vertices) / 22 ms |
| z13 bad (929) | **0** | 35 self-touch | 129 (46 cross) | 108 |
| z14 all (201 k): time; side effects | 82 (91) ms; none | 75 ms | 185 ms; **141 valid pieces emptied, 213 changed area** | 595 (775) ms |
| z15 all (1.98 M): 1 thread | **1.33 s**, 0 invalid; geo-validated 1,976,684 of 1,976,684 | 0.33 s @10t | 0.71 s @10t; 1,864 emptied | 2.87 s @10t |
| Giants z10 (40.5 k, 7.1 M verts) | **0**; 0.25 s; slowest feature 0.09 s (65 k verts) | - | 1,007 invalid; 0.39 s | 826 invalid; 11.7 s; one feature took **8.2 s** |
| Giants z13 (52 k, 18.5 M verts) | **0**; 0.68 s; slowest 0.25 s (292 k verts) | - | 93 invalid; 1.31 s | 95 invalid; 22.5 s; one feature took **18.1 s** |
| Panics / errors, any case | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| Same hash at 1 and 10 threads | yes | yes | yes | yes |

Own exact checker over all 1.98 M z15 pieces: **0.30 s on 1 thread** (0.058 s at 10 threads). Clipper2's behaviour is **upstream**, not a porting bug: C++ Clipper2 2.0.1 (through `clipper2` 0.6.1) returns the same self-crossing ring unchanged and also drops the 3-unit triangle [M]. The crossing is sub-unit: a rounded intersection lands on an existing vertex, and the edge it crosses is not split. Planetiler's 2023 Clipper2-java test saw the same: it "doesn't appear to fix single-point self-intersections" [S #439].

**Polygon merge** per (tile, layer) on wa+lc+lu (groups of 2 or more valid pieces; layer used as the merge key, which overstates group sizes); buffer-union-unbuffer = +8 / −8 units (0.5 px) with mitre joins:

| Case | i_overlay OGC | Clipper2 port | geo |
|---|---|---|---|
| z13 union (579 groups, 65 k pieces): invalid out; time; order-independent | **0**; 52 (72) ms; yes | 176 (111 cross); 58 ms; **no** | 102 (48 cross, 326 non-integer); 53 ms; yes |
| z14 union (1,888 groups, 89 k): 1 thread | **0**; **0.30 s** | 280; 0.40 s; no | 134; 57 ms @10t |
| z13 buffer-union-unbuffer | **0** after a final OGC pass*; 0.54 (0.58) s | 143; 0.18 s; no | 365; 0.47 s |
| z14 buffer-union-unbuffer: 1 thread | **0***; **2.91 s** | 168; 1.25 s; no | 909; 0.69 s @10t |
| Stress: all buildings z13 (264 k pieces, 194 tiles, max 10,789 per tile), buffer-union-unbuffer, 1 thread | **0***; 8.35 s (32 µs/building) | 156; 4.08 s | 191; 11.7 s |
| Same, plain union, 10 threads | **0**; 0.30 s | 165; 0.32 s | 144; 0.39 s |

\* i_overlay's outline (offset) output is not OGC-extracted; without one extra `simplify` it left 71-90 self-touching groups [M].

**Line merge** (own 90-line endpoint-graph join, no crate exists): roads+waterways+transit at z14, 184 k lines in 1,470 tiles → 169 k chains in **25 ms on 1 thread**; z13 69 k → 42 k in 12 ms [M]. The real merge (stubs, loops, attribute keys, extra precision) is bigger, but it is graph work and not a cost centre.

What the trial does not cover: no tile-edge-bridge-free clipper; no attribute merge keys; no `minDist` proximity grouping; no MapLibre render check; Paris plus the giant sample only, with no rural extract. Conversion between our rings and each API's types is included in all timings.

## 4. Owning it

What we would build, for exactly our operations [R]:
- **Integer validity check** (done in the trial in about 250 lines): exact i64 orientation, a sweep by x for large rings, and brute force with fixed-size arrays for rings of 16 vertices or fewer (74% of vertices, 12 §2). With tile-local i16 coordinates the products fit in i32, which allows SIMD over segment pairs.
- **Bridge-free clip**: a cancellation pass along each buffer line in the 13 slab clipper (200-400 lines). This removes most invalid pieces at the source.
- **Repair and union**: integer **snap rounding** (Hobby hot pixels, as in JTS `SnapRoundingNoder`) over the tile grid, then a planar graph, a winding-number fill rule, and OGC ring extraction with hole assignment. Realistically **2.5-4 k lines** with tests outside that count; i_overlay's core is 12.8 k and C++ Clipper2 9.9 k, both general.
- **Offset/buffer**: only if buffer-union-unbuffer is kept: mitre offset of valid rings, then the same union, **1-2 k lines**. A cheaper alternative closes gaps by snapping vertices that lie within 0.5 px of another piece's edge, on integers, before union. It is unproven visually.
- **Line merge**: endpoint graph, stubs, loops, straightest continuation at 3-way nodes, as in Planetiler `LoopLineMerger` (493 Java lines): **400-700 lines**. Own it in every option.

Hard parts and time to earn robustness [S/R]: the degeneracies are exactly the integer-grid cases where crossings round onto vertices, as in i_overlay #100 and our Clipper2 finding. Hole ownership with touching rings fails the same way (i_overlay #91, #57, #27). The evidence from i_overlay: three years old, used in production through geo, and still fixing wrong-result and panic bugs in 2026-09 and 2026-11. Expect **6-12 months of corpus-driven hardening** before an owned overlay is as trustworthy as i_overlay is today [R]. Testing would use: JTS's public fixed-precision overlay XML cases (`TestOverlayAAPrec`, the scale-1 set i_overlay #100 used); differential tests against i_overlay plus geo `Validation`; property tests (area of the union between the largest piece and the sum of pieces, idempotence, invariance to order and rotation); fuzzing on tiny grids such as 16x16, where degeneracies are dense; and a planet regression corpus of every piece that ever failed.

Where a specialized version could win [R]: (1) most of the work never needs an overlay. Valid pieces pass through after a 0.15 µs check, and in a union most pieces have bboxes disjoint from every neighbour, so only overlapping clusters need noding. (2) Per-tile groups are small and coordinates fit i16, so arena-allocated flat columns avoid the `Vec<Vec<Point>>` conversions every crate forces on us. (3) Building-sized rings (median 6 vertices) allow branch-free brute-force noding. (4) An owned snap-rounding is deterministic by construction. Realistic gain over i_overlay on repair: 2-5x on a path that already costs about 1.3 CPU-s per Paris zoom. On union: unknown, and it does not matter if buffer-union-unbuffer goes away.

## 5. Cost at planet scale [X]

Assume planet ≈ 1,000-1,500x Paris features (12 §5; rural areas are heavier in landcover, so take the upper end for merges). Check everything plus i_overlay repair of the residue: **under 1 CPU-hour** for all zooms (unconditional repair at z15 alone ≈ 0.4-0.6 CPU-h). Plain union on wa/lc/lu: about 0.3 CPU-s per Paris zoom → **2-5 CPU-h** over z10-15. Buffer-union-unbuffer with i_overlay: about 3 CPU-s per Paris zoom → **15-50 CPU-h**. Clipper2's buffering is 2.3x faster but invalid. **The merge policy decides the cost, not the library.**

## 6. Options

| | A: crates do everything | **B: own hot path and policy, i_overlay for the rare repair and union (recommended)** | C: own everything |
|---|---|---|---|
| What | i_overlay for check, repair, union, buffer; own line merge | Own: integer check, bridge-free clip, merge policy (plain union by default, opt-in buffer-union-unbuffer on chosen zooms), line merge, drop+count fallback. i_overlay 9.2.0 **pinned and vendored** behind one trait: `repair(rings) -> Result<Rings>`, `union(group) -> Result<Rings>`, optional `grow/shrink` | Own snap-rounding overlay, offset, checker, line merge |
| Performance [M/X] | repair-all 0.67 µs/piece; buffer-union-unbuffer 15-50 CPU-h planet if kept everywhere | check 0.15 µs/piece, repair on 0.2-1.5%; union 2-5 CPU-h planet; buffer-union-unbuffer only where it shows | maybe 2-5x B on repair and union; same policy lever |
| Robustness risk | low today (0 invalid in our trial); exposed to upstream regressions | low; our check gates every library output, failures drop and count | **high for 6-12 months**, falling with the corpus |
| Code we own [R] | ~1 k | ~1.5-2.5 k | ~5-8 k |
| Dependency exposure | 6 crates, 1 maintainer, frequent majors | same 6 crates, but vendored and pinned; replaceable behind one trait | none |
| Code branches | lowest | one fallback branch (invalid → repair → still invalid → drop and count) | the same branch, plus our own engine's internal cases |

**Recommendation: B.** i_overlay is the only candidate that is correct on our data under two independent checkers, uses integer coordinates natively, is pure Rust with 6 crates, and is fast enough. With our own check in front, it is called on fewer than 2% of pieces, which limits both cost and blast radius. Clipper2 fails on validity, and the failure is upstream behaviour. geo is a floating-point detour with 42 dependencies that pins an i_overlay with known panics. Owning the whole overlay now would spend months earning robustness that i_overlay already shows, on a path that costs under 1 CPU-hour at planet scale. The owned work that pays off is the bridge-free clipper and the merge policy.

**What would change it**: (1) a planet or rural bake where i_overlay panics, hangs or returns invalid output that we cannot pin around, or a release cadence we cannot vendor sustainably (the maintainer stops, or the licence changes) → move to C, starting with union and repair. (2) A visual review that shows hairline seams without buffer-union-unbuffer on wa/lc/lu → keep it on the zooms that need it, and own a cheaper integer gap-closer if the cost bites. (3) Profiles showing the overlay above ~10% of bake CPU → specialize the hot path (C for union only).

## 7. Dependency dependability rubric (reusable)

Score each item ✓ / ~ / ✗; one ✗ in items 1-4 needs a written mitigation (pin, vendor, or replace):
1. **Correct on our data**: run on our workload with an independent judge; no panics and no invalid output.
2. **Bus factor**: 2 or more people with publish rights *and* recent commits, or an org or foundation.
3. **Supply chain**: pure Rust preferred; count transitive crates; `-sys`/C/C++ builds counted separately; licence compatible (MIT/Apache/BSD/BSL/Zlib).
4. **Replaceable**: used behind our own narrow interface; the source can be vendored if upstream disappears.
5. **Maintenance signal**: release in the last 6 months, issues answered, a changelog; read the closed correctness bugs, not star counts.
6. **API stability**: semver honoured; frequency of majors; MSRV policy.
7. **Adoption**: real reverse dependencies and downloads, discounting downloads that only arrive through one parent crate.
8. **Determinism**: same output across runs, thread counts and input order where we rely on it.

| Crate (version) | 1 | 2 Bus factor | 3 Supply chain [M/S] | 4 | 5 | 6 | 7 | Verdict |
|---|---|---|---|---|---|---|---|---|
| i_overlay 9.2.0 | ✓ [M] | ✗ one person | ✓ 6 crates, pure Rust | ✓ vendor + trait | ✓ | ~ 6 majors in 2026 | ~ mostly through geo | **Use, pinned and vendored** |
| parquet 60.1.0 (Apache arrow-rs) | ✓ (spike 10) | ✓ Apache, 9 owners | ~ 39 crates; with `zstd` it pulls **zstd-sys** (C libzstd) | ~ big API surface | ✓ monthly, backports to 57-59 | ~ major every ~month | ✓ 25 M recent | **Use**; pin per release; judge zstd separately |
| toml 1.2.1 (toml-rs) | ✓ | ✓ org + epage | ✓ 7 crates, pure | ✓ | ✓ | ✓ 1.x | ✓ | **Use** |
| zstd 0.14.4 (zstd-rs) | ✓ | ✗ one owner (gyscos) | ✗ **wraps C libzstd** (zstd-sys) | ✓ ruzstd 0.9.1 is a pure-Rust alternative (decoder mature, encoder less so) | ✓ | ~ | ✓ 125 M | **Use for now**, flagged native; test ruzstd for decode |
| flate2 1.1.11 (rust-lang) | ✓ | ✓ rust-lang org | ✓ 6 crates; default miniz_oxide is pure Rust (zlib-rs optional, pure) | ✓ | ✓ | ✓ | ✓ | **Use** (gzip for PMTiles/MVT) |
| rayon 1.12.0 | ✓ (our trial) | ~ 2 owners (cuviper active) | ✓ 6 crates | ~ ubiquitous | ~ slow cadence, stable | ✓ 1.x for 10 years | ✓ | **Use**; no rayon state in output order |
| memmap2 0.9.12 | ✓ | ✓ 4 owners | ✓ 2 crates (libc) | ✓ tiny | ✓ | ✓ | ✓ | **Use** (map read-only) |
| wgpu 30.0.2 (not planned for v1) | ✓ (13) | ✓ gfx-rs org | ~ 57 crates on macOS, more elsewhere; driver dependent | ~ | ✓ | ✗ major roughly every quarter | ✓ | **Defer**; pin if adopted |
| geo 0.33.1 | ✗ on integers [M] | ✓ org | ~ 42 crates | ✓ | ~ lags i_overlay | ✓ | ✓ | **Do not use for these ops** |
| clipper2-rust 1.2.0 / C++ Clipper2 | ✗ validity [M] | ✗ / ✓ (Angus Johnson) | ✓ pure / ✗ native | ✓ | ✓ | ✓ | ~ | **Do not use** (offset speed noted) |

## 8. Main unknowns

- Merge cost and seams on a **rural extract** and at planet scale; Paris is light on landcover.
- Whether **plain union without buffer** gives an equal map: needs a MapLibre visual diff on wa/lc/lu at z10-15 (owner decision; 08 option 10).
- The invalid rate after a **bridge-free** version of the 13 clipper (expected near the 0.15% unclipped rate; not measured).
- i_overlay's behaviour on the full planet tail (only 17 k giants tested), and how its iterative snapping drifts: #100 reports 0.34% of random operations still more than 0.75 units outside the exact result after the fix [S]. Our checks test validity, not geometric fidelity.
- Overture's planet building count, used only for the stress comparison, was not verified.
