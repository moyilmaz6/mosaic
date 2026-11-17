# 29 - Join before simplify: can cracks between joined polygons be removed at the root?

Feasibility study. The question: if polygons that will be joined are joined at ingest at full detail, and the joined outline is simplified once, do the hairline cracks between neighbours disappear, and does that fit the design (PLAN.md, report 26)?

Tags: **[M]** measured here, **[S n]** taken from study n, **[R]** reasoning. Scratch: `/private/tmp/claude-501/-Users-moguzy-Projects-map-baker/6d80b802-33a0-4019-a425-ec38a6b36fe8/scratchpad/join-first/` (`export.sql`, the Rust tool `jf/`, outputs `out_match_*.txt`, `out_crack_*.txt`). Every run took under 10 s wall on the M4, under 4.2 GB RSS. The machine was not quiet; times are rough.

## 0. Bottom line

1. **The premise holds where it matters, and the problem is real.** Country borders in the extract are exact twins vertex for vertex: 100% of every Turkish land border, and of every other border between countries present [M]. In water, land and land use, 88-99% of the boundary length where same-class neighbours touch (within 50 cm) is exact twins; the rest is near-misses of 2 cm to 50 cm [M]. Simplifying each polygon on its own at the 0.1 px tolerance opens cracks along 1-5% of country border length at z2-7 and along 4-14% of same-class shared length in land and land use at z8-12, up to 0.19 px wide; at 0.5 px tolerance, up to 0.68 px [M].
2. **Joining at ingest does not fit the design, except as an optional extra.** It needs a profile-free join key, and none exists: the Overture class key leaves cracks between classes that a profile merges (14-94% of same-subtype shared length is between different classes) [M], and the joined shape cannot carry names, ids or per-feature filters [R]. Joined shapes are unbounded: one Turkish forest polygon of 988 k vertices and 149 k holes [M]. Bounding them by a grid brings the cracks back at the grid lines unless the crossing points are anchored [R]. And the originals must stay for high zooms, where they are again merged and simplified one by one, so cracks return from the switch zoom up [R].
3. **Recommended instead: simplify each shared stretch once (shared-stretch keep-zooms).** At ingest, find the vertices where a ring's set of exact-twin neighbours changes (junctions). Make them anchors, and run Douglas-Peucker on each stretch between two junctions on its own. Both neighbours then hold identical keep-zooms on every shared stretch, so their kept vertices are identical at every zoom and tolerance, for any grouping a profile makes. Measured on the same data: cracks fall from 1-14% of shared length to at most 0.07%, and every residual sits at a junction where a shared stretch meets a free edge (a coast, or a neighbour missing from the extract) [M]. The store format does not change. The cost is one extra ingest sort of polygon segments (the "second shuffle" that report 24 rejected) and 0.5-6.5% more kept vertices at z8-12 [M].
4. **Closing becomes a look choice only.** `earth` needs no closing and no ingest join: country borders are exact twins, so the bake's twin cancellation dissolves them exactly at every zoom. Closing stays for the 2-25 m gaps that are in the data (streets and tracks between blocks: 20% of land-use boundary), which no root fix can or should remove.
5. **Left open:** near-misses of 2 cm to 50 cm (0.3-12% of touching length, by layer) still crack under any scheme unless ingest snaps them. Shared walls of buildings were not measured. The planet's coverage, `land_cover` and bathymetry are not in the extract.

## 1. Data and method

