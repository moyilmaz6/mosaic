# 11. Cloud compute: renting GPUs vs CPU-only for a planet bake

Researched 2026-11-16. Tags: **[P]** read from a provider page, **[A]** third-party aggregator of provider prices (instances.vantage.sh, which republishes AWS/GCP list prices; its pages say updated 2026-11-17), **[I]** inferred or from general knowledge, verify before spending.
All prices: USD per hour, Linux, **us-east-1 (AWS)** or **us-central1 (GCP)**, fetched 2026-11-16. Spot prices move continuously; treat them as a snapshot.

## 1. How renting a GPU works

- A GPU is part of a fixed instance shape. On AWS you pick a G-family size (GPU count and vCPU/RAM are bundled); on GCP the L4 (G2) and RTX PRO 6000 (G4) come as fixed machine types, while the T4 attaches to N1 machines. [P: AWS G6/G4 pages, GCP GPU docs]
- Billing is per second like any VM. A stopped-and-deleted VM costs nothing; the image, driver and scratch disk are yours to rebuild each time (use a prebuilt machine image).
- GPU instances are subject to a separate vCPU quota. AWS: "Running On-Demand G and VT instances" and "All G and VT Spot Instance Requests", counted in vCPUs, per account and region; new accounts typically start low or at zero, and increases are requested in Service Quotas and may be denied based on account history. [I from a doc summary; confirm with `aws service-quotas list-service-quotas`]
- GCP: most new projects start with zero GPU quota; Spot (preemptible) GPUs need their own quota separate from on-demand, plus a global GPU total (`GPUS_ALL_REGIONS`). Free-trial accounts get none. [I from search results, Feb 2026 blog and Google docs snippets]
- Spot: two-minute interruption notice (AWS) [I]. GPU spot pools are smaller than CPU pools, so capacity errors and interruptions are more likely than for CPU spot; AWS publishes only bucketed 30-day interruption rates in the Spot Instance Advisor (check g6/g5/g4dn in the target region) [I]. A planet bake must therefore checkpoint per stage, or use on-demand for the GPU stage. Note spot discount on GPU instances varies hugely (g6.2xlarge 22%, g4dn.2xlarge 60%, g6e.2xlarge 8%) [A].
- Regions: GCP L4 is in about 17 locations (US: Iowa, S. Carolina, Virginia, Oregon, Las Vegas; EU: Belgium, London, Frankfurt, Netherlands, Zurich), T4 and RTX PRO 6000 in similar sets. [P: GCP gpu-regions-zones] AWS G6 is widely available but not everywhere [I].

## 2. Candidates (single GPU, batch-sized)

| Instance | vCPU | RAM GiB | GPU / VRAM | OD $/h | Spot $/h | Local NVMe | Src |
|---|---|---|---|---|---|---|---|
| **AWS GPU** | | | | | | | |
| g4dn.2xlarge | 8 | 32 | T4 / 16 GB | 0.752 | 0.301 | 225 GB | A, specs P |
| g6.2xlarge | 8 | 32 | L4 / 24 GB | 0.978 | 0.760 | 450 GB | A, specs P |
| g6.4xlarge | 16 | 64 | L4 / 24 GB | 1.323 | 0.985 | 600 GB | A, specs P |
| g6.8xlarge | 32 | 128 | L4 / 24 GB | 2.014 | 0.950 | 450 GB | A, specs P |
| g5.2xlarge | 8 | 32 | A10G / 24 GB | 1.212 | 0.883 | 450 GB | A |
| g6e.2xlarge | 8 | 64 | L40S / 48 GB | 2.242 | 2.066 | 450 GB | A |
| g7e.2xlarge | 8 | 64 | RTX PRO 6000 Blackwell / 96 GB | 3.363 | 1.954 | 1900 GB | A |
| g4ad.2xlarge | 8 | 32 | AMD Radeon Pro V520 | 0.541 | n/a | 300 GB | P (AWS page) |
| **AWS CPU** | | | | | | | |
| r7g.2xlarge (Graviton3; the Europe run) | 8 | 64 | none | 0.428 | 0.205 | none | A |
| r7g.4xlarge | 16 | 128 | none | 0.857 | 0.494 | none | A |
| c7g.8xlarge (Graviton3) | 32 | 64 | none | 1.160 | 0.513 | none | A |
| c8g.8xlarge (Graviton4) | 32 | 64 | none | 1.276 | 0.469 | none | A |
| c7a.8xlarge (EPYC 9R14, x86) | 32 | 64 | none | 1.642 | 0.593 | none | A |
| c7gd.8xlarge (Graviton3) | 32 | 64 | none | 1.452 | 1.063 | 1900 GB | A |
| **GCP CPU** | | | | | | | |
| c4a-standard-32 (Arm) | 32 | 128 | none | 1.437 | 0.779 | none (-lssd variant has) | A |
| c4d-standard-32 (x86) | 32 | 124 | none | 1.512 | 0.636 | none (-lssd variant has) | A |
| **GCP GPU** | | | | | | | |
| g2-standard-8 / -16 | 8 / 16 | 32 / 64 | L4 / 24 GB | not verified | not verified | none | P specs |
| g4-standard-* (RTX PRO 6000, 96 GB) | from 6 | n/v | 1/8 to 8 GPUs | not verified | not verified | n/v | P specs |

