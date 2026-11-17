# 10 - Feasibility spike: giant-polygon cutting and ingest cost

Throwaway experiment on two fragile parts of 09. Tags: **[M]** measured here, **[X]** extrapolated (assumptions stated), **[I]** inference.
Code and data stay in the session scratchpad (`spike/rs` Rust, `spike/py` range reader, `spike-data/`); nothing else touched.

## 1. Setup

- Machine: Apple M4, 10 cores, 24 GiB, macOS (Darwin 27.2), rustc/cargo 1.95.0, release build. Crates: parquet/arrow 60.1.0, rayon, zstd, i_overlay 9.2.0 (used only in the area check).
- The machine was **not quiet** for part of the session (load average 25-43 from other processes). Best runs are quoted as the figure; contended runs are given as a range.
- Q2 input: the local Paris extract, read in place, read-only: `~/Library/Caches/gm/map/extracts/2026-10-21.0/paris/` (10 parquet files, 548.8 MB; 01 says 11 files / 552.5 MB, the other ~3.7 MB was not found). Not under GreenMenu's repo.
- Q1 input: release 2026-10-21.0, anonymous HTTPS range reads (generic client string). Footers of base/water (32 files), base/land (48), division_area (8), bathymetry (1) were read to rank row groups by compressed geometry bytes and bbox span; then **14 row groups** were fetched with column projection (id, geometry, bbox, subtype, class, country).
- **Downloaded in total: 536 MB (535,789,682 body bytes + ~40 KB STAC/listing).** Footers 52 MB, row groups 484 MB. Cap was 2 GB.
- Q1 sample: 20,129 polygons with WKB >= 2,000 B (597 MB WKB, 34.9 M vertices) from 6 row-group sets. These are the heaviest row groups I could find by footer statistics, **not a proven global top list**. land_cover, bathymetry and unfetched division_area row groups were not read.

## 2. Method (cut as 09 defines it)

- WKB -> lon/lat -> Web Mercator u32 (2^32 world, lat clamp 85.0511288) -> z13 cell = 2^19 units.
- **Cut without new vertices**: every segment is assigned to every z13 cell it touches (exact integer supercover per cell row, i128, rounded outward = conservative). Per cell and ring, consecutive segments form a run; a run stores its vertices. No clipper involved.
- **Full cells**: not tested cell by cell. Per z13 row, the crossings of all polygon edges with the row's centre line are sorted and paired (even-odd); cells whose centre is inside a span and that no segment touches are full. Work is O(edge-row crossings), not O(cells). Full cells are kept as row runs (feature, row, first cell, count).
- Maximal quadtree nodes (for sizing an alternative) are counted from a z13 bitmap, only in the Q1 tool.
- Stored bytes counted for a simple layout: 12 B per piece (cell, feature, nruns) + 4 B per run + 8 B per vertex (absolute u32 pair) + 16 B per full run. This is larger than 09's anchor+delta form; a zstd-3 size of coords+run lengths is given beside it.
- Sanity: area(original, shoelace, even-odd holes) vs sum over partial cells of i_overlay(polygon ∩ cell) + full cells * cell area.

## 3. Q1 results: giant polygons [M]

All timings single-threaded, cut only (decode excluded). Peak RSS is of a process holding only that one polygon (includes ~100 MB reader baseline).

| polygon (Overture) | vertices | parts/rings | bbox in cells | cut ms | partial cells | full cells | full runs | qt nodes | stored B (raw) | stored vtx | zstd B | peak RSS |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| water/lake d26044fc (most vertices) | 1,074,219 | 4 / 2,529 | 18x23 | 36-44 | 227 | 21 | 13 | 21 | 8.64 MB | 1,077,476 | 6.39 MB | 163 MB |
| water/ocean 93942c8e | 761,719 | 1 / 5,815 | 23x39 | 19-32 | 659 | 193 | 50 | 118 | 6.18 MB | 767,298 | 4.18 MB | |
| water/ocean 5c0afc62 | 598,720 | 1 / 7,803 | 24x38 | 15-26 | 582 | 281 | 47 | 113 | 4.88 MB | 603,370 | 3.37 MB | |
| division_area/country RU land ac63467c | 224,251 | 4,355 / 4,355 | 8192x2416 | 13-18 | 73,387 | 3,427,416 | 14,175 | 48,807 | 4.64 MB | 397,517 | 1.73 MB | 119 MB |
| division_area/country RU maritime ede685d8 | 180,359 | 33 / 33 | 8192x2449 | 7 | 35,801 | 3,998,655 | 8,850 | 34,020 | 2.75 MB | 254,055 | 1.32 MB | |
| division_area/country AQ land d0d6962c | 26,042 | 2,004 / 2,004 | 8192x2356 | 9 | 42,552 | 13,852,963 | 7,595 | 45,235 | 1.74 MB | 115,364 | 0.26 MB | |
| **division_area/country AQ maritime 43be04ce (largest bbox)** | **281** | 1 / 1 | **8192x2379 (19.5 M cells)** | **0.7** | 21,138 | **19,467,630** | 2,377 | 31,074 | 0.72 MB | 42,557 | 2,720 | 99 MB |
| division_area/country US maritime 50a03a2c | 124,882 | 29 / 33 | 8192x1940 | 5 | 15,713 | 998,923 | 3,657 | 14,866 | 1.57 MB | 156,876 | 0.94 MB | |
| water/physical sea b4868af2 (world-wide band) | 64,302 | 2 / 46 | 8192x670 | 2-4 | 5,873 | 473,167 | 1,532 | 5,281 | 0.73 MB | 76,732 | 0.47 MB | |
| land/land 715e4216 (full-width) | 25,958 | 2 / 2 | 8192x58 | 0.7 | 494 | 2,813 | 107 | 419 | 0.23 MB | 27,413 | 0.18 MB | |

