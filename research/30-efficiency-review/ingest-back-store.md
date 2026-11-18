The diagnosis is supported. The main waste is repeated materialization and ordering across stage boundaries. Parallel hashing shortened the critical path, but left the underlying readback and repeated hashing intact.

Only source inspection and lightweight searches were run. Nothing was changed. Estimates below are hypotheses from operation counts and your timings, not measured attribution; overlapping estimates should not be added.

1. **Store finalization traverses and hashes the base twice, repeatedly expanding shared facts.**

   **Where:** [writer.rs:545](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:545), [hash.rs:99](/Users/moguzy/Projects/map-baker/crates/store/src/hash.rs:99), [hash.rs:124](/Users/moguzy/Projects/map-baker/crates/store/src/hash.rs:124), [hash.rs:146](/Users/moguzy/Projects/map-baker/crates/store/src/hash.rs:146).

   Merge flushes its columns, reopens them as a `Store`, and hashes every cell. Derive later hashes every base cell again, alongside the new levels. Within each cell, feature attributes and all line ranges/tuple values are traversed again for each run of equal feature references. That deduplication ends at the cell boundary: a stroke crossing many cells repeatedly feeds its complete range table into hashes. Part values are fed per reference; class strings appear in both feature and piece hashing.

   Hashing now uses all cores. Each cell nevertheless allocates a 128 KiB-capacity feed buffer and copies its canonical inputs through it. These are buffered feeds, **not** separate cryptographic hashes per field.

   **Rules:** One decode’s underlying objective, Batches not items; previously All cores.

   **Root fix:** Make initial ingest one construction transaction, publishing final hashes after derived keeps are known. Hash immutable feature/tuple content once and compose cell dependencies from those digests plus geometry and derived presence. Digest composition changes §2.5’s canonical hash definition and therefore existing keys. Preserving current hashes permits caching canonical feature bytes, but cannot eliminate their repeated inclusion. A provisional/final builder boundary also changes §2.5’s writer lifecycle.

   **Expected cost:** Your change removed approximately **63% of old merge wall time and 71% of old derive wall time**. That strongly identifies this path as the historical dominant cost, without proving equivalent CPU savings. I would expect it still to explain a material portion—roughly **15–35%**—of each shortened stage, with considerable uncertainty.

2. **Merge resolves feature references through a disk-backed request/reply permutation.**

   **Where:** [merge.rs:235](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:235), [merge.rs:283](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:283), [merge.rs:534](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:534).

   Each original piece/interior run is read once, merged, and rewritten into dataset runs. Every surviving record generates an `Ask`, sorted by owner. Writing feature rows generates an `Answer`, sorted back by sequence. The dataset payload run is then read and decoded again, alongside the answers.

   Thus a surviving piece incurs **two payload decodes, one additional payload write, two auxiliary sorts, and two auxiliary write/read cycles inside merge**. Its original cell ordering is retained; the code does not sort the full geometry twice. It sorts two representations of its reference instead. Spill consolidation adds further cycles.

   The initial piece/interior/tuple branches overlap, and sorts/decodes have parallel portions. Reference joining and final consumption remain serial.

   **Rules:** One write, One sort, One decode, All cores.

   **Root fix:** Carry an ingest-local feature handle from production. Assign final feature rows once, publish a dense handle-to-row translation, and translate references during the sole cell-order merge. Partition that translation within the memory budget rather than routing each piece through two external sorts. Preserve duplicate identity semantics.

   This changes §2.8’s record identities/handles and merge protocol; final §2.5 feature ordering can remain unchanged.

   **Expected cost:** Likely **25–45% of the current ~7 s merge**, including associated serialization. This path touches essentially every piece, not merely the small low-zoom subset, and creates substantial extra traffic relative to the 0.9 GB Paris store.