Notes:
- GCP GPU prices were not obtained: the aggregator showed $0.29/h for g2-standard-8, which cannot include the L4 and is discarded; Google's own pricing page did not render. Get them from cloud.google.com/compute/gpus-pricing or the Cloud Billing Catalog API before any comparison. GCP T4 ends support 2027-08-01 [P]. On Google, data-center-class CPU instances (C4A/C4D) cost about as much as AWS equivalents [A].
- AWS G6 also has fractional-GPU shapes (g6f: 1/8 to 1/2 L4, 3 to 12 GB) [P]; not relevant for planet-scale work.
- Sizes beyond one GPU (g6.12xlarge, 4x L4; g4dn.metal) exist but a wgpu baker will drive one adapter.
- AWS GPU sizes cap CPU at 8 to 16 vCPU for the cheap shapes. The 32 vCPU L4 shape (g6.8xlarge) is the fair match to a 32 vCPU CPU box and, notably, its spot price (0.95) is under half its on-demand.

## 3. Break-even speed-ups

Definition: GPU box cheaper if `T_cpu / T_gpu > P_gpu / P_cpu`, where `T` is the **end-to-end wall time of the whole bake on each machine as priced** (including CPU-only stages: decode, merge, PMTiles write). Drop the measured end-to-end ratio into the table. Because the GPU instance often has fewer vCPUs, measure on the actual GPU shape, never on "GPU stage speedup alone"; if only a fraction `g` of the CPU box's time is the GPU-able stage (speedup `s`) and the GPU box has `r = vCPU_cpu/vCPU_gpu` times fewer cores, then `T_cpu/T_gpu = 1 / ( (1-g)*r + g/s )`. If `r` is 4 (8 vCPU GPU box vs 32 vCPU CPU box), even an infinitely fast GPU stage yields at most `1/((1-g)*4)` overall, so `g` must exceed about 0.75 before the GPU shape can ever win. [I]

Ratio = P_gpu / P_cpu, from table prices (inferred arithmetic).

| GPU instance | Reference CPU | vCPU match | OD ratio | Spot ratio |
|---|---|---|---|---|
| g4dn.2xlarge | r7g.2xlarge | 8 vs 8 | 1.76x | 1.47x |
| g6.2xlarge | r7g.2xlarge | 8 vs 8 | 2.28x | 3.71x |
| g5.2xlarge | r7g.2xlarge | 8 vs 8 | 2.83x | 4.31x |
| g6e.2xlarge | r7g.2xlarge | 8 vs 8 | 5.24x | 10.1x |
| g7e.2xlarge | r7g.2xlarge | 8 vs 8 | 7.86x | 9.5x |
| g6.4xlarge | r7g.4xlarge | 16 vs 16 | 1.54x | 1.99x |
| g6.8xlarge | c7g.8xlarge | 32 vs 32 | 1.74x | 1.85x |
| g6.8xlarge | c8g.8xlarge | 32 vs 32 | 1.58x | 2.03x |
| g6.8xlarge | c7a.8xlarge | 32 vs 32 | 1.23x | 1.60x |
| g6.2xlarge | c7g.8xlarge | 8 vs 32 | 0.84x | 1.48x |
| g7e.2xlarge | c7g.8xlarge | 8 vs 32 | 2.90x | 3.81x |

