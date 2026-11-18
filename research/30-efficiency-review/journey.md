The structural diagnosis holds. The largest problems are ownership resolution through temporary files, repeated materialization of the same geometry, and cache validation that reconstructs dependencies for every unit.

Read-only inspection only: no files changed, builds, tests, or ingests run. Time shares below are hypotheses from code and your supplied timings, not measured attribution. They overlap and must not be added.

1. **Attaching feature-row IDs requires a second geometry file and two auxiliary sorts.**

   **Where:** [merge.rs:235](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:235), [merge.rs:283](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:283), [merge.rs:535](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:535).

   Pieces arrive already sorted in cell order. Merge decodes them, writes the complete geometry again into per-dataset runs, and emits an `Ask` containing the owner identity and piece sequence. It sorts asks into feature order, joins them against feature rows, writes `Answer`s, sorts answers back into piece order, then rereads geometry and answers together.

   Without spills, each piece therefore causes **four intermediate record writes and four reads**: original piece, rewritten piece, ask, answer. Its payload is decoded twice. The owner relationship participates in three ordering operations: piece order, owner order, sequence order. Interiors take the same route. Split streams have some parallelism; row assignment and final cell emission are serial consumers.

   **Rules:** One write, one sort, all cores.

   **Root fix:** Give features stable provisional handles before cutting; sort compact feature descriptors once, produce a dense handle-to-row permutation, and resolve handles while consuming the single piece run directly into final columns. Partition that permutation if necessary; do not move geometry to resolve ownership. Section 2.8 changes from owner triples on every piece to provisional handles. Section 2.5 can retain final row ordering.

   **Expected share:** Roughly **20–40% of the remaining merge work**, uncertain. It touches every piece and duplicates its full payload. This plausibly explains seconds of the approximately 7-second Paris merge after hash parallelization.

2. **A cache hit is discovered only after reconstructing the unit’s dependencies.**

   **Where:** [item.rs:108](/Users/moguzy/Projects/map-baker/crates/bake/src/item.rs:108), [read.rs:85](/Users/moguzy/Projects/map-baker/crates/bake/src/read.rs:85), [cache.rs:24](/Users/moguzy/Projects/map-baker/crates/bake/src/cache.rs:24), [keys.rs:138](/Users/moguzy/Projects/map-baker/crates/pmtiles/src/keys.rs:138).

   Every attempted unit rebuilds Hilbert read ranges, enumerates matching store-index cells, hashes their identities and hashes, and only then searches the previous archive’s keys. Polygon units also enumerate ancestor interiors. A lookup resolves the layer name and binary-searches the global key table.

   At 3.73 million keyed units, approximately 22 binary-search probes each means **about 82 million probes**, plus dependency enumeration. Hits avoid geometry reads, but not store-index reads. Misses subsequently reconstruct the read set again for computation. Units run in parallel; each dependency walk is serial.

   **Rules:** Cached means free; batches, not items.

   **Root fix:** Persist the complete output identity already largely represented by `run_hash`: build, profile, store root, zooms and extent. An identical invocation can retain the existing archive/key pair. For incremental changes, carry dependency provenance and process old keys in ordered item intervals; resolve layer IDs once. Pass the validated read descriptor to computation on misses. Section 2.7 needs cache provenance and an ordered lookup interface.

   **Expected share:** My working estimate is **25–60% of warm CPU**, with low confidence. The observed 239 CPU seconds is about 64 microseconds per reported layer. Just 10 microseconds of this machinery per layer would consume 37 CPU seconds.