3. **The run abstraction repeatedly turns batches into independently allocated records and back into bytes.**

   **Where:** [runs.rs:75](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:75), [runs.rs:107](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:107), [runs.rs:155](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:155), [runs.rs:198](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:198), [records.rs:354](/Users/moguzy/Projects/map-baker/crates/ingest/src/records.rs:354), [records.rs:690](/Users/moguzy/Projects/map-baker/crates/ingest/src/records.rs:690).

   `Sorter::push` fully encodes every record merely to estimate memory use, discards those bytes, then `RunWriter::push` encodes it again. When spilling occurs, consolidation decodes the chunks and encodes another complete run before its consumer decodes it.

   Reading copies buffered file contents into a raw batch, then constructs owned records. Each piece allocates coordinate and keep vectors, plus indices for lines. Features allocate parts, ranges, attribute vectors and strings. Parallel decoding changes who performs those allocations, not their number. The heap merge yields one owned record at a time; even single-file consumers use that abstraction.

   **Rules:** One decode, One write, Batches not items.

   **Root fix:** Use flat batch-owned payload arenas and offset-based record descriptors. Sort descriptors, retain already encoded payloads where needed, and consume merged spill streams directly instead of materializing another consolidated run. Account memory from owned buffer sizes without encoding records.

   This changes §2.8’s private run representation, not the logical store contract.

   **Expected cost:** Roughly **15–30% of merge**, substantially overlapping finding 2; derive also pays it for level spools. Turkey’s 158 s system CPU is consistent with excessive I/O/allocation work, but cannot attribute that time specifically to this scope.

4. **Derive physically rewrites permanent base geometry because low levels share its files.**

   **Where:** [writer.rs:259](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:259), [writer.rs:469](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:469), [writer.rs:545](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:545).

   `levels` creates fresh cell tables. At finish, `copy_base` serially appends **every base piece, vertex and interior column** after the new low levels. It allocates an adjusted vertex-start vector per dataset and rewrites the base index with shifted offsets. Part keeps are separately copied and modified.

   Feature attributes and ranges are retained; this is not a rewrite of every store file. But unchanged base geometry is read and written again immediately after merge wrote it. The new files are subsequently reread for hashing.

   **Rules:** All cores and the intended One write discipline. The literal “before the store” qualification does not excuse this unnecessary second store write.

   **Root fix:** Give permanent base geometry and replaceable derived levels separate physical segments and independent offsets. Replace only derived segments and presence columns. Initial ingest can share the same builder without publishing an intermediate complete store.

   Change §2.5’s “all levels share one set of tables” layout. Logical cells, feature identities and read results need not change.

   **Expected cost:** I would budget **10–25% of current derive wall time** for copying/index reconstruction, excluding rehashing. Confidence is limited because the supplied 0.9/12 GB store totals do not separate base geometry from attributes and levels.

5. **The store writer forces a serial row-to-column scatter through scalar append calls.**

   **Where:** [merge.rs:55](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:55), [merge.rs:85](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:85), [writer.rs:333](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:333), [writer.rs:393](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:393), [columns.rs:118](/Users/moguzy/Projects/map-baker/crates/store/src/columns.rs:118), [attrs.rs:131](/Users/moguzy/Projects/map-baker/crates/store/src/attrs.rs:131).

   After the initial parallel branches, feature rows and cells are written through one mutable writer. Each feature makes seven fixed-column scalar appends, four per part, plus ranges and attributes. Each piece makes seven scalar appends.

   Geometry follows another chain: owned piece vectors → `CellBuf` copies → separate x/y/keep scratch arrays → column buffers or file writes. The x and y arrays each require a separate traversal.

   **Files are not opened per feature or cell.** Each column is opened once per writer with a persistent 64 KiB `BufWriter`; later hashing reopens/maps the columns. The fault is serial, fine-grained production into these buffers, not millions of file opens.

   **Rules:** All cores, Batches not items.

   **Root fix:** Accept columnar batches, reserve deterministic destination ranges, and let workers construct/write disjoint dataset or cell segments. Keep ordering as an index property instead of requiring all payload production through one ordered mutable object.

   Extend §2.5’s row-at-a-time writer interface and ordered-cell submission contract.

   **Expected cost:** Approximately **10–25% of current merge**, overlapping finding 3’s materialization costs. The original merge’s ~one-core utilization and this serial tail support the concern; the exact current fraction is unknown.

