# 16 - How big is an owned polygon repair + union? Measured code sizes and an estimate

Tags: **[M]** measured here, **[R]** reasoned from reading code, **[E]** estimate. Read 2026-11-16. Builds on 14 (§4 guessed "5-8 k lines" for owning everything, including offset; this file replaces that guess for the two operations the engine needs).

Counting method [M]: Rust = own script (scratchpad `polysize/count.py`; cloc does not strip inline `#[cfg(test)]` modules) that removes block and line comments, blanks, every `#[cfg(test)]` item and files named `tests*.rs`; `tests/`, `benches/`, `examples/` are not in `src/`. C++ = `cloc 2.12` code column (comments and blanks excluded; headers included, tests/bench/fuzzer excluded). Raw per-file tables: `polysize/cnt_*.txt`. tokei is not installed.

## 0. Bottom line

1. i_overlay 9.2.0 plus its four companions is **22.6 k code lines** (13.4 k + 9.2 k), not the 27.6 k + 15.8 k of 14, which counted comments, blanks and tests.
2. Only about **4.7-5.5 k lines of i_overlay** serve our two operations (integer, EvenOdd/NonZero, OGC output); **7.9-8.7 k** exist for things we do not use. Companions add 6.2 k on our path, but most of that is generic numeric plumbing (radix sort, i16..i64 generics, tree variants) that std replaces.
3. Purpose-built precedent: **wagyu 5.1 k** C++ lines for the whole thing (clip + union + snap rounding + topology correction); Clipper2's engine core ~3.4-4.1 k.
4. Estimate for an owned, specialized Rust implementation of exactly the two operations: **2.5-4.5 k lines, most likely about 3-3.5 k**, plus ~1-1.5 k of test harness and reference-comparison code that is not shipped. The 5-8 k figure was too high for these two operations; 14's own "2.5-4 k" in §4 is confirmed.
5. Size is not the risk. The risk is the snap-rounding/noding convergence and touching-ring/hole assignment, which a corpus and a differential reference test best (§5).

## 1. Measured: i_overlay 9.2.0 and companions (code lines) [M]

| Crate | Code lines | Of which on our path [R] | Off our path [R] |
|---|---|---|---|
| i_overlay 9.2.0 | 13,388 | 4,707 (up to 5.5 k with the mixed files) | ~8.0 k (incl. 0.8 k mixed) |
| i_float 5.0.0 | 3,236 | 1,650 (int point, wide ints, triangle, rect) | 1,586 (float, adapter, glam, angle/cordic) |
| i_shape 5.0.0 | 2,099 | 1,284 (int path/area/despike/simple, flat buffer, sources) | 815 (float shapes, macros) |
| i_key_sort 0.12.0 | 2,140 | 2,140 (all of it is sorting variants) | 0 (but `sort_unstable_by_key` replaces it, ~30 lines of ours) |
| i_tree 0.20.0 | 1,762 | 1,171 (key tree/list, seg tree) | 591 (set tree) |
| **Total** | **22,625** | **~11.0-11.7 k** | **~11-11.6 k** |

(Cargo.lock also carries older i_overlay 4.5.2 and its companions, pulled by geo; not counted.)

## 2. i_overlay per module, and what the trial path touches [M count, R classification]

Entry points the trial uses: `Simplify::simplify(EvenOdd|NonZero, IntOverlayOptions::ogc())` on `Vec<IntPoint<i32>>` contours (`core/simplify.rs` → `Overlay::simplify_contour`/`overlay(Subject)` → `segm::build` → `split::solver` → `build::boolean`/`sweep` → `core::extract_ogc`).

| Module | Lines | Role | Class |
|---|---|---|---|
| `split/` (cross_solver, solver, fragment/list/tree strategies, grid_layout, snap_radius, line_mark) | 1,234 | find segment crossings, split, **snap-round** (iterative) | ON (core) |
| `build/` (sweep, boolean, builder, graph, util) minus `string.rs` | 719 | sweep line, winding counts, fill rule, link graph | ON (core) |
| `segm/` minus `string.rs` | 385 | segment type, normalise, merge collinear, sort, winding | ON (core) |
| `geom/` | 171 | sweep-status segment ordering predicates | ON (core) |
| `bind/` | 455 | assign holes to outer rings | ON (core) |
| `core/` overlay, simplify, extract, extract_ogc, hierarchy, graph, link, nearest_vector, solver, edge_data, integer | 1,724 | graph walk, ring extraction, OGC fix-up, driver | ON (about 25% inside is non-OGC extraction or other rules) |
| `core/` rules, edge_overlay, single; `vector/` | 825 | rule enum, vector edge API | MIXED |
| `core/` relate, predicate, point_location | 555 | spatial predicates, point-in-shape | OFF |
| `float/` | 1,846 | f32/f64 adapters, scaling, clip, slice | OFF |
| `mesh/` (outline offset, stroke, variable stroke, arcs, joins) | 4,287 | buffering | OFF |
| `string/`, `build/string.rs`, `segm/string.rs` | 1,153 | polyline clipping/slicing | OFF |
| util, lib | 28 | glue | - |

Not used by us but sitting inside ON files: the other boolean rules (intersect, difference, xor), Positive/Negative fill rules, i16/i64 generic paths, rayon-parallel branches. Not separable by file, so the ON figure is an upper bound for "needed"; a rough 10-20% of it is generality we would drop.