3. **The z13 store is repeatedly expanded before bake knows which features it needs.**

   **Where:** [reader.rs:337](/Users/moguzy/Projects/map-baker/crates/store/src/reader.rs:337), [read.rs:123](/Users/moguzy/Projects/map-baker/crates/bake/src/read.rs:123), [assemble.rs:45](/Users/moguzy/Projects/map-baker/crates/bake/src/assemble.rs:45), [unit.rs:226](/Users/moguzy/Projects/map-baker/crates/bake/src/unit.rs:226).

   A cold unit copies and rebases the selected dataset’s cell geometry into `Batch`; class, feature and part selection follows. It then creates and sorts entry descriptors to regroup cell-ordered pieces into feature/part order.

   The same base cell is expanded again for overlapping tiles, layers and zooms. At z15, even before buffers, one z13 cell covers 16 tiles. Each can read the cell’s geometry before rejecting buildings outside its square. The exact multiplicity is the number of cold read sets containing that cell, not the number of output appearances of the feature.

   **Rules:** One decode, batches not items, one sort.

   **Root fix:** Select through piece/feature metadata before materializing vertices. Expose borrowed cell geometry and selected ranges; share immutable geometry across the spatial work item. Rebase selected coordinates while consuming them. Merge existing ordered streams where possible instead of sorting a freshly collected entry array. Section 2.5’s unconditional materialized `Batch` interface needs an additional selective/view interface; the pure unit result need not change.

   **Expected share:** **10–25% of cold bake CPU** is plausible, particularly for buildings at high zoom. This is uncertain, but the multiplicative cell reads are substantial relative to 624 CPU seconds and the much cheaper isolated geometry kernel.

4. **Finalization rereads and rehashes facts repeatedly, including the whole base twice.**

   **Where:** [writer.rs:545](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:545), [hash.rs:99](/Users/moguzy/Projects/map-baker/crates/store/src/hash.rs:99), [hash.rs:123](/Users/moguzy/Projects/map-baker/crates/store/src/hash.rs:123).

   Merge writes columns, opens them again and hashes every cell. Derive finishes by hashing the base again, plus derived cells.

   Within a cell hash, each new feature-reference run reconstructs the canonical feature values. For a road, this includes **all ranges and their tuple values**, even when the cell contains only a small piece of the stroke. Those facts are revisited in every referencing cell and read level. Hashing is now parallel across cells, but the repeated traversal and canonical serialization remain.

   **Rules:** One decode; batches, not items. “Facts stored once” does not currently mean facts processed once.

   **Root fix:** Separate immutable feature/tuple content digests from geometry and part-presence dependencies. Compute each immutable digest once, then compose cell identities from them. Avoid producing an intermediate fully hashed base during an uninterrupted ingest; retain that operation for a standalone merge checkpoint. Changing the composed digest changes section 2.5’s canonical hash contract and invalidates old cache keys. Reusing unchanged existing hashes does not.

   **Expected share:** This is the strongest measured signal: parallel hashing coincided with roughly **63% less merge wall time and 71% less derive wall time** in Paris. Those are not estimates of removable work; they show how dominant hashing was. The remaining repeated-content share is unknown but still structurally significant.

5. **Derive’s output order forces low-level replay and an unchanged-base rewrite.**

   **Where:** [derive.rs:222](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:222), [derive.rs:333](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:333), [derive.rs:402](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:402), [writer.rs:468](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:468).

   Base geometry becomes `Batch<GridXY>`, then owned `Strand<WorldXY>` arrays, copying keeps and line indices. Each stitch sorts by owner/offset and sorts its output back into store order. Parent levels repeat this ordering.

   Finished level cells are encoded into `level-L.run`, written, read and decoded, copied into writer scratch, then encoded into final columns. Meanwhile, `.levels` receives a complete copy of the unchanged base geometry so that low levels can precede it in the shared tables.

   With defaults, **buildings produce no low-level geometry at all**, yet all their base geometry is copied and hashed again. Part-keep scans, parent construction, final emission and base copying are serial; base-cell expansion and run decoding have parallel portions.

   **Rules:** One write, one sort, all cores.

   **Root fix:** Independently address immutable base columns and per-level final-column shards. Emit those shards directly while constructing the pyramid, then publish an index/manifest referencing them. Keep part-presence changes in their own replaceable columns. Section 2.5’s “all levels share one set of tables” layout must change; its reader semantics can remain.

   **Expected share:** **20–50% of current derive wall time**, uncertain and overlapping hashing. The base rewrite is paid even when almost no derived output exists; level replay adds work proportional to every surviving low-level vertex.

