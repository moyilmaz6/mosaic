# 20 - Caching between geometry and encoding; the bake as a pure, resumable function

Design study for the edit-bake-view loop and for running the planet cheaply. Architecture only.
Tags: **[M]** measured here or in 01-17, **[S]** sourced (research file or spec), **[E]** estimate with stated assumptions, **[R]** reasoning.
Scratch: `scratchpad/ideas-cache/` (`layerstats.py`, `edits.py`, `cost.py` and their outputs). Only Planetiler's existing `.layerstats.tsv.gz` files were read; no timing runs.

## 0. Verdicts

- **Idea 4: adopt in a changed form.** The cut "geometry vs encoding" is in the wrong place for our engine. Cut by **(tile, layer)** instead. A memo entry is one layer's encoded bytes in one tile. Its key is derived from the TOML automatically, with no hand-declared split. The cache is **the previous archive itself** plus a small sidecar of keys. There is no second representation. A live viewer is the same tile function called on demand.
- **Idea 5: adopt the property, not a distributed system.** Make every work item a pure, idempotent function whose output is persisted as soon as it finishes. Completion is "the output exists". Resuming means skipping finished items. That costs almost nothing and serves the laptop and the cloud alike. Many small machines do **not** beat one large machine on price: AWS spot prices are linear per vCPU, and the planet bake is an estimated 6-33 min on one 64-vCPU box. Keep multi-machine runs possible (the same binary given a static share of the plan), but do not build a coordinator.
- The two ideas meet in one mechanism: content-addressed outputs. The same key that lets an edit skip a layer also lets a crashed or remote run skip an item, and lets anyone check an output.

## 1. Idea 4: where the cost is, and why the stated cut misses it

| Step for one (tile, layer) | Depends on | Our cost (evidence) |
|---|---|---|
| Decode Parquet, WKB, project | release only | removed by the store: ingest once [S 09, 10] |
| Select (class map, minzoom, area windows) and attributes | profile rules, feature scalars | small (profile 1-4 % of Planetiler CPU) [M 15, 17] |
| Per-feature geometry: clip, anchored DP, min-size, snap, repair | geometry, z, buffer, tolerance | clip+simplify of all of Paris: **0.1 s on 10 cores** [M 13]; repair not yet measured |
| Merge (polygon union on wa/lu/lc/ea, line merge on ro/ww/tr) | **which features were selected and their attributes** (merge key) | Planetiler: 29 % of Paris and 45 % of Turkey CPU [M 15, 17]; ours estimated ~10x cheaper than buffer-union [S 14] but still the largest non-building step |
| Order, label grid, feature limits | the layer's selected set in the tile | small [R] |
| Encode | the above | ~5 % [M 15] |

Findings [R, from the rows above]:
1. **The cheap part is on the cached side and the expensive part is on the uncached side.** Per-feature geometry is the part that is independent of the profile. With the store already holding projected integer geometry, it is our cheapest kernel. Merge, the expensive step, depends on selection and attributes: a class-filter edit changes what merges with what, and `name`/`subclass` sit in the merge key [S 06 T4]. So merge must re-run after most "cosmetic" edits, and a geometry-product cache cannot help it.
2. **Rereading costs about as much as recomputing.** Geometry products over all zooms are ~1.6x the base vertices (Paris: 29.4 M vertex-visits against 18.6 M vertices [M 12]). Caching them means writing and rereading ~1.5x the store, about 0.5 GB for Paris and ~8 GB for Turkey. That rivals recomputing them from the mmap'd store (0.1 s Paris). On a 24 GB Mac the Turkey products would not stay in the page cache.
3. **The profile has no cross-layer logic** (06 T8: per-layer post-process only). Every merge, label grid, sort and limit is decided inside one layer of one tile. **(tile, layer) is therefore the finest unit whose output is a pure function of inputs we can name.**

## 2. Idea 4, cleanest form: a per-(tile, layer) memo

