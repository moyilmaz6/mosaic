# 05 — GPU acceleration: where it pays, and which stack

Status: research, no decisions. Date: 2026-11-16.

Evidence markers used throughout:
- **[M]** measured on this machine (only hardware facts; no performance was measured for this note)
- **[P]** published claim (paper, vendor doc, changelog, benchmark by someone else), linked
- **[R]** my reasoning or estimate, not yet backed by a measurement

## TL;DR

1. Most of a tile bake is irregular, variable-length, branchy work over many small objects. That suits CPU threads with SIMD better than GPUs. On a base M4 the CPU and GPU also share one 120 GB/s memory bus, so memory-bound stages gain almost nothing by moving to the GPU. [R]
2. Two stages are realistic GPU candidates: (a) per-zoom tile binning plus clip/snap/simplify of quantized integer coordinates, and (b) building tile keys and radix-sorting them. Both pay only if they run back to back with the data kept on the device. [R]
3. Robust geometry (validity repair, union/dissolve, line merge), tile encoding, compression and archive writing should stay on the CPU. [R, with prior art below]
4. For the edit-bake-view loop on a city extract, caching (parse Overture once into a columnar coordinate cache) and incremental rebakes will matter more than the GPU. A city bake on a 10-core M4 should already take seconds on CPU. [R, to be confirmed by experiment E0]
5. The CPU path must be first-class, not a fallback. Production hardware is unknown, and the cheapest cloud machines have no GPU. Build CPU-first, and add the GPU as an optional accelerator for the one or two stages that prove themselves. [R]
6. If the GPU goes in, wgpu 30 is the sensible default stack, with rust-gpu or CubeCL worth a spike for single-source kernels. Pick CUDA only if production turns out to be NVIDIA and the CUDA library ecosystem is wanted. [R]

## Development machine [M]