6. **Tuple interning rereads every feature and sends range values through another external join.**

   **Where:** [merge.rs:379](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:379), [merge.rs:55](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:55), [records.rs:426](/Users/moguzy/Projects/map-baker/crates/ingest/src/records.rs:426).

   The tuple pass decodes **all feature runs**, including building attributes whose range list is empty. The row-writing pass then decodes those features again.

   Every road range is hashed, encoded into a tuple-use record, sorted and written, reread and decoded, assigned a tuple ID, then represented by an answer that is sorted, written and reread in original range order. Equal tuples are deduplicated only after their values have travelled this route.

   **Rules:** One decode, one write, one sort, batches not items.

   **Root fix:** Separate range-value ownership from feature rows. Intern values in bounded partitions as stroke ranges are produced; carry tuple handles thereafter. If canonical tuple numbering is required, sort distinct tuple descriptors and remap handles, not every full range use. Section 2.8’s `WholeRange`/`FeatureRec` hand-off changes; section 2.5’s “tuples stored once” remains.

   **Expected share:** **10–25% of merge CPU**, uncertain and overlapping item 1. Paris’s 1.72 million buildings are needlessly decoded by this pass; Turkey adds much larger feature and range populations.

7. **The run boundary serializes payloads just to count them, then serializes them again.**

   **Where:** [runs.rs:75](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:75), [runs.rs:96](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:96), [runs.rs:155](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:155), [map.rs:160](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:160), [map.rs:627](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:627).

   `Sorter::push` fully encodes each record into scratch to estimate memory, discards that encoding, and retains the owned record. Writing encodes it again. A spill adds another decode/encode cycle when chunks are consolidated.

   Before this boundary, the flat `PieceSink` is split into separately allocated XY/keep/index vectors per piece. Reading runs allocates those vectors again, and merge flattens them back into `CellBuf`. Parallel map results feed a serial collector, which performs the sizing encodes and run insertion.

   **Rules:** One decode, one write, batches not items, all cores.

   **Root fix:** Carry flat batches with offset descriptors across stages. Account for their owned buffers directly. Sort descriptors while payloads remain stationary, then consume sorted batches into the next stage or one spill representation. Section 2.8’s owned per-record vectors and `Record`/`Sorter` interface need replacement.

   **Expected share:** **10–25% of map CPU and 10–20% of residual merge CPU**, low confidence. The duplicated full encoding is unconditional; spills amplify it. These estimates overlap the preceding external-join findings.

8. **Cached archive bytes are staged to disk before being copied to disk again.**

   **Where:** [item.rs:124](/Users/moguzy/Projects/map-baker/crates/bake/src/item.rs:124), [pmtiles/item.rs:225](/Users/moguzy/Projects/map-baker/crates/pmtiles/src/item.rs:225), [join.rs:44](/Users/moguzy/Projects/map-baker/crates/pmtiles/src/join.rs:44), [run.rs:105](/Users/moguzy/Projects/map-baker/crates/bake/src/run.rs:105).

   A hit copies the old mapped frame into a fresh tile vector, writes it into item `.data`, then join reads it and writes it into the new archive. Cold frames follow the same route after encoding. Normal data payloads are not rehashed here.

   Each keyed unit’s 40-byte key row is written three times: item keys, join keys, final keys. Subsequent processing traverses those rows four times, including validation and reporting. Item computation is parallel; the final join is sequential.

   **Rules:** Cached means free; one write’s underlying intent; batches not items.

   **Root fix:** Carry borrowed archive ranges for unchanged frames and stage only new bytes. Join copies old ranges directly into the final archive, coalescing adjacent ranges. Write final key records once after layout. Identical-output reuse from item 2 removes this path entirely. Section 2.7’s item-output contract must accept source ranges rather than requiring every frame in item `.data`.

   **Expected share:** **About 10–30% of warm wall time** is plausible, not established. Roughly 1.58 GB of payload implies approximately 4.74 GB of item-read plus item/final-write traffic. At illustrative throughput of 0.5–2 GB/s, that alone represents 2.4–9.5 seconds, excluding old archive reads and key processing.

