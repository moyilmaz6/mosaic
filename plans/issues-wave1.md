> Kiln history. It says nothing about Mosaic; `plans/mosaic.md` is the north star for the renderer.

> Kiln history. Mosaic agents do not read this file; `plans/pipeline.md` is the index.

Base: `main` at 2c61841. Read `AGENTS.md` and `plans/profile-engine.md` (Hard constraints, Architecture) first.
Each piece below is owned by one Build agent in its own worktree; pieces are independent and do not share
new names. Issue text: `gh issue view <n>`.

## Rules for every piece

- Owner values: own the code, no new crates (no tokio, no FSST/transliteration crates), small and specialized,
  idiomatic modern Rust. Follow the surrounding code's style and naming.
- Determinism: each tile is a pure function of store + profile; output must not depend on thread count or
  completion order. Ingest output must not depend on thread count either.
- Comments: at most one line at an API boundary whose behaviour isn't obvious. No new tests, no docs.
- Done when: `cargo build --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and
  `cargo test --workspace` pass. Commit on your worktree branch (one commit, message in the repo's style: one
  plain sentence describing the change). Do not push, do not open a PR.
- Report: what changed (files), what you decided where the plan left room, anything not done or uncertain.

## A. #3 Strokes and centre lines cross z8 join cells (bug)

Today strokes are walked per `stroke_join_level` cell (`LineRec.join`, `crates/ingest/src/map.rs`; end keys
in `crates/ingest/src/strokes.rs`), and `centre::match_cell` (`crates/ingest/src/centre.rs`) pairs divided-road
sides per join cell. Lines meeting across a cell border are never joined; sides owned by different cells never
pair; `length_m` is short.

Do: after the per-cell walk, stitch strokes whose open ends meet across neighbouring join cells (a second pass
over border ends only, same joining rules as within a cell: same class and whatever else the walk requires),
and recompute the stitched stroke's `length_m`. Let centre matching see strokes from neighbouring cells within
the class's gap, without pairing a side twice. Keep per-cell parallelism for the bulk of the work; the border
pass may be serial if it is small. A stitched stroke's identity/tiebreak must be chosen deterministically.

## B. #10 Feature ids (bug; hierarchies are out of scope)

- Multipoint: part 0 keeps today's id; parts 1.. get a distinct 53-bit id derived from the GERS id and the part
  index (`point_feature`, `crates/ingest/src/map.rs`; `feature_id`, `crates/bake/src/attrs.rs`).
- Lines: line units write ids (`ids: None`, `crates/bake/src/line.rs`): a stroke's id, and for lines merged at
  bake the smallest member id.
- Merged polygons: the smallest member id.
- Collisions: count, per tile and layer, distinct GERS ids that map to the same feature id, and add the total
  to the run report (existing counters/report machinery in `kiln_core::report`). No global planet-wide set.

## C. #6 Per-class geometry knobs (missing feature)

`tolerance_px`, `min_size_px`, `buffer_px` (`crates/profile/src/source.rs`) compile against `ZoomSchema`
(`crates/profile/src/typed.rs`, `zoom_unit` in `crates/profile/src/profile.rs`), so they vary by zoom only.
Allow `class` and `subtype` (and tables keyed by them) in these expressions, evaluated once per class with the
existing class-level partial evaluation, so no per-feature cost is added. Feature columns stay out (a clear
compile error if used). Existing profiles must produce identical output.

## D. #7 Remote ingest I/O (improvement; only these parts)

- `HttpFile::reader` (`crates/ingest/src/remote.rs`) requests `bytes={start}-`: bound it to the length needed.
- A small I/O thread pool of our own (std threads + channels, no async runtime) that fetches the byte ranges of
  upcoming row groups ahead of the CPU work, coalescing adjacent/near ranges into one GET, so CPU workers on the
  budget pool don't block on HTTP. Bound memory held in prefetched bytes (counted against the run budget or a
  fixed cap). Local sources keep today's path.
- Out of scope (waits for measurement): overlapping held-type phases, parallel `match_cell`.

## E. #8 MLT size (improvement; only these parts)

In `crates/mlt/src/encode.rs`:
- Choose each stream's encoding by encoded size: strings plain vs dictionary; int/length/id streams plain
  varint vs RLE.
- Omit the present stream for a column when every feature has a value, if MLT v1 allows it.
Only use encodings the MLT v1 spec defines and `@maplibre/mlt` (as used by maplibre-gl 6.19 in
`tools/viewer/index.html`) decodes. Extend the spec decoder in `crates/mlt/src/tests.rs` where needed so the
existing round-trip tests still decode everything the encoder writes. Out of scope: FSST, shared dictionaries,
FastPFOR, f32.

## Verification (main session)

After the pieces land: merge the branches, then one integrated ingest + bake on the home server against the
same bbox as the measurement baseline, a decoded compare against main (`kiln-check same`), and a look at the
expected differences (longer strokes, ids on lines, smaller tiles; no other changes).

## Measurement (main session, parallel)

Baseline on `main`, home server, remote ingest + bake of `12.0,41.5,13.0,42.3` (Rome region, crosses a z8
border at 12.656): ingest stage wall vs CPU (network wait), bake per-task estimate vs actual and timeline, core
idle over time (vmstat), major faults, whether z0–5 tasks set the critical path. Settles #1, #2 and the rest
of #7.

## Wave 1 outcome

Landed on main: #10 ids (54272d1, with the id-order fix 5380147), #6 per-class knobs (7aebb39), #7 prefetch
(6fbff27), #8 encoding choice (026b4a3). Rome region `12.0,41.5,13.0,42.3`: ingest 10m38s -> 1m26s, archive -2.9%,
decoded tiles identical to main; `@maplibre/mlt` 1.3 decodes every tile. Measurement: bake 1.6 s at 7.9/8 cores, no
scheduler or low-zoom problem at region scale; ingest was ~95% network wait before #7.

## Decisions (recorded one at a time; planning, sanity check and adversarial review come after all are recorded)

Rule: we build every improvement we find, for planet, country and city runs alike. Only a trade-off between the four
trade-offs in AGENTS.md (efficiency, performance, accuracy, elegance) comes back to the owner as a decision.
Byte-identical output is never a goal.

1. **#3 strokes across join cells: cut at the border (decided).** At map time, cut every line that crosses a
   `stroke_join_level` cell border exactly on the border; each piece is owned by its own cell and gets a distinct
   line key (part). Per-cell walking and centre matching then stay as they are and are exact, since every junction
   in a cell involves only that cell's lines and both sides of a divided road are cut at the same border. Shards
   record pieces that end on a cut (cut node, piece length, key); a serial pass after all line shards chains pieces
   through cut nodes (each joins exactly the two halves of one segment), computes whole-stroke length and patches
   `length_m` in the written shards. Rendering relies on the existing bake end-to-end merge. To verify in planning:
   splitting `between` range fractions at the cut, lines ending exactly on a border, tile-edge behaviour.
   Rejected: within-shard stitch (partial), cross-shard spill phase (heavier, not exact by construction).
2. **Default-profile ids: skipped (config).** `feature_ids` stays off in the default profile; deployments set it per
   layer in their own profile. Not a design question.
3. **#1 bake scheduler and #2 low-zoom tiles: measuring on Italy first.** The issues are right, but how bad the
   problem is hasn't been measured. An Italy run on the home server (`~/kiln-measure/italy`) records per-task times,
   memory estimates against the budget, and idle cores. Whatever it shows gets built under the rule above.
4. **Rest of #7 + re-ingest cache.** Phase overlap and parallel `match_cell` get built if the Italy ingest shows idle
   cores at phase barriers or one core stuck in centre matching. New: a local cache of downloaded byte ranges, keyed
   by release file and range, sitting under the prefetch pool. Releases never change once published, so cached bytes
   never go stale. It's a job-file switch, off by default; when on, repeat ingests of the same area skip the network.
5. **#9 fetch only what the profile needs: two switches.** `columns = "profile" | "all"` (default "profile"):
   ingest becomes profile-aware and downloads only the datasets and columns the profile reads, plus key columns.
   The store records which ones it holds, so a profile that needs a missing one triggers a re-ingest instead of
   failing. `cache` (decision 4, default off) keeps downloaded byte ranges on local disk. With both on, a re-ingest
   for a new column or dataset downloads only what's missing; the rest is read from disk. Scenarios: local and middle =
   profile + cache on + keep the store; cloud one-shot = profile + cache off. "all" is for a store shared by several
   profiles. Later, only if Italy shows re-ingest CPU hurts: per-column sidecar files, so a column can be added without
   a re-ingest.
6. **#5 names: local + English + script, transliteration as config.** Each named feature can carry `name` (local,
   as is), `name:en` (Overture's English name, else a transliteration of the local name, else the local name) and
   `name_script` (the local name's script, computed at bake). The app shows `name` to users who read that script and
   `name:en` to everyone else. Transliteration tables are data, not code: the profile (or a file it references) defines
   the tables, e.g. official national standards for Bulgarian, Ukrainian and Greek, and maps countries to tables. The
   engine has no hard-coded language or country list. Since one letter maps differently per language (Г: g in Bulgarian,
   h in Ukrainian), the table is chosen by the feature's country, from Overture's country borders; how features get
   their country is a planning item. A profile `languages` list can add `name:<lang>` columns for an app that wants
   them. `examples/green-menu.toml` gets updated to use this (local + en + script, BG/UA/GR tables). Out: Chinese and
   Japanese readings, every-language tiles.
7. **#4 softer shapes: three settings, each its own module with one plug-in point.** Adding or removing one touches a
   single file, a single setting and a single call site. (a) `simplify = "dp" | "vw"` per dataset, chosen in the one
   function that assigns keep-zooms at ingest; Visvalingam–Whyatt goes in a file next to `dp.rs`. Both stay as config
   (owner, after wave 2). (b) Nearby-polygon merge: the `merge` setting gets a gap
   distance and a minimum size per layer and zoom. It runs as one step in the polygon merge path and needs our own
   robust polygon offsetting. (c) `smooth` per layer and zoom, off by default, applied at bake before shapes are clipped
   to tiles, so shared borders and tile edges stay consistent. GPU smoothing was rejected: it would leave seams at tile
   borders.
8. **#8 tile size, the rest.** The `@maplibre/mlt` 1.3 decoder handles FSST, FastPFOR, shared dictionaries and floats;
   tiles are stored uncompressed, so every byte saved is saved on the wire. (a) FSST for string columns, our own
   encoder. (b) No shared dictionaries; instead `name:en` is written only when it differs from `name`, and the app
   uses `coalesce(name:en, name)`. (c) FastPFOR for integer streams, used per stream only when it's smaller, like the
   varint/RLE choice. (d) f32 only as an explicit column type in the profile (`type = "f32"`); never automatic.
9. **#10 hierarchies: flat ancestor columns.** At ingest, write `country`, `region`, `county` and `locality` (name and
   id) from one chosen hierarchy. Disputed areas (e.g. Crimea) have several hierarchies; which one wins is a config
   rule, e.g. prefer the hierarchy whose country is UA, never a code choice. For places and divisions this also gives
   transliteration (decision 6) its country.

## Wave 2 plan trade-offs (after both reviews; plans/wave2.md)

- B1: store reuse on equality of the narrowed-settings fingerprint (option A). Most elegant, output never depends on
  store history; narrowing a profile re-ingests (CPU only with the cache).
- A1: rejoined strokes patch only the row head (id, tiebreak, length); part size and keeps stay per piece. Loss is
  sub-pixel by construction.
- A4: one border-end key (stable class hash, point) for cut and real ends; a part's own halves pair first, so cuts never
  change the uncut walk (u+). Elegance means few concepts, not few lines.
- Owner: "just follow the recommended" for the rest:
  - C2: pre-pass over division_area (≤ ~2% of a cold ingest, 0 with the cache).
  - C6: hierarchy code table limited to the bbox; switch to complete when `hierarchy.unknown` is non-zero.
  - E2: round joins. E3: `smooth` on polygons only. E9: VW floor with the O(1) bound.
  - F2: `check_union` on each union result.
  - G2: index pass per zoom. G3: job order for small ingest jobs. G5: spill directory entries per task to a file.

## Stage-1 review (owner)

- Fixes 1–7 approved: single settings copy in ingest; rejoin note's cut count; `kiln explain` on a missing store;
  union redo decided once; cut-end scratch; comment trims; a source resolving to no files fails at ingest.
- Tests: "don't write tests for one off checks that we won't break that often". Written: MLT wire format (FastPFOR
  pages/exceptions, FSST escapes) and byte-range cache integrity. Not written: TOML round-trip, rejoin order,
  head-patch verify.

## Working rule (owner, after stage 2 review)

Obvious fixes are applied without asking; whether something is an issue is judged by the four principles and the four
trade-offs. Tests only where they clearly pay off. Only real trade-offs with no clear benefit come to the owner.

## Italy measurement (home server: 8 cores, 7 GB RAM; bbox 6.60,35.40,18.60,47.10; main 026b4a3)

- Ingest took 38m47s at 1.3 cores and downloaded 21.7 GB (about 9.5 MB/s), so it's bound by the home connection's
  bandwidth. The store is 16 GB (vertices 6.8 GB, attributes 3.7 GB) and the archive 2.8 GB.
- Bake took 330 s with 7.84 of 8 lanes busy across 25,381 tasks. The bake-only rerun matched it. The memory budget
  was 3.8 GiB.
- #1: 5 low-zoom tasks (z0–z3) had estimates of 5–6.4 GiB, above the budget, and ran alone. That cost about 16 s at
  5.2 lanes at the start, roughly 2% of the bake here; it grows with core count on a big VM. Estimate vs actual
  log-corr 0.67. Lane time minus CPU time is 9–13% of the bake (284k–458k major faults): the store doesn't fit in RAM,
  so cold pages cost time. Build: the per-zoom estimate, backfill, and spatial order.
- #2: z0–z5 together take 8 s of 2,590 lane-seconds, and no low-zoom task sets the end time once it isn't run alone.
  Splitting low-zoom tiles gains nothing; not built.
- Rest of #7: a remote ingest is limited by bandwidth, so phase overlap and parallel `match_cell` can't show here.
  Fewer bytes (decision 5) and the cache (decision 4) are what help. Measure phase barriers on a cached re-ingest once
  the cache exists.
- New finding: polygon union is 44% of bake time (1,131 of 2,546 s), and the landuse layer alone is 47% (1,191 s).
  This, not scheduling, is the bake's main cost.

## Union investigation (prototypes in playbox `~/kiln-measure/union-probe`, `prototype.patch`, `KILN_UNION_MODE` bits)

Root cause: `merge` sends every member whose box touches another member's box into one union. Real contact is
rare. In Rome only 20.6% of members (38.5% of vertices) touch another member; union output is 97.8% of its input. On
top of that, union costs 1.2–2.0 µs per vertex, about 45% of it sorting. Clip edges (2.3% of vertices) and wide math
are not the cause. Measured on Rome with an LTO build:
1. Exact contact filter in `merge` (`unit.rs`, after `touching`): only members that share an edge, cross, touch a
   segment, lie within one grid diagonal of another member, or contain one go to union. Union −35%, net union+merge
   −24%. Output changes but stays deterministic: polygon order inside the merged feature, pass-through ring start, and
   kept collinear vertices. Feature counts and area are identical. Guard it with a debug validity check, or a fallback
   to the full union.
2. Post-union `feature_valid` (`union.rs:29`) never fired in Italy; make it a debug assertion and keep the counter.
   Union −20%, byte-identical.
3. Packed u64/u128 sort keys, a sort of only the q-side half-edges merged with the p-side, and an explicit two-run
   merge in `node`'s re-sort. Union −13%, byte-identical.
All three together: union+merge −37%, whole bake −16% (Rome); projected Italy about −18% (330 s → about 270 s).
4. Next, not prototyped: dirty-only re-noding, an x-sweep instead of the uniform grid, union per connected cluster.
Open: why rounded crossings exist at all (adjacent features simplified independently, or overlapping land/land_use
polygons).
10. **Union fixes.** Build: union per touching cluster (fixes 1 + 4c), with a fallback to the full union if a result
    is invalid; packed sort keys; sweep noding instead of the grid. The post-union validity check becomes a config
    switch, not a build variant. Re-noding only changed segments: skipped (owner decision).