`sysctl` / `system_profiler`: Apple M4, 10 CPU cores (4 performance + 6 efficiency), 10-core GPU, Metal 4 support, 24 GB unified memory.
Published: 120 GB/s memory bandwidth ([Apple newsroom via AnandTech](https://www.anandtech.com/show/21387)), about 4.3 TFLOPS FP32 theoretical peak ([cpu-monkey](https://www.cpu-monkey.com/en/igpu-apple_m4_10_core)). [P]
M4 is Apple GPU family 9, which matters for 64-bit atomics (below). [P]

What this means [R]:
- **No transfer cost.** The GPU reads the same DRAM as the CPU, so there is no PCIe copy.
- **No bandwidth gain.** A stage that just streams bytes (decode, projection, compaction) is limited by the same 120 GB/s whichever processor runs it. The 4 P-cores alone can pull a large share of that bus.
- **Where the GPU can still win:** compute-dense kernels, or irregular kernels where thousands of threads hide memory latency better than 10 cores do.
- **Other hardware differs.** A Mac Studio (M-Ultra class, several hundred GB/s, much larger GPU) or a discrete NVIDIA card (HBM or GDDR at 1–3 TB/s, but behind PCIe at roughly 25–60 GB/s) moves these conclusions in opposite directions. See "How the answer changes with production hardware".

## Per-stage verdicts

| # | Stage | Data-parallel? | Main obstacles | Verdict |
|---|---|---|---|---|
| 1 | Parquet decompression and column decode | Across pages and row groups only | zstd is sequential within a frame; no GPU zstd outside CUDA | **CPU-with-SIMD** (arrow-rs). On NVIDIA, libcudf is plausible but a heavy C++ dependency |
| 2 | WKB geometry decode | Across features, after an offset scan | Variable length, unaligned f64, memory-bound | **CPU**, done once into a columnar cache. Do not bother with GPU |
| 3 | Mercator projection and quantization | Fully | Needs f64 (no f64 on Metal); memory-bound; cheap | **CPU-with-SIMD**, done once at ingest into u32 world coordinates |
| 4 | Per-zoom clip to tile plus buffer | Per (segment, tile) | Variable output (count, scan, write); one huge polygon vs millions of small ones; fill tiles inside polygons | **Plausible**, the strongest GPU candidate, only as part of a device-resident chain |
| 5 | Simplification | Per feature; DP is recursive | Recursion, data-dependent depth, skew; Visvalingam needs a priority queue | **Plausible** if fused with #4 (grid snap plus DP via segmented scan); otherwise CPU |
| 6 | Validity repair, union/dissolve, line merge | Poorly | Exact predicates, topology, sweep lines, graph traversal | **Do not bother**: CPU (i_overlay/geo) |
| 7 | Min-size filter, label points | Area: fully. Polylabel: no | Polylabel is an iterative priority-queue search | Area filter: fold into the #4 kernel. **Label points: CPU** |
| 8 | Assign features to tiles, sort by tile id | Fully (key generation plus radix sort) | Forward progress on Apple; planet scale exceeds device memory | **Strong GPU win if keys are already on the device**; otherwise parallel CPU radix sort is enough |
| 9 | Tile encoding (MVT, MLT) | Across tiles (coarse) | Varints, protobuf framing, key/value dedup via hashing | **CPU** (rayon per tile). Do not bother with GPU |
| 10 | Compression (gzip/zstd) | Across tiles only | Deflate and zstd are sequential per stream; GPU codecs are CUDA-only | **CPU** (libdeflate/zstd per tile); none for local dev |
| 11 | Archive writing (PMTiles) | No | I/O, dedup hashing, directory build | **CPU**. Do not bother |

## Stage-by-stage detail

### 1. Parquet decompression and column decode
- **Parallelism.** Overture ships zstd-compressed GeoParquet with a native `bbox` struct column usable for row-group pruning ([GDAL tutorial](https://gdal.org/en/stable/tutorials/vector_geoparquet_tut.html), [Wherobots](https://wherobots.com/blog/overture-maps-data-cloud-native-geoparquet-apache-sedona)). [P] Parallelism is per page and per row group. Each zstd frame is sequential. [R]
- **CPU baseline.** zstd 1.5.7 decompresses at about 1.5 GB/s per core on Silesia ([zstd README](https://github.com/facebook/zstd)). [P] Spread across 10 cores, decompression is not the bottleneck for a city extract (hundreds of MB). [R]
- **GPU prior art.**
  - libcudf reads Parquet on the GPU, with zstd decoded through nvCOMP ([cuDF I/O docs](https://docs.nvidia.com/cudf/26.10/cudf/io/io/)). nvCOMP's zstd yields files 3–8% larger than libzstd's ([NVIDIA blog](https://developer.nvidia.com/blog/encoding-and-compression-guide-for-parquet-string-data-using-rapids)). [P]
  - Blackwell has a hardware decompression engine for Snappy, LZ4 and Deflate/GZip, up to 600 GB/s, but **not zstd** ([nvCOMP DE FAQ](https://docs.nvidia.com/cuda/nvcomp/decompression_engine_faq.html), [NVIDIA blog](https://developer.nvidia.com/blog/speeding-up-data-decompression-with-nvcomp-and-the-nvidia-blackwell-decompression-engine/)). [P]
  - A B200 microbenchmark reports about 155 GB/s zstd output with nvCOMP ([arXiv 2512.02189](https://arxiv.org/pdf/2512.02189)). [P]
  - There is no GPU zstd or Parquet decoder for Metal or wgpu that I could find. [R]
- **Rust CPU path.** arrow-rs/parquet 60.1.0 (2026-10-28) is active and fast: 3–9x faster footer parsing since 57 ([Arrow blog](https://arrow.apache.org/blog/2025/10/23/rust-parquet-metadata/)), plus late materialization ([Arrow blog](https://arrow.apache.org/blog/2025/12/11/parquet-late-materialization-deep-dive/)). [P]
- **Verdict.** CPU. This stage runs once per Overture release per extract. Cache its output and it leaves the edit loop entirely. [R]

### 2. WKB decode
- **Parallelism.** Variable-length records, byte-aligned, with unaligned little-endian f64. Decode is parallel across features once offsets are known (Arrow binary columns already carry offsets). The work is pure memory streaming. [R]
- **Verdict.** It is cheap on CPU and gains nothing on a shared bus. The better move is to stop paying for WKB on every bake: convert once to a GeoArrow-style columnar layout (`geoarrow` 0.10.0, 2026-11-06) or straight to the projected u32 coordinate cache (stage 3). GeoParquet 1.1 also allows native GeoArrow encoding instead of WKB ([GeoParquet 1.1](https://geoparquet.org/releases/v1.1.0)). [P/R]

### 3. Projection and quantization
- **Parallelism.** Perfectly parallel. Mercator y needs `ln(tan(...))`.
- **Precision.**
  - An f32 longitude near 180° has a ULP of about 1.5e-5°, roughly 1.7 m. A z14 tile with extent 4096 has units of about 0.6 m at the equator. So f32 lon/lat is **not sufficient**, and the transform needs f64. [R]
  - Metal has no f64 at all ([Apple forums](https://developer.apple.com/forums/thread/709663), [W3C list](https://lists.w3.org/Archives/Public/public-gpu/2022Apr/0006.html)). wgpu's `SHADER_F64` is Vulkan/DX12 only. [P]
  - Double-single emulation exists ([luma.gl](https://luma.gl/docs/api-guide/shaders/gpu-floating-point-precision)) but is slow and fragile. [P]
- **Key design point [R].**
  - Project once on CPU in f64 into **u32 world coordinates** (2^32 units per world, about 9 mm at the equator). That is enough for extent-4096 tiles up to z20.
  - Everything downstream (tile assignment, clipping against tile edges, snapping) then becomes integer arithmetic. Integers are exact, portable across CPU and GPU, and work on every wgpu backend.
  - Tile-local coordinates (world minus tile origin, including buffer) fit in about 16–20 bits. That makes even f32 arithmetic exact for clip intersections when scaled carefully, or i32 with a 64-bit intermediate. `SHADER_INT64` is native-only in wgpu (Metal MSL 2.3+, Vulkan, DX12 with DXC; [wgpu CHANGELOG v0.20](https://github.com/gfx-rs/wgpu/blob/trunk/CHANGELOG.md)). [P]
- **Verdict.** CPU with SIMD, done once at ingest. It is milliseconds per 10^7 points. [R]

### 4. Clipping to tile bounds plus buffer, per zoom
- **Parallelism.**
  - Tile clipping uses an axis-aligned rectangle. Lines: per-segment Liang-Barsky or Cohen-Sutherland. Polygons: Sutherland-Hodgman against four half-planes, or Planetiler-style slicing. Each (segment, tile) pair is independent. [R]
  - Output length varies, so the standard GPU pattern is two passes: count, then exclusive prefix sum, then write ([stream compaction](https://www.scitepress.org/Papers/2009/17836/17836.pdf)). [P]
- **Obstacles [R].**
  - **Skew.** A forest or water polygon spans thousands of z14 tiles, while buildings span one. Parallelizing per feature starves the GPU, so work has to be decomposed per segment and per tile.
  - **Fill tiles.** Polygons need interior tiles that no edge touches. Planetiler handles this by detecting tiles fully inside a polygon without clipping ([Planetiler ARCHITECTURE](https://github.com/onthegomap/planetiler/blob/main/ARCHITECTURE.md)). On the GPU that means a per-row winding or backdrop pass.
  - **Ring reassembly.** Sutherland-Hodgman leaves degenerate edges along tile borders. These are usually acceptable in MVT.
- **Prior art.**
  - The closest analogue is Vello's (formerly piet-gpu) path pipeline on wgpu: path monoid scan, segment-to-tile binning, backdrop prefix sum for interior coverage, then per-tile work. Large inputs need multi-pass scans because WGSL has no cross-workgroup sync ([Skia VelloComputeSteps.h](https://skia.googlesource.com/skia/+/main/src/gpu/graphite/compute/VelloComputeSteps.h), [vello 0.12.0](https://docs.rs/crate/vello/latest)). [P] This proves the pattern works on wgpu, and also shows how much engineering it takes. [R]
  - General polygon clipping on GPU: Ashan, Puri, Prasad (CCGrid 2023) report up to 40x over sequential Foster's algorithm, in CUDA ([paper](https://www.cs.mu.edu/~satish/papers/GH_GPU_Camera_ready.pdf)). [P] Rectangle clipping is a much easier special case. [R]
  - cuSpatial is no longer a reference to build on: RAPIDS stopped publishing it as of v25.06, June 2025 ([RSN 45](https://docs.nvidia.com/datascience/notices/rsn0045/)). [P]
- **Verdict.** Plausible, and the most promising. It is worth it only when it is contiguous with binning (#8) and snapping (#5) on device-resident u32 coordinates, and only at scale: many zooms times many vertices. For a single city extract it may not beat 10 cores. [R]

### 5. Simplification
- **Douglas-Peucker.** Recursive, with depth that depends on the data. A GPU version restructures it into regular work using segmented scans and reports at least 10x over multi-core CPU on embedded GPUs ([ICCS 2020](https://www.iccs-meeting.org/archive/iccs2020/papers/121370232.pdf)). [P]
- **Visvalingam.** Needs a global priority queue per line, so it is effectively sequential. Avoid it on GPU. [R]
- **GPU-friendly alternatives [R].**
  - At a 4096 extent, most of the "simplification" is snapping to the integer grid, dropping duplicates, and removing collinear points. That is a pure map plus compaction, ideal for GPU.
  - DP with a tolerance of about 1/16 to 1/4 pixel can follow, per feature, using bounded iterations with a work stack instead of recursion.
  - Another option is "parallel DP lite": process each segment independently, then fix up borders.
- **Seam consistency.** Planetiler simplifies in scaled world coordinates per zoom before slicing, so shared edges are simplified identically on both sides of a tile border. Simplifying after clipping would break seams. Keep that order on GPU too. [R]
- **Verdict.** Plausible only when fused with #4. On its own it is CPU (`geo` 0.33.1 has DP and VW). [R]

### 6. Validity repair, union/dissolve, line merging
- **Why it stays on CPU.** These need robust predicates, topology graphs, sweep lines and ring/graph traversal, with heavily sequential dependencies. I found no production GPU polygon-union library; cuSpatial never shipped overlay and is now discontinued. [P/R]
- **Rust CPU options.** `i_overlay` 9.2.0 (2026-11-15) is the engine behind `geo` BooleanOps ([geo source](https://docs.rs/crate/geo/0.33.0/source/src/algorithm/bool_ops/mod.rs)). `geo` advises `unary_union` for many-polygon unions. [P]
- **Better lever [R].** Limit dissolve and merge to the few layers and low zooms that need them (landuse, water, roads at z≤10). Precompute the results per Overture release and cache them, outside the edit loop.
- **Verdict.** Do not bother.

### 7. Min-size filtering and label points
- **Area and length filtering.** A shoelace or length reduction per feature, trivially parallel and cheap. Fold it into the #4/#5 kernel if those run on GPU; otherwise CPU. [R]
- **Label points.** Polylabel is an iterative cell-subdivision priority search, so it stays on CPU. Centroid or bbox-centre on GPU is a cheap approximation if the style accepts it. [R]
- **Verdict.** Area filter goes wherever the geometry is. Label points: CPU.

### 8. Assigning features to tiles and sorting by tile id
- **Parallelism.** Generating a key per (feature, zoom, tile) is a map. Sorting the (tile id, feature index) pairs is the textbook GPU win. [R]
- **Published GPU sort numbers [P].**
  - A portable WebGPU hybrid radix sort reaches about 1G elements/s on an M1 Max (16M elements). A Metal port using real subgroup ballots reaches about 3G/s, partly because wgpu has overhead ([Linebender sorting notes](https://linebender.org/wiki/gpu/sorting/)).
  - Onesweep's single-pass decoupled lookback can deadlock or stall on GPUs without a forward-progress guarantee, and Apple is the notable case ([Linebender](https://linebender.org/wiki/gpu/sorting/), [Gridwise](https://gridwise-webgpu.github.io/gridwise/sort), [gpuweb#4437](https://github.com/gpuweb/gpuweb/issues/4437)). PlayCanvas ships OneSweep only for NVIDIA ([PlayCanvas source](https://app.unpkg.com/playcanvas@2.21.1/files/build/playcanvas/src/scene/graphics/radix-sort/compute-radix-sort.d.ts)).
  - Portable choice: a multi-pass reduce-then-scan radix sort, or Gridwise's lookback with fallback.
- **CPU comparison [R].** A parallel LSD radix sort of 64-bit keys plus 32-bit payloads on 10 cores is memory-bound at a few hundred million pairs per second. Expect the GPU to be about 2–5x faster on the sort kernel itself, which is significant only when the sort dominates.
- **Scale [R].** At planet scale the key stream (billions of entries) exceeds device memory, so the sort becomes chunked external sorting like Planetiler's, with the GPU sorting chunks. A city extract fits easily.
- **Verdict.** Strong win *if* keys are produced on the device by #4. As a standalone offload from CPU, it is marginal on M4 and plausible on a discrete GPU only with large batches.

### 9. Tile encoding (MVT / MLT)
- **MVT [R].**
  - The geometry command stream (MoveTo/LineTo/ClosePath, delta, zigzag) is scan-friendly. Varints need a length pass plus prefix sum.
  - Per-tile key and value tables need dedup (hash maps), protobuf nesting needs length prefixes computed bottom-up, and tile sizes vary wildly.
  - All of that is doable on GPU, but it is a lot of machinery for little gain. Tiles are independent, so a rayon `par_iter` over tiles already saturates every core.
  - I found no GPU MVT encoder prior art.
- **MLT [P].** Columnar, with FastPFOR, delta, RLE and Morton/Hilbert encodings (`mlt-core` 0.22.2, 2026-11-16). The paper reports up to 3x faster *decode* than MVT and smaller tiles ([arXiv 2508.10791](https://arxiv.org/html/2508.10791v1)). Its GPU angle is client-side: pre-tessellated meshes go straight to the renderer. FastPFOR is a CPU SIMD codec. [P/R]
- **Verdict.** CPU. Do not bother with GPU.

### 10. Compression
- **Parallelism.** Deflate and zstd are sequential per stream, but tiles are many small independent streams, so the parallelism is across tiles on CPU (`libdeflater` 1.26.1, `zstd` 0.14.4). [R]
- **GPU options.** nvCOMP GDeflate and Blackwell's engine are CUDA-only, mostly decompression, and change ratios ([nvCOMP algorithm selection](https://docs.nvidia.com/cuda/nvcomp/algorithm_selection.html)). Nothing comparable exists for Metal or wgpu. [P]
- **Local loop [P/R].** PMTiles v3 allows tile compression `none` ([spec](https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md)). For the dev loop, skip compression and compress only release builds. That beats any accelerator.
- **Verdict.** CPU.

### 11. Archive writing
- PMTiles writing is sequential I/O plus content hashing for dedup plus directory building (`pmtiles` 0.28.1). It is CPU work and cheap next to geometry. **Do not bother.** [R]

## Restructuring for the GPU

If the GPU earns its place, it should own one contiguous, device-resident segment [R]:

```
CPU, once per Overture release (cached on disk):
  Parquet -> WKB -> f64 Mercator -> u32 world coords (columnar: coords[], ring_offsets[], feature_offsets[])
  plus attributes and dissolve/merge precomputes

GPU, per bake, per zoom range (no readback between steps):
  upload coords (zero-copy-ish on UMA)
  -> per-zoom snap + DP simplify (seam-consistent)
  -> segment->tile binning, counts, prefix sum
  -> rect clip (lines/polygons) + fill-tile detection + area/length filter
  -> emit (tile_key, feature_idx, geom_offset, geom_len) + compacted tile-local i16/i32 coords
  -> radix sort by tile_key
  readback sorted index + coords

CPU: per-tile MVT/MLT encode (rayon) -> optional compression -> PMTiles write
```

- **Readback.** One readback per bake (or per zoom batch), not per stage. On UMA, wgpu still makes `MAP_READ` buffers `COPY_DST`-only unless the native `MAPPABLE_PRIMARY_BUFFERS` feature is enabled. So there is a GPU-side copy at roughly 100 GB/s, cheap but not free. Apple's shared storage mode is the true zero-copy path ([Apple storage modes](https://developer.apple.com/documentation/metal/choosing-a-resource-storage-mode-for-apple-gpus)). [P/R]
- **The edit loop.** Most style edits change attribute filters, zoom ranges or layer assignment, not geometry. So the dominant edit-loop win is caching per-zoom geometry by (feature, zoom), plus incremental rebakes of affected tiles, not raw kernel speed. Design this first; it is independent of GPU. [R]

## GPU stack comparison (as of 2026-11-16)

| Stack | Version (date) | Compute capability | Portability | Maturity / risk | Dependency weight |
|---|---|---|---|---|---|
| **wgpu** (WGSL via naga) | 30.0.2 (2026-11-12) | Good, with gaps: no f64 on Metal; `SHADER_INT64` native-only; 64-bit atomics min/max only on Metal (Apple9 or Apple8+Mac2), all ops on Vulkan/DX12; subgroups native; no cross-workgroup sync or forward progress; default 128 MiB binding / 256 MiB buffer (adapter can raise, binding capped near 4 GiB) | Metal, Vulkan, DX12, GL, WebGPU | High for graphics; compute used in production by Vello and Burn/CubeCL. Breaking release about every 3–6 months | Moderate; pure Rust plus naga |
| **Metal direct** (objc2-metal) | objc2-metal 0.3.2 (2025-10); `metal` crate 0.33 deprecated | Best on Mac: simdgroup ops and barriers, Metal 4; still no f64 | Apple only | Bindings OK; wgpu itself moved to objc2-metal (Jan 2026) | Light |
| **Vulkan via ash** | ash 0.38.0 (Vulkan 1.3.281, 2024-04) | Full: int64, 64-bit atomics, subgroups, f64 where hardware has it | Linux/Windows/Android; Mac via MoltenVK | Thin, stable, unsafe; huge boilerplate | Light crate, heavy code |
| **CUDA from Rust** | cudarc 0.19.10 (2026-09); NVIDIA cuda-oxide 0.1→0.3 (May→Oct 2026, experimental); Rust-CUDA rebooted 2025 | Full, with CUB sort/scan, nvCOMP, libcudf | NVIDIA only; not on the dev Mac | cudarc solid for host side; Rust kernel compilers still experimental | Heavy (CUDA toolkit; C++ libs via FFI) |
| **OpenCL** | opencl3 0.12.4 (2026-10) | Adequate | Deprecated on Apple since 2018 | Declining | Light |
| **rust-gpu** (Rust → SPIR-V, then naga → MSL) | spirv-std 0.11.0 (2026-10-13) | Kernels in Rust; runs through wgpu, so it inherits wgpu's limits | Same as wgpu | Medium-low; pinned nightly toolchain | Toolchain weight |
| **CubeCL** | 0.11.4 (2026-11-09) | Kernels in Rust via proc macros; wgpu (incl. Metal), CUDA, HIP, CPU backends | Broad, including CPU | Driven by Burn and ML (tensors, matmul); frequent breaking releases | Heavy |

Sources: [wgpu CHANGELOG](https://github.com/gfx-rs/wgpu/blob/trunk/CHANGELOG.md) (64-bit atomics introduced in v22.1.0 2024-07; passthrough shaders non-experimental in v29; binding cap fix in Unreleased), [wgpu Limits 30.0.2](https://docs.rs/wgpu/latest/wgpu/struct.Limits.html), [metal crate deprecation](https://docs.rs/crate/metal/latest), [wgpu objc2-metal PR](https://github.com/gfx-rs/wgpu/pull/5641), [Rust-CUDA reboot](https://rust-gpu.github.io/blog/2025/03/18/rust-cuda-update), [cuda-oxide 0.1](https://phoronix.com/news/nvidia-cuda-oxide-0.1), [cuda-oxide 0.3](https://phoronix.com/news/CUDA-Oxide-0.3), [rust-gpu on every GPU](https://rust-gpu.github.io/blog/2025/07/25/rust-on-every-gpu), [CubeCL/Burn](https://burn.dev/blog), crates.io versions checked 2026-11-16. [P]

Assessment [R]:
- **wgpu.** The right default if the GPU is used. It runs natively on the dev Mac and on any Linux GPU in production. Passthrough shaders (MSL, SPIR-V) give an escape hatch for backend-specific tuning. Its compute weaknesses (no forward progress, multi-pass scans, binding limits, a validation layer) are known and workable, as Vello shows.
- **Metal direct.** Fine for a spike measuring the ceiling on this Mac. As the architecture, it is a dead end while production hardware is unknown.
- **CUDA.** The most capable option, and the only one with ready-made GPU Parquet, zstd and sort libraries. It only makes sense if production is NVIDIA. It splits dev (Mac) from prod and pulls in a large C++ toolchain, which runs against the supply-chain motive for this project.
- **Single-source kernels (rust-gpu, CubeCL).** The most interesting option for CPU/GPU parity: the same Rust kernel body could run on CPU and GPU. Both are less mature than wgpu, and CubeCL's abstractions are tuned for dense tensors rather than irregular geometry. Worth a time-boxed spike, not a commitment.
- **OpenCL.** No.

## The CPU path

| Option | What it means | Maintenance cost | When it fits |
|---|---|---|---|
| A. Full dual implementation | Every GPU stage also exists on CPU, kept in sync | High: about 2x code for those stages, parity tests forever | Only for the 1–2 GPU stages; the CPU version doubles as the test oracle |
| B. CPU fallback only where there is no GPU | Same as A in practice; the fallback must be correct, so it must be tested | Same as A, with worse test coverage | Not a real saving over A |
| C. Software adapter | Run the same wgpu kernels on Mesa lavapipe/llvmpipe (Linux) or WARP (Windows) | Low code, but very slow; Mac has no first-party software adapter | CI correctness tests on GPU-less runners, not production |
| D. GPU required | No CPU path for those stages | Lowest | Only if production is guaranteed to have GPUs, which is unknown |
| E. Single-source kernels | Kernel bodies written once in `no_std` Rust over integer coordinates, called from rayon on CPU and compiled by rust-gpu or CubeCL for GPU | Medium; tied to an immature toolchain | Attractive if a spike shows the toolchains hold up |

Recommendation [R]:
- **CPU-first everywhere.** It is required anyway for stages 1–3, 6, 7 (labels), 9, 10 and 11.
- **GPU-accelerated variants only for #4/#5/#8**, behind a stage trait, with the CPU version as the reference (option A, limited to those stages).
- **Option C** for CI on GPU-less runners.
- **Option E** is worth one spike, because it could cut the dual-maintenance cost.

## Keeping CPU and GPU results identical

- **Integer coordinates end to end on the GPU segment** (u32 world, i32 tile-local). Integer add, mul and shift are bit-exact everywhere. The precision problem goes away instead of being managed. [R]
- **Exact intersections [R].** Compute clip intersections with an explicit integer rounding rule: i64 products where `SHADER_INT64` exists, otherwise tile-local values small enough that f32 products are exact. Avoid relying on FMA contraction; WGSL does not guarantee rounding behaviour and implementations may fuse.
- **Determinism [R].**
  - No float atomics.
  - Atomics only for counters whose final value, not order, matters.
  - Output positions come from prefix sums, which are deterministic.
  - Stable sort with full tie-break keys (tile, layer, sort key, feature id).
- **Acceptance test [R].**
  - Target: byte-identical PMTiles between CPU and GPU paths on fixtures.
  - Weaker fallback: decode the tiles and compare canonical geometries (same vertices after normalizing ring start and orientation), plus a tolerance report.
  - Run on Metal, Vulkan and lavapipe in CI.

## How the answer changes with production hardware [R]

| Production hardware | Effect |
|---|---|
| Cloud Linux, CPU only (cheapest; likely default) | GPU path irrelevant; CPU design is everything. Scale-up means more cores, chunked external sort, per-region parallelism |
| Apple Silicon Mac Studio (M-Ultra class) | Several times the bandwidth and GPU cores of base M4, still UMA: #4/#5/#8 on GPU become clearly worthwhile; wgpu or Metal |
| Cloud NVIDIA (L4/A10/H100/B200) | Large GPU compute and bandwidth, but data crosses PCIe once per batch. GPU segment pays at planet scale. CUDA libraries (CUB, nvCOMP, libcudf) become tempting; wgpu on Vulkan works but leaves performance on the table (forward-progress-based algorithms, mature sort/scan libraries) |
| AMD/Intel GPUs | Vulkan via wgpu; CUDA unavailable |

## Cheap experiments to prove or kill the GPU case

Ordered, each time-boxed, each with a kill criterion. Run on a fixed extract: Paris (Île-de-France) and Rome, all Overture themes used by the style, z0–z15.

- **E0 — CPU baseline profile (about 3–5 days, prerequisite).**
  - Minimal rayon CPU pipeline: cached u32 coordinates, clip, simplify, sort, MVT, no compression, PMTiles.
  - Report per-stage wall time on the M4.
  - Kill (for the local-loop goal): if the whole city bake from cache takes about 5 s or less, or if #4/#5/#8 together are under about 40% of bake time, the GPU cannot materially shorten the loop. Stop, and revisit only for planet-scale production.
- **E1 — Tile keys plus radix sort (about 3 days).**
  - Generate (tile_key u64, feature_idx u32) for 10M, 100M and 300M entries.
  - Compare CPU parallel radix sort against wgpu: a portable multi-pass radix, an existing WGSL implementation, or a quick port.
  - Measure end to end, including upload, readback and pipeline creation.
  - Kill: under 2x end-to-end speedup at the city-scale size.
- **E2 — Fused clip plus snap plus area filter at a single zoom (about 1–2 weeks).**
  - WGSL two-pass count/scan/emit over u32 coordinates for roads (lines) and buildings plus landuse (polygons) at z14.
  - Deliberately include one huge polygon to test skew handling and fill tiles.
  - Compare against the E0 CPU stage, with byte-for-byte parity checked on output coordinates.
  - Kill: under 2x on the M4, or parity failures that need float tolerances.
- **E3 (only if production may be NVIDIA) — Rented GPU (about 2 days).**
  - Rerun E1/E2 via wgpu-Vulkan on a rented NVIDIA box, against a 32–64 vCPU instance at similar hourly cost.
  - Compare cost per bake, not speed.
- **Optional E4 — Single-source spike (about 3 days).**
  - Port the E2 clip kernel to rust-gpu or CubeCL and run the same function body on CPU (rayon) and GPU.
  - Judge toolchain friction and parity.

GPU stays in the architecture only if E0 shows the candidate stages dominate and E1 or E2 clears its bar. Until then, design the stage interfaces (columnar u32 coordinate buffers, offset arrays, sorted index output) so a GPU stage can drop in later. This costs nothing and keeps the CPU design clean. [R]

## Open questions

1. What is the production bake hardware: CPU-only cloud, Apple Silicon, or NVIDIA? This decides whether wgpu or CUDA, and whether the GPU matters at all.
2. What is the target bake time for the city loop, and the acceptable planet bake time and cost?
3. What do typical style edits touch? This decides whether per-zoom geometry caching and incremental rebakes eliminate most of the work.
4. MVT only, or MLT too? It affects the encoder, not the GPU question.
5. Is byte-identical CPU/GPU output a hard requirement, or is canonical-geometry equality acceptable?
6. Does the supply-chain motive rule out large native toolchains (CUDA toolkit, libcudf) outright?