9. **Cold geometry crosses several materialized representations after its shape is already known.**

   **Where:** [unit.rs:278](/Users/moguzy/Projects/map-baker/crates/bake/src/unit.rs:278), [merge.rs:45](/Users/moguzy/Projects/map-baker/crates/bake/src/merge.rs:45), [unit.rs:498](/Users/moguzy/Projects/map-baker/crates/bake/src/unit.rs:498), [encode.rs:38](/Users/moguzy/Projects/map-baker/crates/mlt/src/encode.rs:38).

   Buildings are assembled twice: once at the requested threshold and once at `MAX`. Both assemblies copy coordinates; both are copied again into `PiecesInRegion`. A valid singleton polygon is copied into a validation buffer, then copied into the result. Final geometry is copied again into `LayerColumns`.

   Roads materialize joined geometry, projected spans, clipped geometry and then `LayerColumns`. Attributes become owned output rows and then fresh column vectors, cloning strings. MLT converts offsets into additional integer arrays, stages encoded streams, copies those streams into the frame, and shifts the frame to insert its length.

   These operations repeat per cold unit, serially within parallel unit workers.

   **Rules:** Batches not items; one decode’s intent of carrying transformed data forward.

   **Root fix:** Use shared geometry storage with distinct connectivity/filter views; retain both polygon interpretations required for correctness without duplicating their coordinates. Validate borrowed ranges and preserve valid geometry by reference. Give MLT an ordered view of final geometry and attributes plus reusable encoding scratch. Section 2.7’s owned `LayerColumns` and geometry hand-offs need view-based equivalents.

   **Expected share:** **5–15% of cold bake CPU**, uncertain. The case is the cumulative representation chain across 64.1 million output features, not the cost of one `Vec` or one copy.

10. **Work files have pass ownership but no consumption lifetime.**

   **Where:** [lib.rs:149](/Users/moguzy/Projects/map-baker/crates/ingest/src/lib.rs:149), [lib.rs:206](/Users/moguzy/Projects/map-baker/crates/ingest/src/lib.rs:206), [runs.rs:119](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:119), [derive.rs:43](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:43).

   Sort chunks are deleted after consolidation, and derive deletes its own temporary directory. Successful ingest does **not** delete earlier pass runs or merge’s rewritten pieces, asks, answers and tuple files. Their full representations remain alongside the completed store.

   **Rule:** One write: bounded work files, gone when ingest ends.

   **Root fix:** Make intermediate batches/runs consumable resources with explicit last consumers. Delete consumed partitions as final shards commit; retain checkpoints only under an explicit resume policy. Section 2.3’s `--from-pass` behavior must distinguish retained checkpoints from ordinary successful ingest.

   **Expected share:** Little direct CPU saving from final cleanup alone; potentially material I/O pressure during execution. This explains retained disk consumption, not the earlier encoding cost. Deleting at the end fixes the residue but not peak space or throughput.

The two feature journeys and their totals follow. Counts mean logical record/payload operations, not physical disk requests: buffered writes are not one syscall per feature. Exact allocator calls depend on capacities and input shape; the materializations below identify the unavoidable allocation/copy sites.

For the **building**:

| Boundary | Memory and disk forms | Work |
|---|---|---|
| Parquet → map | Arrow arrays → reusable decoded WKB coordinates → `WholeFeature` with `Vec<WorldXY>` and owned attributes | Geometry column decoded once from Parquet; WKB decoded once; projection once. Class/subtype columns are also decoded in plan, then again in map. |
| Map → runs | Whole polygon → filtered arrays → `PieceSink` → `FeatureRec`, `PieceRec`, optional `InteriorRec` | Keep calculation and z13 cut once. Copies into filtered geometry, cut storage, per-piece vectors and polygon-interior scratch. Each sorted record is encoded once for sizing and once for writing. |
| Runs → merge | Framed binary runs → owned records → split runs plus asks/answers → `CellBuf` | Feature row decoded twice. Each piece/interior decoded twice; one ask and one answer generated and consumed. |
| Merge → base | `FeatureIn`, `PieceIn`, world coordinates → typed column files | Facts/attributes stored once; geometry converted to grid columns once; full cell hash pass. |
| Base → derive | Mapped columns; replacement keep column and `.levels` | Defaults exclude buildings from low levels. Nevertheless, part keeps are revisited, base geometry copied once and base cells hashed again. |
| Store → cold unit | Column slices → `Batch<GridXY>` → entry sort → two `Joined` forms → clip input → snapped rings → repair/merge result → `LayerColumns` | One whole-cell read/rebase per containing cold read set; two assemblies; subsequent materializations described in item 9. |
| Unit → archive | MLT frame in tile vector → item `.data` → PMTiles payload | One MLT encode per output unit; one item write, one item read, one final write. No normal data-payload hash. |

