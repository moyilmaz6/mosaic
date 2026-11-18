The structural diagnosis is supported. The strongest faults are repeated materialization, ownership at feature granularity, and parallel computation separated by serial transport.

Read-only inspection only; no builds, ingests, or tests ran. Percentages below are **rough hypotheses, not measured attribution**, and overlap. Ranking reflects expected impact on the supplied workloads.

1. **Sorted runs are materialized again instead of flowing into their consumer.**

   **Where:** [runs.rs:75](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:75), [runs.rs:96](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:96), [runs.rs:107](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:107), [runs.rs:198](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:198), [lib.rs:149](/Users/moguzy/Projects/map-baker/crates/ingest/src/lib.rs:149).

   **Data:** Every sorter record is encoded once merely to estimate its memory cost, then encoded again when written. Without spilling, that means two encodes and one write. With spilling, it means three encodes, two writes, and one intermediate read/decode before the next stage reads it again. Even a single spilled chunk is decoded and rewritten into the final run. Chunk sorting is parallel; serialization and the heap merge’s record selection are serial. Reading copies buffered bytes into another raw buffer, then reconstructs owned records in parallel.

   This is **one comparison sort followed by a merge**, not two comparison sorts. The waste is the extra materialization. Only temporary sort chunks are removed; completed producer runs survive ingest.

   **Rules:** One write, one decode, all cores, bounded and deleted work files.

   **Root fix:** Make sorted partitions the stage output. Consumers merge their cursors directly; retain memory batches when possible and spill each payload only once. Account for batch/arena capacity without serializing it. Retire partitions after their last consumer and clean completed work after success. Change §2.8’s sorter/stage-output contract; §2.3’s `--from-pass` needs an explicit checkpoint lifetime rather than indefinite retention of every intermediate.

   **Expected share:** Roughly **15–30% of front-half CPU/I/O-related time on spill-heavy Turkey**, uncertain. The 21 GB of retained work understates cumulative traffic because temporary chunks were already deleted. Paris can incur less spill amplification, but still pays the sizing encode.

2. **The scheduler repeatedly stops all producers for a serial drain.**

   **Where:** [map.rs:130](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:130), [map.rs:61](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:61), [map.rs:737](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:737), [shape.rs:23](/Users/moguzy/Projects/map-baker/crates/ingest/src/shape.rs:23), [strokes.rs:39](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:39).

   **Data:** Map schedules windows of `2 × threads` row groups, waits for the entire window, then drains all results through one thread into the sorters. No next-window decoding overlaps that drain. Within a row group, Arrow batches are decoded and rows converted sequentially; polygon cutting becomes parallel only after the whole group is materialized. Final piece, interior, feature, segment and line runs are finished successively.

   Shape repeats fill–compute–drain barriers. Strokes processes one join cell at a time, with parallel work inside that cell and serial grouping/output between cells.

   **Rule:** All cores.

   **Root fix:** A bounded pipeline of decoded batches, geometry workers, and independently owned output partitions. Bound it by bytes, not row-group count. Preserve deterministic identities using source ordinals; only order where a consumer requires order. Schedule independent join cells concurrently. This changes the private §2.8 transport contract, not geometry or tile semantics.

   **Expected share:** **30–50% of map wall time** is plausibly removable through eliminating these barriers and serial drains, overlapping finding 1. Paris’s 18.2 CPU seconds over 6.9 wall seconds is 2.64 cores. Its ideal ten-core compute floor is 1.82 seconds; that gap is not all scheduling, but the code supplies substantial serialized intervals. Exact row-group counts and imbalance are unknown.

3. **Columnar input becomes millions of independently allocated object graphs.**

   **Where:** [source.rs:303](/Users/moguzy/Projects/map-baker/crates/ingest/src/source.rs:303), [map.rs:237](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:237), [map.rs:270](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:270), [source.rs:507](/Users/moguzy/Projects/map-baker/crates/ingest/src/source.rs:507), [map.rs:560](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:560).

   **Data:** Parquet produces projected, 8,192-row Arrow batches. Kiln then walks rows individually. Each accepted feature owns its class strings, attribute vector, nested attribute strings/lists, part vector, and coordinate vectors. Attribute column/path lookup and dynamic type access recur per row.

   Geometry moves through reusable WKB lon/lat scratch → separately allocated projected parts → filtered coordinate/index/keep vectors → `PieceSink` → separately allocated vectors in every `PieceRec`. Polygon interiors receive another coordinate copy. The row-group result retains these objects before subsequent work begins. Run decoding reconstructs ownership again.

   **Rule:** Batches, not items.

   **Root fix:** Retain Arrow columns while processing a batch; resolve typed column accessors once. Use batch-owned coordinate, attribute and part arenas with offset records. Move small descriptors through sorting, not nested owned values. Reuse geometry scratch per worker and write pieces into batch arenas directly. Revise §2.8’s ingest record ownership; public `WholeFeature` can remain an adapter for reference checking.

   **Expected share:** **15–30% of map CPU**, with additional memory-pressure effects that cannot be quantified here. Turkey’s 28.6 million buildings make even a handful of allocations per feature a major workload. Peak RSS alone cannot establish how much system CPU comes from faults or allocator activity.