6. **Tuple deduplication requires a second complete feature scan and another request/reply sort pair.**

   **Where:** [merge.rs:56](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:56), [merge.rs:379](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:379), [merge.rs:481](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:481).

   `tuples` decodes **every feature run**, including polygon and point attributes that it does not use. `rows` subsequently decodes those runs again.

   Each line-range occurrence hashes its complete values, enters a value-bearing `TupleUse` sort, is written/read, and produces a `TupleAnswer` sorted back into range order and written/read. Repeated values are carried until the value sort deduplicates them.

   **Rules:** One decode, One sort, Batches not items.

   **Root fix:** Emit tuple definitions and occurrence handles separately when ranges are produced. Deduplicate definitions once; translate handles through a compact mapping while writing range columns. Keep bulky feature attributes outside this operation.

   §2.8 explicitly prescribes the present hash-order/sequence-order protocol, so the plan itself must change. §2.5 can retain distinct tuple rows.

   **Expected cost:** Plausibly **10–20% of current merge**. The unnecessary second scan covers Paris’s millions of non-line features; range-specific expense depends on range counts not supplied. This overlaps finding 3.

7. **The low-level pyramid repeatedly sorts and serializes results already available in memory.**

   **Where:** [derive.rs:223](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:223), [derive.rs:333](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:333), [derive.rs:402](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:402), [derive.rs:743](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:743), [derive.rs:807](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:807).

   Parents do consume their children’s strands: **there is no full z13 geometry reread per zoom**. However, each level sorts strands into owner order, joins and filters them, then sorts into store order. The next parent repeats that ordering work.

   Only base-cell extraction within each top cell is parallel. Top cells, stitching, parent reduction and spool emission proceed serially. Completed cells are encoded into per-level runs, reread into freshly allocated strands, copied into `Scratch`, then converted into store columns. Spool payload includes derivation-only state: approximately `10 × vertices + 4 × line vertices + 53 × strands + 12 × cells` bytes, before run framing, in each I/O direction.

   Separately, a base interior at level `l` is revisited for each read level `l..P`: **P−l+1 reads and presence checks**.

   **Rules:** One sort, One decode, All cores, Batches not items. The level spool alone is one pre-store write, not two.

   **Root fix:** Reduce independent subtrees in parallel, retain a common owner ordering and merge ordered child descriptors. Send completed batches directly to independently writable level segments. Read each interior once and distribute it to eligible levels.

   Logical level/staircase semantics remain unchanged. §2.5 needs independently writable level outputs; §2.8 needs batch rather than owned-strand transport.

   **Expected cost:** Likely **10–30% of current derive**, highly dependent on surviving low-level geometry. The supplied 17 M base vertices cannot establish the spool volume or a firmer share.

8. **Derive materializes rejected geometry and recomputes presence instead of carrying it.**

   **Where:** [derive.rs:149](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:149), [derive.rs:276](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:276), [derive.rs:355](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:355), [derive.rs:479](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:479).

   Part keeps are computed once for the writer, then recomputed from size per non-point piece and per visited interior. `base_strands` first reads/rebases the entire cell, then expands a piece back to `WorldXY` and allocates/copies keep/index vectors, **before** testing `s.present(P)`. Rejected non-point pieces therefore pay both materializations.

   Surviving geometry is filtered before the first stitch and again at that same level. Line vertices failing the keep test repeatedly consult feature/range tables to determine whether they are boundaries.

   **Rules:** Batches not items, Cheap arithmetic first; serial part-keep traversal also breaks All cores.

   **Root fix:** Carry a derived presence column accessible to both writer and level builder. Gate pieces by class/part metadata before touching geometry. Gather only survivors into flat scratch, carrying boundary information explicitly. Filter once per required threshold.

   Extend §2.5 with a selective/batch read path and shared derived-keep view; no geometry semantics need change.

   **Expected cost:** Potentially **10–25% of current derive** on building-heavy input, because many small features cannot reach low zooms. This is less certain than the full-data-pass findings: rejected vertex counts are missing, and the estimate overlaps finding 7.

