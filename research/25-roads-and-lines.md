# 25 - Roads and the other line layers

Design study for the line layers: `roads`, `transit`, `waterways`, `borders`. Until now no study had looked at the road data itself.
Tags: **[M]** measured here, **[S]** sourced (research files, Overture docs, Planetiler source), **[R]** reasoning or estimate.
Scratch: `scratchpad/ideas-roads/` holds `rd/` (a throwaway Rust census that reuses the WKB decoder from `profile/`) and its outputs `paris.txt`, `turkey.txt` and `turkey_allseg.txt`. Only structural counts were run, at `nice -n 19`, about 1.5 CPU-min in total. No timings were taken.

## 0. Summary

1. **The 93.5% claim is right by count and misleading by length.** At z6, 9,262 of Turkey's 137,246 motorway and trunk segments are at least 1 px long, so 93.3% are dropped one by one [M]. But the dropped pieces are short. By length, 49% of motorway and trunk survives at z6 (motorway 67%, trunk 45%), and 82.5% at z8 [M]. So the z6-8 roads are about half missing today: they are fragmentary, not 93% gone.
2. **Chaining fixes it, and the chain key matters more than anything else.** If segments are first joined into strokes of the same Overture class and short pieces are dropped afterwards, **92.6% of motorway and trunk length survives at z6** and 96.8% at z8. Primary at its first zoom (z9) goes from 76% to 98% [M]. Study 23 proposed chaining only where *all* attributes are identical. That does clearly worse: 75-83% at z6, because names and flags change along a road [M].
3. **Today's map silently drops most bridges and tunnels.** The profile reads only `road_flags` that apply to the whole segment [S 01]. In Turkey, 58,531 shown segments carry a bridge or tunnel only on a `between` sub-range, against 12,751 that carry it on the whole segment, so **82% of bridges and tunnels are drawn without their structure** [M]. In Paris it is 63% [M].
4. **Recommendation: class strokes carrying attribute ranges.**
   - Ingest joins segment ends that sit on the same coordinate into strokes of one Overture class.
   - Every other attribute becomes a range along the stroke, `between` ranges included.
   - Ingest runs Douglas-Peucker once per stroke to give the keep-zoom byte.
   - At bake, the profile's attributes for the zoom are projected onto the ranges and equal neighbours are coalesced.
   - Visibility is decided per stroke. A run too short to see is absorbed into its neighbour, not dropped.
   - No line merge runs at bake. The same mechanism serves roads, rail, waterways and borders.
5. **Cost.** For Turkey, all 6.6 M segments become 3.09 M strokes holding 3.46 M range records, with 6.3% fewer vertices [M]. Net store bytes for the layer fall by roughly 10% [R]. Ingest gains one sort of segment ends and one DP pass per stroke.
6. **Weakest point.** Profile-blind low levels. About 80% of the road strokes geometrically visible at z8 are classes the profile shows only from z14 or never (track, residential, unclassified, service). Road levels 0..8 hold about 7 M kept vertices in Turkey [M+R]. Second: joining by coordinate alone cannot see grade separation, and the extract does not hold the columns needed to check it.

## 1. The shape of the line data [M]

**Road segments, Turkey** (6,600,837 rows, 56.1 M vertices; Paris has 519 k and 3.19 M). Lengths are in metres. "Visible" means length >= 1 px. The visible shares are taken by count at z6/z8/z10/z12 and by length at z6/z8/z10.