For the **road segment joined into a stroke**:

| Boundary | Memory and disk forms | Work |
|---|---|---|
| Parquet → map | Arrow/WKB → projected `LineRec`, owned whole-segment and ranged values | One geometry decode and projection. Attributes are cloned into each source-part record. |
| Map → strokes | Sorted binary `lines.run` → owned `LineRec`s → boundary-expanded `Line`s → whole stroke | One line-record write/read without spilling; one join-cell ordering. Geometry copied into expanded lines and again into stroke storage. Attributes become/coalesce into range tuples. |
| Strokes → runs | Whole stroke → filtered arrays → `PieceSink` → stroke `FeatureRec` and `PieceRec`s | DP and z13 cut once per stroke. Geometry copied into per-piece vectors; feature row carries full range values. |
| Runs → base | Same owner-resolution path as building, plus tuple-use/answer runs | Two feature decodes; two piece decodes; two additional sorted records per range; one tuple-content hash per range use. |
| Base → derive | Columns → `Batch<GridXY>` → owned `Strand<WorldXY>` → per-level binary runs → final columns | One base geometry expansion for eligible dataset cells; each emitted level strand has one temporary encode/write/read/decode, then final-column conversion/write. Base still copied and hashed again. |
| Store → cold unit | `Batch` → sorted entries → one `Joined` stroke → projected attribute spans → clipped/snapped lines → `LayerColumns` | Range attributes are projected again per unit/profile zoom; spans must vary with the profile. Geometry and strings are nevertheless rematerialized at each boundary. |
| Unit → archive | Same MLT/item/archive route | One MLT encode per output unit, then two payload writes and one intermediate read. |

The input-side references are [plan.rs:232](/Users/moguzy/Projects/map-baker/crates/ingest/src/plan.rs:232), [map.rs:237](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:237), [map.rs:559](/Users/moguzy/Projects/map-baker/crates/ingest/src/map.rs:559), [strokes.rs:77](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:77), and [strokes.rs:489](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:489).

There is also unused road work: `length_m()` unprojects endpoints and computes haversines for the stroke, then that fact travels through feature runs, store columns and hashes. No production bake consumer uses it; `cut` only preserves it. It is distinct from planar `PartRow.size`, which derive needs. See [strokes.rs:469](/Users/moguzy/Projects/map-baker/crates/ingest/src/strokes.rs:469) and [reader.rs:551](/Users/moguzy/Projects/map-baker/crates/store/src/reader.rs:551). Removing it changes section 2’s fact/hash contract; its total-runtime share is uncertain.

The exact **pre-store work-record totals**, excluding spills, are:

- Let `p` be pieces and `i` interiors belonging to a building.
- Let `n` be source segments in the resulting stroke, `p` its pieces and `r` its ranges. Stroke costs are shared by its constituent segments; assigning all of them independently to each segment would double-count.
- “Sorts” counts record participation in distinct ordering jobs, including auxiliary records. It does not count comparison operations.

| Operation | Building | Whole resulting stroke |
|---|---:|---:|
| Encodes, including discarded sizing encodes | `2 + 7(p+i)` | `2n + 2 + 7p + 4r` |
| Work-record decodes | `2 + 4(p+i)` | `n + 2 + 4p + 2r` |
| Intermediate record writes | `1 + 4(p+i)` | `n + 1 + 4p + 2r` |
| Intermediate record reads | `2 + 4(p+i)` | `n + 2 + 4p + 2r` |
| Sort participation | `1 + 3(p+i)` | `n + 1 + 3p + 2r` |
| Tuple-content hashes | `0` | `r` |

