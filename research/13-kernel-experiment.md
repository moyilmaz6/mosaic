# 13 - Geometry kernel: CPU vs SIMD vs GPU, measured

Tags: **[M]** measured here, **[X]** extrapolated (assumptions stated), **[R]** reasoning. Throwaway code: scratchpad `kernel/` (Rust, ~2.2 k lines incl. WGSL). Raw logs: `kernel/results_final.txt` (1/16-1x), `results_run1.txt` (CPU 4x, 16x), `results_gpu.txt` (GPU 4x, 16x, giants).

## 1. Setup

- Machine: Apple M4 (4 P + 6 E cores, 10-core GPU), 24 GB unified memory, macOS 27.2.1. rustc 1.95.0, release, thin LTO, 1 codegen unit.
- Crates: wgpu **30.0.2** (2026-11-12; naga 30.0.2; Metal backend; read the 30.0 changelog for the new write-only mapping API and `MAPPABLE_PRIMARY_BUFFERS`), rayon 1.12, bytemuck 1.25, pollster 0.4.
- **The machine was not quiet.** OrbStack (a Docker VM, not ours, not touched) used 60-110% of a core with 7-9 GB RSS throughout; load average 7-15, free memory 52-80%. Every case runs 3-5 times; tables quote the **minimum** with the median in brackets where it differs by >10%. 16x runs were under memory pressure (see 4).
- Workload [M]: Paris, 2,205,585 features, 18,558,837 vertices (12 §7). Sub-batches are strided samples (every 16th/4th feature, keeps the layer mix); 4x and 16x are copies translated by multiples of the z4 tile (identical work per copy). Giants: the 12 §5 sample, converted to the same flat layout; land+water (7,154 polygons, 14.65 M vertices, z7+/z4+) and division_area (9,966, 18.6 M, z0+, illustrative only: not a baked layer).

## 2. What the kernel does (identical across all approaches)