| class | segments | vertices p50/p90/p99 | length p10/p50/p90/p99 m | total km | visible by count z6/z8/z10/z12 | visible by length z6/z8/z10 |
|---|---|---|---|---|---|---|
| residential | 3,135,303 | 3/9/30 | 25/72/215/774 | 354,861 | 0.1/2.6/27/87% | 3/20/63% |
| tertiary | 696,912 | 3/22/124 | 17/82/979/4,885 | 271,621 | 5.5/16/39/81% | 52/79/92% |
| track | 583,953 | 13/55/179 | 81/415/1,822/5,471 | 456,707 | 9.4/46/84/98% | 42/85/99% |
| unknown | 467,827 | 6/17/61 | 27/77/280/1,328 | 69,293 | 0.5/4.7/31/88% | 11/35/73% |
| service | 416,526 | 5/15/44 | 27/89/332/1,297 | 69,615 | 0.5/5.7/38/89% | 11/36/78% |
| unclassified | 343,299 | 6/37/149 | 32/183/1,303/4,677 | 177,588 | 5.9/27/61/91% | 40/79/96% |
| secondary | 254,748 | 3/10/65 | 13/64/425/3,511 | 60,756 | 2.6/9.2/31/74% | 41/67/87% |
| trunk | 127,710 | 4/15/49 | 19/122/1,332/4,171 | 59,110 | 6.5/23/51/80% | 45/81/95% |
| primary | 117,310 | 3/10/45 | 14/70/447/3,242 | 27,712 | 2.2/9.5/35/76% | 35/63/87% |
| motorway | 9,536 | 10/37/167 | 53/448/1,998/20,090 | 12,482 | 10/47/81/95% | 67/92/99% |

- Subclasses: `trunk/link` 29.5 k, `primary/link` 12.9 k, `secondary/link` 9.9 k, `motorway/link` 5.8 k, `service/driveway` 40 k, `parking_aisle` 27 k, `footway/sidewalk` 19 k, `crosswalk` 15 k.
- Segments are short: the median trunk segment is 122 m, because Overture splits at connectors. At z6 one pixel in Turkey is about 1.9 km.
- **Rail:** 14.5 k segments, 36 k km (10.3 k `standard_gauge`), median 420 m. 85% of rail length is visible per segment at z6.
- **Waterway lines** (base/water lines): 190.9 k lines, 9.07 M vertices (stream 138 k, canal 41.6 k, river 11.4 k). **Rivers, streams and canals are capped at exactly 2,000 vertices per feature**, so long rivers arrive cut into pieces.
- **Boundaries** (division_boundary): 2,386 lines (county 2,047, region 299, country 40), up to 30 k vertices each, about 100% visible from z4.

**Range-scoped attributes** [M]:
- Turkey: 2.4% of segments have `road_flags`, and 68.9 k of those have a flag on a `between` sub-range.
  - Flag counts, written as whole segment / sub-range: `is_bridge` **8,185 / 63,092**, `is_tunnel` 5,380 / 10,172, `is_link` 64,137 / 6,684, `is_under_construction` 10,959 / 2,424, `is_covered` 1,111 / 2,540.
  - Bridges are mostly sub-ranges because Overture folds a short OSM bridge way into a longer segment [R].
- Segments with interior cut points: 1.4% (90 k), 172 k cut points in all. Of these, 146 k come from bridge or tunnel ranges and 27.6 k segments have `names.rules` with `between`. Paris: 3.7%, 35 k cut points.
- `names.primary` is set on 20.4% of segments in Turkey and 35.8% in Paris.
- The staged extract omits `level_rules`, `subclass_rules`, `road_surface`, `routes` and `connectors` [M schema], so their density is unmeasured. Overture defines `between` as a fraction of WGS84 geodesic length, and a missing `between` means the whole segment [S docs].

**Connectors and topology** [M, Turkey]:
- 6.58 M connectors. **97.0% sit on some segment end**, and 99.97% of segment end nodes sit on a connector (2,102 of 6.38 M do not).
- **Segments do not end at every junction.** 1.14 M segments (17%) pass through a connector at an interior vertex. 1.76 M interior vertices are another segment's end: T-junctions where the through road is not split.
- End-node degrees: 3.09 M of degree 1 (dead ends plus T attachments), 282 k of degree 2, 2.48 M of degree 3, 0.51 M of degree 4.
- Degree-2 nodes are pure split points. Of those, 140 k join the same class, and 122 k of these show no difference in any staged attribute. The class changes at degree-2 nodes are mostly track-residential (29.9 k), footway-steps (23.3 k) and unclassified-residential (8.6 k).
- Waterways: no connectors. 78.5 k degree-2 nodes, 76.5 k of them within the same class.

