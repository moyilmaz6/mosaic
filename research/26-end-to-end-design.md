# 26 - The whole pipeline as one design

This report puts the studies 01 to 25 together into one pipeline, from an Overture release to a tile on a screen. It checks that each stage hands the next exactly what it needs, gives every concept one name, lists the places where the studies do not fit, and says what can be removed now that the whole is visible. It is a design report: concepts, data, contracts and invariants. It contains no code and no file layouts.

It can be read without the earlier studies. Where a number or a rule comes from one of them, the study is named.

**Tags.** **[M n]** measured in study n. **[S n]** taken from study n, where it is that study's reasoning or estimate, not a measurement. **[R]** my own reasoning in this report. Nothing was measured for this report.

---

## 0. Overview

### 0.1 The pipeline in one picture

```
Overture release (GeoParquet files)
   |
   |  INGEST, once per release:   plan -> map -> strokes -> merge -> derive
   v
STORE   base level 13, low levels 0..P, interior nodes, cell hashes, manifest
   |
   |  BAKE:   plan -> work items -> for every unit (one layer of one tile):
   |             key -> found in cache: copy bytes
   |                 -> not found: select -> geometry -> combine -> order -> encode
   v
ITEM OUTPUTS   tile bytes, directory entries, sidecar of keys
   |
   |  JOIN, two passes
   v
ARCHIVE   one PMTiles v3 file of MLT tiles, plus its sidecar
   |          \
   |           `--> is the cache of the next bake
   v