- **Extract** (read-only): Turkey, release 2026-10-21.0, bbox 25.5-45 E, 35.5-42.5 N. Features are whole where they reach the bbox.
- **Countries** [M]: `division_area` subtype `country`, class `land`: TR, GR, BG, GE, AM, AZ, IR, IQ, SY, CY and RU, all whole (US excluded; it is there only because its geometry spans the globe). Every land neighbour of Turkey is present. Missing are the further neighbours of those countries: North Macedonia, Ukraine, Kazakhstan, Lebanon, Jordan, Saudi Arabia, Turkmenistan and so on. Their borders count as free edges. Regions (`subtype = region`, class `land`, 131 features) were added as a second coverage.
- **Water, land, land use** [M]: every polygon of `base/water`, `base/land` and `base/land_use` whose bbox reaches one of four z8 cells: (148,96) Istanbul, (147,96) Marmara forest, (153,98) central Anatolia, (159,96) Georgia and Armenia. That is 144,411 features and 9.88 M vertices. Boundary statistics count only segments whose midpoint lies inside the four cells, so their neighbours are all loaded. `land_cover` and bathymetry are not in the extract.
- **Projection**: u32 world coordinates (2^32 across), as PLAN 2.1. One unit is about 7 mm at these latitudes.
- **Exact twin**: the identical undirected segment (both end points equal) exists in another feature of the same type. **Near-miss**: no twin, but another feature's boundary passes within the bin distance of the segment, measured at points every 1,024 units along it. Gap or overlap is read from the side of the neighbour's segment (rings normalised so the inside is on one side).
- **Groups**: *class* = Overture (type, subtype, class); *subtype* = (type, subtype), which is how today's profile groups land cover; *type* = any class of the same type.
- **Simplification**: Douglas-Peucker importance per vertex as PLAN phase 1 settles it (ring anchored at its smallest vertex and the vertex farthest from it), so that "kept at tolerance t" is "importance > t". Rings whose area is under 1 px² are dropped (the part keep). Tolerance 0.1 px (the floor and today's profile), plus 0.5 px for countries.
- **Crack measure**: along every exact-twin segment of two neighbours with opposite direction (true neighbours, not overlapping duplicates), at points every 0.05 px (at least 1,024 units): is the point inside A's simplified rings, B's, both or neither? Neither = crack, both = overlap. Width = distance to A's simplified boundary plus distance to B's. Points on rings dropped by size are skipped (a vanished small polygon is accepted behaviour, not a crack).

## 2. Question A: is the premise true in the data?

### 2.1 Country borders [M]

Length of each Turkish border, and how much of it is exact twins:

| Turkey with | Border km | Exact twins km | Near-miss within 25 m, km |
|---|---|---|---|
| Greece | 209.7 | 209.6 | 0.02 |
| Bulgaria | 271.8 | 271.8 | 0.03 |
| Georgia | 273.6 | 273.5 | 0.02 |
| Armenia | 331.3 | 331.3 | 0 |
| Azerbaijan (Nakhchivan) | 17.2 | 17.2 | 0 |
| Iran | 550.4 | 550.4 | 0 |
| Iraq | 382.8 | 382.8 | 0 |
| Syria | 916.1 | 916.0 | 0.02 |
| (coast, free) | 6,934.8 | - | - |

- Every other border between two countries in the extract is the same: GR-BG 511.7 of 512, IQ-IR 1,647.6 of 1,647.6, AM-AZ 1,003.6, RU-GE 910.1, and so on. The few tens of metres that are not twins lie where a border meets a coast or a tripoint.
- Regions agree: 77% of region boundary length is an exact twin of another region, and 93% is an exact twin of some division area (the rest is coast).
- **The premise holds exactly for `earth`.** Joining countries at full detail cancels every shared border. A full-detail union of the 11 countries gives 5,037 polygons (islands included), no holes and no slivers, in 0.04 s [M].

### 2.2 Same-class neighbours in water, land and land use [M]

Share of total boundary length inside the four cells. Columns are exclusive bins. "Exact of touching" = exact / (exact + near-miss up to 50 cm).

| Layer, group | Boundary km | Exact | Near ≤ 2 cm | 2-50 cm | 0.5-2 m | 2-25 m | Free (> 25 m) | Exact of touching |
|---|---|---|---|---|---|---|---|---|
| land, class | 98,800 | 7.57% | 0.16% | 0.35% | 0.15% | 5.75% | 86.0% | **93.7%** |
| land, subtype | | 10.50% | 0.16% | 0.40% | 0.18% | 6.25% | 82.5% | 94.9% |
| land/forest, class | 46,327 | 8.06% | 0.32% | 0.75% | 0.24% | 5.48% | 85.2% | 88.3% |
| land/rock, class | 17,132 | 10.30% | 0.01% | 0.00% | 0.09% | 7.87% | 81.7% | 99.9% |
| land/grass, class | 8,291 | 9.97% | 0.00% | 0.01% | 0.10% | 9.80% | 80.1% | 99.9% |
| land_use, class | 86,239 | 6.68% | 0.02% | 0.13% | 0.27% | 19.76% | 73.2% | **97.8%** |
| land_use, subtype | | 7.76% | 0.03% | 0.14% | 0.32% | 20.23% | 71.5% | 97.9% |
| land_use/agriculture, class | 51,175 | 8.26% | 0.01% | 0.11% | 0.29% | 23.52% | 67.8% | 98.6% |
| land_use/residential, class | 13,776 | 5.05% | 0.03% | 0.11% | 0.18% | 17.65% | 77.0% | 97.3% |
| water, class | 6,991 | 0.63% | 0.02% | 0.04% | 0.13% | 2.53% | 96.7% | **91.3%** |
| water, subtype | | 10.18% | 0.02% | 0.04% | 0.13% | 2.56% | 87.1% | 99.4% |

What this says:
- **Where same-class neighbours really touch, they mostly share vertices exactly**: 88-99% of touching length (agrees with 19's finding that shared runs carry identical vertices).
- **Near-misses are small but not zero.** The ≤ 2 cm bin is collinear borders with different vertices (one side has a vertex the other lacks); it is largest in forest (0.32%). The 2-50 cm bin is digitising noise (forest 0.75%).
- **The 2-25 m bin is not a crack problem.** It is streets, tracks and field margins between blocks: 20% of land-use boundary. These gaps are in the data. Showing them closed at low zoom is the job of a closing distance, as a look choice (21 §6).
- **Classes matter.** For land, 28% of same-subtype exact sharing is between different classes (wood against forest, scree against bare rock); for land use 14%; for water 94% (the sea and strait polygons of `water/physical` share with each other, and ocean tiles overlap by 55 m instead of sharing [S 19]).
- 82,411 twin segments in the cells run in the same direction: they are overlapping duplicates (islands over land), not neighbours, and are excluded from the crack measure.

### 2.3 The problem itself: independent simplification [M]

Share of exact shared length (both neighbours present at that zoom) that becomes a crack (covered by neither) or an overlap (covered by both), with the widest crack found. "ring" = each polygon simplified alone, as designed today.

**Countries (earth), 9,353-9,428 km of shared border:**

| z | Tolerance | Crack | Overlap | Crack ≥ 1/16 px | Crack ≥ 1/4 px | Widest crack |
|---|---|---|---|---|---|---|
| 2 | 0.1 px | 5.12% | 3.75% | 1.11% | 0 | 0.10 px |
| 4 | 0.1 px | 1.77% | 1.70% | 0.33% | 0 | 0.11 px |
| 6 | 0.1 px | 1.75% | 0.84% | 0.18% | 0 | 0.10 px |
| 7 | 0.1 px | 0.99% | 0.48% | 0.19% | 0 | 0.10 px |
| 2 | 0.5 px | 8.77% | 9.92% | 7.83% | 3.21% | 0.68 px |
| 4 | 0.5 px | 5.42% | 4.25% | 4.45% | 1.51% | 0.49 px |
| 7 | 0.5 px | 1.39% | 1.68% | 1.08% | 0.30% | 0.57 px |

**Water, land, land use, 0.1 px, same-subtype neighbours:**

| Layer | z | Shared km | Crack | Overlap | Crack ≥ 1/16 px | Widest crack |
|---|---|---|---|---|---|---|
| land | 8 | 2,946 | 13.94% | 6.95% | 2.49% | 0.19 px |
| land | 10 | 4,504 | 8.14% | 4.99% | 1.04% | 0.19 px |
| land | 12 | 4,812 | 3.69% | 3.01% | 0.30% | 0.14 px |
| land_use | 8 | 916 | 10.49% | 6.88% | 1.69% | 0.15 px |
| land_use | 10 | 2,396 | 7.78% | 4.96% | 0.94% | 0.16 px |
| land_use | 12 | 3,249 | 5.50% | 4.51% | 0.45% | 0.18 px |
| water | 8-12 | 14-19 | 0.5-2.0% | 1.7-4.9% | up to 0.91% | 0.12 px |

- Cracks are hairlines: at 0.1 px most are under 1/16 px (one unit of the 4096 tile grid), the widest just under 2× tolerance. Whether a crack under one grid unit survives snapping depends on rounding; it was not simulated.
- They are long, not rare: in land at z8, one shared metre in seven is uncovered.
- A coarser profile tolerance scales them: at 0.5 px, cracks reach 0.68 px.

## 3. Question B: does joining at ingest fit the design? [R unless marked]

| Point | Rule, or failure | Verdict |
|---|---|---|
| **Join key without the profile** | The stroke analogue is the Overture class key (type, subtype, class). It is clean for `earth`: `division_area/country/land` is one class and a true coverage. For the others it is too fine for some profiles and too coarse for others. A profile that merges classes (landcover by subtype merges `wood` and `forest`; land use maps several classes to one) still gets separately simplified joined shapes that touch, so cracks return between them: 14% (land use), 28% (land) and 94% (water) of same-subtype shared length is between classes [M]. A subtype key cannot serve a profile that keeps classes apart. A profile filter on an attribute (name, area range, `require`) cannot be applied to a joined shape at all, because the filter must run before the join and ingest does not know it. Lines escape this because two abutting strokes draw as one line; two abutting polygons simplified apart crack. | **Fails** for water, land and land use. Fits `earth` only. |
| **Attributes and ids** | A joined shape has its class, an id (smallest member id, as strokes), and facts recomputed on the union (area). It has no name, no member ids and no per-member attributes. A profile can select it by class and gate it by its own area; it cannot label it, filter it by member attributes, or style it by subtype if the key was class. | Restrictive; forces a second dataset (next rows). |
| **Where among the passes** | It needs every member of a component before simplification. Components are found from exact twins (the same segment sort as in section 4), then each component must be unioned whole, then simplified and cut. That is a new pass between map and merge that holds whole components, not whole features, and city ingest would have to read whole components outside its extent. | Fits only with an unbounded pass. |
| **Size** | Turkey `land/forest/forest` joined at full detail: largest polygon 988,358 vertices with 149,373 holes (3,895 under 1 m², slivers from near-misses); the largest twin-connected component has 1,727 features and 1.04 M vertices. Union time 4.1 s on one thread for 12.2 M vertices [M]. On the planet, land would be one Eurasia-Africa outline of 10^7-10^8 vertices [S 23], held whole in one item, against the design's bounded memory per item. | **Fails** the memory bound unless bounded. |
| **Bounding (like strokes by z8)** | Cutting the join at z8 cells makes the cell border a shared edge between two joined shapes. Points on that border are kept or dropped by each side's own simplification, so cracks come back at the bound, unless the crossing points are anchors on both sides. That anchor is exactly the shared-stretch rule of section 4. | Bound brings cracks back. |
| **Low levels; level bake equals base bake** | A joined shape is a feature with keep-zooms like any other, so levels filter it and the identity holds. | Fits. |
| **High zooms** | Originals must remain: named lakes, styling by subtype, ids, attribute filters, buildings. So the joined shape sits beside the originals as a derived dataset, used from some profile zoom down. From that zoom up the originals are merged at bake and cracks return: 3.7% of land and 5.5% of land-use shared length at z12 [M]. | **Fails** to remove cracks above the switch zoom. |
| **Store** | The joined copy has almost as many vertices as its members (11.9 M out of 12.2 M for forest) [M]. Stored in the levels it adds roughly one more copy of those datasets' level bytes; stored in the base too (for a switch zoom above P), it nearly doubles them. | Cost, not failure. |
| **Bake merge** | For joined layers below the switch zoom, union work drops to cross-class groups. Twin cancel and union stay for originals. Closing stays as a look choice. | |

What joining does that nothing else does: it keeps **mosaics of small same-class polygons** visible at low zoom (S15 in 26, "open, accepted"). In the four cells, 215 land and 272 land-use twin-connected components are at least 1 px² at z8 although every member is smaller; 111 and 630 at z10 [M]. That is a look feature, not a crack repair, and could be added later as an optional derived dataset.

**Verdict on B:** join-first fits only `earth`, and `earth` does not need it (section 4). For water, land and land use it fails on the key, on size, and at high zooms.

## 4. Question C: the root fix that fits

### 4.1 The rule: simplify each shared stretch once

- **Partners.** For every polygon segment, the set of other features (same dataset, any class) that hold the identical segment.
- **Junction.** A vertex where a ring's partner set changes from one segment to the next. This is symmetric: if A's partner set changes at v, so does B's.
- **Keep-zooms.** Junctions are anchors: present whenever their ring is present (keep-zoom 0; the part keep still decides the ring). Each stretch between two consecutive junctions gets Douglas-Peucker on its own, with ties broken by coordinate, so a stretch and its reverse give the same result. A ring without junctions keeps today's rule (anchors at the smallest vertex and the vertex farthest from it).
- **Consequence.** Two neighbours hold the same vertices with the same keep-zooms on every shared stretch. At any zoom, any tolerance factor and any grouping, their kept vertices there are identical. The bake's twin cancellation then dissolves them exactly, so no union is needed for touching groups and no crack can open. Error stays at most one tolerance, since each stretch is a Douglas-Peucker of its own.

### 4.2 Measured on the same data [M]

Same crack measure as 2.3, with shared-stretch keep-zooms ("arc"):

| Data | z | Tolerance | Crack, ring | Crack, arc | Widest crack, arc | Kept vertices, ring → arc |
|---|---|---|---|---|---|---|
| countries | 2 | 0.1 px | 5.12% | 0.02% | 0.03 px | 17,918 → 18,086 (+0.9%) |
| countries | 2 | 0.5 px | 8.77% | 0.04% | 0.06 px | 3,677 → 4,029 (+9.6%) |
| countries | 7 | 0.1 px | 0.99% | 0.00% | 0 | 189,784 → 189,895 (+0.1%) |
| countries | 7 | 0.5 px | 1.39% | 0.01% | 0.39 px | 96,304 → 96,454 (+0.2%) |
| land | 8 | 0.1 px | 13.94% | 0.07% | 0.13 px | 257,359 → 270,794 (+5.2%) |
| land | 10 | 0.1 px | 8.14% | 0.02% | 0.10 px | 1,076,666 → 1,096,352 (+1.8%) |
| land | 12 | 0.1 px | 3.69% | 0.00% | 0.10 px | 2,483,484 → 2,495,150 (+0.5%) |
| land_use | 8 | 0.1 px | 10.49% | 0.05% | 0.13 px | 116,837 → 124,473 (+6.5%) |
| land_use | 10 | 0.1 px | 7.78% | 0.00% | 0.09 px | 602,223 → 617,383 (+2.5%) |
| land_use | 12 | 0.1 px | 5.50% | 0.00% | 0.09 px | 1,422,908 → 1,442,068 (+1.3%) |
| water | 8-12 | 0.1 px | 0.5-2.0% | 0.00% | 0 | +0.06-0.8% |

(Kept vertices for countries include regions; for the cells they are whole layers, not only shared rings.)

- In the cells, every residual crack point lies on a segment that touches a junction. For countries, the worst residual points sit at tripoints where a border meets a coast or a country missing from the extract (TR-SY-IQ on the Tigris; TR-IR-AZ; GR-BG-North Macedonia). There a free edge on each side is simplified on its own and cuts the corner: a notch in a coast or in the extract's edge, not a gap between the two neighbours. Only the worst points were located, not every residual.
- Junction vertices are 2.35% of the vertices in the cells and 0.09% in the division areas [M] (19 found 2.1% for Turkey [S 19]).

### 4.3 Why 24 dropped junction markers, and whether the reason holds

- **The reason** (24 §2.1, 26 S8). Junctions need every feature that shares a segment. Those features live in other files and cells and are only known after a sort. Douglas-Peucker must finish before the cut. So both together need a second shuffle. The benefit was judged small: a drift of at most 0.2 px between neighbours, "invisible", and covered for `earth` by a closing distance.
- **What still holds:** it is a second shuffle. The segment records must be sorted by segment so that twins meet, before simplification.
- **What no longer holds:** the benefit. The owner rejects any crack, closing is no longer a repair, and the drift is not invisible in measure: 1-14% of shared length at the default tolerance, wider at coarser ones (2.3). The shuffle is bounded and cheap (section 5). So the trade has changed, and the drop should be reversed.
- 25 dropped junction anchors for **lines** for a different reason (pinning 3.3 M road vertices at every zoom). That reason still holds for lines, and lines do not crack: abutting strokes share their end point.

### 4.4 Fit with the design [R]

| Point | Effect |
|---|---|
| Profile independence | Partners are found without the profile. Every grouping inside a dataset gets exact twins. A layer that mixes datasets needs the partner search to span those datasets (one setting naming the datasets that share stretches; re-ingest to change). |
| Attributes, ids, filters, high zooms | Nothing changes: the features stay individual. |
| Store format | Unchanged. Only the values of `vertex/keep` differ. PLAN phase 1's "ring DP anchors at the smallest vertex and the farthest" becomes the fallback for rings without junctions. |
| Passes | Map splits in two around a new **shared** pass. (1) Map: decode and project polygons; write projected whole features to a temporary run, and one record per segment (both end points, dataset, feature row, ring, vertex index). (2) Shared: sort the records by segment with the existing sort engine; adjacent equal records give partners; emit junction marks sorted by (dataset, feature). (3) Map, second half: per feature, read its marks, compute keep-zooms per stretch, cut with staircases. Strokes, merge and derive are unchanged. |
| Bounded memory | Yes. The sort is external, and the second half holds one feature at a time. No component is ever held whole. |
| Levels and byte identity | Unchanged: keep-zooms are per-vertex numbers, and a level filters them. |
| City ingest | A feature's junctions depend on neighbours outside a city's bbox. To keep "direct city ingest equals the cut at zooms ≥ T" (PLAN phase 9), a city ingest reads polygon features over the union of the bboxes of the features it keeps (one ring of neighbours), the polygon analogue of widening lines to z8 cells. |
| Bake | Twin cancellation becomes exact at every zoom. Clipping must compute the crossing point of a segment with the square from the segment's end points in canonical order, or the two twins may round differently. Repair and union stay for overlaps (64% of cluster vertices [S 21]); closing stays as a look choice. |
| Check C1 | The whole-feature reference in `mb-check exact` must use the same junctions. It reads the store's keep values, or reruns the shared pass on the source. |

### 4.5 What it does not fix

- **Near-misses.** Borders that touch within 2 cm to 50 cm without sharing vertices are not twins and still crack: 0.3% of the boundary in land/forest and 6-12% of its touching length; 2-3% of touching length in land use [M]. The ≤ 2 cm bin (collinear borders where one side lacks a vertex) could be made into twins in the same shared pass, by inserting into a segment any vertex of a same-dataset neighbour that lies within 2 units of it. Larger near-misses would need snapping at ingest, i.e. a small overlay. Not built, not measured for cost.
- **Gaps in the data** of 2-25 m: a look question for closing.
- **Small polygons vanishing** (mosaics): unchanged; join-first was the only remedy found (section 3).
- **Buildings**: terraced houses share walls and are not merged. Whether their walls crack at z14-15 was not measured; including `building.polygon` in the shared pass is possible but it is the largest dataset.

## 5. Question D: cost, roughly

| | Shared-stretch keep-zooms | Join at ingest (class key) |
|---|---|---|
| Extra ingest CPU, Turkey | Segment sort in memory: 0.43 s for 17.8 M segments on 10 cores [M]. Junctions plus stretch DP: +0.18 s per 10 M vertices over plain ring DP [M]. Turkey's mergeable polygons (water, land, land use, division areas) hold about 57 M vertices [M, DuckDB counts], so a few seconds against an ingest estimated at 20-40 s [S 24]: about +10-20%. | Full-detail union per class: 5.8 s on one thread for Turkey's 17.8 M forest vertices [M]; about 20 CPU-s for all 57 M [R]. Plus the same segment sort, plus component assembly. |
| Extra temporary disk, Turkey | About 57 M segment records at about 28 B, so about 1.6 GB, plus the projected polygon features (about 0.5 GB) [R]. Planet: of the order of 100 GB more sort volume against about 300 GB for the main sort [R on S 24]. | Same, plus components held whole. |
| Store bytes | Same format. Junction anchors raise kept vertices at z8-12 by 0.5-6.5%, so the low levels of these datasets grow by a few percent; the levels are 4-8% of the store [S 23], so well under 1% of the store [R]. | A second copy of the joined datasets in the levels, and in the base too if the switch zoom is above P. Joined outlines keep 97% of the members' vertices [M]. |
| What it removes from the bake | Cracks, at every zoom. Union calls for groups that only touch (twin-only clusters: 31% of clusters, 19% of buffered merge time in 21), which become exact cancellations. The closing step as a repair; the `earth` crack decision in PLAN §5 item 2. | Union work for joined layers below the switch zoom; cracks only there. |

## 6. Recommendation

- **Adopt shared-stretch keep-zooms** for every polygon dataset that a profile may merge: `water.polygon`, `land.polygon`, `land_use.polygon`, `division_area.polygon` (and `land_cover.polygon` when ingested). It removes cracks at the root, at every zoom and for every grouping, with no change to the store format and a bounded extra sort.
- **Do not join at ingest** as the crack fix. Keep it in mind as a later, optional look feature for mosaics of small same-class polygons.
- **`earth` needs neither join nor closing**: country borders are exact twins and dissolve by twin cancellation. PLAN §5 item 2 falls away.
- **Closing stays a look choice** for real gaps (the "Later step").

Changes this implies to PLAN.md (not made here): a `shared` ingest pass and its stage name; the phase 1 DP rule for rings with junctions; one ingest setting listing the datasets that share stretches; a polygon neighbour widening for city ingest; the canonical crossing-point rule in `clip_close`; C1's reference using the same junctions.

## 7. Unknown

- The planet: whether country polygons cover all land and share borders as exactly as here; `land_cover` (may be an exact coverage, where this matters most) and bathymetry, absent from the extract.
- The cost and benefit of snapping near-misses at ingest.
- Whether cracks under 1/16 px survive snapping to the tile grid (not simulated), and how any of this looks on screen (no tiles rendered).
- Building walls at z14-15.
- The real ingest time of the shared pass as an external sort (only in-memory sorts were timed, on a busy machine).
- How many extra junctions a layer that mixes datasets would add (partners were searched within one dataset only).