Per feature and zoom (minzoom..15), from u32 world columns plus ingest scalars (bbox, a 16-bit "alive at zoom" mask from unsimplified area/length, per 09):
1. **Classify**: dead (below minzoom or min size), **single** (bbox, quantized, touches exactly one buffered tile, i.e. crosses no buffer line), or **multi**.
2. **Quantize** to the global zoom grid (extent 4096, round half up, `(w>>s)+((w>>(s-1))&1)`), then tile-local.
3. **single**: plain integer Douglas-Peucker per ring (tol 1.6 units below z15, 1 unit at z15; first index wins ties), emit.
4. **multi**: insert vertices at every crossing of a buffer line (x,y = k*4096 +- b; i64 math, truncating division), **anchored DP** between those cut points (09's locality contract, so results do not depend on work grouping), then one-pass x-slab and y-slab split (Planetiler-style sweep, never per-tile rescans), connectors along slab edges only into rows with real content, and **fill tiles counted as row spans** from centre-line crossings, never materialized. Points: copy to each touched tile.
5. Output: per tile item, ring headers + packed i16 tile-local x/y.

Not implemented: polygon repair/snap-validity (G6), line-precision bits (G7), merges, label grid, holes' own min-size, antimeridian. Anchors are the inserted cut points (09 allows "<= 2 extra vertices per crossing"). These are the same omissions on every approach, so they do not bias the comparison, but they make all absolute times lower bounds.

Work at 1x Paris [M]: 3.28 M feature-zoom items: 394 k dead (12%), 2.49 M single (76%), 391 k multi (12%); 28.8 M vertex-zoom visits; 3.36 M tile items out; 3,294 fill tiles. Single items with <= 256 vertices (the GPU's share): 2.49 M items, **23.4 M of the 28.8 M visits (81%)**.

## 3. Approaches

- **CPU scalar**: feature-major (all zooms of a feature while its vertices are in cache), rayon over feature chunks.
- **CPU SIMD**: zoom-major restructuring. SoA bbox columns and a branch-free classify loop per zoom (auto-vectorized), item lists, vectorizable quantize loops, explicit NEON (`i32x4`) for the DP max-distance scan on runs > 8 vertices. Multi path unchanged (irregular). "Same-structure scalar" runs the same structure without the vectorized pieces, to attribute gains per sub-step.
- **GPU (wgpu/WGSL)**, integer only, no i64: (a) dense classify over feature x zoom, exclusive scan (3-level, workgroup 256), scatter into an item list; (b) per item, DP once into worst-case slots (private 256-bit keep mask, 64-entry stack, overflow falls back to CPU: never happened), scan of counts, compact. A two-pass count/recompute/write variant was also measured (slower, 4). Buffers allocated once and reused across runs. **Left out on the GPU: the whole multi path (cut, anchored DP, slab clip, fill) and single items with > 256 vertices**; they run on the CPU. The GPU therefore gets the uniform 81% of visits; this favours the GPU column, because the excluded part is the expensive part per visit.
- **"GPU" total** = GPU classify+DP, then the CPU residual (multi + large single) afterwards. **"GPU uniform part"** = the GPU DP on a CPU-built item list, nothing else. **Hybrid** = CPU SIMD classify builds the item list, GPU does the uniform part while rayon does the residual concurrently.

## 4. Results [M]

Wall time, kernel only (no store read, no encode). Throughput in input vertices/s (features/s = vertices/s / 8.4).

| batch | V (M) | CPU 1 core | CPU 10 cores | SIMD 10 cores | GPU total | GPU uniform part | hybrid |
|---|---|---|---|---|---|---|---|
| 1/16 Paris | 1.16 | 36 ms | 7.9 ms (147 M/s) | 9.4 ms | 9.5 ms | 4.6 ms | 5.5 ms (7.3) |
| 1/4 | 4.6 | 127 ms | 21 ms (217 M/s) | 24 ms | 26 ms | 11.5 ms | 17 ms (24) |
| **1x Paris** | 18.6 | **484 ms** | **97 ms (191 M/s)** | 94 ms | 104 ms | 42 ms | **63 ms (295 M/s)** |
| 4x | 74 | 2.31 s | 0.34 s (218 M/s) | 0.79 s | 0.49 s | 0.24 s | 0.49 s |
| 16x | 297 | - | 2.90 s (102 M/s) | 3.95 s | 6.65 s | 3.49 s | 9.27 s |
| giants land+water | 14.7 | 2.78 s | 0.51 s | 0.54 s | 0.64 s | 8 ms (2% of visits) | 0.61 s |
| giants division_area | 18.6 | - | 1.92 s | 1.64 s | - | - | 1.83 s |

GPU breakdown at 1x (min of 5): GPU busy from timestamps: classify 5.1 ms, scans 12.5 ms (of which 11 ms the dense 26.5 M-entry classify scan), scatter 2.4, **DP once 21.5 ms**, compact 2.4. Wall from submit to done: 43 ms (pure) / 26 ms (uniform part). Readback (direct map of a `STORAGE|MAP_READ` buffer, plus copy to a Vec): 2.5-4 ms for 83 MB. CPU prep for hybrid (SIMD classify + partition): 11 ms. Hybrid critical path: prep 11 + max(GPU 26, CPU residual 46) + readback 3. Two-pass DP (count, scan, recompute+write): GPU 40 ms busy, total 130 ms vs 104 ms single-pass.

Same uniform items on CPU (SIMD single phase, 10 cores): 45 ms; on 1 core: 290 ms. **GPU on the uniform part: 21.5 ms busy, ~2x ten M4 cores**.

Upload of the 1x inputs (228 MB, coordinates + offsets + scalars) [M]:

| method | 1/16 (22 MB) | 1x (228 MB) | 4x (912 MB) | 16x (3.6 GB) |
|---|---|---|---|---|
| `queue.write_buffer` (staged) | 4.4 ms | 46-57 ms | 0.41 s | 2.1 s |
| `mapped_at_creation` STORAGE (wgpu stages + GPU copy) | 4.4 ms | 47-56 ms | 0.29 s | 2.0 s |
| fresh `MAP_WRITE|STORAGE` buffer, memcpy (direct UMA) | 2.6 ms | 31 ms | 0.30 s | 0.81 s |
| **re-map already allocated buffers, memcpy** | 0.6 ms | **6-9 ms** | 32-60 ms | 0.10 s |

Unified memory does remove the copy across a bus, but not the cost of **allocating and wiring** fresh GPU memory: a fresh buffer costs ~4x the memcpy. With buffers reused (or the store decoded straight into mapped buffers) upload is a ~30 GB/s memcpy or nothing. Readback likewise: mapping the output buffer directly halved readback versus a staging copy (1x: 3-7 ms vs 8-14 ms).

Scaling [M]: CPU throughput is flat from 1/4x to 4x (190-220 M vertices/s) and falls at 16x (102 M/s, 2.4 GB of coordinates, memory pressure). The zoom-major SIMD structure loses at scale (4x 0.79 s, 16x 3.95 s vs 0.34/2.90 s feature-major): every zoom pass re-reads the feature from DRAM. GPU busy time scales linearly (DP 1.5/5.5/21.5/85/343 ms for 1/16..16x), so GPU throughput is ~1.1 G visits/s at every size above 1/4x, but **wall time at 16x was 4-5x the busy time** (1.84 s vs 0.43 s): ~10 GB of GPU buffers on a 24 GB machine with 7-9 GB taken by the VM paged. Below 1/4x Paris everything is under 25 ms and fixed overheads (submission ~2-5 ms, prep) dominate. The ranking never flips in favour of the GPU end to end: hybrid wins only at 1/16-1x by 30-50 ms, then loses as the CPU residual contends with the GPU for memory and cores.

Device creation 14-260 ms, pipeline compilation 0.12-0.23 s on first run, 2-3 ms when Metal's shader cache is warm. One-time, not in the tables.

## 5. SIMD: which sub-steps vectorize [M]

| sub-step (1x, 1 core) | same structure, scalar | vectorized | note |
|---|---|---|---|
| classify (all zooms) | 49 ms | 46 ms | SoA + branch-free: vectorizes, but is only 8% of the kernel |
| single: quantize + DP + emit | 290 ms | 296 ms | quantize loops auto-vectorize in both; NEON argmax rarely used: DP runs are 4-16 vertices (buildings median 6) |
| multi: cut, anchored DP, slab split, fill | 210 ms | 209 ms | branchy, data-dependent, not vectorizable |
| delta/zigzag/varint stand-in | 66 ms | - | varint is serial per value |

Explicit SIMD bought nothing measurable on this data: the work is short, variable-length runs, not long arrays. The compiler already vectorizes the few long loops (bbox, quantize) in plain code.

## 6. Correctness [M]

- GPU vs scalar CPU outputs are **bit-identical** for every GPU item at every size (2,492,890 items at 1x, 9,971,563 at 4x, plus giants), and SIMD vs scalar is identical for all 3.36 M tile items, including multi.
- Why it works without `SHADER_INT64`: single-tile coordinates are tile-local and < 4096 - 2b apart, so `|cross| < 2^26` fits i32; the DP split test `den*c^2 > num*len2` is done once per DP step with a 32x32->64 multiply built from 16-bit halves. No floats, no atomics in results, offsets from scans.
- The multi path on a GPU would need 64-bit products (cut points in global zoom coordinates reach 2^27 at z15, products 2^54): `SHADER_INT64` (native-only, Metal/Vulkan/DX12, not WebGPU) or a tile-local reformulation.
- Parity testing caught a real GPU bug: the extra workgroups of a 2-D dispatch wrote their scan sum out of bounds, which wgpu/naga's bounds-check policy **clamps onto the last element**, silently dropping the last 164 items. A CPU oracle compared item by item is not optional.

## 7. The kernel's share of a bake [M + X]

- Stand-in after the kernel (ring headers + delta/zigzag/varint of every output vertex): 66 ms on 1 core, 9.7 ms on 10 cores at 1x, i.e. **the kernel is ~88-91% of kernel + stand-in**. The stand-in is far cheaper than a real tail (attribute columns, MLT/FastPFOR, sort by tile, dedup hash, PMTiles write, optional compression), so 90% is an upper bound on the kernel share; 40-70% of a real bake is a plausible range [X].
- Amdahl on the GPU: the uniform part is 48% of the 10-core CPU kernel time at 1x (classify 8 ms, single 45 ms, multi 41 ms). An infinitely fast GPU caps the kernel gain at ~1.9x; measured hybrid **1.54x** (97 -> 63 ms). With a kernel share of 50% the whole-bake gain is at most ~1.3x; at 90% at most ~1.7x.
- For giants the uniform part is negligible (2% of visits fit the GPU path): no gain.

## 8. Local loop (Paris on this Mac) [M]

Kernel for all zooms 4-15 of Paris: **0.48 s on one core, 0.10 s on 10 cores, 0.063 s hybrid** (plus 6-31 ms upload unless buffers stay resident and are refilled in place). The GPU saves ~35 ms per city bake. 10's one-time Parquet ingest of the same extract was 0.44 s; the viewer, encode and write already exceed the kernel. The kernel is not where the city loop's time goes; on CPU it is already sub-second. A country (16x Paris here, 300 M vertices) is ~3 s on CPU, ~0.4 s of GPU busy time that this 24 GB machine could not realize because of memory.

## 9. Planet [X, extrapolated: labelled assumptions]

- Assumptions: planet store ~20-25 B vertices (09); 15-20 B behave like Paris (buildings, roads: 5.2 ns per input vertex on the 10-core M4); 2-5 B sit in large polygons costing like the giant land+water sample (35 ns per vertex; 103 ns for division_area, not baked). M4 10 cores ~ 1/3 of a 32-vCPU Graviton3 (c7g.8xlarge) on this integer code: a guess from P/E core mix, not measured.
- Kernel on the M4: 80-105 s for the Paris-like part + 70-175 s for large polygons, **~2.5-5 min**. On c7g.8xlarge ~1-2 min, i.e. **< $0.05 at $0.51/h spot** (11). The kernel is not a planet cost driver; a planet bake's hours come from elsewhere (I/O, sort, encode, as 08 says for Planetiler).
- GPU instances (NVIDIA L4 etc., **not measured**): an L4 is several times the M4 GPU, but the GPU-able share is at most ~48% of kernel time on urban data and ~0 on large polygons, so the whole-bake gain is bounded near 1.3x even with an infinite GPU, against a required 1.74x (OD) / 1.85x (spot) for g6.8xlarge vs c7g.8xlarge and 1.5-10x for the other shapes (11 §3). PCIe adds ~10 ms per 228 MB of input. Conclusion: GPU instances do not pay for this kernel.

## 10. What the data shape says, and what matters more than hardware [M + R]

- **Skippable before any heavy kernel**: 12% of feature-zoom items die on a precomputed mask; 76% are single-tile and need no clip at all; only 12% are multi. Classification from ingest scalars costs 8 ms for Paris.
- **The 12% multi items cost as much as the 76% single items** (41 vs 45 ms on 10 cores; 4.5x per item). Most of them are small features that merely cross a buffer strip (97.8% of feature-zooms fit one buffered tile, 12 §3b). A fast path for "fits inside one tile + buffer but crosses a buffer line" (anchored DP + copy to the 2-4 tiles, no slab machinery) is the largest remaining kernel lever, larger than any hardware choice [R].
- **Feature-major order beats zoom-major** on CPU (16x: 2.9 s vs 3.95 s): keep a feature hot across all its zooms. The GPU wants the opposite (uniform item lists); that is a cost of the GPU design, not just a feature of it.
- **Fill tiles must be spans**: the giant sample has 1.01 B fill tiles vs 5.5 M content tiles. The first version materialized them as connector edges and took 46 s (10 cores) instead of 4.5 s, with 10 B output words. Fill-as-spans is a correctness-of-design issue, not an optimization.
- **Large polygons are 7-20x more expensive per vertex** than Paris features (35-103 ns vs 5.2 ns) because one vertex feeds many zooms and tiles; at planet they may cost as much as all buildings. The LOD/per-zoom memoization 09 mentions, and low-zoom tile dedup, matter more there than kernel speed.
- Memory, not bandwidth: Paris reads 228 MB in 0.1 s on CPU (~2.3 GB/s of 120 GB/s). The kernel is latency/branch bound, so the unified-memory bandwidth argument for the GPU does not apply.

## 11. Recommendation

1. **CPU-only kernel, one code path**: rayon over work items, feature-major (all zooms per feature), integer arithmetic throughout, classification from ingest scalars, fill as spans. No explicit SIMD in the kernel: write plain loops over SoA columns where they are long (bbox, quantize, delta coding) and let the compiler vectorize; keep `core::arch` out of the codebase unless a later profile shows a long, regular loop (likely candidates are outside this kernel: decode, FastPFOR in MLT, hashing).
2. **No GPU in the design now.** Measured on this Mac, the best case (hybrid) saves ~35 ms per city and loses at country scale; the GPU-able half caps whole-bake gains near 1.3x, below every cloud break-even in 11; it adds a second implementation, a driver dependency, buffer residency management and a parity-test burden (the bound-check bug above shows why that burden is real).
3. **Keep the door open cheaply**: one interface, not a branch. A `trait GeomKernel { fn run(&self, items: &ItemBatch, cols: &Columns, out: &mut TileSink); }` over flat columns (u32 coords, offset arrays, scalars) with an item list sorted feature-major. The CPU implementation is the reference and the oracle; a GPU implementation could later take only the uniform single-tile subset via the same trait (the hybrid shape measured here: CPU classifies and partitions, GPU bulk, CPU residual), with buffers pooled and the store decoded straight into mapped buffers. Settings would pick the implementation; tiles stay identical (shown bit-exact here).
4. **Spend effort instead on**: the buffer-strip fast path for multi items; per-(feature, zoom) memoization for large polygons; the tail of the bake (encode, sort, write), which the stand-in shows is not free and will dominate once the kernel is ~0.1 s per city.
5. **If revisited, measure next**: the kernel with the multi fast path (it shrinks the residual that bounds the hybrid); the real tail cost (MLT encode + PMTiles) to pin the kernel share; one hour on a g6 L4 vs c7g with the same hybrid code, end to end, if planet cost ever matters; a quiet machine (no VM) to tighten the 16x numbers.

Measured: everything in 4-6 and 7's stand-in, on this M4 under background load. Extrapolated: kernel share of a real bake, planet times and cost, cloud CPU scaling, anything about NVIDIA. Unknown: planet vertex mix (how many vertices are in large polygons), real encode cost, L4 behaviour, and quiet-machine 16x GPU wall time.