4. **Every small part pays for the general staircase machinery.**

   **Where:** [cut.rs:12](/Users/moguzy/Projects/map-baker/crates/geom/src/cut.rs:12), [cut.rs:111](/Users/moguzy/Projects/map-baker/crates/geom/src/cut.rs:111), [map.rs:607](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:607).

   **Data:** `cut` constructs nearest-smaller links before determining whether the part needs staircases. Closed rings build two arrays of `3n` integers: **24 bytes per input vertex**, plus temporary monotonic stacks and other scratch. This happens even when the entire ring lies in one cell and both staircases are empty. The work runs on geometry workers, but scratch is allocated per call.

   **Rules:** Batches, not items; cheap arithmetic first.

   **Root fix:** Establish single-cell containment first and emit that part directly. For crossing parts, reuse worker scratch and represent cyclic links once per vertex rather than three turns. Preserve cross-only pieces and east-edge ownership. §2.7’s cut semantics remain; its API needs reusable scratch if that is not held internally.

   **Expected share:** **5–15% of map CPU** is a reasonable hypothesis for building-heavy inputs. Paris and Turkey contain 1.72 million and 28.6 million buildings respectively, so this overhead applies repeatedly to the likely common small-ring case. The actual single-cell fraction was not measured.

5. **Interior generation rediscovers the boundary cells that cutting just found.**

   **Where:** [map.rs:644](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:644), [map.rs:672](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:672), [interior.rs:21](/Users/moguzy/Projects/map-baker/crates/geom/src/interior.rs:21), [interior.rs:65](/Users/moguzy/Projects/map-baker/crates/geom/src/interior.rs:65).

   **Data:** After cutting, retained rings are copied into a polygon buffer. `interior_nodes` walks their segments again to enumerate touched cells, sorts occurrences including duplicates, then performs three further edge scans for row crossings. Recursive traversal repeatedly searches the global touched-cell list. These operations occur independently per polygon, on its worker.

   **Rules:** One sort where order is needed; batches, not items. More fundamentally, the same boundary classification is computed twice.

   **Root fix:** Carry touched-cell information out of `cut`, combine it across outer rings and holes, and use it directly for interiors. A polygon whose boundary occupies one cell needs no full interior traversal. For larger polygons, pass occupied subranges down the tree instead of restarting global searches. Extend §2.7’s cut/interior interface; preserve stored-geometry parity semantics.

   **Expected share:** **5–15% of map CPU**, potentially more of shape for large polygons; uncertain. It adds several passes to polygon geometry, yet frequently produces no interior records for small buildings.

6. **Shared-border discovery carries oversized identities through another serial shuffle.**

   **Where:** [records.rs:293](/Users/moguzy/Projects/map-baker/crates/ingest/src/records.rs:293), [shared.rs:43](/Users/moguzy/Projects/map-baker/crates/ingest/src/shared.rs:43), [shared.rs:117](/Users/moguzy/Projects/map-baker/crates/ingest/src/shared.rs:117), [shared.rs:70](/Users/moguzy/Projects/map-baker/crates/ingest/src/shared.rs:70).

   **Data:** One ring vertex generates one segment record containing two coordinates, a full GersId, feature row, part and index: **49 bytes plus four-byte framing = 53 bytes**. Its geometry also remains in the whole-feature run at eight bytes per vertex.

   Shared scans endpoint-sorted segments serially. Every endpoint group allocates and sorts an ID vector—even a singleton, and even though IDs are already ordered within equal endpoint keys. For a group with `m` occurrences and `k` distinct IDs, it creates `m` hashers and performs `m × (k−1)` ID updates. It writes sorted **37-byte partner records**, reads them back, initializes an entry for every ring vertex, and scans every vertex of a ring with any partner.

   **Rules:** Batches, not items; all cores; unnecessary sorting and intermediate writes.

   **Root fix:** Sort endpoint pairs plus a compact segment ordinal. Recover feature identity and ring position through side tables; approximately 24 bytes of fixed payload suffices for endpoints and an ordinal. Process complete endpoint groups in parallel. Derive each group’s distinct IDs directly from their existing order; assign one canonical full-member-set token, which adjacent edges of the same feature can compare. Scatter sparse results into bounded ring partitions and emit changes without dense per-ring partner arrays. Revise §2.8’s segment and junction transport.

   **Expected share:** **30–60% of shared CPU**, plus material savings in map’s segment traffic. Paris’s entire shared stage is only 0.3 seconds, so this is not its dominant problem. Turkey’s shared-vertex count and stage breakdown are absent; a large Turkey attribution would be speculation.