Each record that goes through spill consolidation adds **one encode, decode, write and read** beyond these totals.

Thus an ordinary **one-piece building with no interior record** incurs **9 encodes, 6 decodes, 5 work-record writes, 6 reads and 4 sort participations before the store**.

A **two-segment, one-piece stroke retaining two attribute ranges** incurs **21 encodes, 12 decodes, 11 work-record writes, 12 reads, 10 sort participations and 2 tuple hashes before the store**.

For the remainder of the journey:

| Operation | That building | That two-segment stroke |
|---|---|---|
| Permanent fact output | One feature/part/attribute output | One stroke feature/part/range output; distinct tuples stored once |
| Base geometry output | One initial write plus one derive copy | Same |
| Base geometry hashing | Twice per referencing cell | Same; each hash also traverses the stroke’s ranges |
| Derived geometry | None with default building earliest zoom 13 | For `L` emitted strand occurrences: `L` temporary encodes/writes/reads/decodes, `L` final conversions/writes; hashes per output cell |
| Cold bake | Repeat store read/assembly for every containing cold read set; MLT encode per surviving output unit | Same, with span projection |
| Archive payload | Per output unit: one item write/read and one final write | Same |
| Warm bake | Zero geometry decode/MLT encode; dependency hashing, old-key lookup, old-frame copy, then the same archive staging | Same |

For example, if that stroke is a motorway surviving as one strand at every default low level 8 through 4, derive adds five temporary records. Its **total ingest work-file traffic becomes 16 writes and 17 reads, with 26 encodes and 17 decodes**, before counting final store output and spill consolidation. The building totals remain unchanged because it emits no low levels.

A finite end-to-end numeric total beyond this requires the actual feature’s cell crossings, range coalescing, surviving levels and tile/profile appearances. In particular, counting only output appearances understates bake reads: rejected neighbouring features were already copied into `Batch`.

The roughly doubled work-directory size is explained by **simultaneously retained generations**, not coordinate compression. Work and store vertices already use the same basic 8-byte grid coordinates plus 2-byte keep, and another 4 bytes for line indices.

A framed polygon `PieceRec` occupies approximately **`68 + 10v` bytes**, versus **`30 + 10v`** in final piece/vertex columns, before amortized cell metadata. Merge retains two copies of that work payload, plus a 40-byte ask and 20-byte answer per piece. For a ten-vertex piece, that is approximately **396 work bytes versus 130 store bytes**, before feature rows. Roads additionally retain `lines.run`, stroke feature ranges and tuple-use/answer files. Shared polygons retain whole-feature, segment, ring, partner and junction runs.

The overall ratio depends on attributes, geometry and derived levels; it is not a fixed multiplier. Your rounded examples are 2.0× for Paris and 1.75× for Turkey. `.levels` adds transient peak space but is removed on success; it does not explain the surviving 21 GB work directory.

To keep total ingest disk near final-store size, the substantial payload must live in **one place at a time**: either a bounded spill partition or its final column shard. Sort compact descriptors, consume and delete spill partitions as shards commit, retain immutable base shards, and write derived levels directly in final form. End-of-run cleanup alone cannot achieve that peak-space bound.

The cost-rule design would decode source batches into flat geometry and attribute arenas, assign stable handles, resolve road connectivity and shared borders through compact indexes, and sort payload descriptors only where final order requires it. Consumed batches would become final store shards directly. Derived levels would reference immutable facts and write their own final shards without moving the base.

Bake would reject unchanged output from persisted provenance, reuse cached byte ranges, select features before reading coordinates, and carry borrowed geometry through clipping and encoding. Only new geometry would be materialized; final archive publication would perform the necessary ordered copy once.

This requires a **rework of the contracts between ingest stages, store publication, and bake/archive output**, especially sections 2.5, 2.7 and 2.8. It is larger than optimizing several functions, while leaving the geometric correctness rules and tile semantics intact.