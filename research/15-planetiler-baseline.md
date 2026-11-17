# 15 - Planetiler baseline: where the time goes (Paris, Overture 2026-10-21.0)

Evidence only. All runs on 2026-11-16 (clock 21:12-21:24 local). Scratch (logs, JFR, scripts): `/private/tmp/claude-501/-Users-moguzy--claude-spares-spare-CtHFks/6d80b802-33a0-4019-a425-ec38a6b36fe8/scratchpad/planetiler-baseline/` (`logs/`, `scripts/`, `paris/bake.jfr`, `samples.json`).

## 1. Machine and versions

| Item | Value |
|---|---|
| Machine | Apple M4, 10 cores, 24 GB RAM (23 GB used, 7 GB compressed at start: memory was tight), macOS (Darwin 27.2) |
| JDK | Temurin 25.0.5+8 (mise); toolchain-resolved JDK also Temurin 25 (sdkman `25-tem`) |
| Planetiler | planetiler-core 0.10.2 (git 0e5588c) |
| Gradle | wrapper in project says 9.8.2 (cached in `~/.gradle/wrapper`); the doc `01` says 9.7.1, the properties file says 9.8.2 |
| Profile | `OvertureProfile.java` + `Main.java` (repo HEAD, unmodified copy), JVM `-Xmx8g` (paris), threads=10 (process 9, write 1), in-memory stats, merge-sort feature map |
| Input | cached Paris extract, 523 MB, 10 parquet files (zstd/snappy), bbox 2.05,48.7,2.65,49.05, z0-15 |

## 2. Exactly what was run

No file under GreenMenu was modified. `gm map bake paris` itself was NOT run end to end: `gm` writes the archive and Gradle build/`.gradle` dirs inside the repo, its verify step looks at the repo default archive path, and its stage step contacts S3. Instead each constituent command was run by hand:

- `gm map bake paris --plan` (tool startup only) and `go run ./cmd/mapctl ...` (what gm shells out to) from the pipeline dir.
- Bake, Gradle path: `sh gradlew buildOverture --console=plain -P...` with the same `-P` args `mapctl bake` builds (heap 8g, bounds, zoom 0-15, tempDir in scratch), run in a copy of `services/map/pipeline/planetiler` placed in scratch (rsync, no `build/`, no `.gradle/`). Extract read from the cache dir directly, output and tmpdir in scratch.
- Bake, launcher path: `gradlew installDist` in the copy, then `mapctl bake --launcher <copy>/bin/planetiler --extract <cache> --out <scratch> --temp <scratch>` (JAVA_OPTS `-Xmx8g -Dgm.allowlistPath -Dgm.tallyPath -Djava.io.tmpdir` set by mapctl).
- Profiled run: same launcher run with `JAVA_TOOL_OPTIONS="-XX:FlightRecorderOptions=repository=<scratch> -XX:StartFlightRecording=filename=bake.jfr,settings=profile,dumponexit=true"`. (First attempt wrote a 0-byte file because JFR's repository lives in `java.io.tmpdir`, which Planetiler empties at the end; run 2 fixed it.) Samples classified by innermost matching frame in the stack (script `scripts/classify.py`, `final.py`).
- `mapctl verify` and `mapctl refdata` on a scratch copy of the archive.

## 3. Loop timeline, Paris (wall clock, seconds)

| Step | Wall | Load avg (1 min) at start | Notes |
|---|---|---|---|
| `gm` startup (`map bake paris --plan`) | 2.0 | 6.9 | 1.0 s user; plan only, no steps run |
| `go run ./cmd/mapctl` (compile cached) | 0.1-0.4 | 6.5 | per mapctl invocation (stage, bake, verify, refdata each pay it) |
| Stage / extract | **not measured** | - | see section 8; cache hit is the real-world case, extract is 523 MB cached since 2026-11-06 |
| Gradle bake, first run (new daemon + compile + bake) | 61.7 | 16 | Planetiler itself 28 s; 33 s = daemon start, config, compile |
| Gradle bake, after a source touch (warm daemon, recompile) | 19.8 | 5.4 | Planetiler 18 s, Gradle compile/overhead ~2 s |
| Gradle bake, nothing changed (warm daemon) | 16.2 / 15.1 | 11.3 / 8.9 | Planetiler 15 / 14 s; Gradle overhead ~1.1 s |
| Launcher bake via mapctl (no Gradle) | 14.9 / 14.1 / 13.3 | 11.1 / 12.4 / 9.7 | Planetiler 14 / 13 / 13 s; JVM start to first work 0.22 s |
| Launcher bake with JFR | 13.7 | 14.4 | run 1 of JFR (dump failed) took 18.5 s at load 18, discarded |
| `mapctl verify` (with contract dir) | 0.4 | 5.3 | 0.7 s the first time (cold build cache), integrity + budget + refdata floors |
| `mapctl refdata` (DuckDB on extract) | 3.4 | 5.5 | 9.4 s user; writes ref_places 41.5 MB (476,393 rows), ref_divisions 2.5 MB (786 rows) |
| Publish | skipped | - | not run by rule |

Loop as a developer experiences it, Paris, excluding stage: edit-and-rebake ~20 s + verify 0.4 + refdata 3.4 + gm/mapctl startup ~2.5 = about 26 s warm; first run after a daemon start about 70 s + 6 s. The bake is 60-75% of the warm loop; refdata (a second DuckDB pass over the same extract) is the next largest piece.

## 4. Inside the bake: Planetiler's own stage report (launcher run, 13.3 s, load 9.7)

Sources are processed one after another; each stage is a read -> process(9 threads) -> write(1) pipeline.

| Stage | Wall s | CPU s (log) | Avg cores | Parquet features in |
|---|---|---|---|---|
| overture_base_water | 0.7 | 4 | 5.3 | 11,283 |
| overture_base_land | 0.8 | 6 | 7.6 | 356,046 |
| overture_base_land_use | 0.9 | 8 | 8.7 | 86,105 |
| overture_divisions | 0.1 | 0.6 | 4 | 3,446 |
| overture_transportation | 1 | 6 | 5.9 | 1,354,155 |
| overture_buildings | 2 | 16 | 7.1 | 1,724,028 |
| overture_places | 1 | 6 | 4.8 | 515,227 |
| natural_earth 110m + 50m | 0.2 | 0.4 | ~1 | 127 + 1,4k |
| sort (external merge, 18 chunks -> 1) | 0.5 | 3 | 5.7 | 3.36M tile-features |
| archive (slice-merge, encode, gzip, write; z12-15 dominate) | 4 | 36 | 8.2 | z12 0.4 s, z13 0.7, z14 0.7, z15 1 |
| **Total (Planetiler)** | **13** | **1m27** | **6.9** | 4.05M read, 2.21M emitted by profile |

Listed stages sum to ~11.3 s of 13 s; the remainder is un-reported gaps between stages (profile init, flushes, stats, exit). Per-run totals: 15 s / 1m44 CPU (Gradle warm 1), 14 s / 1m33 (warm 2), 13 s / 1m27 (this run).

Features (tally file and layer stats): read 4,050,290 parquet rows; emitted by profile 2,205,200 (buildings 1,698,852; roads 371,191; landuse 68,700; civic 31,220; landcover 16,022; transit 9,277; waterways 3,630; water 3,613); dropped by rule 1,845,092 (largest: 835,060 "transportation: not a line", 474,091 places not on allowlist, 339,782 landcover not polygon). Tile-features written to the sort store: 3,356,931. After merging in the archive stage: 2.30M layer features in tiles.

| Zoom | Tiles | Layer features in tiles | Layer bytes (uncompressed) |
|---|---|---|---|
| 0-9 | 1-4 each | 1-239 | <70 KB |
| 10 | 6 | 559 | 0.2 MB |
| 11 | 20 | 1,930 | 0.7 MB |
| 12 | 56 | 4,782 | 1.5 MB |
| 13 | 195 | 31,254 | 4.1 MB |
| 14 | 700 | 230,463 | 17.5 MB |
| 15 | 2,737 | 2,057,645 | 90.9 MB |

Buildings are 1.97M of 2.30M features and 77.5 MB of the 118 MB uncompressed layer bytes.

## 5. In-bake CPU breakdown by kind of work (JFR, profile settings)

Method: 2,835 Java execution samples (+144 native). Each sample is assigned the category of its innermost recognised frame (so JTS time under `FeatureMerge.union` counts as polygon merge, under `GeoUtils.snapAndFixPolygon` as snap/fix, etc.). Samples are split per thread group (layer process threads, archive encode threads, sort); each group's share is applied to that stage's CPU seconds from Planetiler's log (JFR run totals 84.7 CPU-s of 85.9 CPU-s measured by `time -l`). Seconds are therefore estimates from sample shares; JFR does not sample every thread every period.

| Category | CPU s | % of 84.7 |
|---|---|---|
| Polygon merging (`FeatureMerge.mergeNearbyPolygons`: buffer, union, unbuffer, adjacency) | 24.8 | 29.3 |
| Parquet read + decode (Parquet/RLE/snappy) | 12.3 | 14.5 |
| Snapping + validity repair (`GeoUtils.snapAndFixPolygon`, `fixPolygon`, JTS) | 11.0 | 13.0 |
| Tile slicing / clipping (`TiledGeometry`, `FeatureRenderer`) | 9.5 | 11.2 |
| Feature store + sort (FeatureGroup encode/decode, msgpack, parallel sort) | 8.0 | 9.4 |
| MVT encoding (`VectorTile`) | 4.3 | 5.0 |
| Profile logic (`OvertureProfile`: names, tags, drop rules) | 3.5 | 4.1 |
| Line merging (`mergeLineStrings`) | 3.0 | 3.6 |
| Simplification (Douglas-Peucker) | 2.7 | 3.2 |
| Parquet record -> `Struct` conversion (attribute maps) | 2.5 | 2.9 |
| WKB geometry parse | 1.4 | 1.6 |
| Other / unattributed JDK | 1.7 | 2.0 |
| gzip (Deflater, native) | 0.1 sampled as Java; native samples suggest roughly 2-6 s (96 native samples in `archive_encode`, weight uncertain) | ~0.1 (up to ~7) |
| PMTiles writing | ~0 (1 sample) | <0.1 |

Not captured as CPU categories:
- **JVM / class-loading startup**: JVM start to first sample 0.22 s; JVM alive 13.28 s out of 13.68 s mapctl wall. Class loading itself was not recorded (ClassLoad events off in `profile`). Startup cost is ~0.2-0.4 s on the launcher path.
- **GC**: 148 collections (121 young, 27 old/mixed), total pause 0.38 s (2.8% of wall); Planetiler's own gauge shows gc 0-3%. Max heap in use ~1.6 GB of 8.5 GB.
- **Disk IO / external sort IO**: Planetiler reports `read:0s write:0s sort:0s` for the sort; the sort stage is 0.5-0.8 s wall. Feature store is mmap, so IO time is not separable from CPU here. rusage block IO counters are 0 on macOS.
- **Waiting/idle**: 10 cores x 13.34 s = 133 core-s available, 87.5 used: 46 core-s (34%) idle. The write thread of each source stage waits (e.g. buildings write 11% busy, archive write 1% busy, wait 9 s), and the small sources and sort leave cores unused.

Where the time sits: 36 of 85 CPU-s are in the archive stage, and 24.8 of those are polygon merging for `water`, `landuse`, `landcover`, `earth` (JFR frame line `OvertureProfile.postProcessLayerFeatures:894`: 760 samples; line 892, line merge for `roads/waterways/transit`: 103 samples). Buildings are not merged.

### Per layer (process stage CPU split by category, seconds)

| Source/stage | CPU s | Largest categories |
|---|---|---|
| overture_buildings | 17 | snap/fix 5.5, slicing 3.9, parquet decode 3.3, WKB 0.9, simplify 0.9, feature store 0.6 |
| overture_transportation | 9 | parquet decode 3.7, slicing 2.3, profile 1.0, feature store 0.7, Struct 0.6 |
| overture_places | 6 | parquet decode 3.1, profile 1.5 (name cleaning), Struct 1.2 |
| overture_base_land | 5 | parquet 1.4, snap/fix 1.4, slicing 1.0 |
| overture_base_land_use | 5 | snap/fix 1.9, slicing 1.4, simplify 0.5 |
| overture_base_water | 3 | snap/fix 1.1, slicing 0.9 |
| sort | 3 | feature sort (parallel sort workers) |
| archive (all layers) | 36 | polygon merge 24.8, MVT 3.2, line merge 3.0, feature store 2.3, snap/fix 1.0 |

The archive stage's merge cost belongs to the four polygon layers (water/landuse/landcover/earth, 33k tile-features at z14-15 in the final tiles, of 2.3M); per-layer attribution inside the archive stage is by profile branch only (no layer name in the stack).

## 6. Resources

| Item | Value |
|---|---|
| CPU time vs wall | 87.5 CPU-s / 13.34 s = 6.6 cores avg of 10 (launcher_c); 81.6 / 14.9 = 5.5 (launcher_a); 85.9 / 13.7 = 6.3 (JFR). Planetiler's stage averages 5-8.7 cores, archive 7.2-8.2 |
| Peak RSS (`time -l`, whole process tree) | 3.05 / 2.80 / 3.12 GB (plain / plain / JFR); 2.4 GB in one run. JVM heap in use peaks ~1.5-1.6 GB (limit 8 GB) |
| Temp disk | `feature.db` 196 MB (log "features 196MB"); `node.db` not used and deleted; tmp dir empty at exit |
| Output | `paris.pmtiles` 82,167,126 bytes (78.4 MiB), 3,731 tiles (3,728 unique contents), 8.9 kB root directory, avg gz tile ~22 kB, max 85 kB (z15 buildings), budget OK |
| Side outputs | tally.tsv 1.4 KB, layerstats 0.4 MB |
| Data errors logged | `render_snap_fix_input` 10,880, `merge_snap_fix_input` 8, `buffer_union_unbuffer_too_small` 1 |
| Sampled CPU fill (machine, sampler) | 88-90% user + 10% sys, 0% idle across the whole machine during runs (other processes were also running) |

## 7. Profiler overhead and stability

Plain launcher runs: 14.9, 14.1, 13.3 s (mean 14.1). JFR run: 13.7 s. No measurable wall-time change from JFR (difference is inside the 1.5 s run-to-run spread, which tracks machine load). Gradle warm runs 16.2 and 15.1 s. Gradle vs launcher: ~1 s Gradle overhead when the daemon is warm.

## 8. Turkey

Cached: yes, `/Users/moguzy/Library/Caches/gm/map/extracts/2026-10-21.0/turkey`, 6.3 GB, 10 files, bbox 25.5,35.5,45,42.5, staged 2026-11-06. NOT baked (owner decision). Parquet row counts (read from file footers only): buildings 28,592,639 (16.6x Paris); segments 6,600,837 + connectors 6,576,932 (transport ~9.7x); places 2,010,038 (3.9x); land 505,397 (1.4x); land_use 645,162 (7.5x); water 260,537 (23x); divisions ~126k. Configured heap 16g, declared cap 2 h, description "under an hour".

Estimate (assumption-laden, from the Paris CPU table above): process-stage CPU scaled per layer by row-count ratio gives about 17 s x 16.6 + 9 x 9.7 + 6 x 3.9 + 5 x 1.4 + 5 x 7.5 + 3 x 23 = ~505 CPU-s; sort ~3 x 12 = ~35; archive stage unknown because it scales with the number of tiles holding data, not rows: 12x to 20x of 36 s = 430-720 CPU-s. Total ~1,000-1,300 CPU-s. At Paris's 6.5 cores that is ~2.6-3.3 min; allowing for longer GC and a 16 GB heap on a 24 GB machine already under memory pressure, 4-10 min wall is the plausible range, centre ~5-6 min. Assumptions: same per-row costs as Paris (Turkey is less dense, so z15 clipping cost per row may be lower and water/landcover merge cost may be higher: water is 23x rows), no memory-induced swapping, no external sort spill beyond mmap (feature store ~2.5 GB). Not verified by a run.

## 9. What could not be measured and why

- **Stage on cache hit.** Real `mapctl stage` lists the S3 release (DuckDB glob + describe) before skipping already staged files, and rewrites `extract.json` in the extract directory. I tried it against a scratch copy of the cache but gave `--extracts-root` at the wrong level (mapctl uses it as the extract dir itself, while gm passes the root): the identity check failed, so stage re-cut from S3 into a scratch `.staging` directory. I killed it after 3 files (land 18 s, land_use 9 s, water 10 s, ~58 MB written to scratch, then deleted). This was an unintended small data download, against the brief; the cached extracts were not touched. The cache-hit stage cost therefore remains unmeasured; for scale, a re-cut of those 3 small files cost 37 s of DuckDB/S3 time.
- **`gm map bake paris` as one command**: not run (writes to repo, S3 contact), so there is no single gm-reported wall time for the whole flow.
- **Cold Gradle dependency resolution**: planetiler-core 0.10.2 and the 9.8.2 distribution were already cached; resolution succeeded offline-fast, so the Maven breakage was not reproduced.
- **JVM class-loading time, gzip CPU, disk IO time** as separate figures (JFR settings and mmap storage), see section 5.
- **Per-layer split inside the archive stage** beyond the profile merge branch.
- First-run Gradle numbers (61.7 s) used a Gradle daemon that was not reusable and ran at load 16; a clean cold-machine start was not repeated (would require stopping other users' daemons).

## 10. Load conditions

Load average (1/5/15 min) at timed starts: gm plan 6.9/7.4/8.0; gradle first run ~16/12/10; gradle warm 11.3/12.1/10.2; launcher_a 11.1/12.1/10.3; launcher_b 12.4/12.3/10.4; JFR run 14.4/12.9/10.7; launcher_c 9.7/10.5/10.0; verify/refdata 5.3-5.5/10/9.9. At the start a polyops-related shell/rustc build from the other experiment was present (process count 1 to 2 intermittently, 0 for most timed runs; always checked through `ps`); OrbStack Helper ran at ~85% of one core throughout. The machine showed 0% idle during runs, so absolute times are inflated by contention; relative breakdowns are more reliable than totals. The quietest runs (load ~5-10) gave 13.3-15 s.
