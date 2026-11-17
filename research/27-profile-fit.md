# 27 - Does today's profile fit a store with fixed limits?

Question: would `OvertureProfile.java` show the same things on a store that fixes a few limits at ingest (tolerance floor, size floors, class floor table, point quota, strokes, attribute superset)?

Sources. `P:n` is a line of `/Users/moguzy/Projects/GreenMenu/services/map/pipeline/planetiler/src/main/java/OvertureProfile.java`. `M:n` is a line of `Main.java` in the same folder. `06:n`, `24:n`, `26:n` are lines of the research files of that number. Planetiler defaults are taken from 06 (marked [V] there, verified in a Planetiler clone), not re-read. Nothing was run or measured.

## 1. Verdict

**Works with changes.** No rule is in DOES NOT FIT. Two rules are in FITS ONLY WITH A CHANGE. Both are small, and neither needs a finer limit. Tolerance, the size floors and the point quota all equal what the profile already uses.

| Class | Count (rules at zooms 0-9) | Count (rules above 9) |
|---|---|---|
| FITS | 18 | 4 |
| FITS ONLY WITH A CHANGE | 2 (R3, R8) | 0 |
| DOES NOT FIT | 0 | 0 |

Natural Earth is not counted (section 4). R8 also acts above zoom 9.

## 2. Rules that decide what appears at zooms 0-9

"Floor" is the class-floor value the profile needs. A floor of 10 or more means base only. A floor from P+1 up behaves the same, so the table may store the profile value as is.

