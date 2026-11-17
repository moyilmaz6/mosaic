# 17 - Planetiler baseline, Turkey vs Paris (Overture 2026-10-21.0)

Evidence only. Same method as `15-planetiler-baseline.md` (launcher path via `mapctl bake`, JFR through `JAVA_TOOL_OPTIONS`). Runs on 2026-11-16, 21:35-21:43 local. Scratch (logs, JFR, scripts, 2 archives): `/private/tmp/claude-501/-Users-moguzy--claude-spares-spare-CtHFks/6d80b802-33a0-4019-a425-ec38a6b36fe8/scratchpad/planetiler-baseline/turkey/`.
Only `mapctl bake --coverage turkey --extract <cache dir directly> --launcher <scratch installDist copy>` was run: no stage, no download, nothing written under GreenMenu or the gm cache. Input 6.3 GB, 10 parquet files, bbox 25.5,35.5,45,42.5, z0-15, heap `-Xmx16g` (project's configured value; not raised), threads 10. Two runs only (plain, JFR); no repeats, so run-to-run spread is not known.

## 1. Measured: wall time and conditions

| Run | Wall | CPU (user+sys) | Avg cores | Peak RSS | Load avg at start (1/5/15) |
|---|---|---|---|---|---|
| Plain | **238.4 s (3m58s)** | 1437.8 s | 6.0 | 8.38 GB | 3.11 / 3.26 / 5.85 |
| JFR (profile settings) | **199.7 s (3m20s)** | 1419.5 s | 7.1 | 8.08 GB | 14.09 / 10.84 / 8.67 (the plain run had ended 20 s earlier; the 1-min figure is its tail) |
| Paris (doc 15, JFR run) | 13.7 s | 85.9 s | 6.3 | 3.12 GB | 14.4 |

The plain run took under 12 minutes, so the recorder ran as a separate second run. The JFR run was 38 s faster than the plain one, so JFR overhead is not visible; the difference is most likely memory contention in the plain run (section 5), not proven. Both runs wrote an identical archive (same size and tally). Exit code 0, no OOM.

## 2. Measured: Planetiler's phases (log), Paris vs Turkey

| Phase | Paris wall / CPU | Turkey plain wall / CPU | Turkey JFR wall / CPU | Wall growth | CPU growth |
|---|---|---|---|---|---|
| Read + process, all sources | ~8 s / 41 s | 87 s / 6m33 | 69 s / 6m33 | 8.6x-10.9x | ~9.6x |
| sort (external merge) | 0.5 s / 3 s | 22 s / 37 s (read 16 s, sort 10 s, write 12 s) | 7 s / 25 s (read 6, write 2, sort 2) | 14x-44x | 8x-12x |
| archive (slice-merge, encode, gzip, write) | 4 s / 36 s | 128 s / 14m50 | 122 s / 14m52 | 30x-32x | 24.8x |
| Total | 13 s / 1m27 | 3m57 / 23m56 | 3m18 / 23m38 | 15x-18x | 16.3x-16.5x |

Per source stage, JFR run (CPU s from Planetiler's log; Paris from doc 15 section 4):

| Stage | Parquet rows (Turkey) | Row growth | Turkey wall / CPU | Paris wall / CPU | CPU growth |
|---|---|---|---|---|---|
| overture_base_water | 260,537 | 23x | 6 s / 43 s | 0.7 / 4 | 10.8x |
| overture_base_land | 505,397 | 1.4x | 23 s / 174 s | 0.8 / 6 | **29x** |
| overture_base_land_use | 645,162 | 7.5x | 1 s / 9 s | 0.9 / 8 | 1.1x |
| overture_divisions | 125,906 | ~36x | 0.9 s / 6 s | 0.1 / 0.6 | 10x |
| overture_transportation | 13,177,769 | 9.7x | 8 s / 61 s | 1 / 6 | 10x |
| overture_buildings | 28,592,639 | 16.6x | 26 s / 185 s | 2 / 16 | 11.6x |
| overture_places | 2,010,038 | 3.9x | 3 s / 21 s | 1 / 6 | 3.5x |
| sort | | | 7 s / 25 s | 0.5 / 3 | 8x |
| archive | | | 122 s / 892 s | 4 / 36 | **24.8x** |

The archive stage is 63% of CPU and 61% of wall time (Paris: 41% of CPU, 31% of wall). Archive z6-z15 each run 2-35 s wall at 7.4-8.3 cores; z15 alone is 35 s wall / 3m08 CPU. `overture_base_land` is the outlier: 1.4x the rows but 29x the CPU (144 of its 174 s are snap/validity repair).

## 3. Measured: CPU by category (JFR, 55,419 execution samples, stack depth 64, same regex classifier as Paris)

Method as in doc 15: each sample goes to its innermost recognised frame, split per thread group, group share applied to that stage's log CPU. Seconds are estimates from sample shares (total 1416 s of 1419 s measured). Native samples (gzip) are outside this table.

| Category | Paris s (%) | Turkey s (%) | Growth | Exponent vs 16.6x |
|---|---|---|---|---|
| Polygon merging (`FeatureMerge`) | 24.8 (29.3) | **638.7 (45.1)** | **25.8x** | 1.16 |
| Snap + validity repair (`GeoUtils.snapAndFix*`) | 11.0 (13.0) | **273.2 (19.3)** | **24.8x** | 1.14 |
| Feature store + sort | 8.0 (9.4) | 119.8 (8.5) | 15.0x | 0.96 |
| Tile slicing / clipping | 9.5 (11.2) | 97.9 (6.9) | 10.3x | 0.83 |
| MVT encoding | 4.3 (5.0) | 69.5 (4.9) | 16.2x | 0.99 |
| Parquet read + decode | 12.3 (14.5) | 66.6 (4.7) | 5.4x | 0.60 |
| Line merging | 3.0 (3.6) | 50.3 (3.6) | 16.8x | 1.00 |
| Simplification | 2.7 (3.2) | 36.4 (2.6) | 13.5x | 0.93 |
| Parquet record -> Struct | 2.5 (2.9) | 15.3 (1.1) | 6.1x | 0.64 |
| Profile logic | 3.5 (4.1) | 13.7 (1.0) | 3.9x | 0.49 |
| WKB parse | 1.4 (1.6) | 11.9 (0.8) | 8.5x | 0.76 |
| Other / unattributed JDK | 1.7 (2.0) | 20.1 (1.4) | 11.8x | 0.88 |
| gzip, Java-side | 0.1 | 2.3 | | |
| PMTiles writing | ~0 | 0.7 | | |
| **Total** | **84.7** | **1416.4** | **16.7x** | |

- gzip (native Deflater): 1,693 of 1,822 native samples in the archive threads are gzip, 106 are PMTiles write. If native and Java samples carry equal weight this is ~40 s (~3%); the weighting is unknown (same caveat as Paris), so treat as 2-45 s.
- Polygon merge is 71.6% of archive-thread samples; `OvertureProfile.postProcessLayerFeatures` line 894 (polygon layers) 23,907 samples, line 892 (line layers) 1,884. Layer name is not in the stack, so the merge cost cannot be split per layer.
- GC (JFR): 1,399 collections (1,077 young, 322 old), total pause **6.95 s = 3.5% of wall** (Paris 0.38 s, 2.8%); longest pause 0.22 s; Planetiler's log shows gc 9 s (plain) / 7 s (JFR) summed over threads. Heap used peaked **8.3 GB of 16 GB** (Paris ~1.6 of 8.5 GB).
- Idle/waiting: JFR run 10 cores x 199.7 s = 1,997 core-s, 1,419 used, 578 idle (29%; Paris 34%). Plain run: 2,384 core-s available, 1,438 used, 40% idle. The sort stage (1.7-3.7 cores) and single-threaded source write stages leave cores idle (buildings write thread: wait 19 s of 27).
- Disk IO is not separable (mmap feature store; macOS rusage block counters are 0). Sort stage log: read 16 s / write 12 s / sort 10 s in the plain run, 6/2/2 s in the JFR run, i.e. IO time in sort varied 4-6x between runs.
- Per source stage, largest categories (seconds): buildings 185 = slicing 54, snap/fix 53, parquet 32, store 13, WKB 9; land 174 = snap/fix 144, slicing 12, simplify 9; transportation 61 = slicing 19, parquet 18, store 8, profile 4; water 43 = snap/fix 22, slicing 9; places 21 = parquet 10, profile 5; archive 892 = polygon merge 639, store/sort 64, MVT 54, snap/fix 51, line merge 50.

## 4. Measured: features, tiles, output

| Item | Paris | Turkey | Growth |
|---|---|---|---|
| Parquet rows read | 4.05 M | 45.3 M | 11.2x |
| Emitted by profile | 2.21 M | 34.87 M (buildings 28.59 M, roads 5.35 M) | 15.8x |
| Features through archive stage (log) | 3.36 M | 56 M | 16.7x |
| Layer features in final tiles | 2.30 M | 39.5 M | 17.2x |
| Addressed tiles | 3,731 | 1,716,544 (1,274,522 entries, 1,235,858 contents) | **460x** |
| z15 tiles | 2,737 | 1,263,810 | 462x |
| Archive size | 82.2 MB | 1,588,197,956 B (1.48 GiB) | 19x |
| Avg gz bytes per tile entry | ~22 kB | ~1.2 kB | |
| Data errors `render_snap_fix_input` | 10,880 | 442,503 | 41x |

Tile-features in final tiles by layer (Turkey vs Paris): buildings 33.0 M vs 1.97 M (17x); roads 2.24 M vs 171 k (13x); landcover 619 k vs 6.4 k (97x); water 636 k vs 5.3 k (121x); waterways 525 k vs 4.5 k (118x); landuse 318 k vs 20 k (16x); civic 1.16 M vs 122 k (9.5x); place_labels 785 k vs 12 k (64x). The four polygon-merged layers (water, landuse, landcover, earth) carry 1.57 M tile-features vs 31.8 k (49x), against a 25.8x merge-CPU growth.

## 5. Measured: memory, swap, disk

| Item | Value |
|---|---|
| Machine | M4, 10 cores, 24 GB |
| Before plain run | swap 6.83 GB used of 8.0 GB, pressure level 1 (normal), system free 66% |
| During plain run | pressure level 2 (warn) seen, never 4 (critical); lowest free 35%; swap grew to 11.90 GB (+5.07 GB, swapfile expanded to 12 GB), below the 6 GB stop limit |
| Before JFR run | swap 11.53 GB, free 78%, level 1 |
| During JFR run | level 2 seen; lowest free 43%; swap fell to 10.6 GB (no growth) |
| Peak RSS (`time -l`) | 8.38 GB plain, 8.08 GB JFR (watcher samples at 5 s: 7.4 GB) |
| Heap | `-Xmx16g`; JFR heapUsed max 8.3 GB; G1, 9 parallel GC threads |
| Temp disk | `feature.db` 3.2 GB (log "features 3.2GB"); output 1.5 GB; free disk before 141 GB; tmp dir empty after the run (as Paris) |
| Aborts | none; the watcher (swap growth > 6 GB, level 4, 30 min) never fired |

The swap growth cannot be attributed to the bake alone (other apps were open; swap was already 85% full before the run). The pressure rise is consistent with the JVM taking 8 GB on a machine with 7-12 GB swapped out; the slower plain run and its 3x slower sort IO fit that, but this is an inference.

## 6. Side by side: what scales how

Linear = 16.6x (buildings rows; overall rows 11.2x; z15 tiles 462x).

| Piece | Paris | Turkey | Growth | Verdict |
|---|---|---|---|---|
| Total CPU | 85 s | 1,416 s | 16.7x | linear overall (composition shifts) |
| Wall | 13.7 s | 200-238 s | 15x-17x | linear |
| Polygon merge | 24.8 s | 638.7 s | 25.8x | worse |
| Snap/validity repair | 11.0 s | 273.2 s | 24.8x | worse |
| Archive stage CPU | 36 s | 892 s | 24.8x | worse |
| Feature store + sort | 8.0 s | 119.8 s | 15.0x | about linear |
| MVT encode, line merge | 4.3 / 3.0 s | 69.5 / 50.3 s | 16.2x / 16.8x | linear |
| Simplification | 2.7 s | 36.4 s | 13.5x | slightly better |
| Tile slicing | 9.5 s | 97.9 s | 10.3x | better |
| Parquet decode | 12.3 s | 66.6 s | 5.4x | much better (rows grew 11x) |
| Profile logic / Struct | 3.5 / 2.5 s | 13.7 / 15.3 s | 3.9x / 6.1x | much better |
| Heap used | 1.6 GB | 8.3 GB | 5.2x | better |
| Peak RSS | 3.1 GB | 8.4 GB | 2.7x | better (JVM baseline plus mmap) |
| Temp feature store | 0.2 GB | 3.2 GB | 16x | linear |
| Output | 82 MB | 1.59 GB | 19x | about linear |
| Tile count | 3.7 k | 1.72 M | 460x | follows area, not rows |

Reading: totals scale with building rows, but the mix moves from decode/slicing toward merge and snap/fix, which follow the number of tiles that a rural, polygon-heavy feature touches (water, land, landcover are 7-23x rows but 49-121x tile-features). The earlier pre-run estimate in doc 15 section 8 (1,000-1,300 CPU-s, 4-10 min wall) came out low on CPU (1,416) and high on wall (3.3-4 min).

## 7. EXTRAPOLATION (not a measurement)

Two points only (Paris, Turkey) per category. "High" applies each category's own Paris-to-Turkey exponent (column above) to the further growth k; "Low" scales every category linearly from Turkey. Wall assumes the same 7 cores average and no memory limits.

| Input size | CPU, linear (Low) | CPU, exponents (High) | Wall at 7 cores | Largest shares (High) |
|---|---|---|---|---|
| Turkey (measured) | 1,416 s | | 3.3-4 min | merge 45%, snap/fix 19%, store/sort 8.5% |
| 10x Turkey (~165x Paris, ~285 M buildings) | 14.2 k s | 16.9 k s | 34-40 min | merge 54%, snap/fix 22%, store/sort 6.5%, MVT 4% |
| 90x Turkey (~1,500x Paris, about planet buildings) | 127 k s | 193 k s | 5.1-7.7 h | merge 60%, snap/fix 24%, store/sort 5%, MVT 3% |

Unscaled by this model: temp feature store ~32 GB (10x) / ~290 GB (90x); archive ~15 GB / ~140 GB.

Weaknesses:
- Two data points cannot separate "size" from "kind of terrain": Paris is dense urban, Turkey adds sea, coast and rural land. A 10x larger area of Turkey-like mix may scale linearly (Low), not with the Paris-to-Turkey exponents (High). The truth for a Turkey-like continent is probably nearer Low; High is a ceiling for compositions that stay rural-heavy.
- Merge and snap/fix growth follows tile-features and polygon size, not rows; their drivers (tile count 460x, rural polygons) were not isolated. `overture_base_land` alone grew 29x on 1.4x rows.
- Heap and memory are not extrapolated. Heap used 8.3 GB of the 16 GB limit already; a 2x larger input could reach the limit, and a 24 GB machine already swapping 7-12 GB has no room for it. Planet-scale would need a different memory plan; this data does not say what.
- Wall time assumes the same core utilisation; the archive stage runs at 7.3-8.2 cores but the sort stage and single-thread writer stages did not scale with it, and sort wall varied 3x between the two runs.
- Category seconds are sample shares (JFR does not sample every thread each period), and gzip is under-sampled.

## 8. Not measured
- Per-layer split inside the archive stage; cache-hit stage cost; `gm map bake turkey` as a single command; class-loading time; repeat runs (variance).