object storage -> tile service (range reads, gzip passed through) -> MapLibre
```

### 0.2 The design in ten sentences

1. The world is one quadtree of squares, called **nodes**, ordered along the Hilbert curve. A store cell, a tile, a work item and the interior of a big polygon are all nodes, so every stage speaks the same address.
2. **Ingest** reads each Overture feature whole, exactly once. It computes everything that needs the whole feature: its size, its tie-break key, and for every vertex a **keep-zoom**, the zoom from which that vertex is present. Then it cuts the feature into **pieces**, one per store cell.
3. Line features (roads, rail, rivers, borders) are first joined end to end into **strokes** of one class, so that simplification and the "too small to show" test see a whole road and not 120 m fragments.
4. The **store** holds the pieces in cells of zoom 13 (the base), plus a short stack of **low levels** 0..P that hold only what is present at each low zoom. A level is a filter of the base, never new information.
5. The store does not know the profile. It knows only data and a few engine constants (**floors**) written in its manifest.
6. The **bake** is one function applied to one **unit**: one layer of one tile. The function reads the cells under the tile plus a small margin, selects features by the profile, filters vertices by keep-zoom, clips, combines (polygon union, line spans or label grid) and encodes.
7. No geometry is simplified at bake time, no lines are merged at bake time, and no tile depends on another tile. Therefore a tile is the same bytes whatever the memory, thread count or grouping.
8. Each unit is compressed on its own, so the bytes of a unit in the archive are also the cache entry for that unit. A re-bake computes a **key** per unit and copies the old bytes when the key is unchanged.
9. Work is split into **work items** by a planner that only looks at a memory budget. Items are independent; an item is done when its output exists.
10. A two-pass **join** turns item outputs into the archive, and the result does not depend on how the work was split.

### 0.3 What this report changes

The studies compose, with the corrections below. Each is argued in section 3 or 4.

| Change | Against | Why |
|---|---|---|
| The pinned-simplification rule in the decided design must be formally retired | decided design | Every study from 18 on replaces it with keep-zooms; the two cannot both hold (S1) |
| Points carry a keep-zoom in the base, with a thinning ceiling | 24 | Otherwise tiles differ with the level setting P (S3) |
| The margin is the layer's buffer plus the simplification tolerance | 09, 24 | It turns an accepted 0.1 px error into an exact rule (S4) |
| "Absorb short runs" on lines is deleted | 25 | It has no definition that a single tile can evaluate (S6) |
| Repair is the union of one piece; a fill is defined by its result | 14, 22 | One engine and one definition instead of two each (X2, X3) |
| The low levels get a class floor in the same floor table | 23, 24, 25 | It removes the weakest point all three studies name, pending one census (S5) |
| Resume, cache and viewer session are one mechanism | 20, 22 | All three are "a set of item outputs looked up by key" (X6) |
| No GPU stage, and no interface reserved for one | 05, 13 | The stage a GPU could take no longer exists in the bake (D7) |

### 0.4 The decisions that wait for the owner, in order

1. Retire pinned simplification; adopt keep-zooms (blocks the store).
2. Accept that the store fixes part of the map (floors, stroke rules, class floors).
3. Accept the store as the only copy of a release, and fix the attribute set it keeps.
4. Choose how a non-zero closing distance is implemented in the merge.
5. Delete short-span absorption on lines.
6. Gzip per layer as the archive form.
7. No GPU stage.
8. Keep a planet store in object storage and cut cities from it.

Section 5 gives options, recommendation and the cost of waiting for each.

### 0.5 The largest risk

**No tile has ever been baked from this store.** The whole design rests on one chain of claims: a tile rebuilt from pieces, staircases, keep-zooms and interior nodes is exactly the tile that would be computed from the whole features; and the same tile comes out of a low level as out of the base. Each link was measured or reasoned separately (18, 24). The chain as a whole exists only on paper [R]. If it holds, determinism, the low levels, the cache and distribution all follow. If it does not, they all fail together. It is cheap to test early (build step 2 in section 7), so it should be tested before anything else is polished.

---

## 1. Core concepts

Each concept has one name here. The last column lists the names the studies used for the same thing.

| Concept | Definition | Replaces |
|---|---|---|
| **Node** | A square of the Web Mercator quadtree, addressed (zoom, x, y). Nodes of one zoom are ordered along the Hilbert curve, which is also the PMTiles tile order [M 09, checked exhaustively]. The children of a node are contiguous in that order at every deeper zoom. | block, quadtree cell, tile address, level cell |
| **Extent** | The set of nodes a store or a bake covers: the planet, or the nodes over a city. | coverage, bounds, bbox (for the area being processed) |
| **Level, cell, base** | A *level* is a zoom at which the store holds content. A *cell* is a node at a stored level, with its content. The *base* is level 13 and holds everything. The *low levels* 0..P (P about 8) hold only what is present at that zoom. | store cell, block store cell, generalization level, pyramid level |
| **Feature, part, class** | A *feature* is one Overture row, or one stroke. A *part* is one ring, one line or one point of it. Its *class* is the store's category code for that Overture type (subtype and class). Class is used for five things: the order inside a cell, stroke joining, the class floor, the per-cell class list, and profile selection. | row, feature; ring, part; class code, subtype, merge class, chain key, (type, subtype) |
| **Fact** | A value computed once at ingest from the whole feature and never recomputed: geodesic area, length, the planar size of each part, the id, the tie-break key. | whole-feature scalars, ingest scalars, size class, bbox |
| **Keep-zoom** | The zoom from which a thing is present. Every vertex has one (from one Douglas-Peucker pass over the whole part). Every point has one (from rank thinning). Every part has one, derived from its size fact. It is stored in steps of 1/16 zoom. **Presence rule: a thing is present at zoom z when its keep-zoom is at most z.** | keep byte, importance, straddle zoom, visibility zoom, alive mask, size-class prefix, level membership, thinning rank |
| **Floor** | An engine constant in the store manifest that bounds what a profile may ask: finest tolerance, smallest visible size, point quota, lowest zoom per class. A profile may be stricter than a floor, never looser. | tolerance schedule, visibility floor, min pixel size default, class floor |
| **Piece, staircase** | A *piece* is the portion of one part stored in one cell: the vertices of every segment that touches the cell, in order. At each cut end it also carries a *staircase*: the vertices beyond that end whose keep-zoom is lower than that of every vertex nearer to the cell. The staircase lets a tile find, for any zoom, the nearest kept vertex outside the cell without reading another cell. No vertex is moved or added by cutting. | piece, cut piece, run (of vertices), one-segment overlap, straddle entries |
| **Interior node** | A node that lies wholly inside one polygon and touches none of its boundary. Stored as one small record at the node's own level in place of geometry. Only maximal nodes are stored. | full cell, full run, interior coverage, coverage record, coverage node, corner bit |
| **Stroke, range, span** | A *stroke* is a line feature made at ingest by joining lines of one class end to end. A *range* is a stretch of a stroke with one set of the remaining attributes (name, bridge, tunnel, level). A *span* is made at bake time: neighbouring ranges whose attributes are equal after the profile has picked the attributes for that zoom. | chain, class stroke; range record; run (of attributes), merged line |
| **Work item** | A node and a start zoom. The item bakes every tile inside the node from the start zoom down to zoom 15. | block (as unit of work), item, shard |
| **Read region, margin** | The *read region* of a unit is its tile grown by the *margin*. The margin of a layer at a zoom is its clip buffer plus the simplification tolerance. A unit reads the cells that touch its read region, and the interior-node records of their ancestors. | halo, margin, buffer neighbours |
| **Unit, fill** | A *unit* is one layer of one tile. It is the unit of computation, of compression and of caching. A *fill* is a unit whose geometry is exactly the tile square. | (tile, layer), tile-layer, layer frame, layer segment; fill tile, filled tile, pure fill |
| **Effective rule, key** | The *effective rule* is the profile evaluated for one layer at one zoom, after the floors are applied: which classes are in, which attributes are active, the numbers that apply. The *key* of a unit is a hash of its effective rule, the content hashes of the cells it reads, and the engine build. | effective-rule projection, memo key, cache key |
| **Item output, archive, run** | An *item output* is what one work item writes: tile bytes, directory entries and sidecar rows (one key per computed unit). The *archive* is the join of all item outputs. A *run* is one directory entry that stands for consecutive identical tiles. | per-zoom blobs, spill, memo, sidecar |

Two rules tie the concepts together.

- **Presence rule.** Whether anything is in a tile at zoom z is decided by comparing a stored number with z. A low level L is the set of things whose keep-zoom is at most L. So a level adds no information, and choosing P changes speed and never bytes.
- **Locality rule.** Every value in a tile is either a fact fixed at ingest, or is computed from store content inside the tile's read region [S 09]. No unit reads another unit's output. This is what makes tiles independent of grouping, threads, memory and machine.

---

## 2. The pipeline, stage by stage

### 2.1 Ingest

Ingest runs once per Overture release. It is the only place that knows Parquet, and the only place the Apache `parquet` crate is used. It has five passes [S 24]. All five use one external sort, and all are split into work that fits a memory budget. A city ingest is the same passes over fewer files.

| Pass | Takes in | Does | Hands on | Guarantees |
|---|---|---|---|---|
| **Plan** | The release index (file bounding boxes), file footers, the extent | Chooses files, row groups and columns. Sizes the work to the memory budget. | A plan file | The plan depends on the release, the extent and the engine constants only. |
| **Map** | Column chunks, read by range request and discarded after decoding | Decodes each feature whole. Projects to 32-bit integer world coordinates. Normalises ring direction. Computes the facts. For polygons and points: computes vertex keep-zooms, cuts into pieces with staircases, finds interior nodes. For lines: hands the whole line to the strokes pass. | Sorted runs of pieces, keyed by cell; line records keyed by join cell | Everything written is a function of one whole feature. Cutting moves and adds no vertex. |
| **Strokes** | All line records of one zoom-8 join cell | Removes duplicates by id. Inserts a vertex at every place where an attribute changes part-way along a line. Joins ends that share a coordinate and a class (two ends: join; more: the straightest pair, under 60 degrees, ties by id). Turns the other attributes into ranges. Computes keep-zooms once per stroke. Cuts into pieces. | Sorted runs of stroke pieces, same key as the map pass | A stroke depends only on the lines that start in its join cell, so memory is bounded and a city store has the same strokes as the planet store [S 24]. |
| **Merge** | All runs | Merges the runs. Per cell: removes duplicate features by id, orders by (class, fine Hilbert position, id), copies into the cell every feature row and string it refers to. | The base level | A cell is self-contained: one range read per column gives everything a tile needs from it. Cell content depends only on the features that touch the cell. |
| **Derive** | The base level, read once in Hilbert order | Computes point keep-zooms by rank thinning. Builds the low levels by filtering the base. Computes per-cell statistics, class lists and content hashes, and their parents up the quadtree. | Low levels, summaries, index, manifest | A level is exactly the base filtered by keep-zoom and class floor and re-cut at its own grid. Derive can be re-run alone when a floor or P changes, without touching Parquet. |

Notes that matter for the contracts.

- **Keep-zooms for vertices.** Douglas-Peucker splits a line at its farthest vertex, and that vertex is the same for every tolerance. So one pass per part gives each vertex an importance, and "kept at zoom z" is a threshold on it. This is exact: the filter gives the same vertices as running Douglas-Peucker at that zoom, on every one of 100+ test rows [M 18]. The byte is stored in 1/16-zoom steps, so a profile can choose any tolerance at or above the floor and still get exact results [S 23].
- **Keep-zooms for points.** A point's keep-zoom is the lowest zoom at which it is among the best K points of its class in its cell of a fixed world grid (K = 16, grid 64 px). With that quota per class, no place label the current profile shows at zooms 2 to 9 is lost in Turkey [M 24]. The value is capped at the **thinning ceiling** T (default P + 1): from zoom T every point is present. See S3.
- **Keep-zooms for parts.** A polygon ring is present from the zoom at which its area reaches the size floor, a stroke from the zoom at which its length does. Both are facts, so no stage after ingest needs the whole feature to decide.
- **Interior nodes.** They are found on the original geometry, one scanline per level, at a cost that follows the boundary and not the area [M 10]. One Antarctic polygon has 19.5 million covered base cells and about 31,000 maximal nodes [M 10]; this is why interiors are stored as nodes and not per cell.
- **What is not in the store** [S 24]: bounding boxes, ring-closing vertices, vertices never kept even at zoom 15, connectors, and anything derived from the profile.

**Evidence.** The cut and the interior count are measured on the largest polygons that could be found (up to 1.07 M vertices, a few tens of milliseconds each) [M 10]. Decode, project, cut and write of Paris took 0.44 s on 10 threads [M 10]; that covers about half of the map pass and none of the others [S 24]. Stroke joining is measured for map quality on Turkey: motorway and trunk length present at zoom 6 rises from 49% to 92.6% [M 25]. Everything about the cost of the sort, the strokes pass, the levels and the hashes is an estimate [S 24].

### 2.2 The store

The store is a set of memory-mapped column files per Overture type, one index over (level, cell, type), one summary per cell and one manifest.

| Part | Content |
|---|---|
| **Base (level 13)** | Every feature, with vertices kept at the zoom-15 floor, as pieces per cell. For lines, the ranges and attribute tuples of each stroke piece. |
| **Low levels 0..P** | The same format. Level L holds the parts whose keep-zoom is at most L, with only the vertices whose keep-zoom is at most L, cut at the level-L grid. A cell at level L is the size of one zoom-L tile. |
| **Interior nodes** | One record per maximal node, stored in the cell of that node at its own level. Levels P+1 to 12 hold nothing else. |
| **Feature rows** | Facts and an engine-defined superset of attributes, with typed columns. Copied into every cell that holds a piece of the feature. |
| **Summary per cell** | Counts, the list of classes present, a content hash, and a hash that also covers the cell's children. The top hash names the store. |
| **Manifest** | Release and source files; engine build; the constants. |

The constants in the manifest fall into two kinds, and the difference matters.

| Kind | Constants | Changing one |
|---|---|---|
| **Speed only** | Base cell level (13), P | Changes read sizes and store bytes, never a tile. Re-run derive (P) or ingest (cell level). |
| **Part of the map** | Tolerance floor (0.1 px; 0.0625 px at zoom 15), size floors (1 px; 1/16 px at zoom 15), point quota K and grid, thinning ceiling T, class floor table, the join grid (zoom 8) and pairing angle for strokes, the attribute superset | Changes tiles. Floors, quota, T and class floors need a derive re-run (minutes). Stroke rules and attributes need a re-ingest of the types concerned. |

**Invariants of the store.**

1. **Profile independence.** No byte of the store depends on the profile file. A profile edit never invalidates the store.
2. **Presence rule**, as in section 1. In particular: a tile baked from level z is byte-identical to the same tile baked from the base.
3. **Bounded reads.** A unit reads a named, bounded set of cells: those touching its read region at its read level, plus the interior-node records of their ancestors. The read level is z itself when level z is stored, and the base otherwise.
4. **Piece rule.** A cell holds a piece of a part exactly where the original boundary of the part touches the cell, at every level [S 24]. Where it holds none, the interior nodes decide whether the cell is inside.
5. **Same layout at any size.** A city store is the same files over fewer cells.

**Size.** About 270 GB for the planet with today's 8 Overture types, in a range of 240 to 320 GB [S 24]. The keep-zoom byte costs about 24 GB, the low levels 15 to 25 GB, and dropping the bounding box and closing vertices pays for both [S 24]. These numbers rest on Paris encoding rates and on vertex counts inferred from Parquet sizes, so they carry plus or minus 30% on the polygon types [S 24].

### 2.3 The bake

The bake turns a store and a profile into item outputs.

**Profile.** A TOML file of plain values: layers, class tables, zoom ranges, attributes with their own minimum zooms, buffers, tolerance factors, sizes, merge distances, label grids, sort keys, compression level. Logic that is not a table (name cleaning, script checks) is Rust and is covered by the engine build id. At the start of a bake the profile is turned into the **effective rule** for every (layer, zoom), with the store floors already applied.

**Plan.** The planner starts from (the whole extent, zoom 0) and uses the per-cell statistics [S 09]:

- if the estimated working set of (node, start zoom to 15) fits the per-thread budget, it is one work item;
- otherwise, if the node is larger than one tile of the start zoom, split the node in four;
- otherwise emit the single tile as an item and continue with the four children at the next zoom.

Every tile belongs to exactly one item. Open sea becomes a few huge items and a dense city becomes single-tile items for a few zooms and whole-subtree items below. The plan depends on store statistics, profile and budget; the tiles do not.

**The unit function.** For one layer of one tile:

| Step | What happens | Contract |
|---|---|---|
| **Key** | Hash the effective rule (restricted to the classes present in the cells read), the content hashes of those cells, and the engine build. Look the key up in the cache. On a hit, copy the bytes and stop. | A hit returns exactly the bytes a computation would produce. |
| **Select** | From the cells of the read region, take the class ranges the rule includes. Drop parts whose keep-zoom (from the size fact) is above z. Apply per-feature rules on facts and attributes. | Uses only classes, facts and attributes. No geometry yet. |
| **Geometry** | Join the pieces of each part along the part. Keep vertices with keep-zoom at most z, plus one staircase vertex at each open end. Clip to the tile plus buffer. Close clipped polygon boundaries along the clip square by ring direction; where no boundary crosses the square, the interior nodes decide. Snap to the tile grid, which is aligned to the world, so neighbouring tiles snap a shared point identically. Check validity. | The result equals: simplify the whole feature at zoom z, then clip. No simplification runs here. |
| **Combine** | By geometry kind. **Polygons** of a layer that merges: group by output attributes, cancel twin segments, union what touches or overlaps, with the layer's closing distance at this zoom. A single invalid polygon goes through the same union on its own. **Lines:** map each range to the attributes active at z and join equal neighbours into spans. **Points:** apply the layer's label grid. | Depends only on what is inside the tile plus buffer. |
| **Order** | Sort by the layer's sort key, then by the tie-break fact. | No order ever depends on storage or arrival order. |
| **Encode** | Section 2.4. | |

**Work follows the boundary.** Inside an item, tiles are visited by descending the quadtree. A node with no pieces of the selected classes inside the node plus margin produces the same fill, or nothing, for every tile under it at every remaining zoom. It is emitted as runs and not descended. So the cost of a bake follows the amount of boundary and never the area. This is not an optimisation that can be left for later: a sample of giant polygons has a billion fill tiles against 5.5 million tiles with content [M 13].

**What the bake does not do**, compared with Planetiler and with the earlier studies: it does not decode Parquet, does not simplify, does not merge lines, does not sort features by tile on disk, and does not test whether a feature is large.

**Invariants of the bake.**

1. A unit is a pure function of the cells it reads, its effective rule and the engine build.
2. Tiles are byte-identical for any memory budget, thread count, plan, store location and value of P.
3. An item is done when its output exists. Re-running it writes the same bytes.

**Evidence.** The cost centres of Planetiler were polygon merge (45% of CPU on Turkey) and snap-and-repair (19%) [M 17]. The decided merge method costs about 35 CPU-seconds on Turkey against 639 for Planetiler's merge step, and 59 to 69% of pieces in the merged layers are isolated and pass through [M 21]. Overture polygons are almost all valid at source (4 invalid of 1.79 million); a careless clip is what makes invalid pieces (5.6% of clipped pieces), and a validity check costs 0.15 microseconds a piece [M 14]. Clip and simplify of all of Paris took 0.1 s on 10 cores in an earlier kernel that worked on whole features [M 13]; the kernel designed here reads pieces and has not been built.

### 2.4 Encode

A computed unit is a set of flat columns: features in final order, offsets from feature to rings to vertices, tile-local integer vertices, and one typed column per active attribute. The encoder writes these straight into MLT v1 streams with one fixed choice of encoding per stream [S 22]. It then compresses the layer as one self-contained deflate segment.

- **Contract in:** columns in final order, vertices snapped, rings unclosed and wound correctly.
- **Contract out:** the unit's bytes, their length and checksum.
- **Invariant:** the bytes depend on the columns and the compression level only. Dictionaries are built in order of first use.
- **Invariant:** a tile is a fixed gzip header, its layers' segments in profile order, and a fixed trailer. This is one ordinary gzip stream, so the bytes of a unit in the archive are the unit's cache entry, and a re-bake copies them without inflating [S 22].

The MLT specification says layers can be concatenated without re-encoding [S 22]. That the segmented gzip stream is accepted by every client we ship has not been tried.

### 2.5 Item outputs and the cache

A work item writes, by temp file and rename:

- the tile bytes, in tile order, with consecutive identical tiles collapsed and fill tiles left out;
- one directory entry per tile or run;
- the distinct fill tiles it used, by content hash;
- one sidecar row per computed unit: layer, key, where the unit's bytes are, length, checksum.

The **cache** is any set of item outputs: joined into an archive, or still separate. A lookup is (tile, layer) to key and bytes. The previous archive with its sidecar is the usual cache. The partial outputs of an interrupted run are a cache too, which is all that "resume" means. There is no cache directory, no eviction and no second format [S 20].

Fill units and empty units are not cached. They cost less to produce than to look up [R].

The sidecar is about 32 bytes per computed unit [S 22]. Turkey has 3.95 million layer-tiles [M 20], so its sidecar is of the order of 100 MB beside a 1.6 GB archive. The sidecar also holds every number the tile budget check needs (bytes per layer per tile), so no separate statistics file is required [R].

### 2.6 The join

Two sequential passes with bounded memory [S 22].

1. **Entries.** Read the items' entry lists in tile order. Merge a run across an item border when the tiles on both sides are identical. Place each distinct fill tile once and point later uses back to it. Assign offsets. Write the leaf directories.
2. **Bytes.** Write header, root directory, metadata, leaf directories and tile data in that order. Nothing is patched afterwards.

- **Invariant:** the archive bytes, not only the tiles, are independent of how the work was split.
- **Invariant:** the archive is clustered (tile data in tile order) and passes its own read-back check before it is renamed into place.

In Planetiler's Turkey archive, runs plus a table of fill tiles capture every duplicate there is: every shared tile is at most 512 bytes [M 22]. So no global table of tile hashes is needed.

### 2.7 Warm re-bake and live view

**Warm re-bake** is the cold bake with a non-empty cache. Nothing else differs. Most edits a designer makes (a zoom threshold, a class table, a label grid, one layer's attributes) change the effective rule of one layer at a few zooms, which is under 5% of the output by bytes on Turkey; a global tolerance or a building rule changes 25 to 50% [M 20, bytes as a stand-in for time]. After the changed units are recomputed, the join is a sequential copy.

**Live view** is the unit function called for the tiles on screen, by an HTTP front, with the same cache in front of it [S 20]. It is not a second engine. The owner has put the edit loop after the engine, so this report fixes only the property the engine must keep for it: one tile can be baked alone, from a one-tile work item, and gives the same bytes as in a full bake.

### 2.8 Serving

The archive is uploaded as one file. The existing tile service reads the directories and tiles by range request and passes the gzip bytes through unchanged [S 22]. Three things change outside the engine: the tile type in the archive is MLT, the styles declare the MLT encoding, and the service must accept both [S 22].

### 2.9 Three kinds of values

| Kind | Examples | May change tiles? |
|---|---|---|
| Resource settings | memory, threads, store location, plan | Never. Checked in CI by byte comparison. |
| Store constants | section 2.2 | The speed-only ones never; the others define the map and are in every key. |
| Profile values | the TOML | Yes, and exactly the units whose effective rule changes. |

### 2.10 The twelve layers on the one path

| Layer | Source | Kind | Combine step | Low zooms |
|---|---|---|---|---|
| earth (z0-7) | country land areas | polygon | union with closing | levels |
| water | water polygons | polygon | union | levels, many fills |
| landcover | land polygons | polygon | union (mostly true overlaps [M 21]) | levels |
| landuse | land-use polygons | polygon | union | levels |
| buildings | buildings | polygon | none; invalid ones repaired | not shown below z14 |
| roads | road segments | stroke | spans | levels |
| transit | rail segments | stroke | spans | levels |
| waterways | water lines | stroke | spans | levels |
| borders | boundary lines | stroke | spans | levels |
| place_labels | division points | point | label grid | point keep-zoom |
| civic_landmarks, transit_stations | place points | point | label grid | not shown below z12 |

No layer has a mechanism of its own. There are three geometry kinds, and each has one combine step. That split is in the nature of the data, not a special case.

---

## 3. Seams

A seam is a place where two studies do not fit, say the same thing twice, or leave something to nobody. Each has a resolution and a status: **clean** (resolved by reasoning), **measure** (resolved if a named measurement confirms it), or **open**.

### S1. Pinned simplification against keep-zooms. *Conflict with a decided item.*

- **What does not fit.** The decided design says simplification is pinned at tile-buffer lines so that results do not depend on grouping [S 09]. Studies 18, 23, 24 and 25 all assume the opposite: simplification happens once at ingest and the bake only filters. The pinned rule makes simplification differ from zoom to zoom in a way that cannot be precomputed [M 18], so the low levels and strokes cannot be built on it.
- **Resolution.** Retire the pinned rule. Its purpose, tiles independent of grouping, is met more strongly by a per-vertex number fixed at ingest. It also removes the 0.5 to 8% extra vertices the pinned rule added [M 18].
- **Status.** Clean, but it overturns a decision, so it is owner decision D1.

### S2. One address, several names.

- **What does not fit.** 09 has store cells and blocks. 23 makes a cell (level, x, y). 18 and 10 keep interiors as runs of cells; 24 as quadtree nodes. 20 has a Merkle quadtree; 23 has per-level hashes. 22 has tile ids. These are five views of one quadtree.
- **Resolution.** One concept, the node. A cell is a node with stored content, a tile a node with output, a work item a node with a start zoom, an interior a node inside a polygon. Each cell has two hashes: one over its own content, used by the units that read it, and one that also covers its children, used to name the store and to compare stores. A low-zoom unit is then invalidated only by changes present at its own zoom [S 23].
- **Status.** Clean. It also replaces the decided wording "full cells stored as runs" with interior nodes, which is the same information in aligned form.

### S3. Point thinning breaks "levels change speed, never bytes".

- **What does not fit.** 23 gives points a keep-zoom like vertices. 24 says thinning changes only which level a point is filed in, never the base. But then a tile at zoom 5 baked from the base (no low levels) sees every point, and the same tile baked from level 5 sees the thinned set. The identity that 23 and 24 both rely on fails for points.
- **Resolution.** The point's keep-zoom is stored in the base, written by the derive pass. To stop the store from hiding points at high zooms, where the profile filters much more finely than the store's class, the value is capped at a thinning ceiling T: from zoom T every point is present. T is its own constant with the one condition P < T, so P stays a speed-only choice.
- **Why not thin at every zoom.** At high zooms the store would keep 16 points per class per 64 px, ranked without knowing the profile's filters (name present, script check). It could then drop a point the profile wanted. The ceiling removes the question. Below T only division points are shown today, and for those the quota is measured safe [M 24].
- **Status.** Clean.

### S4. An accepted error that can be made exact.

- **What does not fit.** A simplified segment can cut the corner of a cell that the original boundary never touches. 24 accepts this as an error of at most the tolerance. 09 sets the margin to the buffer only.
- **Resolution.** Set the margin to buffer plus tolerance. Every point of a simplified segment lies within the tolerance of the original path [R: the original path between the two kept vertices stays inside a strip of that half-width around the segment and must cross every cross-section of it]. So any simplified segment that enters tile plus buffer has original boundary inside the read region, the piece rule guarantees a piece there, and its staircase supplies the segment's two ends. The result is exact, for 0.1 px more margin.
- **Status.** Clean by reasoning; confirmed or refuted by build step 2.

### S5. Low levels filed without knowing the profile. *The weakest point named by 23, 24 and 25.*

- **What does not fit.** Levels are filled by geometry alone, so they carry everything large enough to see. About 80% of the road strokes present at zoom 8 are classes the profile shows only from zoom 14, or never [M 25]. Polygons carry about three times the vertices the profile shows [S 23]. For points the quota is per class, and places have thousands of classes.
- **Resolution.** Add one column to the floor table that already exists: for each class, the lowest zoom at which it may appear. A level is then "keep-zoom at most L and class floor at most L". This is the same kind of constant as the size floor, lives in the same place, and is applied by the same filter in the derive pass. The default table ships with the engine and is set generously below the default profile. A profile that asks for a class below its floor gets a clear error naming the floor to change; changing it is a derive re-run, not an ingest.
- **What it costs.** The store is still independent of the profile file, but it is no longer independent of every conceivable profile. That was already true of the size floor.
- **Status.** Measure. A census of level sizes per class on Turkey (proposed as L1 in 23 and R3 in 25, 15 to 25 CPU-minutes) shows what the table saves and picks P. Nothing in the format waits on it.

### S6. Absorbing short spans has no local definition.

- **What does not fit.** 25 says a span shorter than the profile's minimum takes the attributes of its longer neighbour. A tile sees only its read region. On a motorway at zoom 6 one pixel is about 1.9 km, and bridges, tunnels and name changes follow each other more closely than that. Which neighbour finally absorbs a chain of short spans can depend on spans far outside the margin, so two neighbouring tiles could disagree [R]. 24 adds a second, different rule: the store folds ranges shorter than 1/16 px.
- **Resolution.** Delete absorption. Three existing mechanisms already cover what it was for.
  - Continuity: neighbouring spans share their boundary point, so nothing is ever punched out of a road.
  - Tiny spans: a span that collapses to one grid point when snapped is dropped, and its neighbours still meet. 1/16 px is exactly one grid unit, so 24's fold rule is this, and need not be a separate store rule.
  - Too many features at low zoom: the profile already has "attribute from zoom N". Leaving bridge and tunnel out below some zoom makes those ranges equal, and they join into one span.
- **Status.** Measure. Count road features per tile at zooms 6 to 12 on Turkey with and without the structure attribute (about 2 CPU-minutes). If the owner wants true absorption, it must be resolved at ingest on whole strokes with a fixed floor; it can never be a bake-time rule.

### S7. The closing distance has a policy but no mechanism.

- **What does not fit.** The decided merge is "cancel twins, then union, with a closing distance per zoom that is zero at high zooms". No study says how a non-zero distance is carried out. The two candidates are buffer-union-unbuffer with an owned offset routine (1 to 2 thousand lines [S 14]; 222 CPU-seconds on Turkey if used everywhere, almost all of it land cover [M 21]) and raster closing (400 to 600 lines, vertices on a quarter-pixel lattice, cheaper below zoom 13 and dearer above [M 21]).
- **Two facts the choice must respect** [R].
  - Closing cannot be dropped altogether. Neighbouring countries are simplified independently now that junction markers are gone (S8), so their shared border can open by up to twice the tolerance. The `earth` layer at zooms 0 to 7 is the union of countries, and it needs a closing distance of at least twice the tolerance or hairlines appear along borders.
  - Closing adds vertices (66.5 M in, 89.0 M out on Turkey with buffering [M 21]) and the bake has no simplifier any more. Either the extra vertices are accepted where the distance is non-zero, which is a small share of bytes at low zooms, or a simplifier returns to the bake for this one case. Accept them.
- **Resolution.** Offset, union, inverse offset inside the one union engine, used only where the profile's distance is above zero. An offset of zero is the identity, so it is still one method with a number.
- **Status.** Open until the owner has seen the picture: a side-by-side at zooms 6 to 13 of zero distance, buffered closing and raster closing (H2 in 19). This is decision D4.

### S8. Junction markers were dropped; three things depended on them.

- **What does not fit.** 19 and 23 use a per-vertex junction marker so that neighbours simplify identically. 24 drops it, because finding neighbours before simplification needs a second shuffle of the whole data. 23's `earth` and 25's junction rule were written with markers in mind.
- **Resolution.** Keep them dropped. The consequences are bounded and now stated: neighbouring polygons can drift by up to twice the tolerance (0.2 px), which the closing distance covers for `earth` (S7) and which is invisible elsewhere; a side road can sit up to 0.1 px off the through road, which is safe while the tolerance stays under half the thinnest line [S 25].
- **Status.** Clean, with one constraint to keep: closing distance for dissolved layers at least twice the tolerance.

### S9. Repair appears three times.

- **What does not fit.** 14 has a check and a separate repair call. 18 proposes repair at ingest by raising keep-zooms. 21's merge produces valid output by itself.
- **Resolution.** One engine. Every polygon is checked after clipping. A polygon that fails, or that touches or overlaps another with the same output attributes, goes through the union; a failing polygon alone is a union of one. Everything else passes untouched. A result that is still invalid is dropped and counted. Repair at ingest stays a later, optional refinement; it changes keep-zoom values, not the format [S 24].
- **Status.** Clean.

### S10. The kernel that was measured is not the kernel that is designed.

- **What does not fit.** The "0.1 s for Paris" figure and the GPU comparison [M 13] come from a kernel that reads whole features from flat arrays and simplifies at bake time. The designed kernel reads variable-length coordinates from pieces, joins pieces, and does not simplify. 09 promised a store that needs no parsing and can be handed to a GPU as a slice; 24's coordinates must be decoded first.
- **Resolution.** Accept the decode. It halves the vertex bytes of the store (about 4.2 against 8 bytes a vertex [M 10]) and decoding is far cheaper than what follows [R]. But treat every bake-time figure as an estimate until the new kernel exists.
- **Status.** Measure, in build steps 1 and 2.

### S11. Compression in the loop.

- **What does not fit.** 20 keeps tiles uncompressed in the edit loop and inflates old tiles before reuse. 22 compresses every unit separately so nothing is ever inflated.
- **Resolution.** 22 wins. The compression level is a profile value, hence a number in the effective rule, and a low level serves the loop.
- **Status.** Clean, subject to two checks from 22: the size penalty of per-layer segments (expected 1 to 2%) and acceptance by all clients.

### S12. Order inside a cell.

- **What does not fit.** 09 orders by size class so that low zooms read a prefix. 23 and 24 order by class so that a profile's class filter is a range.
- **Resolution.** Class order. The low levels now do what the size prefix did, and for the zooms read from the base a scan of the size column is cheap. "Size class" disappears as a concept; the part's keep-zoom replaces it.
- **Status.** Clean.

### S13. City and planet.

- **What does not fit.** 09 wants a city store to match the planet store cell for cell. Strokes (bounded by the join grid) and polygons (kept whole) allow it. Point thinning does not: a point's rank at a low zoom depends on every other point in a grid cell that can be a sixteenth of the world.
- **Resolution.** Two statements instead of one. A city ingested directly from Overture gives tiles identical to the planet's at zooms from T up, wherever the read region lies inside the extent. A city **cut from the planet store** gives identical tiles at every zoom, because low-level cells are small and the cut simply includes the ancestors of the city's cells. The second is the better way to get a city once a planet store exists (D8).
- **Status.** Clean. The CI check compares tiles, not cell hashes.

### S14. What the key covers.

- **What does not fit.** 20 builds the key from the profile rule, cell hashes and build id. 24 moves visibility floors into the manifest and has the bake apply them at every zoom. A floor change can alter a tile read from the base without altering the base cell.
- **Resolution.** The effective rule is computed after the floors are applied, so the floors are inside the key. The read set in the key is the read region of S4 plus the ancestors' interior records.
- **Status.** Clean.

### S15. Gaps nobody owns.

| Gap | Proposal [R] | Status |
|---|---|---|
| **The edge of the world.** 09 says margins wrap in x and features crossing 180 degrees are split; 10 found no long segments in a sample. Nobody owns the rule. | x is circular: longitude +180 and -180 are the same coordinate, read regions wrap in x and never in y. Check on planet boundary and stroke data. | open until planet data is read |
| **Stroke identity and direction.** A stroke needs an id for tie-breaks and a direction for simplification ties; 25 gives neither. | Id is the smallest segment id in the stroke. Direction starts at the end with the smaller coordinate; a closed stroke starts at its smallest-id segment. | clean |
| **Position of a piece along its part.** 24 joins pieces "by vertex index" but the piece record it lists has no index. | A piece records where its first vertex sits in the part. | clean |
| **Built-in measurement.** The owner judges by time per stage, peak memory, disk and cores busy; no study owns it. | Every pass and every work item writes its counters into its output; the join adds them into one report. | clean |
| **Tally, tile budget, layer statistics.** Required today (06), absent from 20 to 25. | Counters as above; sizes from the sidecar (section 2.5). | clean |
| **Bad input.** | One rule everywhere: drop the feature or piece and count it, by reason. | clean |
| **Small polygons that form a large patch.** A mosaic of sub-pixel polygons of one class vanishes at low zoom, because the size test is per feature before merging. Strokes fixed exactly this for lines; nothing does for polygons. | None. Doing it would need a profile-aware dissolve at ingest, which 19 rejected. It is today's behaviour too. | open, accepted |
| **Service and styles for MLT.** | Outside the engine; needed before the first archive can be served. | open |

---

## 4. Simplifications

What can be removed, merged or made uniform now that the whole is visible.

| # | Simplification | Removes |
|---|---|---|
| X1 | **One presence rule.** Vertex simplification, small-feature dropping, point thinning and level membership are all "keep-zoom at most z". | size class, alive masks, level membership, a separate visibility test, bake-time Douglas-Peucker, the pinned rule |
| X2 | **Repair is a union of one** (S9). | a repair routine and its policy |
| X3 | **A fill is defined by its result**: a unit whose geometry is the tile square, wherever it came from. A tile on the seam between two overlapping ocean pieces becomes a fill after union, and is deduplicated like any other. | the distinction between "structural" fills and fills that happen to result; the "fill absorbs" rule as a named mechanism |
| X4 | **No line work in the bake.** Strokes at ingest and span joining at bake replace line merging [M 25]. Since nothing is merged by end point at bake time, lines no longer need extra precision carried until a merge. | the line merger (400 to 700 lines [S 14]), the extra-precision rule, short-span absorption (S6) |
| X5 | **One recursion.** The planner, the walk over tiles inside an item, the interior nodes and the archive's runs are the same descent of the same quadtree, stopping where there is no boundary. | separate handling of low zooms, of large features and of ocean |
| X6 | **One cache mechanism.** Resume after a crash, re-bake after an edit and a viewer session are all "find the unit by key in a set of item outputs". | a resume protocol, a cache store, an eviction policy, a session memo |
| X7 | **The sidecar is the statistics file** (section 2.5). | the separate per-tile layer statistics output |
| X8 | **The base is a level.** It is the level that serves zooms P+1 to 15, cut at grid 13. Read rule: level z if stored, otherwise the base. | a low-zoom mode, tiers, a second read path |
| X9 | **A city is a cut of the planet store** (S13). Direct city ingest stays, as the same ingest over fewer files. | the question of city and planet agreement at low zooms |
| X10 | **Class-restricted keys can wait.** Restricting the effective rule to the classes present in a tile's cells [S 20] only raises the hit rate; it never changes bytes. The store keeps the per-cell class list either way. | nothing permanently; one piece of work from the first engine |
| X11 | **Fill and empty units are not cached** (section 2.5). | most sidecar rows over sea and empty land |
| X12 | **No GPU interface.** 13 proposed a kernel trait so that a setting could pick a CPU or GPU implementation. A setting that picks an implementation is a mode. With no GPU stage in sight (D7), the trait is removed. | a second kernel, a parity-test duty, a driver dependency |

Dropped by the latest studies and confirmed here [S 24]: junction markers, clipping ocean pieces to their nominal squares, the corner-inside bit, stored bounding boxes, the connector type, chains split on every attribute, a stored pyramid of every zoom, the shared-edge model.

**What is left to own in geometry**, after these: the cut and interior scan (ingest), Douglas-Peucker importance (ingest), the clip that closes polygons from pieces, the validity check, and one union engine with an optional offset. The union engine is estimated at 3 to 3.5 thousand lines [S 16].

---

## 5. Decisions for the owner

### 5.1 Ordered list

**D1. Retire pinned simplification; adopt keep-zooms.**
- Options: (a) keep-zooms fixed at ingest; (b) keep the decided pinned rule and simplify at bake time.
- Recommendation: (a). It is exact [M 18], it removes a bake stage, and the low levels and strokes need it.
- Cost of waiting: everything. The store format cannot be fixed without it.

**D2. Accept that the store fixes part of the map.**
- The tolerance floor, the size floors, the point quota and ceiling, the stroke rules (same class, zoom-8 join grid, 60-degree pairing) and, if S5 is accepted, the class floor table are engine constants. A profile works inside them.
- Options: (a) accept, with the class floor table; (b) accept without class floors (levels by geometry only, as studied); (c) make levels depend on the profile.
- Recommendation: (a), with the table's values set after the level census. (c) would make profile edits invalidate the store.
- Cost of waiting: none for the format. Level sizes and P stay provisional; changing them later is a derive re-run.

**D3. The store is the only copy of a release; fix the attribute set.**
- Overture keeps a release for 60 days [S 03] and the design stores no raw Parquet [S 24]. A new attribute in the superset means re-ingesting that type, possible only while the release is still online.
- Options: (a) accept, and choose a wide attribute set now (all name languages are cheap: 10.8 MB against 25.3 MB of primary names for Turkey's roads [M 24]); (b) also archive the projected Parquet columns (about 330 GB a release [S 24]).
- Recommendation: (a), as long as the rule is "always move to the latest release".
- Cost of waiting: none until the first planet ingest.

**D4. How a non-zero closing distance is done** (S7).
- Options: (a) offset, union, inverse offset in the union engine; (b) raster closing; (c) distance zero everywhere except `earth`.
- Recommendation: (a) as the mechanism, and a default schedule that is zero from zoom 10 up, where closing changes under 0.4% of merged area [M 21]. Decide zooms 7 to 9 by looking at the side-by-side.
- Cost of waiting: little. The union engine is built first with distance zero. `earth` at zooms 0 to 7 waits on it.

**D5. Delete short-span absorption** (S6).
- Options: (a) delete; (b) resolve it at ingest per stroke with a fixed floor.
- Recommendation: (a), after the feature count.
- Cost of waiting: none; (b) could be added later as one more number per range.

**D6. Gzip per layer as the archive form** (S11).
- Options: (a) each layer its own gzip segment; (b) whole-tile gzip, inflating on reuse; (c) another codec.
- Recommendation: (a) if the measured penalty is at most about 2% and all clients accept the stream [S 22].
- Cost of waiting: the cache design stays provisional. The encoder itself does not change.

**D7. Is there a GPU stage?**
- Evidence. On the M4, a GPU ran the uniform part of the old kernel about twice as fast as ten cores, bit-identically; that part was 48% of kernel time, so the kernel gained 1.54 times on Paris and lost on a country-sized batch for lack of memory [M 13]. A cloud GPU machine needs the whole bake to run 1.5 to 2 times faster to pay for itself [S 11]. Since then the design has moved the GPU-friendly work out of the bake: simplification is one pass at ingest (about 18 CPU-minutes for the planet [S 24]) and the bake filters a byte. What remains is decoding variable-length integers, clipping, a union, MLT encoding and deflate, all serial or irregular [S 05]. The one candidate left is raster closing, and only if D4 chooses it.
- Options: (a) no GPU stage; (b) keep a kernel interface for a later GPU; (c) build one now.
- Recommendation: (a), and not (b): a reserved interface is a second path waiting to happen (X12). This differs from the owner's note, which expects GPU acceleration; the evidence does not support it for this workload. Revisit only if D4 picks raster closing and a measurement then shows merging dominates the bake.
- Cost of waiting: none. The data stays in flat columns either way.

**D8. Keep a planet store online and cut cities from it.**
- Options: (a) keep the store in object storage (about 270 GB) and fetch a city's cells on demand; (b) ingest each city directly from Overture on the Mac.
- Recommendation: (a) for normal work, since it makes city tiles equal to planet tiles at every zoom (S13); (b) remains available because it is the same code.
- Cost of waiting: none until a planet store exists.

**Not for the owner; settled by measurement:** P (8 or 9), the quota K, the base cell level, the compression level.

**Already deferred by the owner:** the live viewer and the edit loop.

### 5.2 Status of each experimental idea

| Idea | Status | Note |
|---|---|---|
| Keep-zoom per vertex at ingest | **Adopt** | D1 |
| Staircase at piece ends | **Adopt** | merges 09's overlap and 18's straddle entries [S 24] |
| Low levels 0..P | **Adopt** | P by census |
| Class floor for levels | **Measure first** | S5; level census |
| Visibility floors in the manifest | **Adopt** | makes a level a pure filter [S 24] |
| Strokes with attribute ranges, zoom-8 join grid | **Adopt** | [M 25]; grade separation at joins is unmeasured |
| Short-span absorption | **Drop** | S6 |
| Point keep-zoom by rank thinning | **Adopt**, stored in the base with a ceiling | S3 |
| Interior nodes | **Adopt** | |
| Corner-inside bit | **Drop** | derivable from ring direction [S 24]; confirm in build step 2 |
| Junction markers | **Drop** | S8 |
| Shared-edge (topological) model | **Drop** | 2 to 12% shared boundary [M 19] |
| Stored pyramid of every zoom | **Drop** | 3.2 times the store [M 18] |
| Ocean pieces clipped to squares | **Drop** | the union handles the overlap [S 24] |
| Twin cancellation then union | Decided | |
| Raster closing | **Measure first** | D4 |
| Repair at ingest by raising keep-zooms | **Measure first**, later | no format change [S 24] |
| `earth` from country areas | **Adopt, measure first** | world coverage of country polygons is unverified [S 23] |
| Cache per (tile, layer), archive as cache | **Adopt** | |
| Cell hashes up the quadtree | **Adopt** in reduced form | S2 |
| Reuse across releases | **Unknown** | ids churned completely in one recent release [S 20]; the design does not rely on it |
| Pure, resumable work items | **Adopt** | |
| Several machines | **Do not build** | one large machine is as cheap [S 20]; the property that allows it is kept |
| MLT v1 with fixed encodings | **Adopt** | |
| Gzip segment per layer | **Adopt, measure first** | D6 |
| Two-pass join | **Adopt** | |
| Triangles pre-computed in tiles | **Not now** | ignored by the web renderer, 22 to 36% larger [S 22] |
| Live viewer | Deferred by the owner | same unit function |
| Any GPU stage | **Drop** | D7 |

---

## 6. Measured, estimated, unknown

### 6.1 Measured

| Fact | Source |
|---|---|
| Planetiler, Paris: 13 to 16 s, 84.7 CPU-s, 3 GB. Turkey: 238 s, 1,416 CPU-s, 8.4 GB. Merge 45% and repair 19% of Turkey CPU. | 15, 17 |
| 82% of the work is at zooms 14 and 15; buildings at zoom 15 are half of it; 90% of feature-tile pairs need no clipping. | 12 |
| Filtering by keep-zoom equals Douglas-Peucker at every zoom. Staircases cost 0.7 to 4.6 entries per cut piece. | 18 |
| Cutting without new vertices and finding interiors works on the largest polygons found, in milliseconds each. | 10 |
| Source polygons are valid; careless clipping makes 5.6% of clipped pieces invalid; a check costs 0.15 microseconds. | 14 |
| The decided merge costs about 35 CPU-s on Turkey against 222 with buffering everywhere and 639 in Planetiler. | 21 |
| Same-class neighbours share only 2 to 12% of their boundary. | 19 |
| Class strokes keep 92.6% of motorway and trunk length at zoom 6 (49% today). Today's profile draws 82% of bridges and tunnels without their structure. | 25 |
| A quota of 16 per class loses no division label at zooms 2 to 9 in Turkey. | 24 |
| Features alive at low zooms carry 18 to 190 times more vertices than survive. | 23 |
| Most profile edits touch under 5% of output bytes. | 20 |
| Runs plus a fill table capture every duplicate tile in the Turkey archive. | 22 |
| A GPU doubles the speed of a kernel stage that the design no longer has. | 13 |

### 6.2 Estimated

| Quantity | Estimate | Source |
|---|---|---|
| Planet store | 270 GB (240 to 320) | 24 |
| Ingest | Paris 2 to 3 s; Turkey 20 to 40 s; planet 2 to 3.5 CPU-hours, 15 to 30 min on one 64-core machine, disk peak 550 to 650 GB | 24 |
| Low levels | 4 to 8% more vertices | 23 |
| Cold bake | Paris 1 to 5 s; Turkey 140 to 470 core-seconds, so some tens of seconds on the M4; planet 6 to 33 min on one 64-core machine. All three rest on the assumption "3 to 10 times less CPU than Planetiler", not on a model of this pipeline. | 08, 22, 20 |
| Warm re-bake | the changed share plus one sequential copy | 20 |
| Sidecar | about 32 bytes per computed unit | 22 |
| Planet archive | 100 to 150 GB | 22 |
| Disk for a planet bake | store, item outputs, new archive and previous archive: roughly 600 to 750 GB | [R] |
| Owned union and repair | 3 to 3.5 thousand lines, and 6 to 12 months of hardening on real data before it is trusted | 16, 14 |
| Encoder and writer | about 1.6 thousand lines | 22 |

### 6.3 Unknown

- Any end-to-end time of this pipeline, at any size. No stage after the cut has been built.
- Whether a tile rebuilt from pieces equals the tile from whole features, in practice (section 0.5).
- The cost of reading the new store: decoding, joining pieces, the sort and merge of ingest.
- The planet's tail: the largest features, the densest cells, the real vertex counts per type, land cover and bathymetry (not in either extract).
- Whether country polygons cover all land and share borders exactly worldwide.
- Whether joining road ends by coordinate ever joins roads that cross at different heights; the extract lacks the columns to check [S 25].
- How an owned union behaves on the planet's worst polygons.
- Whether the map looks right with the decided merge: the side-by-side has not been made.
- Segment gzip: its size penalty and its acceptance by every client.
- Whether any cached unit survives a new release.
- Behaviour at the 180-degree line.

### 6.4 The largest risk

As in section 0.5: the exactness of the unit function over this store. It carries determinism, the low levels, the cache and the city cut. It is unproven as a whole and cheap to prove.

The second risk is the owned polygon union. It is a known kind of risk (hard corner cases found only on real data [S 14]) with a known mitigation: the validity check in front, drop-and-count behind, and i_overlay as a reference to compare against during development.

The third is map quality at low zooms from Overture alone: `earth` from country areas, land cover from true overlaps, and the closing distance. It needs eyes, not numbers.

---

## 7. Build order

Each piece can be built and measured alone, on Paris first, then Turkey, then the planet. The order follows the pipeline, with the riskiest claim tested as early as possible.

| # | Piece | What it proves | Data |
|---|---|---|---|
| 1 | **Base store for polygons and points.** Map pass (decode, project, facts, vertex keep-zooms, cut with staircases, interior nodes) and merge pass. | Store bytes and ingest time per feature and per type. Staircase counts. That two budgets and two thread counts give the same store hash. | Paris, Turkey |
| 2 | **The unit function for polygons and points, from the base only.** Read, select, join pieces, filter, clip and close, snap, check. Compared against a throwaway reference that simplifies and clips whole features. | The largest risk: exactness from pieces, the margin rule (S4), interiors without a corner bit. First real numbers for the heaviest work, buildings at zooms 14 and 15. | Paris, Turkey water and land |
| 3 | **Encode and join.** MLT, gzip segments, PMTiles. One work item for the whole city is enough. | A map on screen in every client. Encoder speed, compression gain, the segment penalty (D6). Archive bytes independent of splitting. | Paris |
| 4 | **Strokes.** The strokes pass, ranges, spans. | The line layers. Road continuity at zooms 6 to 10 by eye. Features per tile without absorption (D5). | Turkey |
| 5 | **Union.** Twin cancellation, union, repair as union of one; then the offset for closing. Compared piece by piece with i_overlay. | Water, land cover, land use. Cost per layer and zoom. The side-by-side for D4. | Turkey |
| 6 | **Derive.** Point thinning, low levels, class floors, cell hashes. | Level sizes and P (D2). The identity check: a bake with no low levels and a bake with them give the same bytes. `earth` at zooms 0 to 7. | Turkey |
| 7 | **Planner and work items.** Splitting by budget, resume, the report of time, memory, disk and cores. | Flat memory. Byte identity across budgets and threads. The first full cold bake to set against Planetiler's 238 s. | Paris, Turkey |
| 8 | **Cache.** Keys, sidecar, lookup. | Warm re-bake times for the edits listed in 20. A cached bake equals a clean bake byte for byte. | Paris, Turkey |
| 9 | **Planet.** Range reads from the release, the fetch of a cell range, one large cloud machine. | Store size, ingest time and network rate; the giants and the 180-degree line; planet bake time and its slowest items; the city cut (D8). | planet |
| 10 | **Live view.** | Deferred by the owner. | |

Steps 1 and 2 together are small, need no decision except D1, and answer the question the whole design depends on.

### Measurements this report adds to those already proposed

| Name | What | Cost |
|---|---|---|
| N1 | Exactness of tiles from pieces: step 2 above, as a throwaway prototype if the owner wants the answer before committing to the store format. Byte-compare tiles at zooms 6 to 15 against whole-feature simplify-then-clip, for Paris and for Turkey water and land. | about 2 thousand throwaway lines; minutes of CPU |
| N2 | Road features per tile at zooms 6 to 12 on Turkey, with and without the structure attribute, with no absorption (S6). | about 2 CPU-minutes |
| N3 | The level census of 23 (L1) and 25 (R3) run once, with and without a class floor table (S5). | 15 to 25 CPU-minutes |

The measurements already proposed in the studies and still needed are: the ingest prototype (I1 in 24), the visual side-by-side of merges (H2 in 19), compression and client checks (M2, M5, M6 in 22), world coverage of country polygons (L2, L3 in 23), grade separation at stroke joins (R2 in 25), and the planet bake on one machine (M-D in 20).