| # | Rule | Where | Class | Floor / what it needs |
|---|---|---|---|---|
| R1 | Water polygon: subtype maps to a class, unmapped subtypes dropped, min zoom 4 | P:180-187, 227-239 | FITS | water polygon, every mapped subtype (ocean/sea, river, stream, lake, reservoir, canal, pond, spring/water/wastewater): 4 |
| R2 | Water polygon `name` attribute, min zoom by whole-feature area (z9 at 1 km2 and up, then 12, 14, 16) | P:188-190, 257-268 | FITS | Needs the geodesic area m2 fact, which exists (24:44). Name must be in the superset. Only the z9 step falls in 0-9. |
| R3 | Waterway lines: river 8, canal 11, stream 13, other subtypes dropped | P:201-209, 218-225 | FITS ONLY WITH A CHANGE | Floors river 8, canal 11, stream 13. Water polygons and water lines share one Overture type and one subtype vocabulary, with different floors (polygon river 4, line river 8). A key of (type, class) forces one value. Taking the minimum (4) is not wrong, but it files every stream and canal line into levels 4-9 for nothing. Change: key the floor by (type, geometry kind, subtype). |
| R4 | Landcover: five subtypes kept (forest, grass, wetland, sand, shrub), min zoom 7 | P:246-253, 270-279 | FITS | land, those five subtypes: 7 |
| R5 | Landuse min zoom 10 | P:293-295 | FITS | land_use, every kept subtype: 10 (base only). Nothing below 10. |
| R6 | Road class to min zoom | P:365-372, 440-466 | FITS | segment: motorway 6, trunk 6, primary 9, secondary 12, tertiary 12, residential and unclassified 14, living_street 14, pedestrian 14, service 15, steps 15, footway 15 |
| R7 | Road drops: classes not mapped (track, path, cycleway, ferry, unknown) and subclass in parking_aisle, driveway, alley, sidewalk, crosswalk | P:343-346, 365-368, 39-40 | FITS | Show-fewer only. Unmapped classes have floor "never". Dropping a subclass drops a range of a stroke at bake. Those subclasses only occur on service and below, which are at 15. |
| R8 | Road `structure` attribute: bridge or tunnel read from `road_flags` rules without `between` only, bridge wins. Same for rail with `rail_flags`. | P:384-421, 374-377, 352-355 | FITS ONLY WITH A CHANGE | Applies at every zoom including motorway at z6. The store keeps `between` flags as ranges (24:45). A flag on a whole segment becomes a range over that segment of the stroke, so it looks the same as a `between` flag. The profile ignores `between` flags (P:402-404). Without a distinction the map would show bridges the profile does not show today. Change: the superset holds the whole-segment flags apart from the `between` flags, or holds a derived `structure` computed with this rule. |
| R9 | Road attributes: `class`, `subclass`, `name` from z14 | P:373, 378-380, 423-427 | FITS | Superset attributes. The name attribute does not exist below 14, so below 14 equal neighbours join. |
| R10 | Rail (subtype rail or class in rail, subway, light_rail, tram, monorail, funicular): layer `transit`, min zoom 11 | P:348-355, 30-31 | FITS | segment rail classes: 11 (base only) |
| R11 | Borders: only country and region kept, country 0, region 4 | P:468-478, 561-578 | FITS | division_boundary: country 0, region 4. Others never. Borders come only from `division_boundary` lines (06:17). |
| R12 | Division points: subtype must be country, region, locality or neighborhood, and must have a name | P:481-490 | FITS | Show-fewer. Name check is a bake filter. |
| R13 | Fixed label min zoom: country 2, region 5, neighborhood 13 | P:529-536 | FITS | division point: country 2, region 5, neighborhood 13 |
| R14 | Locality min zoom from `cartography.prominence` (90 gives 4, 80 gives 6, 70 gives 7, 55 gives 8, 40 gives 9, 25 gives 10, else 12) | P:539-546, 548-554 | FITS | Class floor = the lowest value, 4. The prominence steps are a per-feature "show later" on a superset attribute. Point rank is (prominence, population, id) (24:126), the same order, so a point the profile shows is never ranked out. Quota is per (type, subtype) (24:126), which keeps countries and regions (prominence 0) from being crowded out (24:128). |
| R15 | Label sort key: country 0, region 1, others by prominence | P:497, 520-526 | FITS | A bake-time sort key on the points the level holds (23:89). The store rank is only the thinning order. |
| R16 | Label grid: 64 px, limit 4 (neighborhood 96 px, limit 2), up to z14 | P:498-502 | FITS | Bake rule on the points present. The store keeps up to 16 per subtype per 64 px cell, which is at least the profile's 4. Neighborhoods start at 13, above the thinning ceiling T, so all points are present. |
| R17 | Division attributes: `prominence`, `population`, `capital` (non-empty `capital_of_divisions`), `name:en` | P:503-513, 556-559, 844-861 | FITS | Superset must hold cartography.prominence, population, capital_of_divisions, names.primary, names.common.en. |
| R18 | Line merge for roads, waterways, transit: (minLength 0.5, tolerance 0.1, buffer 4) | P:891-892; 06:20 | FITS | Replaced by strokes and spans. Not "unchanged": at low zoom today's per-segment 1 px test drops 93.5% of Turkish motorway and trunk segments (23:13), where a stroke test keeps the long road. This is the intended change and shows more, not less. The 0.1 tolerance equals the floor. |
| R19 | Polygon merge for water, landuse, landcover, earth: (minArea 1, minHoleArea 1, minDist 0.5, buffer 0.5) | P:893-894; 06:20 | FITS | Bake combine. The 1 px2 per-ring floor equals Planetiler's default pre-merge test (06:14, 24:126). The closing distance is in 26:188. Whether the bake also applies minArea and minHoleArea after the union is not stated in 26 (not determined). |
| R20 | Planetiler defaults used by the profile: simplify 0.1 px below the max zoom and 0.0625 at the max zoom; min feature size 1 px and 0.0625 at the max zoom; points forced to 0 | 06:13-14 | FITS | Equal to the engine floors (26:155). Nothing finer is asked. |

## 3. Rules that matter above zoom 9