**Conclusion:** joining on coordinates is the same as joining on connectors for chaining. It needs neither the connector table (424 M rows, 23 GB on the planet [S 03]) nor the `connectors` column.

## 2. What the map needs from each line layer [S 01, 06]

| layer | classes, first zoom | attributes styled | draw order | merge today |
|---|---|---|---|---|
| roads | motorway, trunk z6; primary z9; secondary, tertiary z12; residential (incl. unclassified), living_street, pedestrian z14; service, steps, footway z15 | `class`, `structure` (bridge/tunnel), `name` from z14. `subclass` is produced but never styled | via style layers (36 line layers split by class and structure); no sort key; `level` unused | per tile, key = class, structure, subclass, name |
| transit | rail classes z11 | `structure` (`class` and `name` unused) | style | per tile |
| waterways | river z8, canal z11, stream z13 | `class` | style | per tile |
| borders | country z0, region z4 | `admin_level` | style | none |

What the design must therefore carry:
- Class, structure resolved per range (today's profile loses 82% of it).
- Name per range.
- `level` as a range, for future draw order: it is cheap, and it is the right key for stacking grade-separated roads.
- Per-class zoom tiers.
- Merging only so that low-zoom roads are continuous and per-tile feature counts stay low.

## 3. Range-scoped attributes

**The tension.** The profile decides which attributes matter and at which zoom (name only from z14). The store is built once per release. Splitting at ingest by the profile's attributes would tie the store to the profile. Splitting by every attribute would multiply pieces and break chains.

**Resolution: ranges are data and runs are a bake-time projection.**
- Ingest inserts each interior `between` boundary as a vertex. That is 172 k vertices for Turkey, +0.3%.
- Each stroke carries a list of ranges `(first vertex, tuple id)`. The tuple holds every non-class attribute the store keeps: flags, rail flags, subclass, level, name and variant reference. Adjacent equal tuples are coalesced at ingest.
- At bake, for zoom z the profile maps each tuple to its output attributes for z (for example class+structure below z14, class+structure+name from z14). Adjacent ranges with equal output are coalesced into **runs**. That is a linear scan with no geometry work.
- A profile edit changes only the projection. It never changes the store. Today's bridge loss disappears, because structure is evaluated per range.

**Run boundaries under simplification.**
- A boundary vertex has its own DP keep-zoom; it is not anchored.
- When it is not kept at z, the bake emits its projection onto the simplified segment that spans it. Both neighbouring runs use that one point, so there is no gap and no overlap. DP guarantees that the original lies within the tolerance, so the error is at most 0.1 px [R].
- Anchoring boundaries instead would pin about 3.3 M vertices at every zoom, roughly one per 160 m of road. Rejected.

**Short runs are absorbed, not dropped.** A run shorter than the profile's minimum size at z takes the output attributes of its longer neighbour. A sub-pixel bridge then simply stops being a bridge at low zoom; it does not punch a hole in the motorway. Today's rule drops pieces, which is exactly what fragments roads.

**Mapping `between` to positions.** `between` is a geodesic fraction. Ingest uses cumulative length per edge scaled by cos(latitude). That stays within about 0.1% of geodesic along one segment, which is metres at worst [R]; R7 checks it.

**Store cost (Turkey, all 6.6 M segments)** [M counts, R bytes]:
- 3.29 M attribute runs plus 0.17 M cut points give **3.46 M range records**, about 28 MB at 8 B each.
- Against that, the vertices shared at chained junctions save 3.5 M vertices (−6.3%, about −32 MB with the keep byte), and 3.5 M fewer feature headers save about −70 MB at roughly 20 B each.
- Net: about −10% of the road layer's bytes. The tuple dictionary (distinct names and flags) is not measured.
- If per-segment GERS ids are ever needed in tiles, a side column of one id per range record costs 16 B each.

## 4. Chaining and merging

**Measured: what survives when short pieces are dropped** (share of class length kept, Turkey) [M]:

| class | rule | z4 | z6 | z7 | z8 | z9 | z10 |
|---|---|---|---|---|---|---|---|
| motorway | per segment (today) | 47.0 | 66.7 | 79.5 | 91.7 | 97.8 | 99.2 |
| | class strokes | 78.6 | **87.3** | 92.3 | 96.8 | 99.4 | 99.8 |
| | all-attribute chains (study 23) | 53.1 | 75.0 | 87.0 | 95.7 | 99.1 | 99.7 |
| trunk | per segment | 3.5 | 45.2 | 66.4 | 80.5 | 90.1 | 95.3 |
| | class strokes | 86.6 | **93.7** | 95.0 | 96.8 | 98.3 | 99.1 |
| | all-attribute chains | 52.2 | 82.6 | 90.0 | 95.1 | 97.8 | 98.9 |
| primary | per segment | 5.9 | 35.4 | 50.4 | 63.1 | **75.7** | 87.1 |
| | class strokes | 66.0 | 87.1 | 92.9 | 96.0 | **97.7** | 98.7 |
| rail | per segment / class strokes | 77.6 / 82.3 | 84.9 / 86.6 | 89.4 / 90.5 | 95.8 / 96.3 | | |
| river | per segment / class strokes | 73.6 / 91.0 | 95.3 / 97.5 | | | | |
| stream | per segment / class strokes | 20.3 / 42.2 | 66.1 / 75.6 | | 92.5 / 95.1 | | |

- Today's key at low zoom (class, subclass, whole-segment structure) behaves like the class key, within about 1 point.
- Chaining on Overture subtype alone is only 1-2 points better, and 148 k of its strokes mix classes.
- At their first zooms, secondary and tertiary (z12) are already above 98% per segment. So fragmentation is a motorway, trunk and primary problem at z6-10, plus streams.
- Turkey's class strokes: motorway median 0.51 km, p99 72 km, longest 237 km; trunk p99 64 km; tertiary median 0.94 km; rail longest 900 km; river longest 761 km.
- Paris shows the same pattern, limited by the extract's size: motorway at z6 goes from 28% to 72% [M].

**Rule (ingest, profile-free).**
- Nodes are exact end coordinates.
- At a node, the ends of one Overture subtype and class are paired. With exactly two, they are joined. With three or more, they are paired greedily by straightest continuation, with deflection under 60° and ties broken by GERS id.
- Carriageways, links and roundabouts come out as their own strokes or cycles.

**Why class and not all attributes:**
- Class is the partition every line layer uses for routing and zoom tiers.
- Everything else is a range, so chains do not break when the name or a flag changes.

**Why ingest and not bake:**
- Strokes are whole features before the cell cut, so tile and cell borders never break a chain.
- DP and visibility become per stroke.
- The bake's endpoint-graph merge (Planetiler's `LoopLineMerger`, 400-700 owned lines [S 14]) goes away, replaced by run coalescing.