Reading: with matched cores, an L4 machine needs the whole bake to run roughly 1.5 to 2x faster than the same-priced Arm/x86 box; a high-end GPU (L40S, RTX PRO 6000) needs 5 to 10x versus 8-vCPU CPU boxes and about 3 to 4x versus a 32-core box. The cheap rows (g4dn T4, g6.4xlarge, g6.8xlarge) are the only plausible winners for a modest speedup. A 2x whole-job speedup is a lot for a pipeline dominated by IO, parquet decode and tile encoding.
CPU spot has a much lower price than GPU spot except g4dn and g6.8xlarge, so comparing spot GPU vs on-demand CPU (or the reverse) will mislead; compare like with like.

Cost per planet bake = `hours × $/h` for the measured shape plus scratch and egress; a measured time of `T` hours on a 32-core spot Graviton box costs about `T × 0.47 to 0.51` (c7g/c8g.8xlarge) [A].

## 4. Running Vulkan/wgpu headless

- **Drivers.** AWS documents NVIDIA Tesla, GRID and gaming driver variants per family; G4dn, G5, G6, G6e, G7, G7e support all three, and the page lists Vulkan among the APIs for all three types [P: docs.aws.amazon.com install-nvidia-driver]. Drivers come from: AWS AMIs with the driver preinstalled, a public NVIDIA download, an AWS-customer S3 bucket (GRID/gaming), or NVIDIA's site [P]. g6f/gr6f shapes support GRID only [P]. Whether the Tesla/data-center driver exposes a usable Vulkan ICD on a headless Linux box without X is not confirmed by the page; verify with `vulkaninfo` on a launched instance. [I]
- **Image.** Stock Ubuntu/Amazon Linux plus the NVIDIA proprietary driver (kernel module and `libnvidia-glcore`/Vulkan ICD JSON) is enough for wgpu's Vulkan backend. Build one machine image (AMI) with the driver pinned and reuse it. [I]
- **Containers.** Need NVIDIA Container Toolkit with the `graphics`/`utility` capabilities (not just `compute`) so the Vulkan ICD is mounted. [I]
- **Dependency risk.** Yes, it reintroduces a closed-source third party: the proprietary NVIDIA driver (and CUDA-less is fine), the cloud's GPU AMI or S3 driver bucket, and the Linux kernel/driver version coupling. It is a different class from a Maven package (no transitive resolution and it can be vendored: mirror the `.run` installer and the AMI in your own account), but it is a single-vendor, non-reproducible binary on the hot path, and the main risk is silent output differences between drivers. Mitigation: pin driver version in the image, keep a CPU path as the reference (and as production fallback), and run lavapipe/llvmpipe (Mesa software Vulkan) only as a **correctness oracle** in CI, not for speed. AMD G4ad instances use AMD's driver instead [P] and are a weaker, cheaper but low-support option. [I]
- Apple Silicon (Metal) needs none of this.

## 5. Apple Silicon in the cloud (EC2 Mac)

| Fact | Value | Src |
|---|---|---|
| Types | mac-m4.metal (10 CPU cores, 24 GB), mac-m4pro.metal (14, 48 GB), mac-m4max.metal (16 cores, 128 GB, 40 GPU cores), mac-m3ultra.metal (28 cores, 256 GB, 60 GPU cores), plus older M1/M2 | P: aws.amazon.com/ec2/instance-types/mac |
| Sold as | Dedicated Hosts only, bare metal | P |
| Minimum | 24-hour minimum allocation (Apple licence); billed per second afterward; release any time after 24 h | P |
| Purchase | On-demand or Savings Plans (up to 44% off, 3-year); no spot | P; spot N/A on aggregator |
| Price | mac-m4pro.metal $1.97/h (so a 24 h minimum is about $47); mac2-m2pro.metal $1.56/h; M4 Max and M3 Ultra prices not retrieved | A |
| Local disk | M4 and M4 Pro hosts include a 2 TB instance store | P |
| Regions | not listed on the page; check Dedicated Hosts pricing | P |