**Unit.** One layer's encoded bytes in one tile. A run of identical fill tiles is one unit (see section 8). A tile is the concatenation of its layer units in a fixed order:
- MVT `Tile` is `repeated Layer` (field 3). Concatenated encoded Layer fields form a valid tile [S 04 §3a, protobuf encoding].
- MLT layers are self-contained, each with its own version tag [S 04 §3b]. Concatenation is inferred and must be checked.

Compression, when used, is applied after concatenation at assembly. In the loop tiles stay uncompressed [S 08 #8].

**Key** = 128-bit hash of:
1. **The effective rule at (layer, z).** The TOML is evaluated into a canonical per-(layer, zoom) table: for each (source type, class code), whether it is included, its output class, the attributes active at z with their thresholds, sort key, buffer, tolerance, min size, merge parameters, grid. A minzoom becomes "present at z or not". An area threshold appears only at the zooms where it applies. Hashing this table *is* the geometry/non-geometry split, derived rather than declared. Nobody has to classify fields, and new profile fields are covered automatically.
2. **Restricted to the class codes present in the input.** At ingest the store records a per-cell bitset of (type, class code). Before hashing, the effective rule is restricted to codes present in the tile's input cells. An edit to `horticulture` then invalidates only tiles that contain horticulture polygons. This is exact, because the rule is a function of codes and feature scalars only [R].
3. **The input-cell hash.** At ingest, each cell gets a content hash over its pieces and the feature-table rows they reference. These hashes are rolled into a **Merkle quadtree**, the same pyramid that already holds per-cell statistics [S 09 §2]. A tile's input is the cells under tile + that layer's buffer, so its hash takes O(few nodes) at any zoom.
4. **The engine build id.** Rebuilding the engine invalidates everything. Profile edits do not rebuild the engine (profile is TOML [S brief]).

**Where it lives.** The memo is the previous archive plus a sidecar. The sidecar holds, per tile entry and layer, (key, byte range within the tile blob): 16-24 B per layer-tile. Turkey has 3.95 M layer-tiles [M], so the sidecar is ~65-95 MB, 4-6 % of the 1.59 GB archive.

A re-bake works like this:
- compute each (tile, layer) key;
- copy the old bytes on a match, otherwise compute;
- assemble.

The cold bake is the same path with no previous archive. There is no cache directory and no eviction policy: keep the last archive, or the last N for undo and A/B. If the old archive is gzip-compressed, inflate before reusing it (~400 MB/s per core [S 04 §5]; Turkey ~4 core-s [E]).

**One code path.** "Previous bytes or compute" is a data-driven lookup, not a mode. The memo stores encoder output split at layer boundaries, the same bytes the bake writes anyway. CI check: a memo bake equals a clean bake byte for byte [S 08 §5].

## 3. Idea 4, obstacles and how each is removed

| Obstacle | Real? | Removal |
|---|---|---|
| Merge, label de-dup, limits, sort depend on neighbours and on the whole tile | yes, for a geometry/encode cut | Cut at (tile, layer): all of these live inside one layer of one tile [S 06, 09 §3.1] |
| A "cosmetic" edit changes geometry (a class filter changes merges; a name minzoom changes the merge key) | yes | The whole layer at that zoom is recomputed. The effective rule covers merge keys, so the edit cannot be missed |
| Cross-layer logic added later (e.g. drop roads under buildings, 06 §3) | not today | Key such a layer on the rule hashes of the layers it reads. Release-scoped global logic stays an ingest precompute [S 08 §5] |
| Key too coarse (a building attribute edit recomputes 52 % of the bytes) | yes | Accept. Buildings are the copy+snap+encode kernel (90 % need no clip [M 12]). A finer geometry-product reuse would save little (section 1) |
| Key too fine: index size at planet | moderate | Planet ~0.3-0.7 G layer-tiles [E: Turkey 2.3 per tile x ~1.5-3e8 tiles] gives a 6-17 GB sidecar on disk, sorted by tile id and binary-searched; fill runs are one entry each |
| Staleness bugs | yes, the main risk | Build id in the key; Merkle hashes over everything a tile reads, halo and scalars included; 128-bit keys (64-bit has ~3 % collision odds at 10^9 entries); CI clean-vs-memo comparison |
| A halo edit (neighbour cell changed) | handled | The input set is cells under tile + buffer, so neighbour edits invalidate border tiles exactly |
| Budget checks, dedupe, runs | handled | All are recomputed at assembly from blob hashes and sizes, which is cheap |

## 4. Edit-invalidation table (today's profile)

Share of the cold bake's output that must be recomputed, measured as **uncompressed layer bytes of the Turkey Planetiler archive per (layer, zoom)** [M, `edits.py` on `turkey_plain.pmtiles.layerstats.tsv.gz`; 2.04 GB of layer bytes in 1.72 M tiles]. Bytes are a proxy for work. Merged polygon layers cost more CPU per byte than buildings do.

| Edit (source: 01/06) | Invalidates | Share |
|---|---|---|
| roads primary minzoom z9 -> z8 | roads @ z8 | 0.01 % |
| landcover minzoom z7 -> z8 | landcover @ z7 | 0.03 % |
| waterways stream minzoom z13 -> z12 | waterways @ z12 | 0.18 % |
| landuse name area threshold 50k -> 100k m2 | landuse @ z13 | 0.32 % |
| water name threshold 1e5 m2 | water @ z12-13 | 0.62 % |
| roads name minzoom z14 -> z13 (merge key changes) | roads @ z13 | 1.05 % |
| landuse add `managed` -> park (class filter, changes merges) | landuse, all zooms (less with class-presence keys) | 2.57 % |
| place label grid size or limit | place_labels | 3.08 % |
| buildings minzoom z14 -> z13 (01 mistake 1) | adds buildings @ z13 | new work ~3.5 % |
| water class map | water | 3.56 % |
| civic allowlist | civic_landmarks | 4.54 % |
| drop `roads.subclass` (06 Q4) | roads, all zooms | 15.4 % |
| polygon merge params / line merge params | 4 polygon / 3 line layers | 19.1 % / 20.5 % |
| global tolerance below z15 | all non-point layers, z0-14 | 24.8 % |
| drop `name:en` everywhere (06 Q2) | 8 named layers | 34.4 % |
| buildings area window / class rule | buildings @ z15 / all | 48.7 % / 52.3 % |
| layer added (e.g. building_part) / removed | that layer only / nothing (assembly only) | its own cost / 0 |
| global tolerance at all zooms, engine rebuild, new release | everything (a release only where Merkle hashes differ) | 92-100 % |

Reading: most edits a designer makes (zooms, thresholds, class maps, label grids, one layer's attributes) recompute under 5 %. Global edits (tolerances, `name:en`, building rules) recompute 25-50 %. These are rarer and are still bounded by the layer split. In the Paris archive buildings are 67 % of layer bytes and z15 is 79 % [M], so the same edits are cheaper there except building rules.

## 5. The stronger form: geometry products as further store levels

Rejected for z >= ~10, open for low zooms [R]:
- Products depend on profile values (tolerance, buffer). As store levels they would make the store profile-dependent, against 09 §5 ("the store survives profile edits"). Otherwise every tolerance edit means a re-ingest.
- At z13-15 products are about as large as the base vertices. Three such levels add ~1.5x the store: +480-600 GB at planet [E], for a recompute that costs 0.1 s for Paris.
- They are worth it only where a zoom-z read touches far more vertices than it emits, which is the low zooms and large polygons. That is the separate zoom-pyramid study. If that pyramid is generalized at a **fixed fine tolerance** (profile tolerance applied on top), it stays profile-independent and fits this memo unchanged.

## 6. The natural end of idea 4: a live local viewer

- `bake serve` runs the bake as an HTTP tile source for MapLibre. A request for z/x/y runs the item function on a one-tile item (the planner already emits single-tile items [S 09 §4]), with the memo in front. On a profile save:
  1. the server recomputes the keys of the tiles in view;
  2. it recomputes the changed (tile, layer) units, a few dozen tiles;
  3. a websocket tells the page to reload the source.
- Expected latency is tens to hundreds of ms for city zooms [R]. The batch bake then turns the session's memo into an archive.
- It is not a second code path. Under the locality contract a tile is the same pure function whether it comes from a 1-tile item or a 10^4-tile item [S 09 §0]. What is new is an HTTP front, viewport-first ordering [S 08 #7], and reload signalling.
- Cost per tile is higher than in a block bake because of halo reads (points use 96 px of halo, ~3x the area). That is irrelevant at viewer scale.
- Low-zoom tiles over a Turkey-sized store read the size-class prefix of the whole store once, then come from the memo.
- Extras the memo makes free: a "changed tiles" overlay (keys that differ), per-edit tile-budget deltas, and instant undo (the old keys still match the old archive).

## 7. Idea 5: cleanest form

- **Unit**: the planner's work item (quadtree cell, zoom range) [S 09 §4].
- **Inputs**:
  - the store byte ranges of the item's cells plus halo. These are contiguous ranges in every Hilbert-ordered column file: ~10 types x ~20 columns, so ~200 range reads per item [E];
  - the profile;
  - the engine build.
- **Output**: per zoom, the tile run (blobs plus directory entries and the layer sidecar), named by item id and output hash.
- **Plan**: a deterministic function of (store statistics, profile, budget), written once as a file.
- **Completion and resume**: an output that exists, written by temp-plus-rename locally or by a conditional PUT in object storage, means done. After a crash, or with a fresh machine, the run re-reads the plan and skips existing outputs. Determinism makes duplicates harmless: two workers computing one item write identical bytes.
- **Coordinator**: none. A worker is the same binary given (store location, plan, share), where a share is item index mod N or a Hilbert range. Stragglers at the tail: re-issue unfinished items to idle workers, first finisher wins (idempotent).
- **Laptop**: N = 1. Threads take items from the same plan and outputs go to a local directory. Killing a Turkey bake and restarting it resumes. There is no "distributed mode", only a share size.
- **One I/O path**: the bake always mmaps local files. A remote worker first runs a *fetch* step that materializes its byte ranges into a local sparse copy of the store. That fetch is the same tool that lets a Mac pull a city's cell range from the planet store [S 09 Q3]. Remote workers need no object-storage reader inside the bake.
- **Assembly**: for each zoom, concatenate item outputs in Hilbert order [S 09 §1]. Offsets come from prefix sums of the entry lists, then directories and header are written. In object storage this can be server-side: S3 multipart `UploadPartCopy` (5 MB-5 GB parts, at most 10k parts), with small low-zoom sections compacted first and leaf directories placed after the tile data, which the spec allows [S 04 §1; part limits from AWS docs, I]. Locally it is a ~100 GB sequential copy, minutes on NVMe [S 09].
- **Checking**: each output carries its hash. Recomputing a random sample of items on another machine or architecture audits determinism cheaply. This presumes integer-only arithmetic, already decided [S 08 #13].

## 8. Idea 5, obstacles

| Obstacle | Assessment | Removal or trade-off |
|---|---|---|
| Getting a 320-400 GB store to many machines | In-region S3 transfer is free; ~200 GETs per item, ~1000 items gives ~$0.08 per bake [E, $0.0004/1k GET, S 11]; PUT of the store once per release ~$0.01 | The store lives in S3 (~$9 per month for 400 GB [E, $0.023/GB-mo]). Each worker reads only its share plus halo (~10 %) |
| Low zooms: one z0-7 item reads the size-class prefix of **every** cell | From object storage that means millions of tiny scattered GETs: impractical | Needs low-zoom data stored contiguously, as a pyramid or a store order with a size-band-major section (**coupling** with the pyramid study). Interim: run the few low-zoom items where the store is local, at no algorithmic cost |
| Spot interruptions | 2-min notice [S 11]; items take seconds to minutes | Lose only items in flight. Outputs and store must sit on S3 or EBS, never on instance store alone |
| Stragglers | Item size is bounded by the planner's budget; dense cities and large-polygon items are the tail | Over-partition and re-issue the tail. Cost estimates should count boundary work, not area (**coupling** with interior-coverage) |
| Many small vs one large on price | Spot $/vCPU-h: c8g.8xl 0.0147, c7g.8xl 0.016, c7a.8xl 0.0185, r7g.2xl 0.0256 [M from S 11 prices] | No price win; distribution only shortens wall time. See section 9 |
| Ingest is a shuffle (bucket by Hilbert range), harder to spread out | Ingest is network-bound (621 GB: 10 min at 1 GB/s, 1.7 h at 100 MB/s [S 10]) | Keep ingest on one large machine in us-west-2 (free read [S 11]). It is the long pole, not the bake |
| Cross-release reuse of item outputs | Overture base IDs churned 100 % in 2026-09 [S 08] and GERS ids are tie-breakers | Automatic where Merkle hashes match. Size it with M-C below before counting on it |

## 9. Cost: planet bake on one large machine vs many small spot machines

**Assumptions [E]:**
- Planetiler's extrapolated planet cost is 127-193 k M4 CPU-s [S 17 §7]. Ours is 3-10x less.
- A Graviton4 vCPU does ~0.6 of an M4 P-core's work [I]. That gives **6-30 vCPU-h**.
- One c8g.16xlarge: 64 vCPU, $0.94/h spot (linear from c8g.8xl), 85 % utilization, 1 TB gp3 for the store.
- 32 x c8g.2xlarge: $0.117/h each, +10 % halo/fetch, +15 % straggler tail, 3 min boot, store kept in S3 for a week.
- Ingest is excluded from both: it is the same one-machine job, 10-100 min, network-bound.

| Case | One c8g.16xlarge | 32 x c8g.2xlarge |
|---|---|---|
| 10x faster than Planetiler (6-9 vCPU-h) | 6-10 min, ~$0.2-0.3 | 5-6 min, ~$2.8-2.9 |
| 3x faster (20-30 vCPU-h) | 22-33 min, ~$0.45-0.6 | 10-13 min, ~$3.1-3.3 |
| No faster than Planetiler (60-90 vCPU-h) | 65-100 min, ~$1-1.6 | 25-35 min, ~$3.5-4 |

Most of the small-machine cost is S3 storage of the store, not compute. If the store is kept between releases anyway, both are around a dollar.

**Headline: one large spot machine costs about $0.2-1.6 per planet bake and finishes in 6-100 min. Many small ones save minutes, cost about the same or more, and add operations.** The bake is shorter than the ingest that precedes it. Resumability is what matters for reliability, and a single machine gets it from idea 5's property alone.

## 10. Effect on the judged measures, resources and code paths [R/E]

| | Idea 4 (memo) | Idea 5 (pure items) |
|---|---|---|
| Ingest | + per-cell content hash, Merkle pyramid, class bitsets: negligible | unchanged; the store is uploaded once if remote workers are used |
| Cold bake | + key hashing and sidecar writing: ~1 % | unchanged; outputs persisted per item (they are written anyway) |
| Warm re-bake | proportional to section 4's share (mostly < 5 %), plus assembly (Turkey: ~2 GB copy, seconds) and gzip if compressed. Viewer: tens to hundreds of ms per edit | resumed runs redo only missing items |
| Memory | none extra | none |
| Disk | sidecar 4-6 % of archive; previous archive kept | per-item outputs ≈ archive size until assembly |
| Code paths | 1 ("previous bytes or compute") plus an HTTP front for the viewer | 1; plus fetch and assembly tools that are needed anyway |

## 11. Couplings with the parallel studies

- **Interior-tile coverage**: fill tiles must be memo units **per run**, not per tile, or the ocean inflates the sidecar. The planner's cost model must count boundary work for item balance and straggler control. No conflict.
- **Zoom pyramid at ingest**: needed by idea 5 to keep low-zoom items from scattering reads over the whole store, and it helps the viewer at low zoom. **Conflict** if pyramid levels bake in profile tolerances: every tolerance edit would then mean a re-ingest. Requirement: the pyramid must be profile-independent (fixed fine tolerance) or be part of the bake's memo.
- **Shared-edge storage for area layers**: compatible if shared edges never span layers whose rules differ, or the key includes every layer sharing an edge, and if edge simplification stays anchored at buffer lines (locality). It strengthens the case against per-feature geometry caching, because edges belong to several features.

## 12. Better ideas found along the way

1. **The previous archive is the cache** (section 2): no cache store, no eviction, no second format.
2. **Effective-rule projection per (layer, zoom), restricted to classes present**: automatic, exact invalidation from the TOML. The same table can print "this edit affects layers X at zooms Y, about Z % of the bake" before baking.
3. **A Merkle quadtree of cell hashes at ingest**: memo keys at any zoom, a free release-to-release change map, cross-release reuse where data is unchanged, and verifiable distributed outputs.
4. **Coordinator-free distribution**: a static plan plus existence-as-completion, with fetch-then-mmap so the bake has one I/O path.
5. **Release builds can use the memo safely**: with full-input keys and the CI equality check, "clean bake only for releases" (08 owner Q6) becomes a choice, not a necessity.

## 13. Heavy measurements proposed (not run)

- **M-A, per-(layer, zoom) bake cost** (on the E0 prototype; Turkey warm store; one run, ~5 min, quiet machine). Record CPU-s per (layer, zoom), split into select, per-feature geometry (clip/DP/snap/repair), merge and encode. This turns section 4's byte shares into true time shares. It also decides whether a second-level geometry-product reuse inside a recomputed merged layer is ever worth it: only if per-feature geometry exceeds ~50 % of those layers' time.
- **M-B, memo correctness and size** (same prototype; Paris and Turkey; minutes). Apply each section 4 edit, bake with the memo, then bake clean, and byte-compare. Record units recomputed, sidecar bytes and assembly time.
- **M-C, release-to-release cell stability** (needs a 2026-08-19 Turkey extract; ~7 GB download, so an owner decision; ~10 min of compute). Ingest both releases and compare per-cell Merkle hashes, with and without GERS ids in the hash. This decides whether cross-release reuse is real.
- **M-D, planet bake on one c8g.16xlarge spot** (once the engine exists; ~$1-2). Record wall time, peak memory, and the distribution of per-item time (max over median). That is the evidence that would justify, or finally rule out, multi-machine runs.

## 14. Recommendation

- **Idea 4: adopt in a changed form.** Memoize at (tile, layer):
  - keys from the effective-rule projection plus class-presence bitsets, Merkle cell hashes and the build id;
  - the previous archive plus sidecar as the store;
  - the live viewer as the same tile function.
  
  Reject a geometry-product cache and geometry levels in the store above the low zooms. They cache our cheapest step and miss our most expensive one (merge), and the low zooms belong to the pyramid study.
- **Idea 5: adopt the property; defer the distribution.**
  - Items are pure, deterministic and idempotent, with outputs persisted per item, completion by existence, and resume by skipping.
  - Production uses one large spot machine with the store on EBS or S3.
  - Multi-machine runs stay possible with the same binary and plan, but are built only if M-D shows the bake, not the ingest, is the long pole and wall time matters more than a few dollars.