9. **Store cutting reads all selected geometry twice and rebuilds unchanged cell hashes.**

   **Where:** [cut.rs:37](/Users/moguzy/Projects/map-baker/crates/store/src/cut.rs:37), [cut.rs:124](/Users/moguzy/Projects/map-baker/crates/store/src/cut.rs:124), [cut.rs:226](/Users/moguzy/Projects/map-baker/crates/store/src/cut.rs:226).

   The first walk only needs feature references, but `walk` calls full `Store::read`, copying/rebasing every selected vertex. The second walk repeats that read, converts positions back to world coordinates, remaps references and writes columns. Selected attributes are also converted into owned values. Both walks are serial; finish rereads output for hashing.

   **Rules:** One decode/materialization, All cores, Batches not items.

   **Root fix:** Inside `kiln_store`, scan only reference columns first, then copy selected column spans directly with batched reference remapping. Reuse source cell hashes: the cut retains whole cells and hash inputs exclude row numbers. Rebuild only the resulting tree.

   No public §2 contract change is required; this is an internal cut implementation change.

   **Expected cost:** **Zero of the supplied ingest timings**—`cut` is separate. The redundant walk accounts for roughly half its geometry-read/materialization work; its share of total cut time is unknown without a cut timing.

10. **Successful ingest has no lifecycle that retires consumed work files.**

   **Where:** [ingest/lib.rs:149](/Users/moguzy/Projects/map-baker/crates/ingest/src/lib.rs:149), [runs.rs:119](/Users/moguzy/Projects/map-baker/crates/ingest/src/runs.rs:119), [merge.rs:23](/Users/moguzy/Projects/map-baker/crates/ingest/src/merge.rs:23), [derive.rs:43](/Users/moguzy/Projects/map-baker/crates/ingest/src/derive.rs:43), [writer.rs:619](/Users/moguzy/Projects/map-baker/crates/store/src/writer.rs:619).

   Sorter removes its spill chunks, and derive removes its own directory. The ingest driver simply returns after the passes. Upstream runs and merge’s split payloads, asks, answers and tuple runs survive. The store writer intentionally leaves `.work` alone.

   This explains why large work files outlive successful ingest; it does not establish the exact composition of Turkey’s 21 GB without inspecting those artifacts.

   **Rule:** One write’s explicit bounded-work and cleanup requirements.

   **Root fix:** Make ingest own artifact lifetimes, retiring each run after its last consumer commits and removing remaining owned scratch after successful completion. Resume checkpoints may survive failure, not successful ingest. Coordinate this with removal of the extra materializations above.

   §2.5 already assigns ownership correctly. §2.3’s `--from-pass` behavior needs an explicit retained-checkpoint policy if restarting completed ingests is intended.

   **Expected cost:** This directly explains the retained disk footprint, **not a separable share of elapsed ingest time**. The time spent creating those files is counted in earlier findings.

The intended flow would assign feature and tuple handles once, transport flat batches, and perform the one necessary cell ordering without rewriting geometry to resolve references. Workers would write independent immutable base segments while computing reusable content dependencies. A bounded subtree reduction would derive presence and low levels from those batches, preserve useful ordering, and write directly to separate level segments. Finalization would publish one index/tree/manifest and retire consumed scratch.

This requires **reworking the contracts between stages**, particularly §2.8’s reference/tuple protocol and §2.5’s single ordered writer and shared-level files. It is larger than fixing several functions. The existing bottom-up pyramid can remain conceptually intact.

The reader already provides borrowed attributes and one reusable-buffer geometry rebase; it does not require owned attribute decoding. Geometry is copied per read, and strings are UTF-8-validated on access. Its index-only `cells` API permits cache checks without geometry reads, so this scope alone does not explain Turkey’s 239 CPU seconds of warm bake. Merge and derive do not call union, snap or validity processing; those kernels cannot explain their reported times.