| # | Rule | Where | Class | Note |
|---|---|---|---|---|
| A1 | Buildings: drop above 300,000 m2 and below 2 m2; min zoom 14 at 400 m2 and up, else 15; `setMinPixelSize(0.6)` | P:42-44, 592-603, 617-625 | FITS | Needs the area m2 fact. The 0.6 px is only effective at z14 (06:18). A 400 m2 building is at least about 4 px2 at z14, so the 1 px floor never binds. Floor: building 14. |
| A2 | Landuse `name` min zoom by area (11, 13, 14, 15) | P:296-299, 304-315 | FITS | Area fact. |
| A3 | `transit_stations`: allowlist of leaves, min zoom 12. `civic_landmarks`: allowlist, min zoom 13, sort key `civicRank`, grid (15, 64 px, limit 6), `name` required, script-versus-country check | P:46-47, 662-707, 652-655, 709-720, 800-807 | FITS | Floors: place transit leaves 12, civic leaves 13, any other leaf never. From zoom T up every point is present (26:299), so thinning never hides one. Superset needs taxonomy.primary, addresses[].country and names. Note that `gm.allowlistPath` can replace the allowlists at run time (P:50-69), so the leaf table is not fixed by the source. |
| A4 | Border, road and polygon attributes at z10-15 | P:373-380 | FITS | Covered by R8 and R9. |

What the limits would still block above 9: nothing found for tolerance (0.1 and 0.0625 equal the profile) or stroke joining (strokes are of one class and the profile merges only equal attributes, so spans give the same lines). The attribute superset is the one real hook: R8 needs the whole-segment-versus-`between` split, and the other attributes in the lists above must be in it.

## 4. Layers from Natural Earth at zooms 0-7 (listed, not judged)

- `earth`, class `land`, from `natural_earth_land_110m` for zooms 0-4 and `natural_earth_land_50m` for zooms 5-7 (P:155-156, 162-173; M:46-56). `setMinPixelSizeBelowZoom(7, 1.0)` equals the default (06:19). No `earth` above zoom 7 (P:156), and a missing file means no land below z8 (M:50-52).
- No other layer reads Natural Earth. The `earth` layer also goes through the polygon merge (P:893).

## 5. The class-floor table the profile implies

Floor is the earliest zoom the profile shows the class. Anything of 10 or more is base only.

| Overture type | Class or subtype | Floor |
|---|---|---|
| water (polygon) | ocean/sea, river, stream, lake, reservoir, canal, pond, spring/water/wastewater | 4 |
| water (line) | river / canal / stream | 8 / 11 / 13 |
| land | forest, grass, wetland, sand, shrub | 7 |
| land_use | park, cemetery, recreation, winter_sports, golf, pedestrian, protected, managed with class grass, horticulture with class garden | 10 |
| segment | motorway, trunk | 6 |
| segment | primary | 9 |
| segment | secondary, tertiary | 12 |
| segment | residential, unclassified, living_street, pedestrian | 14 |
| segment | service, steps, footway | 15 |
| segment | rail, subway, light_rail, tram, monorail, funicular (subtype rail) | 11 |
| division_boundary | country / region | 0 / 4 |
| division (point) | country / region / locality / neighborhood | 2 / 5 / 4 / 13 (locality 4 is the minimum over prominence) |
| building | all | 14 |
| place | transit leaves / civic leaves | 12 / 13 |

Class key for segments is class, else subtype, else type (P:336-339). A null class is treated as the subtype, so rail with no class lands in rail.

## 6. What could not be determined

- Which side of 9 and 10 P falls on. Floors 9 (primary roads, prominence 40-54 localities) are in a level if P is 9, and base only if P is 8.
- Whether the bake applies `minArea` and `minHoleArea` after union (R19).
- Whether the engine's geodesic area m2 (24:44) matches Planetiler's `areaMeters()` closely enough that no feature crosses a threshold (1e6, 1e5, 1e4 m2 for water names; 2 and 400 m2 for buildings). Not compared.
- Whether the rank (prominence, population, id) keeps every profile-visible locality in the top 16 per subtype per cell outside Turkey. It was measured on Turkey only (24:127, 26:300).
- Whether an unnamed point can take a quota slot ahead of a named one, since the profile drops unnamed points (P:487-490) and the store rank does not know names. Not measured.
- Ties in the profile's sort key for countries and regions (all 0 and all 1), where Planetiler's tie order is not in the source read.
- Whether Planetiler's default line min size acts per segment or after merge. 06:14 says "Lines: length"; the 93.5% figure (23:13) implies per segment.