**Confidence**: file-level classification is high for the large OFF blocks (mesh, float, string = 7.3 k, certain: no import path from `simplify`). For ON files it is medium (±15%); the MIXED 0.8 k and the generic share inside ON files could move the on-path figure between about 4.0 k and 5.5 k. I traced imports and read `simplify.rs`, `overlay.rs` heads, `extract`'s imports; I did not read every function body.

## 3. Precedents for a purpose-built version [M]

| Library (repo, latest commit read) | Code lines | What is included |
|---|---|---|
| **wagyu** (mapbox, C++ headers, 25 files) | **5,106** | Vatti sweep, `snap_rounding` 168, `intersect*` 378, `ring`+`ring_util` 1,265 (ring assembly, hole assignment), **`topology_correction` 1,149** (the repair of self-touch/overlap after snapping), `quick_clip` 120, edges/bounds/local minima ~800, scanbeam, result building |
| Clipper2 C++ `clipper.engine.cpp` + `.h` | 3,129 | Vatti sweep, rounding of intersections, ring/polytree output, no separate snap-rounding or topology fix |
| Clipper2 `clipper.core.h` (types, helpers, partly unneeded) | 968 | |
| Clipper2 offset / rectclip / triangulation / export | 516 / 873 / 934 / 641 | not needed |

Reading: wagyu is the closest precedent in intent (integer tile coordinates, union plus validity repair for tippecanoe) and needed **5.1 k lines of verbose C++** (templates, many small headers; comparable Rust would be perhaps 15-30% shorter). Its biggest single part, topology correction at 1.1 k, exists because Vatti output plus rounding is not valid on its own. Clipper2 skips that step and is smaller (about 3.4-4.1 k with core.h) but failed our validity judge (14 §3). So the size that buys correctness is nearer wagyu's than Clipper2's. i_overlay on our path (4.7-5.5 k, plus generics) sits in the same band, which is mutual confirmation.

## 4. Estimate for our own implementation [E]

Rust, integer tile-local `i32` points (range small, products fit i64; no `i128` or generic numbers), one fill rule per call, OGC output only.

| Component | Lines (low-high) | Can we omit or simplify? | Correctness risk |
|---|---|---|---|
| Types, exact predicates (orient, segment intersection point with rounding in i64) | 150-250 | generics, floats, wide ints dropped | medium: overflow bounds must be proven for our range |
| Segment build, normalise, dedupe, merge collinear, sort (std sort) | 150-250 | radix sort, flat buffers dropped | low |
| Intersection finding + noding (grid or bbox buckets per tile; most pieces disjoint) | 300-500 | Tree/List/Fragment strategy zoo → one | medium |
| **Snap rounding to convergence (hot pixels / iterative re-split)** | 400-800 | cannot omit | **high** |
| Sweep with winding/fill (NonZero, EvenOdd), sweep-status ordering | 400-700 | other rules, Positive/Negative dropped | **high** (ordering predicate on degenerate input) |
| Graph (half edges), angular order at nodes | 250-400 | cannot omit | medium |
| Ring extraction, self-touch splitting at nodes (OGC), spike/degenerate drop | 300-500 | cannot omit | **high** |
| Hole assignment (touching rings, nested islands) | 200-400 | cannot omit | **high** |
| Union driver (group, bbox culling of disjoint pieces) + repair driver (validity gate, min-area drop, drop-and-count) | 180-350 | policy is ours anyway | low |
| **Total** | **2,330-4,150**, call it **2.5-4.5 k**, most likely **3-3.5 k** | | |

Omitted versus i_overlay: floats and adapters, other rules, offset/stroke, polylines, relate, generic numerics, parallel solver branches, flat-buffer APIs. That is why ours is below i_overlay's own on-path size (4.7-5.5 k, plus 1.6-2 k of real companion code) and below wagyu (5.1 k). Excluded from the estimate: the buffer-union-unbuffer offset (14 §4: 1-2 k more, only if that policy is kept) and the bridge-free clipper (200-400, owned regardless).

Where correctness risk concentrates: (1) snap rounding where a rounded crossing lands on an existing vertex and the edge it crosses is not re-split (the Clipper2 failure and i_overlay #100); (2) hole ownership and ring splitting when rings touch at a point (i_overlay #91, #57, #27); (3) sweep-status ordering for collinear and zero-length segments; (4) arithmetic range proofs. Everything else is routine.

## 5. Test harness that makes owning it safe [R]

Run per tile and per group on the real Paris workload (all zooms, 1.98 M pieces at z15) and the giant-polygon samples (`kernel/giant-data`, z10 and z13), reusing the trial's pipeline and checker (`polyops/`):

- **Validity gate**: the exact integer checker (crossing, collinear overlap, self-touch, spike, degenerate; 0.30 s for 1.98 M pieces on one thread) over every output; target 0 invalid.
- **Area conservation**: repair keeps area within the snapping tolerance of the input's EvenOdd area; union area is at most the sum of input areas and at least the largest input; flag any piece emptied.
- **Determinism**: output hash identical at 1 and 10 threads and with the input order of each group reversed.
- **Differential**: i_overlay 9.2.0 as a dev-dependency only (never shipped), compared by symmetric-difference area per feature and ring/hole count; every disagreement is classified (ours invalid, theirs invalid, tolerance) and kept as a regression fixture. Add fuzzed grids near the 3-unit-triangle and rounds-onto-vertex cases, and wagyu/JTS fixed-precision cases if wanted.

Test and comparison code: roughly 1-1.5 k lines, not counted above.
