# NOTES

Agent claimed, so talk to the owner before taking each as a fact.

(M) = measured in the main session, (A) = reported by an agent, (D) = derived, not measured.

## Known inefficiencies

### Bake
1. Wall time is set by disk reads: about 283,000 major page faults, about 4.5 GB, per Turkey bake. 16-20 s wall at about 80 CPU s; 11.5 s when memory was free. (M)
2. Peak memory 5.6 GB for a Turkey bake. What holds it is not broken down. (M)
3. Buildings at zooms 14-15: 38 of 139 thread-seconds, 27% of the bake. About 49 M buildings take the common path; every ring gets a validity check, about 4 CPU s. (M, A)
4. Union: 34 of 139 thread-seconds, 25%. 160 ns per output vertex at zoom 15, rising to 760 ns at zoom 9. (M, A)
5. Merged features cost more than the 3 µs budget: earth 133 µs, landcover 45, landuse 18, water 3.8. Figures predate the last two optimizations. (A)
6. 0.73 M shapes on Turkey still take the slow full-detail path, mostly rivers and lakes whose box covers the tile. (M)
7. A zoom 14 tile reads 4.0 whole zoom-13 cells, a zoom 15 tile 2.36. (A)
8. 21.7 M of 24.7 M units at zooms 14-15 are empty. (A)
9. Road strokes: about 3.8 CPU s at zooms 14-15; lines 9.1 thread-seconds in total. (A, M)
10. Writing the archive (join) runs on one core: 1.75-2.2 s on Turkey. (M)
11. 229 M pieces tested for 60 M used; 42 M blocks tested for 6.4 M opened. Costs under 1% of CPU. (M, A)
12. Box lookup is a binary search per feature run; finding is 10.6% of task time. (A)
13. Low zooms 0-9: under 1 s on Turkey; not measured at planet size. (M)
14. Interior index is rebuilt on every bake, not stored. At planet size about 450 MB, 1.5 GB peak while building. (D)
15. `PieceIndex::new` needs 1.5-3 GB transient at planet size. (D)

### Ingest
16. Shared-border and line datasets are held fully in memory. Turkey peak 4.0 GB. Per-vertex memory estimates (72 and 136 bytes) were measured on Paris only. (M, A)
17. Paris ingest wall time is dominated by writing one 179 MB buildings shard. (A)
18. Mapping a place costs 0.62 µs against a 0.4 µs budget. (A)
19. Strokes cost 174 ns per line vertex on Turkey. (M)

### Store
20. 6.5 GB for Turkey: 34.9 M features, 246 M vertices. About 150x for the planet. (M)
21. A place takes about 410 bytes, 306 of them attribute text. (A)
22. `taxonomy.primary` is stored twice for places. (A)
23. Strings are not shared within a shard. (A)
24. A point is stored through the same feature, part, piece and vertex rows as a polygon. (A)
25. Shards overlap in space: 175 of 190 building shard pairs on Turkey. (A)
26. Junction vertices are kept at every zoom: landuse bytes +2.4% overall, +12% at zoom 10. (A)

### Archive
27. Feature ids cost about 8 bytes each: +29% on Paris, +26% on Turkey. (M)

### Measuring
28. Phase timers are sampled: the same bake reads 139-180 thread-seconds from run to run. (M)
29. Wall time for the same build varies 11.5-20 s between days. (M)

### Unused
30. Settings with no effect: `limits.point_quota`, `point_grid_px`, `thinning_ceiling`, `point_rank`, `low_levels`. (A)
31. Workspace dependencies not used: `i_overlay`, `mlt-core`. (A)

## The step plan

Steps 1-3 are labelled from the commit messages.

1. Map pass: Parquet to flat in-memory chunks. Done (`c264d6a`).
2. Store: one shard per chunk of input, borrowed-slice reader. Done (`201150e`).
3. Bake for plain polygon layers; block scan; cheaper small-polygon validity. Done (`d099f92`, `2d3840d`).
4. Point layers. Done (`9c2fcb6`).
5. Merged polygon layers and shared borders. Done (`e5e5a72`, `3d6534d`).
6. Line layers. Done (`41e5797`).
7. Low-zoom levels (pre-filtered copies of the geometry for zooms 0-8). Not built. Measured gain on Turkey under 2%. The `derive` stage it needs does not exist. Not measured at planet size.
8. Re-bake reuse (bake only what changed after a profile change). Not built. Decided so far: cache key is the engine major.minor version, bumped by hand.
9. Planet readiness. Not built:
   - spill shared-border and line datasets to disk during ingest
   - smaller store
   - reading an Overture release over the network (`remote.rs` predates the rewrite, unverified)
   - cutting a store by bounding box
   - the planet run
10. Port the `decode` and `exact` checks in `crates/check` to the new engine. Not done.

### Done outside the plan
- Shard directory, run report by zoom and layer, archive bounds, feature ids (`a1f72d9`).
- Box skip, ring-closing fix, union validity over a grid (`e528eb5`).
- Union snap fix, centre zoom, skip counter (`bfc3cb2`).
- Debug viewer in `tools/viewer/` (`34fdb02`).

### In progress
- Read-only design pass on store size and store reading. No result yet.

## Known bugs and issues