Whole sample (20,129 polygons, 34.9 M input vertices): total cut time **0.9-2.1 s** single-threaded (load-dependent), 642,401 partial pieces, 47.3 M full cells, 36.5 M stored vertices (1.046x the input), 0 unclosed or short rings, 0 rows with an odd crossing count, 0 WKB decode failures. Whole-sample process RSS 664-811 MB, almost all of it the 20 k decoded polygons held at once.

Area sanity (9 polygons, 2.4 k-291 k vertices, 6 to 21,585 full cells): relative error 1e-11 to 1.5e-9 in every case. The two partial-heavy ones (RU-sized polygons) were not checked this way, since n x cells is too slow with a general clipper; for those only the structural checks above hold.

Observations:
- **Overture already splits what 09 feared.** Ocean polygons come as about 1-degree tiles (23-25 cells wide, up to 760 k vertices, thousands of island rings). Antimeridian is handled by multi-part geometry: Russia, US and Antarctica have bbox -180..180 but no segment is longer than 1,365 cells (zero segments over half the world), so no wrap defect was found in the sample. Antarctica's bbox is already clamped to -85.0511.
- **True giants are division_area (country, maritime), full-width land and AQ**, and they are cheap: <= 18 ms each.
- **A per-cell "full" record is not workable.** One polygon (AQ maritime) has 19.5 M full cells; the sample has 47 M. At 4-8 B per cell that is 80-380 MB for a single polygon or one sample. As row runs they are 2,377 records for AQ (38 KB), 14,175 for RU; as maximal quadtree nodes 31 k and 49 k. 09 says "one interior-coverage record" per cell; it should say per run or per quadtree node.
- **Long straight edges cost one piece per cell crossed**: AQ maritime has 281 vertices and produces 21,138 pieces and 42,557 stored vertices (151x); RU land 1.77x; sample overall 1.05x. Harmless in bytes here, but 09's "pieces reassemble exactly" must tolerate vertices stored thousands of times.
- Cutting without new vertices needs no polygon clipper; "clipper robustness" is not a failure mode of the cut. The one place a clipper ran (the check) had no errors.

## 4. Q2 results: Paris ingest [M]

Work measured: parquet read of id, geometry, class/subtype/subclass/type, height, names.primary (projection pushdown) -> WKB decode -> project -> cut (incl. full runs for polygons) -> per-feature scalars (bbox, vertex count, planar area, length, uuid as 16 B, dictionary codes, names) -> raw column files, 19-22 files per type, one process, files written to disk. **Not** measured: Hilbert sort, bucketing, dedupe by id, STAC/network.

| run | wall | features/s | parquet MB/s | RSS |
|---|---|---|---|---|
| 1 thread, quiet (best of 2) | 1.86 s (compute 1.61, write 0.25) | 2.18 M | 295 | 0.98 GB |
| 10 threads, quiet (best of 3) | 0.44 s (compute 0.31, write 0.12) | 9.2 M | 1,250 | 1.2 GB |
| 1 thread, machine loaded (6 runs) | 2.6-6.5 s | 0.6-1.5 M | | 0.5-0.67 GB |
| 10 threads, machine loaded (8 runs) | 0.5-1.3 s | 3-8 M | | 0.9-1.2 GB |

Speed-up 4.2x on 10 cores: parallelism is by row group (DuckDB-written, few per file, so tail effects) and the write phase is per type. 4,050,290 features, 548.8 MB parquet in, 402.6 MB WKB.