7. **Stroke construction repeatedly copies full geometry and attribute tuples.**

   **Where:** [map.rs:328](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:328), [strokes.rs:122](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:122), [strokes.rs:205](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:205), [strokes.rs:259](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:259), [strokes.rs:407](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:407).

   **Data:** Map clones attributes and range values for each line part, including the single-part case. After reading `LineRec`, `insert_boundaries` copies the whole coordinate array even when no boundaries exist. Tuple construction clones whole-segment attributes for each interval; stroke assembly clones retained tuples again and copies coordinates into stroke order. Filtering and cutting subsequently copy coordinates into additional arrays.

   Line preparation and stroke construction use Rayon within one cell; ownership and copying remain per line, range and stroke.

   **Rule:** Batches, not items.

   **Root fix:** Batch-owned source geometry and immutable tuple storage, with line/range descriptors referencing them. Represent unmodified lines as slices; materialize geometry once into final stroke order. Coalesce tuple references, then carry them into feature output without deep cloning. Update §2.8’s `LineRec`, `WholeRange` and production stroke interface; retain an owned reference-check adapter.

   **Expected share:** **10–25% of strokes CPU**, uncertain and dependent on attribute width and interval counts. Paris’s 2.9 CPU seconds across roughly 519,000 road segments leaves several microseconds per segment for these allocations and copies; Turkey scales to 6.6 million segments.

8. **DP computes the complete simplification tree before discarding its unusable tail.**

   **Where:** [dp.rs:44](/Users/moguzy/Projects/map-baker/crates/geom/src/dp.rs:44), [dp.rs:88](/Users/moguzy/Projects/map-baker/crates/geom/src/dp.rs:88), [map.rs:522](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:522), [map.rs:567](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:567), [strokes.rs:489](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:489).

   **Data:** DP visits the full split tree, computes keep values, and only afterward does ingest discard vertices beyond `max_zoom`. On an ordered collinear stretch, coordinate tie-breaking can repeatedly select the next vertex and scan successively shorter suffixes: quadratic work to classify vertices that will all be discarded. Each feature/stroke runs this internally serial algorithm on its worker.

   **Rule:** Cheap arithmetic first: expensive refinement continues after its result cannot affect stored output.

   **Root fix:** Add an ingest cutoff to DP. Once inherited importance proves a subtree cannot survive the storage threshold, stop refining it. Preserve exact required values for forced stroke range vertices and canonical shared-border behavior. Keep the existing full-keep API for reference consumers; extend §2.7 with a bounded ingest variant.

   **Expected share:** **Possibly 5–20% of geometry-heavy shape/strokes CPU, but confidence is low**. It can dominate pathological long parts; the supplied totals do not reveal their frequency. This ranks last because its algorithmic defect is clear but its contribution to these extracts is not.

The exact work-file comparison is important: positions are already eight-byte grid coordinates, not twelve-byte serialized `WorldXY`. A piece costs **68 bytes of framing/header plus 10 bytes per vertex**, or **14 bytes for lines with indices**, versus the store’s stated approximately nine bytes. Small pieces amplify the header cost substantially. Whole and line records carry eight-byte coordinate payloads plus their metadata and attributes.

Across the passes, `shared` rereads segments, ring metadata and its own partner output; `shape` rereads whole shared features and junction marks; `strokes` rereads lines. They do not reread Parquet geometry. Plan does decode subtype/class columns before map decodes them again, but Paris’s 0.1-second plan makes that a lower-value target. Completed strokes also receive an ID sort before their feature/piece outputs are sorted; that production ordering deserves removal, but its isolated cost is uncertain.

**Turkey’s 158 seconds of system CPU cannot be assigned conclusively within this scope.** There is no mmap churn here. Run I/O uses 1 MiB buffers, so per-record `write_all` calls are not per-record syscalls; readers also buffer. The evidenced contributors are amplified bulk file traffic, repeated allocation/materialization, and unbounded-by-bytes row-group windows that can increase memory pressure. Page faults, paging, and costs in merge/derive remain unproven explanations. Claiming that small writes or mmap churn caused those 158 seconds would contradict or exceed the inspected evidence.

The intended data flow would decode projected Arrow batches once, keep attributes and coordinates in batch arenas, and move compact descriptors through workers. Plain polygons would compute keeps, cut and interior information together. Shared polygons would retain one geometry payload while compact endpoint descriptors produce junctions. Lines would be partitioned by join cell, assembled once, then cut. Output descriptors would receive their required ordering once; bounded partitions would spill once and flow directly into consumers, with payloads retained or referenced rather than reconstructed. Completed partitions would be retired promptly.

This requires a **rework of the ingest stage contracts in §2.8**, plus smaller cut/interior and DP interface changes. Reworking a few functions would remove meaningful geometry overhead, but would leave the dominant ownership, scheduling and disk-materialization structure intact.