### Output
1. A border shared by shapes of two different merge groups or layers can end up to about 0.7 tile unit apart after union, because each group is snapped on its own. (A)
2. Cleaning a thin spike in one shape can leave a gap under one unit against its neighbour. Measured in single tiles: 33 of 1,887 shared points at zoom 9, 1 of 102 at zoom 10. (A)
3. Gaps under one unit between separately mapped neighbours in the source data are left as they are. Example: two forest relations 0.13 m apart. (A)
4. The union snap fix changed 6,285 Turkey tiles and 153 Paris tiles by bends under one unit. Sampled changes were further from the exact union, not closer. (A)
5. Stored geometry that crosses itself is not handled by a defined rule. (A)
6. `features.repaired` is 11,106 on a Turkey bake. Not investigated. (M)
7. One transit tile at zoom 8 differs from the old engine by 6 bytes. The staircase vertex index at chain ends is approximated. (A)
8. Small same-class polygons vanish at low zoom. (A)
9. Roads and merged layers carry no feature ids. (M)
10. 53-bit feature ids: a few hundred colliding pairs expected worldwide. (D)
11. Both test extracts give archive bounds of -180..180 and centre zoom 0 unless `--bbox` is given, because they contain whole-country polygons. (M)

### Engine gaps
12. Only the first point dataset and the first line dataset of each Overture type is read. Example not read: `water.point`. (A)
13. `plan.rs` takes `class_from` from the first line dataset only. (A)
14. Profile function `script_ok` is not built. (A)
15. Point thinning at ingest is not built. (A)

### Run report
16. When one pass maps a type's polygon and line datasets together, all map time is booked to the polygon dataset. (A)
17. Ingest write time per dataset is wall time, not CPU. (A)
18. The tile-tree descent in the bake is not timed. (A)

### Checks
19. The new code has no tests. 12 older tests exist. (M)
20. No line-by-line read of the new code has been done. (M)
21. Feature ids were checked in MapLibre GL JS 6.19 on one Paris view only. (M)
22. Turkey output was never compared with the old engine. (M)

### Docs and tooling
23. `PLAN.md`, `AGENTS.md` and the whiteboard are behind the code. `AGENTS.md` still says GPU; the decision is no GPU. (M)
24. The viewer loads MapLibre and pmtiles from a CDN and fonts from the MapLibre demo server. (M)
25. Stores and archives from this session sit in a temporary folder that is wiped. (M)

## Where the code differs from the data flow in PLAN.md section 10

All items (A).

### Missing from the planned data flow
1. Spool: chunks never spill to disk and there is no work directory. Chunks stay in memory until their shard is written.
2. `derive` stage: none. No low levels, no `ingest --from-pass`.
3. Point thinning at ingest: none. The label grid in the bake does the thinning.
4. Re-bake reuse: no key file, no rule or run keys, no `bake --cold`, no `units.cached`, no reading of the old archive.
5. Bake memory budget: every task's finished tiles are held in memory until the join. The bake does not read `--memory-mb`. Likely explains much of the bake's 5.6 GB peak memory; not verified.
6. `kiln cut`: the command exists and stops with "not built yet".
7. `bake --watch`: does not exist.
8. A per-vertex index for lines is not stored.

### Parsed but without effect
9. `--work-dir` is read by no code.
10. `--memory-mb` has no effect on the bake.
11. `low_levels`, `limits.point_quota`, `point_grid_px`, `thinning_ceiling`, `point_rank`.

### Different from the plan
12. Store: one self-contained shard file per chunk of input, not column files per dataset.
13. The class dictionary is per shard, not one global dictionary in the manifest.
14. Keep-zooms for parts and pieces are computed in the write stage, not in derive.
15. Duplicate ids are removed per shard only for polygon and point datasets. A copy of an id in another shard is not seen. Line datasets dedupe across the whole type. May be a bug: a feature whose id appears in two shards could be drawn twice; not verified.
16. Shared borders: the whole dataset is held in memory; segments are matched by a 64-bit hash.
17. Strokes: all line chunks of a type are held in memory.
18. Write: one shard is gathered in memory, hashed and written as a whole file.
19. Bake plan: sizing the tasks builds an index over every base cell of every dataset the profile reads.
20. Interiors come from an index built per bake, not from the store per task.
21. Area uses a flat shortcut with the exact formula as fallback. Plan decision 9 said keep the geodesic formula; a later decision in this rewrite chose the cheaper formula.
22. `engine_build` is still a hash of all source files. The decision was major.minor. Nothing is keyed on it.
23. Stage names in the reports differ from the plan's.
24. Snap, clip and union use 128-bit integers in places. Not checked whether each sits behind a magnitude test.

### Stale
25. `crates/check` is excluded from the workspace and would not compile: it calls functions that no longer exist, and `same` has no `--tiles`.
26. The budgets in `PLAN.md` 10.5 for derive, level roots, re-bake and spool name things that do not exist.

### In the code, not in the plan
27. Block tables (64 pieces per block), feature boxes, the shard directory, feature ids, `ingest --verify`, `shard_bytes`, `class_from`, sampled phase timers.

### Not established
28. Whether hot loops in the map pass and the bake unit still allocate.
29. The exact definition of the piece keep-zoom in the write stage.