| type | features | parquet in MB | out MB raw | out MB zstd-3 | out/in raw | vtx/feature | pieces/feature | full cells |
|---|---|---|---|---|---|---|---|---|
| building | 1,724,028 | 263.6 | 231.1 | 132.3 | 0.88 | 8.4 | 1.008 | 0 |
| segment | 519,095 | 72.6 | 67.1 | 35.9 | 0.92 | 6.1 | 1.036 | 0 |
| place | 515,227 | 75.2 | 47.3 | 19.9 | 0.63 | 1 | 1.0 | 0 |
| connector | 835,060 | 57.1 | 58.5 | 25.7 | 1.02 | 1 | 1.0 | 0 |
| land | 356,046 | 30.2 | 30.4 | 13.9 | 1.01 | 2.1 | 1.005 | 1,474 |
| land_use | 86,105 | 27.5 | 19.5 | 12.6 | 0.71 | 18.9 | 1.053 | 97 |
| division_area | 1,274 | 18.3 | 15.8 | 7.3 | 0.86 | 897 | 131 | 9,427,484 |
| water | 11,283 | 3.4 | 2.3 | 1.6 | 0.67 | 16.3 | 1.058 | 0 |
| division / boundary | 2,172 | 0.7 | 0.4 | 0.2 | 0.55 | | | 0 |
| **total** | 4,050,290 | 548.8 | **472.2** | **~250** | 0.86 | | | |

Raw output is 86% of the parquet input (45% with zstd). Per building: 134 B raw = 68 B coordinates (8 B per vertex, absolute u32) + 66 B per-feature columns (id 16, bbox 16, area, length, height, class, vertex count, piece header 12, run length 4). Coordinates as cell-relative delta varints: 35 B per building (60.7 MB vs 116.9 MB).

## 5. Planet extrapolation [X]

Assumptions: Paris bytes per feature by type, times planet row counts from 03 (4.37 B features). Types missing from the Paris extract use a proxy: address = connector + 40 B of strings; land_cover = land_use; infrastructure = segment; building_part = building; bathymetry = land. Paris is dense (8.4 vertices per building; 03 implies about 7.5 planet-wide), so per-feature numbers are good for buildings and weak for polygon themes (planet polygon sizes unknown).

| layout | planet store |
|---|---|
| as built here (absolute u32 coords, 66 B per-feature columns) | 572 GB |
| delta-varint coords, 46 B per feature (id 16, bbox 16, 14 for area/class/height/header), names kept | **385 GB** (buildings 216 GB, addresses 46, segments 31, connectors 24) |
| raw layout, zstd-3 over the files | 321 GB |

- **The 150-350 GB estimate is optimistic.** Buildings alone: 2.53 B features x (35 B coordinates + 40-46 B per feature) is 190-216 GB. To fit 350 GB total, per-feature overhead must be about 30 B and coordinates compressed; 150 GB is not reachable with a 16 B id and a 16 B bbox per feature. Reasonable planning range: **320-400 GB**; levers are dropping bbox (derivable), id (kept in a cold file), and LZ4/zstd.
- Ingest time (compute + write only): features scale 1,078x from Paris, input bytes 1,130x (621 GB). From the quiet runs: ~33 min on 1 thread, ~8 min on 10 cores. Likely too low: planet files are Spark-written with more nesting, polygon themes have heavier WKB, and the design's bucket/sort/dedupe pass (one more write and read of the store) is not included. Network is the real bound: 621 GB at 100 MB/s is 1.7 h; at 1 GB/s, 10 min.
- Memory: this prototype held all output in RAM (1.2 GB for Paris, ~1.2 x store size would be needed for the planet); 09's K buckets are required for the planet, not optional.

## 6. What went wrong or surprised

- The GreenMenu extract is not in the repo; it lives in `~/Library/Caches/gm/map/extracts/2026-10-21.0/paris/` (found by search), 10 files, no 11th.
- Largest-polygon search by footer stats works but is heuristic: bbox statistics identify the row groups with world-wide spans, compressed geometry bytes identify the vertex-heavy ones. Row groups are 5-66 MB each for polygon themes, so each probe costs tens of MB; this dominated the download (484 MB).
- Whole-world features: Overture clamps Antarctica at -85.0511 itself; no pole handling was needed.
- The first check (area) refused to run on the bigger polygons only because of my size filter; the later run covered 9.
- Timings are affected by other processes on the machine (up to 3.5x on the same binary). Treat the quiet figures as best case.
- Not done (out of scope or time): sort/Hilbert order, bucket pass, dedupe across files, per-type attribute fidelity beyond class/subtype/height/primary name, segment `between` ranges, margin reads.

## 7. Verdicts

- **Q1, giant polygons: feasible with caveats.** Cutting without new vertices plus run-length "full" records handles the largest polygons obtained (1.07 M vertices, 19.5 M full cells) in 1-44 ms and a few MB each, with no robustness failure and area errors under 2e-9. Caveats: (1) "full" must be stored as row runs or quadtree nodes, not per z13 cell; (2) long edges multiply stored vertices (up to 150x for a 281-vertex polygon), so the stored form must not assume vertex-count preservation; (3) the sample is the heaviest row groups I could find, not the proven top of the planet; (4) overlapping or self-intersecting polygons were not stressed, and the even-odd rule would silently misclassify cells there.
- **Q2, ingest cost: feasible.** 2.2 M features/s on one core and about 9 M/s on ten for decode + project + cut + raw write; the compute is not the bottleneck, network and the sort/bucket pass are. **Store size: not as estimated.** 150-350 GB is likely 320-400 GB unless per-feature columns are trimmed to ~30 B and coordinates are delta-coded.