**What is lost.** A profile that maps two Overture classes to one output class still gets two abutting strokes. They draw identically. Turkey has 8.6 k such unclassified-residential joins, all shown from z14 only.

## 5. Simplification under the keep-zoom idea

- **Per stroke, not per segment.** Per-segment DP pins every segment end. At z12 that keeps 30.5 M vertices of visible units, against 26.5 M for strokes (−13%) [M, all Turkish segments]. At z6-8 strokes keep more vertices (0.79 M against 0.57 M at z6), because more road is visible at all [M].
- **Junctions stay attached without anchors** [R]:
  - A side road ends at the junction, and DP always keeps a stroke's ends.
  - The through stroke may drop the junction vertex. If so, that vertex lies within the tolerance of the simplified line, which is at most 0.1 px.
  - Road lines are at least 0.5-1 px wide, so the drift is invisible. Two crossing strokes each move at most 0.1 px.
- **Rule:** the tolerance must stay below half the narrowest line width. If a profile ever raises it, the profile-free fix is a junction anchor: the junction vertex's keep-zoom becomes min(its DP keep-zoom, the visibility zoom of the meeting stroke). That costs nothing until then; R4 sizes it.
- **Tile and cell borders.** Simplification is a per-vertex predicate fixed at ingest (18), so a border sees identical geometry from both sides. Strokes are cut at cells with 18's straddle entries (0.77 per cut piece for waterways [S 18]).
- **Grid snapping.** Rounding identical inputs gives identical points, so junctions coincide after snapping. Lines need no repair.