Verdict: realistic for one-off "same hardware as the laptop" runs (a day's minimum of about $47 for an M4 Pro, plus the bake) and for validating Metal output, but not for a cost-optimised production planet bake: no spot, a 24 h floor, 14 cores at $1.97/h compares unfavourably with 32 Graviton cores at $0.51 spot or $1.16 to 1.28 on-demand. [I]

## 6. Data-side costs

- **Overture hosting.** Public S3 bucket `overturemaps-us-west-2` in **us-west-2**, GeoParquet; also mirrored on Azure; STAC catalog at stac.overturemaps.org/catalog.json points to the latest release. [P: docs.overturemaps.org/getting-data, release notes]
- **Compute in us-west-2 (AWS):** S3 to EC2 in the same region is free; per-request cost is $0.0004 per 1,000 GETs on S3 Standard, normally borne by the bucket owner for a public non-requester-pays bucket (not confirmed). [P: aws.amazon.com/s3/pricing; ownership I]
- **Compute in another AWS region:** inter-region transfer example $0.02/GB (Oregon to N. Virginia) [P], so 580 GiB (about 623 GB) is about $12.5. Scratch and output stay in that region.
- **Compute on GCP or elsewhere:** data leaves AWS to the internet; list egress is of the order $0.09/GB (the S3 page shows $0.09/GB for one region as an example; first 100 GB/month free) [P example], so about $56 per full read of 580 GiB. Parquet column pruning and bbox filters reduce this for extracts, not for a full-planet bake. [I]
- **Takeaway:** run the planet bake in us-west-2 on AWS and the read is free. GCP loses roughly $50 to $60 per run plus transfer time, which is small against compute but breaks "free read". Check GPU/CPU spot capacity in us-west-2 specifically (prices above are us-east-1; us-west-2 can differ).
- **Scratch.** Several hundred GB: use instance-store NVMe where included (g6.2xlarge 450 GB, g6.4xlarge 600 GB, g7e.2xlarge 1.9 TB, c7gd.8xlarge 1.9 TB) [P/A], else EBS gp3 (about $0.08/GB-month, so 500 GB for a day is about $1.3) [I]. Instance-store is ephemeral and lost on stop or spot interruption. r7g/c7g/c8g have none and need EBS.

## Open items for the measured experiment

1. Obtain GCP g2/g4 prices from Google directly; fetch us-west-2 on-demand and spot prices for the final shortlist.
2. Run `vulkaninfo` on a g6.xlarge and a g4dn.xlarge (cheap, minutes) to confirm headless wgpu works with the Tesla vs GRID driver, then price with the real end-to-end ratio in section 3.

## Sources (accessed 2026-11-16)

- https://aws.amazon.com/ec2/instance-types/g6/ , /g4/ , /mac/ (P)
- https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/install-nvidia-driver.html (P)
- https://aws.amazon.com/s3/pricing/ (P)
- https://docs.overturemaps.org/getting-data/ (P)
- https://docs.cloud.google.com/compute/docs/gpus , /gpus/gpu-regions-zones (P)
- https://instances.vantage.sh/aws/ec2/{g4dn.2xlarge,g5.2xlarge,g6.2xlarge,g6.4xlarge,g6.8xlarge,g6e.2xlarge,g7e.2xlarge,r7g.2xlarge,r7g.4xlarge,c7g.8xlarge,c8g.8xlarge,c7a.8xlarge,c7gd.8xlarge,mac-m4pro.metal,mac2-m2pro.metal} (A)
- https://instances.vantage.sh/gcp/{c4a-standard-32,c4d-standard-32} (A)

---

# Part B. Does Planetiler use explicit SIMD?

Checked the local shallow clone (HEAD dated 2026-11-14; read only, nothing run).

- **No.** A case-insensitive search of the whole tree for "simd" and "incubator" returns zero hits; there is no `jdk.incubator.vector`, no `--add-modules` flag, and no Vector API use in Java source or POM. The build targets Java 25 (`maven.compiler.release` 25).
- **Dependencies:** geometry is pure-Java JTS; the tile and bitmap work uses hppc and RoaringBitmap; the only native code is behind compression and storage: lz4-java and snappy-java (JNI), sqlite-jdbc, and jnr-ffi (used for `madvise` in `Madvise.java`). Those C libraries may use SIMD internally for LZ4/Snappy, but nothing in Planetiler's own simplify/clip/encode path does. [from POM and source; "may use SIMD internally" is I]
- **Implication:** any vector speed Planetiler has comes from JIT auto-vectorisation of simple loops and from its multi-threaded design, not explicit SIMD. A Rust implementation with NEON/AVX2 for coordinate transforms, clipping, simplification, delta/zigzag encoding and bulk compression has real headroom over Planetiler. The honest ceiling is set by memory bandwidth, Parquet decode and sorting, so expect gains to be uneven. Compare against Planetiler's measured per-stage times before claiming a number. [I]
