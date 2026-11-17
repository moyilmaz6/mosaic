# 21 - Merge census: what polygon merging consists of on Turkey

Tags: **[M]** measured here, **[S]** sourced from research files, **[R]** reasoned. Scratch: `scratchpad/merge-census/` (Rust, about 1,500 lines: `ingest.rs`, `geom.rs`, `census.rs`, `methods.rs`; raw outputs `out/tk_main_*.tsv`, `tk_ras_*.tsv`, `tk_fine_census.tsv`, `paris_a_census.tsv`). This carries out the H1 of 18 and 19 in one run.

## 0. Bottom line

1. **Census [M], Turkey, z6-15, whole population (no tile sampling).** Of 3.82 M pieces in water, landcover, landuse and earth (1.61 M tile-layers), **59-69% are isolated** (no same-key piece within 0.5 px; Planetiler already skips these), and 73% of water pieces at z13-15 are fills. Of the rest, by pieces: **twin-touching 1-15%, other contact 1-6%, gap 0.5-23%, overlap 0.3-49%**. Landcover z7-12 is mostly overlap (20-49% of pieces, 45-66% of vertices). Landuse is mostly isolated, with a gap share of 20% at z10-12.
2. **Clusters** (what Planetiler's merge actually unions): 292 k clusters of 2+ pieces holding 994 k pieces and 66 M vertices (94% of the vertices are landcover). By count: gap-only 25%, twin-only 31%, other contact 12%, overlap 30%, fill group 2%. By vertices: overlap 64%, twin 20%, gap-only 11%, contact 5%.
3. **Gaps closing by snapping alone [M]:** at the 4096 grid, gap pairs narrower than 1 unit are **3-27%** (27% only in sparse water at z6-9; 3-4% at z13-15), narrower than a quarter pixel **13-66%**. Re-running the census on a 4x finer grid moves the class shares by at most 3 points, so snapping is not a substitute for a merge on most of the gap workload.
4. **Simple exact rules remove** (from the 994 k pieces now sent to buffer-union-unbuffer, BUU): fill absorption 0-15% of pieces (water z13-15 only; 3% of its vertices); twin cancellation a further 0-40% (landcover z13-15 40%, water z10-12 19%, landuse z13-15 19%); dropping gap-only clusters (gaps left open) another 9-54%. **What is left for a real union: 39-88% of pieces and 40-93% of vertices** (landcover z7-9 88%, z10-12 68%, z13-15 51%; landuse 39-45%; water 43-77%; earth 100%). The remainder is almost all overlap, not touching.
5. **Cost, 1 thread, CPU-s, min of 3 [M, sampled clusters]:** twin cancellation 2.4; plain union (i_overlay) of contact+overlap clusters 12.5, of all clusters 15.9; **BUU (profile parameters, i_overlay mitre) 222**; raster closing, my unoptimised form, 290; the cluster check itself 20 (10 threads). Planetiler spent **639** on its polygon merge. Policy "rules + plain union, gaps left open" is about **35 CPU-s**; "rules + BUU on the rest" about **210**. Landcover is 95% of BUU cost (212 of 222 s).
6. **Visible difference BUU vs plain union [M]:** BUU adds 6.5% area to merged landcover at z7-9 (27 px² per cluster), 0.3% at z10-12 (12 px²), 0.01% at z13-15 (3 px²); landuse 0.4-0.9%; water about 0. It fills 85% of landcover holes at z7-9, 24% at z10-12, 10% at z13-15. It does not bridge short facing edges: see section 6.
7. **Hard part:** landcover overlap (z7-12 holds 34 M of the 66 M cluster vertices), the choice between plain union and closing, and the cost of closing: landcover z11-13 alone is 117 of BUU's 222 s.

## 1. Method and conditions

- **Data [M]:** Turkey extract, base/water, base/land, base/land_use polygons: 403,220 routed features, 31.8 M vertices. Keys follow `OvertureProfile.java`: water `class` (8 values) + `name` when the zoom is at or above the area-based name zoom; landcover `class` = subtype (5); landuse mapped class (6) + name; **earth** = Overture `base/land` subtype `land` (land, island, islet, archipelago; 5,770 features), class `land`, 8 px buffer, z2-7 (the profile still uses Natural Earth; 06 Q1).
- **Pipeline per zoom [M]:** world u32 to the zoom's 1/16 px grid, per-ring minimum area (1 px, z15 1/16 px), integer DP (0.1 px, z15 0.0625 px), Sutherland-Hodgman clip per tile with the profile buffer (4 px, earth 8), i_overlay even-odd repair of cut pieces, whole population processed block by block (z12 blocks, hierarchical clip, fills detected per node). 1 unit = 1/16 px = 1/4096 tile = 0.23 m at z15, 7.5 m at z10 (lat 38).
- **Classes per piece** (a piece is one source feature in one tile, as in Planetiler): strongest relation to any same-key piece. *Overlap*: boundaries cross, or a vertex lies strictly inside, or same-direction identical segments. *Twin-touching*: an identical segment with opposite direction exists and no overlap. *Contact*: distance 0 without twin (point or T contact). *Gap*: 0 < distance <= 8 units (the merge distance). *Isolated*: none, or a group of one. *Fill group*: the key has a fill piece in the tile.
- **Validated [M]** on 20 k Paris clusters (q=1): gap-only clusters stay separate under union in 98%; twin-only clusters give the same area under cancellation and union in 99.7%; 97% of overlap clusters lose components under union. Only about 32% of non-twin contact clusters change under union (the rest touch at a point).
- **Timing [M]:** per-thread CPU time (`CLOCK_THREAD_CPUTIME_ID`) of each method over stored clusters, sampled by size (clusters under 32 vertices 15%, under 600 20%, larger 30%; 55,765 of 291,880 = 19%, inverse-probability weights), 3 repetitions at 1 thread and 3 at 10 threads, all on the same clusters. Raster closing on a 25% subsample of those. Sampling error was not measured separately. **Load: not quiet.** At the main run start the load average was 7.5 with an OrbStack helper at 200-260% CPU and other jobs; the raster rerun started at load 18, the fine-grid run at load 6. Repetition spread is under 8% (BUU 222/226/238), all-core CPU is 21% above 1 thread (contention).
- **CPU spent:** about 25 CPU-min in all, estimated from the runs, not metered (census 60 s, three single-thread timing passes 225 s, three all-core passes about 300 s, comparison pass about 300 s, raster rerun about 250 s, fine-grid census 62 s, probes, Paris, validation).

## 2. Workload and cost per layer and zoom [M]

Cost columns are 1-thread CPU-s, min of 3, scaled to the whole of Turkey; BUU = buffer-union-unbuffer +/- 0.5 px, mitre; the union "contact+overlap" is what is left after the rules. Cells are minima, so they sum slightly below the method totals in section 5.

| layer | z | tiles | pieces | pcs/tile mean/p99 | clusters (pieces) | twin | union: contact+overlap | union: all | BUU: all | raster: all |
|---|---|---|---|---|---|---|---|---|---|---|
| water | 6 | 15 | 464 | 30.9/90 | 43 (195) | 0.00 | 0.00 | 0.01 | 0.17 | 0.00 |
| water | 7 | 35 | 961 | 27.5/60 | 81 (316) | 0.00 | 0.01 | 0.01 | 0.14 | 0.01 |
| water | 8 | 121 | 2.4k | 20.2/73 | 228 (887) | 0.00 | 0.03 | 0.03 | 0.44 | 0.06 |
| water | 9 | 420 | 5.6k | 13.3/74 | 415 (1.7k) | 0.00 | 0.02 | 0.03 | 0.43 | 0.28 |
| water | 10 | 1.6k | 11k | 6.8/43 | 842 (2.8k) | 0.00 | 0.02 | 0.03 | 0.59 | 0.57 |
| water | 11 | 5.3k | 20k | 3.8/34 | 1.7k (5.0k) | 0.01 | 0.02 | 0.04 | 0.71 | 1.99 |
| water | 12 | 16k | 39k | 2.4/19 | 2.9k (7.5k) | 0.02 | 0.02 | 0.04 | 0.79 | 2.32 |
| water | 13 | 50k | 77k | 1.5/10 | 4.4k (10k) | 0.02 | 0.02 | 0.04 | 0.73 | 6.08 |
| water | 14 | 162k | 191k | 1.2/5 | 6.6k (14k) | 0.02 | 0.02 | 0.04 | 0.63 | 13.10 |
| water | 15 | 574k | 607k | 1.1/2 | 11k (23k) | 0.02 | 0.02 | 0.04 | 0.39 | 26.92 |
| landcover | 7 | 32 | 21k | 643.3/2135 | 1.4k (18k) | 0.00 | 0.38 | 0.39 | 3.14 | 0.05 |
| landcover | 8 | 98 | 35k | 357.3/1646 | 2.9k (29k) | 0.00 | 0.84 | 0.87 | 7.02 | 0.23 |
| landcover | 9 | 341 | 59k | 171.9/1079 | 5.8k (44k) | 0.01 | 0.97 | 1.03 | 9.54 | 0.46 |
| landcover | 10 | 1.2k | 99k | 83.4/755 | 11k (65k) | 0.04 | 1.82 | 1.96 | 21.02 | 1.55 |
| landcover | 11 | 4.0k | 155k | 38.3/442 | 17k (90k) | 0.12 | 2.29 | 2.62 | 33.37 | 4.23 |
| landcover | 12 | 13k | 214k | 16.9/205 | 24k (105k) | 0.28 | 2.13 | 2.69 | 42.34 | 10.29 |
| landcover | 13 | 38k | 282k | 7.4/86 | 31k (109k) | 0.51 | 1.58 | 2.30 | 41.23 | 28.09 |
| landcover | 14 | 117k | 407k | 3.5/34 | 44k (126k) | 0.64 | 0.91 | 1.56 | 28.72 | 59.88 |
| landcover | 15 | 373k | 741k | 2.0/14 | 75k (182k) | 0.65 | 0.55 | 1.08 | 18.19 | 131.23 |
| landuse | 10 | 1.1k | 16k | 13.8/153 | 1.3k (4.2k) | 0.00 | 0.02 | 0.03 | 0.36 | 0.06 |
| landuse | 11 | 3.9k | 50k | 12.7/155 | 4.9k (15k) | 0.00 | 0.03 | 0.04 | 0.55 | 0.05 |
| landuse | 12 | 11k | 100k | 9.0/158 | 10.0k (32k) | 0.01 | 0.04 | 0.07 | 0.93 | 0.13 |
| landuse | 13 | 25k | 160k | 6.3/122 | 14k (42k) | 0.01 | 0.03 | 0.07 | 0.98 | 0.28 |
| landuse | 14 | 57k | 213k | 3.8/63 | 12k (37k) | 0.02 | 0.04 | 0.07 | 1.00 | 0.45 |
| landuse | 15 | 153k | 320k | 2.1/25 | 9.8k (29k) | 0.02 | 0.03 | 0.05 | 0.75 | 0.73 |
| earth | 4 | 4 | 255 | 63.8/177 | 16 (253) | 0.00 | 0.00 | 0.00 | 0.02 | 0.01 |
| earth | 5 | 6 | 313 | 52.2/140 | 22 (312) | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 |
| earth | 6 | 15 | 458 | 30.5/134 | 48 (453) | 0.00 | 0.00 | 0.00 | 0.07 | 0.01 |
| earth | 7 | 36 | 641 | 17.8/143 | 88 (631) | 0.00 | 0.01 | 0.01 | 0.19 | 0.09 |
| **total** | | 1.61M | 3.82M | | 292k (994k) | **2.4** | **12.5** | **15.9** | **222.1** | **290.2** |

Merge groups (same key, 2+ pieces): 387 k, holding 2.40 M of the 3.82 M pieces. Planetiler's own count of tile-features after merging was 1.57 M over all zooms (17).

## 3. Census: what the relationships are [M]

Cells are shares of **pieces / vertices / area** in %, over all tile-layers of the band (piece = source feature in a tile). Isolated includes groups of one. Earth at S=1 shows 21% twins; they are created by snapping seams (section 4).

| layer | zooms | isolated | twin-touch | other contact | gap | overlap | fill group |
|---|---|---|---|---|---|---|---|
| water | z6-9 | 67/60/16 | 8/4/0 | 6/4/34 | 8/7/0 | 12/26/47 | 0/0/3 |
| water | z10-12 | 68/82/17 | 5/7/0 | 5/2/14 | 9/2/0 | 3/6/2 | 10/1/66 |
| water | z13-15 | 22/75/5 | 1/3/0 | 3/1/2 | 1/0/0 | 0/1/0 | 73/20/93 |
| landcover | z7-9 | 21/11/9 | 6/6/7 | 5/3/2 | 19/13/10 | 49/66/71 | 0/0/0 |
| landcover | z10-12 | 44/23/27 | 10/14/20 | 3/2/1 | 23/16/9 | 20/45/42 | 0/0/0 |
| landcover | z13-15 | 67/59/54 | 15/19/16 | 2/1/1 | 3/5/1 | 9/16/9 | 4/0/19 |
| landuse | z10-12 | 69/69/61 | 3/3/0 | 2/2/0 | 20/16/0 | 6/10/1 | 1/0/37 |
| landuse | z13-15 | 69/77/19 | 4/5/0 | 1/1/0 | 6/6/0 | 4/5/0 | 16/7/80 |
| earth | z4-7 | 1/7/1 | 21/5/6 | 1/0/0 | 0/0/0 | 76/88/92 | 0/0/0 |

- [R, not tested] Overlap is large in landcover probably because several Overture classes (`wood` 63 k and `forest` 46 k features) fall under the one key `forest`; the data is overlapping layers, not a mosaic of touching polygons (agrees with 19).
- Paris quick check [M, full population]: isolated 54-87% (water), 29-77% (landcover), 47-64% (landuse); gap 4.7/10.8/16.7% at z13-15 for water/landcover/landuse (denser town, more gaps than Turkey's 0.5/3.4/6.4%); overlap 1.4-10% at z13-15.
- Fill-only tile-layers (the whole tile is one key's fill, nothing else in the layer):

| layer | zooms | tile-layers | pure-fill | pure-fill share | fills | pieces absorbed by a fill |
|---|---|---|---|---|---|---|
| water | z6-9 | 591 | 5 | 0.8% | 5 | 0 |
| water | z10-12 | 23k | 7.1k | 30.4% | 7.1k | 26 |
| water | z13-15 | 785k | 630k | 80.2% | 634k | 3.4k |
| landcover | z7-9 | 471 | 0 | 0.0% | 0 | 0 |
| landcover | z10-12 | 18k | 19 | 0.1% | 23 | 17 |
| landcover | z13-15 | 528k | 57k | 10.8% | 58k | 1.4k |
| landuse | z10-12 | 16k | 686 | 4.2% | 800 | 30 |
| landuse | z13-15 | 235k | 102k | 43.2% | 108k | 0 |

## 4. Gap widths and grid snapping [M]

All same-key pairs with 0 < distance <= 16 units (1 px) in the layer-tile, widths measured on the snapped grid. A pair is counted once per tile. The last column re-runs the census on a 4x finer grid (1/64 px, no snapping to the 4096 grid) and gives the share of pairs below 1 unit there, which is what snapping could close.

| layer | zooms | gap pairs <=1 px | <1 unit (snap) | <=0.25 px | <=0.5 px | metres <=1 / <=3 / >3 | fine-grid pairs <1 unit |
|---|---|---|---|---|---|---|---|
| water | z6-9 | 1.2k | 27% | 66% | 80% | 0/1/99% | 26% |
| water | z10-12 | 7.5k | 4% | 32% | 66% | 1/3/97% | 3% |
| water | z13-15 | 8.3k | 3% | 13% | 40% | 6/26/74% | 3% |
| landcover | z7-9 | 77k | 16% | 42% | 63% | 0/1/99% | 19% |
| landcover | z10-12 | 197k | 7% | 34% | 62% | 1/5/95% | 7% |
| landcover | z13-15 | 104k | 4% | 13% | 40% | 6/22/78% | 5% |
| landuse | z10-12 | 50k | 4% | 30% | 62% | 1/5/95% | 4% |
| landuse | z13-15 | 97k | 3% | 15% | 43% | 5/32/68% | 3% |
| earth | z4-7 | 229 | 4% | 34% | 59% | 0/0/100% | 5% |

- Widths in metres: at z13-15 only 5-6% of gap pairs are under 1 m and 22-32% under 3 m; at z10-12 and below, 95%+ are over 3 m. A gap that is sub-pixel at z10 is metres wide on the ground.
- Closing by snapping: share of gap pairs under 1 unit 3-27%; under a quarter pixel (4 units) 13-66%; under half a pixel (the merge distance) 40-80%. The 4x finer census gives nearly the same numbers (3-26% below 1 unit), so most gaps are real separations of one or more units. Twin shares are partly an effect of snapping: earth at z4-7 has 21% twin pieces at the 4096 grid and 2% on the finer grid; landcover moves 6.3 to 5.6%, 10.4 to 10.0%, 15.2 to 14.9%.

## 5. What the simple rules remove, and the cost of each method

Pieces (vertices) entering the merge today, i.e. in clusters of 2+: A. After each rule in turn: B. fill absorbs (a fill in the group drops the other pieces); C. twin cancellation resolves twin-only clusters (cluster pieces touch only along twin segments, with or without gaps left open); D. gap-only clusters dropped, which is only right if gaps may stay open (plain-union policy).

| layer | zooms | clusters | A. BUU input today: pieces (verts) | B. after fill absorbs | C. after twin cancel | D. after gap-only dropped (gaps left open) | D as share of A: pieces / verts |
|---|---|---|---|---|---|---|---|
| water | z6-9 | 767 | 3.1k (330k) | 3.1k (330k) | 2.9k (322k) | 2.4k (275k) | 77% / 83% |
| water | z10-12 | 5.5k | 15k (695k) | 15k (695k) | 12k (476k) | 6.5k (387k) | 43% / 56% |
| water | z13-15 | 22k | 47k (774k) | 40k (747k) | 34k (368k) | 29k (309k) | 62% / 40% |
| landcover | z7-9 | 10k | 90k (6941k) | 90k (6941k) | 89k (6864k) | 79k (6431k) | 88% / 93% |
| landcover | z10-12 | 52k | 260k (27346k) | 260k (27346k) | 240k (25139k) | 176k (21833k) | 68% / 80% |
| landcover | z13-15 | 150k | 418k (28106k) | 415k (28080k) | 250k (17786k) | 212k (15064k) | 51% / 54% |
| landuse | z10-12 | 16k | 51k (626k) | 51k (624k) | 47k (584k) | 20k (321k) | 39% / 51% |
| landuse | z13-15 | 35k | 108k (1113k) | 108k (1113k) | 88k (889k) | 48k (559k) | 45% / 50% |
| earth | z4-7 | 174 | 1.6k (87k) | 1.6k (87k) | 1.6k (87k) | 1.6k (87k) | 100% / 100% |

- Rules A to D leave a union to do on overlap and contact clusters: landcover z10-12 alone is 21.8 M vertices, z7-9 6.4 M, z13-15 15 M; everything else together is about 2 M. Contact-only clusters would need no union at all in about two thirds of cases (point touch).
- BUU cost split by cluster type [M, 1 thread, 222 s]: overlap 66% (147 s), twin 19% (42 s), gap-only 11% (25 s), contact 4% (9 s), fill groups about 0%. So cancelling twin clusters removes about 19% of BUU time, dropping gap-only clusters 11%, and nothing else cheap exists.

| method (Turkey, estimated from sampled clusters) | 1 thread CPU-s min / median | 10 threads CPU-s min | 10 threads wall |
|---|---|---|---|
| cluster check: proximity, twin detection, classes (this census) | - | 20.2 | - |
| twin cancellation, twin clusters only | 2.4 / 2.8 | 3.3 | |
| plain union (i_overlay, OGC) of contact+overlap clusters | 12.5 / 12.5 | 14.7 | |
| plain union of all clusters | 15.9 / 16.1 | 18.8 | |
| BUU, all clusters (profile: +/- 8 units, mitre) | 222.1 / 226.3 | 268.1 | 11.8 s (with twin and union passes, 55.8 k clusters) |
| raster closing, all clusters (1/4 px, square element radius 2, bit-packed, contours traced) | 290.2 / 295.5 | 391.3 | 3.0 s (25% sample) |
| **Planetiler polygon merge (17, JFR share)** | **639** | | |
| **policy: check + twin + union of the rest (gaps open)** | **about 35** | | |
| **policy: check + twin + BUU on the rest (gaps closed)** | **about 210** | | |

- Comparable: same machine class, same data, same four layers and parameters; output vertices (pre-DP) are 66.5 M in, 61.1 M plain union, **89.0 M BUU**, 350 M raster (1/4 px lattice, before DP). **Not comparable:** Planetiler's 639 s is JFR-sampled CPU in `FeatureMerge` frames (JTS decode of tile features, STRtree clustering, JTS buffer, union, snap-and-fix of results, GC, JIT warm-up), whereas mine are i_overlay on integer pieces with no decode or encode; Planetiler's earth is Natural Earth, mine Overture land; mine excludes clip and simplify (34 CPU-s here) and tile encoding; my cost is a 19% cluster sample, on a loaded machine; the raster closer is unoptimised (scan conversion and contour tracing dominate, the bitset morphology is a few %).
- Raster closing is 5-10x cheaper than BUU at z<=12 and 1.5-7x dearer at z13-15 (landcover z15: 131 s against 18 s) because every cluster gets its own raster of its bounding box.

## 6. What BUU leaves visibly different from plain union [M, 25% sample, counts only]

| layer | zooms | clusters | area added by BUU | per cluster | holes removed | gaps between plain-union components that are <=1/4 px / <=1/2 px |
|---|---|---|---|---|---|---|
| landcover | z7-9 | 9.4 k | 6.5% | 27 px² | 85% | 80% / 98% |
| landcover | z10-12 | 52 k | 0.29% | 12.5 px² | 24% | 57% / 92% |
| landcover | z13-15 | 150 k | 0.01% | 3.0 px² | 10% | 39% / 71% |
| landuse | z10-12 | 17 k | 0.94% | 1.6 px² | 43% | 54% / 99% |
| landuse | z13-15 | 37 k | 0.38% | 1.2 px² | -3% | 47% / 99% |
| water | z6-12 | 6.4 k | 0.01-0.04% | 2-4.5 px² | 47-52% | 52-67% / 84-99% |
| water | z13-15 | 19 k | 0.00% | 0 | 15% | 31% / 94% |

- Under plain union **every gap pair stays open** (all pairs in section 4, 0 < width <= 0.5 px). BUU does not close all of them: for gap-only clusters, a single component results in 59-88% of clusters whose widest gap is under 4 units, and 44-74% where it is 4-8 units (gap-check on 15% of gap-only clusters, Turkey). The reason is geometric: closing by a 0.5 px radius only bridges where two edges face each other along about a pixel; a gap between two tips changes nothing. Components after BUU are not a clean count (the reference leaves tiny sliver islands), so the area and hole columns are the reliable ones.
- Reading [R]: BUU differs from plain union by under 0.4% of area at z>=10 and under 3 px² per cluster at z13-15; at z7-9 landcover it is a visible 6.5% area change (27 px² per cluster) and 85% of holes. Whether a viewer can see the seams at z10-15 (a 0.25 px gap is a hairline) is the owner's visual call (H2).
- JTS buffers may differ slightly from i_overlay's mitre offsets; this reference was not compared with JTS output.

## 7. What the numbers imply

| share of the merge work | handled by | evidence |
|---|---|---|
| 59-69% of pieces (isolated) | nothing: pass through; Planetiler already does this | sections 3, 5 |
| fill groups: 4% of landcover, 16% of landuse, 73% of water pieces at z13-15; 80% of water and 43% of landuse tile-layers there are a pure fill | fill detection in cut/ingest; absorbs only 0-15% of cluster pieces | section 3 tiles table |
| twin-touching: 1-15% of pieces, 20% of cluster vertices; 19% of BUU cost | twin cancellation, 2.4 s in all | section 5 |
| gap: 1-23% of pieces, 25% of clusters, 11% of cluster vertices and of BUU cost | plain union leaves open; snapping closes 3-27% of the gap pairs; the rest needs BUU or a raster closing, or acceptance | sections 4, 5, 6 |
| overlap: 3-49% of pieces, 64% of cluster vertices, 66% of BUU cost | a real union: plain union costs 12 s for the lot | section 5 |

- Plain union is 14x cheaper than BUU here (16 s against 222 s). The cost of merging is decided by whether sub-pixel gaps must be closed (BUU), not by the union engine.
- Landcover carries nearly all of it: 94% of cluster vertices, 95% of BUU cost, with the work peaking at z10-13 and overlap-dominated.
- What remains genuinely hard: (1) unions of large overlapping landcover polygons at z7-12 (tens of thousands of vertices per cluster); (2) closing sub-pixel gaps without BUU's 14x cost, where my first raster closer is no cheaper at z13-15; (3) whether the gap closing is needed at all (open questions H2); (4) an exact, grouping-independent meaning for the clip margin: pieces are merged inside the buffered tile, so every cluster is merged twice at tile borders (not measured); (5) earth: 76-97% of its pieces overlap (islands on land), but the workload is tiny (87 k vertices).
- Not measured: land_cover and bathymetry (not in the extract); output of the merge after DP and encoding; tile sizes; JTS parity; the 4x finer-grid census was class and gap counts only.