## 6. Low zooms

**Which classes appear when:**
- z0-5: borders only.
- z6: motorway and trunk, 580 + 2,363 visible strokes in Turkey [M].
- z8: rivers.
- z9: primary.
- z11: rail and canals.
- z12: secondary and tertiary.
- z13: streams.
- z14-15: the rest.

**Level sizes for roads (profile-blind, all segments, Turkey)** [M], given as strokes visible / kept vertices:

| level | z4 | z6 | z7 | z8 | z9 |
|---|---|---|---|---|---|
| strokes / kept vertices | 21.8 k / 98 k | 154 k / 0.79 M | 341 k / 1.87 M | 673 k / 3.90 M | 1.19 M / 7.19 M |

- Levels 0..8 hold about 7 M road vertices, about 2.2% of Turkey's ~325 M store vertices [R on M]. Adding level 9 doubles that.
- Of the 673 k strokes visible at z8, track (244 k), residential (190 k), unclassified (74 k), service and unknown make up about 80%. The profile shows them from z14 or never. Study 23 guessed "3x"; for roads it is closer to 5x [M].

**Does any mechanism outside 23's levels help?** Only one is road-specific, and it is optional: an engine constant giving each Overture class a floor level, so that track and footway are never filed below, say, level 10. It is profile-like and saves bytes, not reads (class-sorted cells already keep reads proportional). Decide with R3, not now.

**Otherwise roads need nothing that polygons and points do not have:**
- visibility = stroke length >= 1 px;
- keep-zoom from DP;
- class-sorted cells;
- ranges read from the same level.

## 7. One mechanism for all line layers?

**Yes.** The single rule: chain same-class ends at shared coordinates, keep every other attribute as ranges, DP per stroke, coalesce runs at bake.

| layer | what the rule does there | anything special? |
|---|---|---|
| roads | 6.6 M segments → 3.09 M strokes; ranges matter (bridges, names) | no |
| rail | 14.5 k → strokes; few ranges (1.6 k `between` flags) | no |
| waterways | 190.8 k lines → 104.7 k strokes. Undoes Overture's 2,000-vertex cap and the river/stream splits (river median 1.06 km, longest 761 km); no ranges | no connectors exist, and none are needed |
| borders | 339 country/region lines → 142 strokes; already long | maritime/land is a range attribute (`class`) |

- Disputed status and perspectives (`division_boundary`) would also become ranges or tuple fields if ever styled [R].
- Shared borders appearing twice, at region and country level, were not checked.

## 8. Recommendation

**Design, from ingest to tile:**
1. **Ingest**, per line type:
   - decode class, subclass, flags, rail flags, `level_rules`, `subclass_rules`, names (primary and `between` rules) and optionally `routes`;
   - insert `between` boundaries as vertices;
   - sort segment ends by coordinate and pair them by the class rule (§4);
   - walk the links into strokes;
   - coalesce equal adjacent tuples into ranges;
   - run DP once per stroke to get keep-zoom bytes, and record stroke length and visibility zoom as whole-feature facts;
   - cut into cells and levels with straddle entries.
2. **Store:** the line column set gains `range_start: u32`, `range_tuple: u32` and a per-release tuple dictionary. Nothing else is new.
3. **Bake**, per tile and line layer:
   - select class runs;
   - filter vertices by keep-zoom;
   - drop strokes below the min size;
   - project tuples to profile attributes for z;
   - coalesce, absorbing sub-min runs;
   - emit runs, with boundaries interpolated on the simplified line;
   - clip and encode;
   - sort by (`level`, structure) if the profile asks.

**Cost** [M+R]: store about −10% on the road layer and about −1% on waterways. Ingest adds one sort of 2 ends per segment (13 M in Turkey, ~0.7 G on the planet) and one DP pass, about 1.4 vertex-visits per vertex. Code: stroke building (~250 lines) replaces bake line merge (400-700 lines).

**Map quality** [M]:
- Low-zoom motorway and trunk are about 93% present at z6 instead of 49%.
- Primary is 98% at z9 instead of 76%.
- Bridges and tunnels are correct everywhere (+58 k in Turkey).
- Junctions are within 0.1 px at every zoom.

**Weakest point:**
- Profile-blind levels carry minor road classes, about 7 M road vertices in levels 0..8 for Turkey, 80% of them classes not shown there.
- Second: coordinate joins are blind to grade separation, which is unmeasured.
- Third: the 60° pairing rule is a judgement.

**Better ideas found:**
1. Run coalescing replaces bake-time line merging entirely.
2. "Absorb, don't drop" for sub-pixel runs.
3. No connector table is needed for cartography at all.
4. Fix the bridge loss now in the current Planetiler profile: evaluate structure per `between` range. It is a cheap win before the new engine exists.

**Measurements that would settle it (proposed, not run):**
- **R1 Visual A/B (~10 CPU-min with a prototype):** Turkey at z6-10, today's archive against class strokes. Count gaps over 1 px along motorway and trunk.
- **R2 Grade separation (needs a re-stage of Turkey segments with `connectors` and `level_rules`, a download decision):**
  - Count coordinate joins whose two ends do not share a connector id or differ in `level` at the join.
  - Report the `level_rules` and `subclass_rules` density and their cut points.
- **R3 Road levels with class split (part of 23's L1, ~5 CPU-min):** kept vertices and bytes per level and class for P = 6..10, with and without a class floor.
- **R4 Junction drift (~2 CPU-min):** per zoom, junctions where the meeting stroke is visible but the junction vertex is dropped. Measure the maximum offset in px, and the anchor cost at tolerances 0.25-1 px.
- **R5 Pairing sensitivity (~2 CPU-min):** thresholds 30/45/60/90°. Report stroke counts and visible length at z6-9, with a visual sample of motorway interchanges.
- **R6 Planet stroke assembly:** the size of the end sort, the longest strokes (the per-feature memory bound) and the cross-cell stroke share.
- **R7 `between` mapping error (~1 CPU-min):** geodesic against cos-scaled fraction, giving the maximum offset in metres over Turkey's 172 k cut points.

## 9. For the parallel ingest/store study

- Line types need a **global step before the cell cut**: sort ends by coordinate, pair them, walk strokes. That is one external sort of 2 records per segment.
- DP and keep-zoom run per stroke on whole geometry, then the cut follows. Strokes may span hundreds of km (rail 900 km, rivers 761 km).
- Project `level_rules`, `subclass_rules`, `road_flags`, `rail_flags`, `names.rules` and `between`. Today's extract lacks the first two.
- **`connectors` and the connector type need not be ingested.**
- The store adds a range column pair and a tuple dictionary per line type. Features are strokes, not segments.
