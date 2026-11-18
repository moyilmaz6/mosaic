# PLAN - Kiln

Implementation plan for Kiln, our map tile baking engine, in build order. Design source: `research/26-end-to-end-design.md`, with the final decisions of 2026-11-17 overriding it: no compression, no GPU, keep-zooms, facts stored once, no short-span absorption, a fixed 15 cm grid (research 28), each format private to one crate, plain coordinate storage first, shared borders simplified once (research 29). Where this plan names a value it is a placeholder unless the decisions fixed it; every number is a setting, set from measurement. The repository directory stays `map-baker`. The owner's renderer, Mosaic, is out of scope.

---

## 1. Overview

```
Overture release (GeoParquet: local hive dir or remote base URL)
  │  kiln ingest           kiln_ingest: plan → map → shared → shape → strokes → merge → derive
  ▼
STORE dir                  kiln_store: z13 base + levels 0..P, manifest (format private to kiln_store)
  │  kiln bake             kiln_bake: rules → plan → work items → unit fn per (tile, layer)
  │                            unit: key → cache copy | select → filter → clip → merge → order → encode (kiln_mlt)
  ▼
ITEM OUTPUTS per zoom      kiln_pmtiles::ItemWriter (data, entries, keys, fills)
  │  join (sequential)     kiln_pmtiles::join
  ▼
ARCHIVE  out.pmtiles + out.pmtiles.keys      (is the cache of the next bake)
```

The target data flow that replaces this path is section 10; it is a proposal until the owner approves it.

### Workspace

```
map-baker/
  Cargo.toml                 workspace, edition 2024, resolver 3, [workspace.lints], [workspace.dependencies]
  rust-toolchain.toml        channel = "1.100.0"
  crates/
    core/      kiln_core       nodes, Hilbert, tile ids, projection and grid, keep-zoom, dataset ids, ids, stable hash, run report
    settings/  kiln_settings   ingest settings + limits TOML, profile TOML; embedded defaults in crates/settings/defaults/{ingest,profile}.toml
    geom/      kiln_geom       dp (ring and stretch rules), cut (pieces + staircases), interior, clip (+ close), snap, valid, union
    store/     kiln_store      store writer, reader, manifest, content hashes, cut of a store
    ingest/    kiln_ingest     source (parquet, the only user of `parquet`), passes plan/map/shared/shape/strokes/merge/derive, external runs
    mlt/       kiln_mlt        LayerColumns → MLT v1 layer frame
    pmtiles/   kiln_pmtiles    item outputs, two-pass join, archive + key-file reader
    bake/      kiln_bake       effective rules, planner, item walk, unit function, cache lookup, watch
    cli/       kiln            binary; clap; calls one `run` per crate; build.rs computes the build id
    check/     kiln_check      dev-only binary `kiln-check` (not a dependency of anything): reference checks
```

Dependency direction (no cycles): `core` ← `settings` ← `geom`, `store` ← `ingest`; `core`, `settings`, `geom`, `store`, `mlt`, `pmtiles` ← `bake`; everything ← `cli`; `check` uses all plus dev judges.

**Each format is private to one crate.** How the store sits on disk is known only to `kiln_store`: ingest writes only through `StoreWriter`, and every other crate gets points from `Store` in the working form (2.5) and never reads a raw column. The tile format is private to `kiln_mlt` and the archive format to `kiln_pmtiles`. Any of the three can be replaced inside its crate; the proof of the change is a byte-identical archive (C3).

### Crates (latest stable, checked 2026-11-17)

| crate | version | used by | why |
|---|---|---|---|
| parquet | 60.1.0 (`default-features = false`, features `arrow`, `zstd`, `snap`) | kiln_ingest only | Overture input; feature names confirmed at build |
| arrow | 60.1.0 (only the array types parquet's arrow reader needs) | kiln_ingest only | nested column access |
| memmap2 | 0.9.12 | store, pmtiles | mmapped columns and previous archive |
| bytemuck | 1.25.2 | store | `&[u8]` → `&[u32]` etc. on mmaps |
| rayon | 1.12.0 | ingest, bake | all parallel work |
| blake3 | 1.8.7 | core, store, bake, pmtiles; build script of cli | content hashes, keys, build id |
| serde 1.0.229, toml 1.2.1, serde_json 1.0.154 | | settings, store, pmtiles, core | settings, manifest, report, PMTiles metadata |
| clap | 4.6.8 | cli, check | commands |
| thiserror 2.0.21 / anyhow 1.0.104 | | libraries / binaries | errors |
| libc | 0.2.191 | core | `getrusage` for CPU time and peak RSS |
| ureq | 3.5.2 | ingest (package N) | HTTP range reads, STAC |
| notify | 8.2.2 | bake (package L) | `bake --watch` |
| i_overlay 9.2.0, mlt-core 0.22.2 | | kiln_check only | union reference, MLT decode judge |

No compression crate is a dependency. `unsafe_code = "deny"` workspace-wide, allowed only at the `Mmap::map` calls in `kiln_store` and `kiln_pmtiles` and in `kiln_core`'s `rusage` module (`getrusage`).

**Build id.** `crates/cli/build.rs` hashes, with blake3, every `crates/**/*.rs`, `Cargo.lock` and `rust-toolchain.toml` by sorted relative path into `BUILD_ID: [u8; 32]`. The binary passes it to `Run::new`; libraries read it from `Run::build()`, so a source edit rebuilds the edited crate, its dependents and the binaries, not the whole workspace through `kiln_core`.

---

## 2. Shared names (fixed; Build agents build to these)

### 2.1 kiln_core

```rust
pub const BASE_LEVEL: u8 = 13;                       // fixed by design
pub const GRID_SHIFT: u32 = 4;                       // fixed: one grid step = 16 world units
                                                     // = 2^15 steps per z13 cell, 2^28 across the world (14.9 cm at the equator)
pub struct Node { pub z: u8, pub x: u32, pub y: u32 }
impl Node {
    pub fn root() -> Node;
    pub fn hilbert(self) -> u64;                     // index along the Hilbert curve at zoom z (= PMTiles order)
    pub fn from_hilbert(z: u8, h: u64) -> Node;
    pub fn tile_id(self) -> u64;                     // PMTiles v3 TileID
    pub fn from_tile_id(id: u64) -> Node;
    pub fn parent(self) -> Option<Node>;
    pub fn children(self) -> [Node; 4];              // in Hilbert order
    pub fn ancestor(self, z: u8) -> Node;
    pub fn rect(self) -> WorldRect;                  // half-open
    pub fn at(z: u8, p: WorldXY) -> Node;            // the node of level z holding p: half-open, the east edge in the last column
}
pub struct WorldXY { pub x: u64, pub y: u32 }       // 2^32 units across the world, y down; every stored position is a grid point;
                                                     // x in 0..=2^32 (lon -180 → 0, lon +180 → 2^32), y in 0..2^32
impl WorldXY {
    pub fn wrapped(self) -> WorldXY;                 // x mod 2^32: the east edge read as the west edge (twin keys, tiebreak)
}
pub struct WorldRect { pub min_x: i64, pub min_y: i64, pub max_x: i64, pub max_y: i64 } // unwrapped: x may leave 0..2^32
pub fn project(lon: f64, lat: f64) -> WorldXY;      // Web Mercator, latitude clamped, then grid_point
pub fn grid_point(x: f64, y: f64) -> WorldXY;       // nearest grid point per axis, ties to even; x clamped to 0..=2^32,
                                                     // y to 0..=2^32 - 16. The only rounding to the grid (project, G's range boundaries).
pub fn unproject(p: WorldXY) -> (f64, f64);
pub fn world_per_px(z: u8) -> f64;                   // 256 px tiles

// working form: what every crate outside kiln_store computes on
pub struct Frame { pub x: i64, pub y: i64 }          // origin in unwrapped world units, a grid point
pub struct GridXY { pub x: i32, pub y: i32 }        // grid steps from a frame origin; never wrapped
pub struct GridRect { pub min_x: i32, pub min_y: i32, pub max_x: i32, pub max_y: i32 }
impl Frame {
    pub fn world_copy(self, k: i64) -> Frame;        // reads world copy k: a stored x lands at x + k·2^32
    pub fn to_grid(&self, p: WorldXY) -> GridXY;     // (p - origin) >> GRID_SHIFT, no wrap
    pub fn to_world(&self, p: GridXY) -> WorldXY;    // the inverse of to_grid in the same frame, no wrap
    pub fn rect(&self, r: WorldRect) -> GridRect;    // rounds outward: a superset, exact for grid-aligned edges
}

pub struct KeepZoom(pub i16);                        // zoom in 1/16 steps, signed; NEVER = i16::MAX
impl KeepZoom {
    pub const NEVER: KeepZoom;
    pub const MIN: KeepZoom; pub const MAX: KeepZoom; // finite range: zoom -32.0 ..= 31.9375
    pub fn from_zoom(z: f64) -> KeepZoom;            // ceil to the 1/16 grid, clamp to MIN..=MAX
    pub fn threshold(z: u8, factor: f64) -> KeepZoom;// floor16(z - log2(factor)), may be negative; factor = profile / limit value, >= 1
    pub fn from_area(area: f64, floor_px: f64) -> KeepZoom;   // first zoom where a ring of planar area (world units²) >= floor² px²
    pub fn from_length(length: f64, floor_px: f64) -> KeepZoom;// first zoom where a line of planar length (world units) >= floor px
    pub fn present(self, t: KeepZoom) -> bool;       // self <= t   (the presence rule, used everywhere)
}

pub enum OvertureType { Address, Bathymetry, Building, BuildingPart, Division, DivisionArea,
    DivisionBoundary, Infrastructure, Land, LandCover, LandUse, Place, Segment, Water } // no Connector
pub enum GeomKind { Point, Line, Polygon }
pub struct DatasetId { pub ty: OvertureType, pub kind: GeomKind }  // Display/FromStr: "segment.line", "water.polygon"
pub struct GersId(pub u128);                         // Overture UUID, dashes ignored
pub struct FeatureRef(pub u64);                      // row in a dataset's feature table
pub struct ClassCode(pub u16);                       // index into the dataset's class dictionary
pub struct ClassKey { pub subtype: Option<String>, pub class: Option<String> }

pub trait StableHash { fn stable_hash(&self, h: &mut blake3::Hasher); }  // canonical, field order fixed

pub mod report {
    pub struct Run;          // Run::new(command: &str, build: [u8; 32]); run.build(); run.stage(name) -> StageGuard; run.finish(path) -> RunReport
    pub struct StageGuard;   // on drop records wall_s, cpu_s, cores = cpu_s / wall_s, peak_rss_bytes, bytes_written
    pub type Counters = std::collections::BTreeMap<&'static str, u64>; // returned by pure items, merged by the caller
    pub struct RunReport;    // serde: command, build_id, stages[], counters, disk { path -> bytes }, layers[] (bake)
}
```

Peak RSS is the process high-water mark at stage end (`getrusage`); a stage's own peak is measured by running it alone (`--from-pass`).

Zooms are at most 30 everywhere (CLI, `limits.max_zoom`, profile), inside the finite KeepZoom range.

**Edges.** Every rectangle is half-open, `min <= p < max` per axis: nodes and cells (`Node::rect`), tiles, the clip square and the read region. Every tile edge at z <= 28 is a grid line; `Frame::rect` rounds other edges outward.
- A point belongs to the one rectangle that holds it (`Node::at` for nodes and cells); a segment to every cell it has a point in (C's cut, `interior_nodes`, derive, I's read).
- A unit reads every cell that shares area with its read region.
- Lines are clipped to the half-open square: a stretch lying along a min edge is in, along a max edge out; the output is the closure.
- Polygons are clipped as regions (polygon ∩ square, closed along the square), so an edge lying on the square's boundary adds nothing and D ignores it.
- Points are kept when the square holds them.

**The 180° line.** The east edge of the world is its own position: longitude +180 maps to x = 2^32, one step past the last grid position of the last column, and that line belongs to the last column at every level (`Node::at`); longitude -180 maps to 0. Nothing wraps a stored position and no side is ever inferred from neighbours. The two edges are the same line only through world copies: a unit whose read region crosses the line reads the cells beyond it at the neighbouring copy (2.5), so the east edge of the last column lands on x = 0 of copy +1 and the two sides meet in the frame. Where only the equality of positions matters across the line (the segment records that find twins and junctions, 2.8, and the tiebreak, 2.5), positions are read `wrapped()`. Lines whose ends meet only across the line are not joined (4.3 G).

**The grid is part of the contract** because it shapes the tiles. Every position is rounded to the grid once, by `grid_point()`: in `project()` before cleaning, orientation, facts, simplification and the cut, and for each range boundary G inserts (4.3 G); nothing later moves a stored vertex. Measured effect on Paris (research 28 §2.2): 0.002-0.09% of vertices become duplicates, a handful of rings collapse, and polygons with a self-intersection or touch rise from 23 to 124 of 1.83 M (the bake's repair handles them).

### 2.2 Stage and counter names

Stages: `ingest.plan`, `ingest.map`, `ingest.shared`, `ingest.shape`, `ingest.strokes`, `ingest.merge`, `ingest.derive`, `bake.rules`, `bake.plan`, `bake.items`, `bake.join`, `bake.check`, `cut`.

Counters (dotted, static): `features.read`, `features.written`, `dropped.<reason>` (reasons: `bad_geometry`, `bad_id`, `duplicate_id`, `dataset_disabled`, `outside_extent`, `degenerate`, `invalid_after_union`, `empty_after_clip`), `segments.shared`, `junctions`, `pieces.written`, `pieces.cut`, `staircase.entries`, `interior.nodes`, `strokes.written`, `ranges.written`, `vertices.written`, `vertices.never_kept`, `levels.pieces`, `levels.vertices`, `levels.interiors` (derive, all low levels), `units.computed`, `units.cached`, `units.fill`, `units.empty`, `tiles.written`, `tiles.runs`, `fills.distinct`. Bake report `layers[]`: per (layer, zoom) data-unit count and bytes total / max / p99; fills are counted by `units.fill` only.

### 2.3 CLI (`kiln`)

```
kiln ingest --source <dir|url> --store <dir> [--bbox minlon,minlat,maxlon,maxlat]
            [--settings <ingest.toml>] [--from-pass plan|map|shared|shape|strokes|merge|derive]
            [--threads N] [--memory-mb M] [--work-dir <dir>]
kiln cut    --store <planet-store> --bbox ... --out <store>
kiln bake   --store <dir> --out <file.pmtiles> [--profile <profile.toml>] [--zooms A..B]
            [--bbox ...] [--cold] [--watch] [--threads N] [--memory-mb M] [--work-dir <dir>]
kiln release latest                 # prints release id and base URL (package N)
kiln-check same     <a> <b>                                # byte compare two stores or two archives (with key files)
kiln-check exact    --store S --source P [--settings <ingest.toml>] [--profile <profile.toml>] [--zooms A..B] [--layers ..]
kiln-check union    --store S [--profile <profile.toml>] [--layers ..] [--zooms A..B]
kiln-check decode   --archive F --store S [--profile <profile.toml>]
```

- `--source`: a local hive directory (`theme=*/type=*/*.parquet`) or the release base URL. No `--bbox` means the whole source.
- `--from-pass derive` is how limits are changed after ingest.
- Bake cache: the existing archive at `--out` and its `.keys` file; `--cold` ignores them.
- `--threads`, `--memory-mb`, `--work-dir` are resource settings and never change bytes. Defaults: all cores, a placeholder share of RAM, `<store>/.work` and `<out>.work`.
- Each crate exposes one entry point: `kiln_ingest::run(&IngestOptions, &mut Run)`, `kiln_store::cut(&CutOptions, &mut Run)`, `kiln_bake::run(&BakeOptions, &mut Run)`. The option structs mirror the flags and are defined by phase 0.

### 2.4 Ingest settings (`ingest.toml`; default embedded; `<ph>` = placeholder set from measurement)

```toml
[store]
low_levels = <ph>                    # P; speed only; derive re-run

[limits]                             # part of the map; copied into the manifest
max_zoom = <ph>
finest_tolerance_px = <ph>           # keep-zooms are computed with this; re-ingest to change
size_floor_px = <ph>                 # polygon ring: area >= s^2 px^2; line stroke: length >= s px; derive re-run
point_quota = <ph>                   # K per (dataset, subtype) per grid cell; derive re-run
point_grid_px = <ph>
thinning_ceiling = <ph>              # T; from zoom T every point is present; must be > low_levels
stroke_join_level = 8                # z8 join cell (decided); re-ingest
stroke_max_deflection_deg = 60       # decided; re-ingest
shared_stretches = ["water.polygon", "land.polygon", "land_use.polygon", "division_area.polygon"]
                                     # polygon datasets whose shared borders are simplified once (research 29 §6); re-ingest

[limits.earliest_zoom]               # derive re-run; most specific key wins; a missing key means 0
"segment.line" = <ph>
"segment.line.road" = <ph>
"segment.line.road.motorway" = <ph>  # key = dataset[.subtype[.class]]
# ...

[limits.point_rank]                  # thinning order, descending, then GersId
"division.point" = ["cartography.prominence", "population"]
"place.point"    = ["confidence"]

[dataset."segment.line"]
attributes = [                       # points, polygons: once per feature row; lines: whole-segment tuple fields
  { path = "names.primary", kind = "string" },
  { path = "names.common",  kind = "string_map" }, # ...
]
range_attributes = [                 # line datasets only: values along the segment (tuple fields)
  { path = "subclass",    kind = "string" },
  { path = "road_flags",  kind = "flags" },   # tuple field "road_flags": the flags in effect on the stretch
  { path = "rail_flags",  kind = "flags" },
  { path = "level_rules", kind = "rules_int" },
  { path = "names.rules", kind = "rules_string" },
]
# one [dataset."<type>.<kind>"] table per enabled dataset; a dataset absent here is not ingested
```

**A stroke keeps at stroke level only what it was joined on: dataset and class.** For a line dataset every listed attribute becomes a range tuple field, so two joined segments with different names give two ranges. Tuple fields, in order: `attributes`, then `range_attributes` (`DatasetSettings::tuple_fields(kind)`).

Attribute kinds: `bool`, `int`, `float`, `string`, `string_list`, `string_map`, `flags`, `rules_int`, `rules_string`. Nested paths are dotted (`cartography.prominence`, `addresses.country`). A listed path missing from the source is stored as absent and listed in the manifest. A profile that reads it fails with an error naming the path.

Default datasets: `building.polygon`, `water.polygon`, `water.line`, `land.polygon`, `land_use.polygon`, `segment.line`, `division.point`, `division_area.polygon`, `division_boundary.line`, `place.point`. Attribute lists are wide: every non-geometry, non-bbox column of each type except `sources` and the few the default file names as left out; every path the default profile reads is listed.

**Flags.** A `flags` value (road or rail flags) is stored per stretch as the union of the flags of every Overture entry covering it, whole-segment entries and `between` entries alike; there is one way to read them.

### 2.5 Store

**Layout (private to `kiln_store`; no other crate reads these files).** The first store keeps plain world-grid integers, intentionally (section 6).

```
<store>/
  manifest.toml
  index/  read_level.u8  level.u8  hilbert.u64  dataset.u8             # one row per non-empty cell, sorted
          piece_start.u64  piece_count.u32  interior_start.u64  interior_count.u32
          hash.u128                                                    # content hash
  tree/   level.u8  hilbert.u64  hash.u128                             # Merkle node hash per (level, cell), all read levels; root in manifest
  <dataset>/                                                           # e.g. segment.line/
    feature/  id.u128  class.u16  tiebreak.u64  area_m2.f64  length_m.f64  first_part.u64  part_count.u32
              first_range.u64  range_count.u32                         # line datasets only
              attr/<path>.valid.bits  attr/<path>.{i64|f64|bool.bits|str.off.u64+str.bytes|...}   # points, polygons
    part/     keep.i16  role.u8  polygon.u32  size.f64                 # role: 0 outer, 1 inner, 2 line, 3 point
    piece/    feature.u64  part.u32  class.u16  offset.u32  left.u16  right.u16  vertex_start.u64
    vertex/   x.u32  y.u32  keep.i16                                   # x, y in grid steps (world >> 4); x in 0..=2^28
              index.u32                                                # line datasets only: stroke-vertex index
    range/    start.u32  tuple.u32                                     # start = stroke-vertex index
    tuple/    attr/<field>...                                          # line datasets: distinct range tuples, same scheme as feature/attr
    interior/ feature.u64  part.u32                                    # part = the outer ring
```

- **File and column naming.** A column file is `<table>/<column>.<elem>`, little-endian. All levels share one set of tables; cells are contiguous in (read_level, level, hilbert, dataset) order.
- **A cell is (read level, level, hilbert, dataset).** The read level names the geometry a row belongs to: 13 for the base, L for low level L ≤ P. Pieces sit only at level = read level; interior records of read level r sit at their node's level ≤ r. Base rows (read level 13) are permanent; derive replaces read levels 0..P. A unit reads only rows of its read level.
- **The store directory** holds the store's entries and nothing else of its own: every entry whose name starts with `.` belongs to someone else (`.work` to ingest, `.levels` to `StoreWriter::levels`, `.check-exact` to `kiln-check exact`) and is never read, hashed, compared or removed as part of the store. `StoreWriter::create` removes the entries of an earlier store (a directory holding `manifest.toml`) and refuses a non-empty directory that is not a store.
- **Feature, part, range and tuple rows are stored once per dataset** (facts stored once). Feature rows are sorted by (tiebreak, id), ties in ingest's `source_part` order (2.8). Every part is stored, whatever its keep.
- **Part size and keep.** `size` is the part's planar size on the world grid before simplification: ring area in world units², line (stroke) length in world units, 0 for a point. `keep` = `KeepZoom::from_area(size, size_floor_px)` for rings, `from_length` for lines, the thinning result for points; derive recomputes every part keep, so `size_floor_px` changes need only derive.
- **Pins.** Junctions, line ends and the two ring-rule anchors keep `KeepZoom::MIN`, at or below every other vertex keep and every part keep, so a pin is present whenever its part is, at any threshold. A staircase stops at the nearest pin (nothing is below `MIN`).
- **Pieces in a cell** are sorted by (class, feature row order, part, offset).
- **Part-vertex index.** Each part's vertices are numbered once, after map (and for strokes after G inserts range boundaries), before never-kept vertices are dropped. `offset`, range `start` and the line `index` column use these numbers; they stay the same at every level.
- **Vertex layout.** A piece's vertices are `[left staircase][inside][right staircase]`, all in part direction; the left staircase ends just before the inside run, the right begins just after it, and both wrap around a ring's end. `offset` is the part-vertex index of the first vertex after the left staircase: the first inside vertex, or, for a piece of a segment that crosses the cell with neither end inside (no inside vertex), the first right-staircase vertex.
- **Point layout.** A point is a piece with one vertex. Its presence is `part.keep`.
- **Interior records** are maximal nodes, in the cell of their node.
- **Not stored:** bbox, ring-closing vertices, vertices never kept at `max_zoom` (except range boundaries and junctions), connectors.
- `tiebreak` = `Node { z: 31, x: p.x >> 1, y: p.y >> 1 }.hilbert()` of p = `wrapped()` of the first vertex of the first part as stored (for a stroke, its first vertex in stroke direction): 62 bits. One function computes it (`map::tiebreak`); G uses it.
- **Content hash** of a cell = blake3 over the values a unit reads from that cell: pieces, world-grid positions and keep-zooms (and line indices), interior records, and the referenced feature, part, range and tuple rows with class values as strings, not codes (part `size` excluded). Truncated to 128 bits. It is computed from values, never from file bytes, so a new storage form keeps every hash, the Merkle root and the unit keys.

`manifest.toml` keys: `format`, `engine_build`, `release`, `extent` (bbox or `"planet"`), `base_level`, `low_levels`, `merkle_root`, `cut_of` (parent root, for cuts), `[limits]` (copy of the ingest limits), `[[source]]` (`path`, `bytes`, `etag`), `[dataset."<id>"]` (`index` = the u8 code, `features`, `classes` = list of `[subtype, class]` sorted, `attributes`, `range_attributes`, `absent`).

**Reader.** A unit asks for a cell range once and gets everything in one working form, in a reusable buffer. The read is one rebase pass per vertex (vertex minus frame origin, no wrap), which research 28 §3.3 measured at 0.9-1.8 ns a vertex for plain columns and 1.0-2.2 ns for the cell-local form, so the working form costs what an in-place read costs and a later storage form changes only this pass. **World copies:** the frame picks the copy. A read region crossing x = 0 or 2^32 is read once per world copy it covers, each with `frame.world_copy(k)`, so a buffered z0 tile gets the east-edge cells at k = -1, the world at 0 and the west-edge cells at +1. A position on the east edge (x = 2^32, stored in the last column) read at copy k lands at (k + 1)·2^32, where the west edge of copy k + 1 lands: like any position on a tile edge, a point there belongs to the first-column tile whose min edge it lies on, and a line along it is in that square, not in the last-column square whose max edge it is.

```rust
pub struct CellRange { pub read_level: u8, pub level: u8, pub h: std::ops::Range<u64>, pub ds: DatasetId }
pub struct Store;                          // Store::open(dir) -> Result<Store>
impl Store {
    pub fn manifest(&self) -> &Manifest;
    pub fn read_level(&self, z: u8) -> u8;                                    // z if z <= P, else BASE_LEVEL
    pub fn read(&self, cells: &CellRange, frame: Frame, out: &mut Batch);     // appends
    pub fn cells(&self, cells: &CellRange) -> impl Iterator<Item = CellEntry> + '_; // node, hash, piece/interior/vertex counts
    pub fn feature(&self, ds: DatasetId, f: FeatureRef) -> FeatureView<'_>;  // id, class, facts, parts, ranges, tuple(t), attr(path)
    pub fn tuple(&self, ds: DatasetId, t: u32) -> TupleView<'_>;
    pub fn tree_hash(&self, n: Node) -> Option<u128>;
}
pub struct Batch {                         // clear() keeps capacity; reused across units by one thread
    pub cells: Vec<CellInfo>, pub pieces: Vec<Piece>, pub interiors: Vec<Interior>,
    pub xy: Vec<GridXY>, pub keep: Vec<KeepZoom>,                            // index-parallel
    pub index: Vec<u32>,                                                     // line datasets: index-parallel with xy; else empty
}
pub struct CellInfo { pub node: Node, pub ds: DatasetId, pub hash: u128,
    pub pieces: std::ops::Range<u32>, pub interiors: std::ops::Range<u32> }
pub struct Piece { pub feature: FeatureRef, pub part: u32, pub class: ClassCode, pub offset: u32,
    pub left: u16, pub right: u16, pub xy: std::ops::Range<u32> }             // xy indexes Batch.xy / keep / index
pub struct Interior { pub node: Node, pub feature: FeatureRef, pub part: u32 }
```

`FeatureView::attr` serves points and polygons; a line feature's attributes are read from its tuples (`FeatureView::tuple(range.tuple)`).

**Writer.** Used only by `kiln_ingest` (merge, derive) and by `cut`. It takes world-grid positions and logical rows, never column bytes.

```rust
pub struct CellKey { pub read_level: u8, pub node: Node, pub ds: DatasetId }
pub struct StoreWriter;
impl StoreWriter {
    pub fn create(dir: &Path, base: ManifestBase) -> Result<StoreWriter>;    // merge: a new store
    pub fn levels(dir: &Path, low_levels: u8, limits: Limits) -> Result<StoreWriter>; // derive: replaces read levels 0..P,
                                                                             // every part keep, low_levels, limits
    pub fn feature(&mut self, ds: DatasetId, row: &FeatureIn) -> FeatureRef; // rows in (tiebreak, id) order; parts, ranges, attrs
    pub fn tuple(&mut self, ds: DatasetId, row: &TupleIn) -> u32;
    pub fn part_keep(&mut self, ds: DatasetId, f: FeatureRef, part: u32, keep: KeepZoom);
    pub fn cell(&mut self, key: CellKey, pieces: &[PieceIn], xy: &[WorldXY], keep: &[KeepZoom],
                index: &[u32], interiors: &[InteriorIn]);                    // cells in (read_level, level, hilbert, dataset) order
    pub fn finish(self, run: &mut Run) -> Result<u128>;                      // hashes, tree, manifest (engine_build = run.build())
}
```

### 2.6 Profile (`profile.toml`; default embedded; plain values only)

```toml
name = "..."            attribution = "..."
extent = <ph>           max_zoom = <ph>            # max_zoom <= limits.max_zoom
[metadata]              # passed into PMTiles metadata JSON as is

[[layer]]               # array order = layer order in every tile
name = "roads"
datasets = ["segment.line"]
min_zoom = <ph>   max_zoom = <ph>
buffer_px = <ph>
tolerance_px = <ph>               tolerance_px_at = { "15" = <ph> }   # >= limits.finest_tolerance_px
min_size_px = <ph>                min_size_px_at = {}                 # >= limits.size_floor_px
merge = true                      # polygon layers: union shapes whose output attributes at this zoom are all equal;
                                  # false (default) = each feature alone, repair only
sort_by = ["$class_order"]        # attribute names or "$class_order"; then tiebreak, then id, always
label_grid = { size_px = <ph>, limit = <ph>, max_zoom = <ph> }        # point layers only

  [[layer.class]]                 # first match wins; unmatched features are dropped
  subtype = "road"  class = "motorway"   # either may be omitted; or match = { attr = "taxonomy.primary", in = [..] }
  out = "motorway"                # value of the output `class` attribute
  min_zoom = <ph>
  min_zoom_by = { attr = "cartography.prominence", steps = [[<ph>, <ph>]] }
  min_zoom_by_area = [[<ph m2>, <ph zoom>]]
  area_m2 = [<ph>, <ph>]          # keep only features in this range
  require = ["name"]              # output attributes that must be non-null

  [[layer.attribute]]
  name = "name"
  from = "names.primary"          # a store path, or "fn:<name>" for Rust logic
  min_zoom = <ph>
  min_zoom_by_area = []
```

Rust functions available to `from`/`require` live in `kiln_bake::functions` and are part of the build id: `fn:clean_name`, `fn:structure` (reads `road_flags` / `rail_flags`), `fn:capital` (1 when `capital_of_divisions.division_id` is non-empty), `fn:script_ok`, `fn:place_rank`. A new one is added there. In a line layer an attribute's `from` (store path or function) reads the range tuple (`TupleFn`); elsewhere it reads the feature row.

**Output values.** One conversion (`features::out_value`, with `out_type` for the column type) turns every stored value into a tile value, for feature attributes and spans alike: bool → Boolean; int, float and `rules_int` → Number; string and `rules_string` → String; a string list or `flags` → a JSON array string; a string map → a JSON object string in stored key order. Each layer's attribute names and types (`class`, store paths and function outputs) have one source in the rule set, which builds the unit's columns and the archive metadata (`RuleSet::layer_fields`).

**Merge rule.** Shapes merge only when everything they output at that zoom is equal: the merge key is the full output attribute tuple, nulls included. Nothing is ever picked between conflicting values; a profile that wants large merged shapes leaves differing attributes (the name, say) out at that zoom. The merged feature takes id, tiebreak and `$class_order` from its member that sorts first in layer order (`sort_by`, tiebreak, id); `merge` takes that order as a comparator (`order::layer_order` of the unit's rule).

**Zoom maps.** `tolerance_px_at` and `min_size_px_at` are steps: the value at zoom z is the entry with the largest key <= z, else `tolerance_px` / `min_size_px`.

**Effective thresholds** of a (layer, zoom), as `LayerZoomRule::vertex_threshold` and `part_threshold` (2.7); a vertex or part is present when its keep <= the threshold:
- vertices: `KeepZoom::threshold(z, tolerance(z) / limits.finest_tolerance_px)`;
- parts of rings and strokes: `KeepZoom::threshold(z, min_size(z) / limits.size_floor_px)`;
- points: `KeepZoom::threshold(z, 1.0)` (a point's keep is the zoom it appears from).

The profile has no closing key until the closing phase (4.3) adds `closing_px_at`.

**Profile checks against limits.** The effective rule build fails with an error naming the limit key and the value needed when:
- a class shows below `earliest_zoom`;
- a tolerance or min size is finer than its limit;
- a label grid below T asks for more than `point_quota` per `point_grid_px`;
- an attribute is absent.

**Shape checks** (`validate.rs`): every zoom in the ingest settings and the profile ≤ 30; a layer's datasets share one geometry kind; `merge` only on polygon layers; in a line layer `match`, `min_zoom_by`, `min_zoom_by_area`, `area_m2` and `require` are errors (a stroke has only dataset and class at stroke level); `buffer_px` ≤ 128 and `label_grid.size_px` ≤ 64 (a unit reads within one tile of its tile, which the cut's margin relies on), `tolerance_px` ≤ 60 (the square's centre lies farther from its edge than the tolerance, 4.3 D) and `min_size_px` ≤ 240 (a hole too small to show is smaller than a tile, 4.3 D), each including its `_at` steps.

### 2.7 Bake, geometry, encoder, archive

```rust
// kiln_bake
pub struct LayerZoomRule;  // effective rule for (layer, zoom), limits applied; impl StableHash
pub struct RuleSet;        // RuleSet::build(&Profile, &Manifest) -> Result<RuleSet, LimitError>; rule(layer, z)
pub struct ItemId { pub node: Node, pub start_zoom: u8, pub end_zoom: u8 }
pub fn plan(store: &Store, rules: &RuleSet, opts: &BakeOptions) -> Vec<ItemId>;          // Hilbert order
pub fn bake_item(ctx: &BakeCtx, item: ItemId) -> Result<Counters>;                        // pure; done = outputs exist
pub enum Unit { Empty, Fill(LayerColumns), Data(LayerColumns) }
pub fn compute_unit(store: &Store, rule: &LayerZoomRule, tile: Node, scratch: &mut Scratch) -> (Unit, Counters);
pub fn inspect_unit(store: &Store, rule: &LayerZoomRule, tile: Node, scratch: &mut Scratch, out: &mut UnitInspect) -> Counters;
pub struct UnitInspect { pub kind: GeomKind, pub ids: Vec<GersId>, pub rings: Rings, pub lines: Lines,
    pub points: Vec<GridXY>, pub groups: RingGroups }  // after clip and snap, before merge, spans or label grid;
                                                       // ids (stroke ids for lines) parallel to the kind's features
pub fn unit_key(build: &[u8; 32], store: &Store, rule: &LayerZoomRule, tile: Node) -> [u8; 16];
pub fn read_region(rule: &LayerZoomRule, tile: Node) -> WorldRect;   // clip square + margin, unwrapped x; margin = whole grid
                                                                     // steps: 16·(ceil(effective tolerance / 16) + 1) world units
pub fn clip_rect(rule: &LayerZoomRule, tile: Node) -> WorldRect;     // tile + buffer, unwrapped x: the clip square
impl LayerZoomRule {
    pub fn part_threshold(&self) -> KeepZoom;                         // effective thresholds (2.6)
    pub fn vertex_threshold(&self) -> KeepZoom;
    pub fn selects(&self, ds: DatasetId, feature: &FeatureView) -> bool; // classes, class rules, functions; not part keeps
}
// unit frame = the tile's origin (Node::rect min); kiln-check builds the same frame

// kiln_geom  (ingest on world-grid WorldXY; bake on GridXY in the unit's frame; output i32 tile coordinates)
pub fn dp_keep(xy: &[WorldXY], closed: bool, anchors: &[u32], finest_tol_px: f64, out: &mut Vec<KeepZoom>);
                           // pins (junctions, line ends, ring anchors) keep KeepZoom::MIN; each stretch between anchors simplified alone, canonical
                           // direction and ties by coordinate; no anchors on a ring = the ring rule (4.3 C)
pub struct PartGeom<'a> { pub xy: &'a [WorldXY], pub index: &'a [u32], pub closed: bool } // index: part-vertex index per xy
pub fn cut(part: &PartGeom, keep: &[KeepZoom], grid: u8, out: &mut PieceSink);          // pieces + staircases;
                           // PieceSink { pieces: Vec<CutPiece { node, offset, left, right, xy }>, xy, keep, index }
pub fn interior_nodes(polygon: &PolygonGeom, max_level: u8, out: &mut Vec<Node>);        // maximal nodes, stored geometry
pub fn clip_close(input: &PiecesInRegion, rect: GridRect, out: &mut Rings);              // close along the square by ring
                           // direction; a crossing point is computed from the segment's end points in canonical order
pub fn clip_lines(xy: &[GridXY], rect: GridRect, out: &mut Lines);                        // half-open square, same crossings
pub fn snap(rings: &mut Rings, tile: Node, frame: Frame, extent: u32);                   // to the tile extent grid
pub fn is_valid(rings: &Rings) -> bool;
pub fn union(groups: &RingGroups, out: &mut Rings, counters: &mut Counters);            // cancel twin segments, then union;
                                                                                         // repair = union of one

// kiln_mlt
pub struct LayerColumns { pub name: String, pub extent: u32, pub kind: GeomKind,
    pub geom_offsets: Vec<u32>, pub part_offsets: Vec<u32>, pub ring_offsets: Vec<u32>,
    pub xy: Vec<[i32; 2]>, pub attrs: Vec<AttrColumn> }        // features in final order, rings unclosed, wound
                           // offsets n + 1 long. Point: one xy per feature, no offsets. Line: geom_offsets feature → lines,
                           // ring_offsets line → xy. Polygon: geom_offsets feature → polygons, part_offsets polygon → rings,
                           // ring_offsets ring → xy. Unused offsets empty; single or multi geometry is J's choice.
pub struct AttrColumn { pub name: String, pub values: AttrValues }    // AttrValues: Bool/I64/F64/Str, each Vec<Option<_>>
pub fn encode_layer(cols: &LayerColumns, out: &mut Vec<u8>);        // one MLT v1 frame; fixed encodings per report 22 §2

// kiln_pmtiles
pub struct ItemWriter;     // ItemWriter::create(work: &Path, item: ItemId, zoom: u8)
                           //   .push(tile: Node, units: &[UnitBytes]) / .push_run(node: Node, z: u8, units: &[UnitBytes]) / .finish()
pub fn join(work: &Path, items: &[ItemId], meta: &ArchiveMeta, out: &Path, run: &mut Run) -> Result<()>;
                           // reads the outputs of exactly `items`; anything else under `work` is ignored
pub struct Archive;        // Archive::open(path) -> mmap + KeyFile
impl Archive {
    pub fn unit(&self, tile_id: u64, layer: &str) -> Option<(&[u8; 16], &[u8])>;   // via the key file
    pub fn tiles(&self) -> impl Iterator<Item = (u64, u64, &[u8])> + '_;           // (first tile id, run length, bytes), TileID order
    pub fn tile(&self, tile_id: u64) -> Option<&[u8]>;
    pub fn units(&self) -> impl Iterator<Item = (u64, &str, &[u8; 16], &[u8])> + '_; // key rows: (tile id, layer, key, bytes)
    pub fn metadata(&self) -> &serde_json::Map<String, serde_json::Value>;
}
```

**Item outputs.**
- Location: `<out>.work/<run-hash>/z<zz>/<item>.{data,entries,keys,fills}`. `<item>` = `<start_zoom>-<end_zoom>-<node.z>-<hilbert hex>`.
- `run-hash` = blake3(build id, profile, store root, zooms, bbox).
- `<out>.work/<run-hash>/items` holds the item list of the first run with that run-hash. A resumed run reuses it and never plans again, so resource settings cannot change the partition; `join` gets exactly this list.
- Each file is written to a temp name and renamed; `.entries` is renamed last and marks the item done.
- **Open files.** An item bakes its zooms in sequence, with one `ItemWriter` (four files) open at a time, so open files are bounded by the thread count whatever the item's zoom span.

**Tile and archive.**
- A tile is its non-empty layer frames concatenated in profile layer order. An empty tile is not written.
- PMTiles header: tile type `0x06` (MLT), tile compression `0x01` (none), internal compression `0x01` (none), clustered.
- Metadata JSON: `vector_layers` (id, min zoom, max zoom capped by the profile's, fields from the rule set), `name`, `attribution`, `[metadata]`, `engine_build`, `profile_hash`, `store_root`.

**Key file `<archive>.keys`.**
- Header: magic `KILNKEY1`, build id, the layer-name table.
- Rows sorted by (tile_id, layer): `tile_id u64, layer u16, key [u8;16], offset u64, len u32`. `offset` is absolute in the archive.
- Fill and empty units have no row.

**Unit key** = first 16 bytes of blake3 over:
- `"kiln-unit/1"`;
- the build id;
- the rule's stable hash;
- for every cell read, in (world copy, level, hilbert, dataset) order: the world copy (i64) and the cell's content hash. The cells read, all at the unit's read level, are the cells under the read region per world copy, plus the ancestors that hold interior records for the layer's datasets.

### 2.8 Ingest internals (crate-private; fixed by phase 0 because packages F, G and H share them)

- `runs::Sorter<R>`: the one external sort engine, for every record type below; spills to `--work-dir` within `--memory-mb`.
- `WholeFeature` (public): one source feature after map: dataset, id, `source_part`, class key, attribute values, facts, parts as `Vec<WorldXY>` (snapped, cleaned, oriented, unclosed). For a line dataset, one whole stroke: (id, source_part) = the smallest (id, source_part) of its lines, one line part, no attribute values, `ranges: Vec<WholeRange { start, values }>` (values parallel to the tuple fields). `source_part` is 0 for points and polygons.
- **Feature identity in ingest records** is (tiebreak, id, source_part): `FeatureRec`, `PieceRec`, `InteriorRec` and merge's asks carry `source_part` after `id` in their sort keys, so two strokes that share an id (parts of one multi-part line) stay apart. Merge drops a row as `dropped.duplicate_id` only when all three are equal; strokes never are.
- `SegmentRec { a: WorldXY, b: WorldXY, ds: u8, feature: u64, id: GersId, part: u32, index: u32 }`: the segment's ends `wrapped()`, so a segment on the east edge and its twin on the west edge are equal (2.1); `a < b`; `feature` is the row in the whole-feature run.
- `JunctionMark { ds: u8, feature: u64, part: u32, index: u32 }`, sorted by (ds, feature, part, index).
- `PieceRec`: sort key (dataset, level, hilbert, class, tiebreak, id, source_part, part, offset), the piece, its world-grid vertices, keep-zooms and, for lines, stroke-vertex indices.
- `LineRec`: a source line, or one part of a multi-part source line, for strokes, keyed by (dataset, z8 join cell of its first vertex, id, source_part): class code, attribute values, range values with `between`, vertices. Map writes one record per part of at least 2 distinct vertices; `source_part` is the part's index in the source geometry (0 for a LineString). Every part takes the row's attributes and ranged values, `between` measured on that part.
- **Record byte forms** are F's (`records.rs`, `Record`): little-endian fixed widths, positions as u32 grid steps, u32 lengths and counts, tagged attribute values; private to `runs` and `records`.
- **Range tuples** are deduplicated by external sort in merge: each range of a kept feature asks with its values' 128-bit hash and its sequence number; equal hashes share one tuple, written in (dataset, hash) order; the answers are sorted back by sequence and read in step with the feature rows.
- `strokes::cell_strokes(ds, lines, classes, settings, out: &mut Vec<WholeFeature>)`: the whole strokes of one join cell, with ranges, vertex keeps and part keep. Package G writes it; `strokes::run` cuts its output, and `source::whole_features` (F) calls it for line datasets.
- Each pass module exposes `pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()>`.

---

## 3. How this is built

- **Phase 0 is the contracts skeleton.** One agent writes the workspace, every crate, every public type and signature of section 2 (and the crate-private names of 2.8) with `todo!()` bodies, the settings structures, the CLI parsing every command, and the embedded defaults. It must compile, with `clippy -D warnings` and `fmt --check` clean. Nothing else starts before it.
- **Packages.** After phase 0, work is split into packages (section 4). Each owns whole crates or modules exclusively, is built against the skeleton alone, and is built in parallel by a separate agent. Integration order (4.2) says which packages need real upstream output to be checked.
- **Agents build and run small checks only.** No command over five minutes inside a subagent; anything longer (ingest or bake beyond a toy input, every C-check on Paris or Turkey) is run by the main session. No verification loops: build, put together, see where it breaks, fix that place.
- **Questions stop the work.** An agent that meets a question the contracts do not answer stops and reports; it does not patch locally. A signature changes only by updating this plan first.
- **Putting together.** The main session integrates the pieces and runs them on Paris (then Turkey). One adversarial review after a substantial chunk, never in rounds.
- **Tests stay minimal:** the four checks of section 5, plus only what the owner approves later.

---

## 4. Packages and integration

### 4.1 Package table

Every package builds against the phase 0 skeleton only; all of A-N can start right after phase 0 (14 at once). Model tags: **Sonnet** where the contract leaves nothing to decide, **Opus** where the builder must resolve real local ambiguity.

| Pkg | Package | Model | Owns | Builds against | Can start after | Needs for checking |
|---|---|---|---|---|---|---|
| 0 | Skeleton | Opus | `Cargo.toml`, `rust-toolchain.toml`, every `lib.rs`/`main.rs` and public item, `crates/settings/**` structs and defaults, `crates/cli/**` | section 2 | - | compiles |
| A | Core | Sonnet | `crates/core/**` bodies, `crates/settings/src/validate.rs` | 0 | 0 | nothing (own round trips) |
| B | Store | Sonnet | `crates/store/**` except `cut.rs` | 0 | 0 | F's output (I1) |
| C | Simplify and cut | Opus | `crates/geom/src/{dp,cut,interior}.rs` | 0 | 0 | F on data (I1) |
| D | Tile geometry | Opus | `crates/geom/src/{clip,snap,valid}.rs` | 0 | 0 | I, C1 (I2) |
| E | Union and merge | Opus | `crates/geom/src/union.rs`, `crates/bake/src/merge.rs` | 0 | 0 | unit inputs from I, C2 (I4) |
| F | Ingest, polygons and points | Opus | `crates/ingest/src/{source,plan,map,shared,shape,runs,merge,records}.rs` | 0 | 0 | A, B, C (I1) |
| G | Lines | Opus | `crates/ingest/src/strokes.rs`, `crates/bake/src/spans.rs` | 0 | 0 | I1, I2 (I5) |
| H | Derive | Opus | `crates/ingest/src/derive.rs` | 0 | 0 | I1-I3; G for line levels (I6) |
| I | Unit | Opus | `crates/bake/src/{rule,read,select,assemble,functions,points,order,unit}.rs` | 0 | 0 | I1, D, C1 (I2) |
| J | MLT | Sonnet | `crates/mlt/**` | 0 | 0 | I, C4 (I3) |
| K | PMTiles | Sonnet | `crates/pmtiles/**` | 0 | 0 | I, J (I3) |
| L | Bake run | Sonnet | `crates/bake/src/{item,plan,run,cache,watch}.rs` | 0 | 0 | I3; H's hashes (I7) |
| M | Checks | Sonnet | `crates/check/**` | 0 | 0 | with each milestone |
| N | Planet | Sonnet | `crates/ingest/src/remote.rs`, `crates/store/src/cut.rs` | 0 | 0 | everything (I8) |
| X | Closing | Opus | `crates/geom/src/close.rs`, `closing_px_at` in settings (plan updated first) | 0 | I6 rendered, mechanism chosen | I6 |

Why each model:
- **0 Opus:** fixes every private detail the plan leaves to code (option structs, error types, record fields) that fourteen agents then share.
- **A Sonnet:** Hilbert, tile ids, projection and KeepZoom are fully specified by PMTiles and 2.1.
- **B Sonnet:** layout, reader, writer and hash inputs are fixed in 2.5.
- **C Opus:** the stretch rule's symmetry, ring anchors and staircases are local geometry decisions.
- **D Opus:** closing along the square, canonical crossings and the snap's effect on validity are geometry.
- **E Opus:** an owned union on integer coordinates meets corner cases no contract lists.
- **F Opus:** snap cleanup, junction finding and bounded passes need judgment.
- **G Opus:** stroke pairing, walking and span projection have real ambiguity (research 25).
- **H Opus:** levels must be byte-identical to the base; thinning and re-cutting are subtle.
- **I Opus:** the largest risk; assembly from pieces, staircases and interiors must be exact.
- **J Sonnet:** encodings are fixed by report 22 §2 and judged by C4.
- **K Sonnet:** PMTiles v3 and the item/key formats are fully specified.
- **L Sonnet:** planner, resume and cache follow report 26 §2.3 and 2.7.
- **M Sonnet:** each check is defined in section 5.
- **N Sonnet:** range reads, STAC and the cut are mechanical.
- **X Opus:** the mechanism is chosen on rendered tiles and then built as geometry.

### 4.2 Integration order (main session; each milestone runs on Paris, then Turkey)

| Milestone | Adds | Checks | Owner looks at |
|---|---|---|---|
| **I1 Store** | A, B, C, F, M (`same`) | Paris and Turkey stores written; report (per-stage time, RSS, disk; counters incl. junctions, staircase entries, interior nodes, never-kept share, bytes per dataset); C3 for `--threads 1` against all cores and two `--memory-mb` values | |
| **I2 Exact tiles** | D, I, M (`exact`) | C1 on Paris, all polygon and point layers of the default profile, z0..max from the base; Turkey water and land; time per unit for buildings at the two highest zooms | |
| **I3 Map on screen** | J, K, L, M (`decode`) | `kiln bake` on Paris writes an archive; C4 | Paris in MapLibre GL JS and one native client through the Go server |
| **I4 Union** | E, M (`union`) | C2 on Paris and on Turkey water, land cover and land use unit inputs; union time per layer and zoom; Turkey bakes with merged layers | merged polygons |
| **I5 Lines** | G | C1 on Paris line layers; C3 again; features per tile at z6..12 on Turkey | road continuity at z6..10 |
| **I6 Levels** | H | C3: `low_levels = 0` against P, all zooms, Paris and Turkey; level bytes per level and class (owner sets P, `earliest_zoom`, quota) | `earth` at z0..7 from `division_area` countries: low-zoom land first renders here |
| **I7 Full bake** | L at scale | C3: Turkey archive equal for two thread counts, two budgets, a killed and resumed run; after each of five edits (class min zoom, label grid, one layer's attribute, a tolerance, layer order) warm equals `--cold`; flat peak RSS; cold and warm times, `units.cached` | |
| **I8 Planet** | N | planet ingest and bake with full report; a Paris cut bakes byte-identical to the same tiles of the planet bake; the 180° line, the largest features, `earth` coverage (Antarctica, disputed areas) | |

Closing (4.3) is a phase of its own right after I6; I7 does not wait for it.

### 4.3 Package details

**A - Core.** All of 2.1, and the shape checks of 2.6 in `validate.rs`. Done: node/tile-id round trips agree with the PMTiles spec on z0..15 corners; grid points round-trip through `Frame`, including across the 180° line.

**B - Store.** Writer, reader (one rebase pass into `Batch`, no wrap: the frame picks the world copy), manifest, content hashes from values, Merkle tree. Cells of a range are read in hilbert order. Rows are keyed by read level (2.5); `levels` leaves read level 13 untouched.

**C - Simplify and cut.** `dp_keep`, `cut`, `interior_nodes`. Settles:
- polygon ring rule (no junctions): anchors at the ring's smallest (x, y) vertex and the vertex farthest from it, both pins;
- pins (junctions, line ends, ring anchors) keep `KeepZoom::MIN` (2.5);
- stretch rule: Douglas-Peucker per stretch between consecutive junctions, run in a canonical direction with ties broken by coordinate, so a stretch and its reverse give the same keep-zooms;
- the cut adds no vertex and moves none (input is on the grid); it copies each vertex's part-vertex index into `PieceSink.index`; cells are `Node::at`'s, so the east edge is in the last column and no segment steps past it;
- a segment that crosses a cell with neither end inside gives a piece with no inside vertex: left staircase ending at the segment's start, right staircase starting at its end, `offset` = the end's index (2.5).

**D - Tile geometry.** `clip_close` (crossing points from the segment's end points in canonical order, so twins clip identically), `clip_lines`, tile `snap`, `is_valid`; edges as 2.1.
- **Square with nothing crossing it.** When no kept chain runs through the open square, the square is wholly on one side (`square_inside`):
  1. kept rings wholly inside the square: the outermost (smallest least vertex, larger area on a tie: no other contains it) decides: a hole → inside, an outer ring → outside;
  2. otherwise the stored geometry decides (`PiecesInRegion.stored`: the present parts at every vertex the read level stores). Each stored chain is closed along the boundary of `complete` (the read cells' rectangle, shrunk at a low read level by that level's margin; not shrunk at the base) by ring direction, like `clip_close`. The probe p is the square's centre in doubled coordinates, made odd, so it meets no vertex or edge. The answer is the winding sum of the closed rings that contain p, plus a background term when nothing stored crosses `complete`: the outermost stored ring wholly inside decides (a hole → inside), and with no stored ring the background is `held`;
  3. `held` = an interior record, or a piece of a hole of a present polygon whose part is not present (too small to show), in a cell sharing area with the tile.
- Why it is exact: the kept and stored boundaries lie within the effective tolerance of each other (DP's band property), so with nothing kept crossing the square they put its centre on the same side, because the centre lies more than the tolerance (< 64 px from `tolerance_px` ≤ 60) from the square's edge. A dropped hole is smaller than a tile (`min_size_px` ≤ 240), so a square inside it shares a cell with one of its pieces. These hold for every zoom, above z13, and for several rings, holes and polygons, by stored winding.

**E - Union and merge.** `kiln_geom::union`: cancel twin segments, then plain union, our own code, on integer tile coordinates after snap; output valid, wound, unclosed; a result still invalid is dropped and counted. `kiln_bake::merge::merge(input, layer_order, out, counters)`: group by the full output attribute tuple and union (merge rule, 2.6); the group's first member in `layer_order` gives the merged identity; a group of one valid polygon passes through untouched. `merge::repair`: each feature alone. Settles: no size test after union; the part keep is the only size test.

**F - Ingest, polygons and points.**
- `source`: local hive reader, row groups by bbox stats, column projection, WKB decode, `whole_features(...)`: a public iterator of projected whole features with facts and keep-zooms from the same rules as the store (it runs the shared sort over the extract; for line datasets it yields whole strokes from `strokes::cell_strokes`). Also used by `kiln-check exact`.
- `plan`. A bbox ingest treats the extract as its whole world and promises no match with the planet at the extract's edges; a cut of the planet store (N) is the form that matches the planet.
- `map`: decode, project (snaps), remove consecutive duplicates, drop rings with under 3 distinct vertices and lines with under 2 (`dropped.degenerate` when nothing is left), orient (exterior clockwise in y-down), unclose, facts on the snapped geometry. A multi-part line is split into one `LineRec` per part (2.8); nothing is dropped for being multi-part. Points and polygons of datasets not in `shared_stretches`: `dp_keep` (ring rule), part keep, `cut` at z13 with staircases, `interior_nodes` → piece runs. Shared datasets: `WholeFeature` to a temporary run, and one `SegmentRec` per segment. Line datasets → `LineRec` runs (strokes).
- `shared`: sort `SegmentRec` by (ds, a, b), ends wrapped (2.8); equal segments of different ids are partners (same dataset, any class). A junction is a vertex where a ring's partner set changes between its two segments. Emit `JunctionMark`s sorted by (ds, feature).
- `shape`: per whole feature, read its marks; `dp_keep` with the junctions as anchors; part keep; cut; interior → piece runs. Holds one feature at a time.
- `runs`, `merge`: one sort engine; merge dedupes by (tiebreak, id, source_part), deduplicates range tuples by sort (2.8) and writes cells and rows through `StoreWriter`. Every merge step is a sort or a merge of sorted runs within the budget. Run files are read in batches decoded in parallel and yielded in order; merge's piece split, interior split and tuple sort are independent and run side by side, sharing the budget; rows and cells are then written in order.
- `records`: the record types of 2.8 and their byte forms.
- Work directory: `<store>/.work` (or `--work-dir`) is ingest's; the store writer never touches it (2.5). Ids are unique per type within an Overture release, and ingest relies on that: copies of one id are identical, so they sort next to each other and merge drops all but one (`dropped.duplicate_id`). There is no extra sort by id and no rule for copies that differ.
- Settles: part `size` on the snapped part before simplification and `part.keep` from it (2.5); every part stored; geodesic area by spherical excess on lon/lat.
- Cost (research 29 §5): one extra sort of about 28 B a segment record (Turkey about 1.6 GB plus 0.5 GB of whole features; planet of the order of 100 GB more sort volume against 300 GB); +10-20% ingest CPU; 0.5-6.5% more kept vertices at z8-12, well under 1% of the store.
- Interim: point `part.keep` = 0 until H.

**G - Lines.** Lines are simplified once per stroke.
- `strokes`: dedupe (records equal in (id, source_part) are copies; keep one); insert `between` boundaries as vertices: the point at that fraction of the cos-latitude-scaled length, interpolated linearly in world coordinates along its segment, then `grid_point`; a boundary that lands on an existing vertex inserts none and uses that vertex; boundaries landing on one point coalesce (the empty range between them is dropped, the later value starts there); pair ends of one ClassKey at equal coordinates, unwrapped, so ends on the two sides of the 180° line never pair (two ends: join; more: straightest pair under the deflection limit, ties by id); walk strokes ((id, source_part) = the smallest of its lines, 2.8; tiebreak by 2.5's one function on the stroke's first vertex; direction from the smaller end coordinate; a closed stroke starts at its smallest-id segment); a stroke keeps only dataset and class: every attribute becomes a tuple field (2.4), so segments with different names give different ranges; coalesce equal tuples into ranges, a stretch's flags being those in effect on it (2.4); number the stroke's vertices (2.5); part `size` = stroke length; DP per stroke, cut, stroke runs merged by F's merge. Ends a few centimetres apart in the source may now pair after the snap.
- `spans`: locate range starts among the part's vertices by `StrokePart.index`; read tuples through `FeatureView::tuple`; project tuples to the attributes active at z and join equal neighbours. A boundary vertex that is not kept is projected onto the kept segment, and both spans share that point. `spans` keeps every span; the unit drops what collapses at the tile snap (`snap_lines`: repeated points removed, lines under 2 points dropped).

**H - Derive.** One Hilbert-ordered pass over the base, reading through `Store` and writing through `StoreWriter::levels`:
- every part keep: rings and strokes from `size` and `size_floor_px` (2.5), through `StoreWriter::part_keep`;
- point `part.keep` by per-(dataset, subtype) top-K per `point_grid_px` cell; rank from `point_rank`, then id, capped at T; top-K of a node = top-K of its children's lists;
- read levels 0..P, each the base filtered by keep ≤ `KeepZoom::threshold(L, 1.0)` and `earliest_zoom` ≤ L, re-cut at the level grid (cells and the thinning cells by `Node::at`; positions read back with `Frame::to_world` of the frame they were read with), vertices keeping their part-vertex indices; staircases are the base staircases filtered by the same threshold; range boundary vertices and junctions are always kept;
- **the level rule** (one rule for derive and the unit): read level L is the base cut at L's grid, then filtered. A level piece keeps the offset of its first base run; a run left with no inside vertex stays a piece, so several pieces may stand for one kept segment; a ring wholly in a cell has left = right = 0 and starts at its smallest-offset run. The unit joins pieces by (offset, inside) and treats consecutive pieces giving the same kept segment as one;
- interior records per level; `finish` writes hashes, tree and root.

**I - Unit.** `rule` (RuleSet and the limit checks; `part_threshold`, `vertex_threshold` as 2.6); `read` (read region, split per world copy, every cell sharing area with it and ancestor interiors at the read level, one `Store::read` per cell range into a per-thread `Batch`, frame = the tile origin, `world_copy(k)` per copy; `clip_rect`); `select` (`selects`: classes, per-feature rules, `functions`; then part keep against `part_threshold`); `assemble` (join pieces of a part by `offset`, including pieces with no inside vertex; keep inside vertices with keep ≤ t plus the innermost staircase vertex ≤ t at each open end); `points` (half-open square, label grid); `order` (`layer_order`: `sort_by`, tiebreak, id); `unit` (`compute_unit` and `inspect_unit`, calling `merge` with `layer_order` or `repair`; until E is integrated, invalid polygons are dropped and counted).
- For D's square rule (4.3 D), `PiecesInRegion` holds every chain of the feature's present parts in the cells read, also chains that never reach the square: whole rings as closed chains, the rest as open chains in ring direction from the innermost kept left-staircase vertex to the innermost kept right-staircase vertex, consecutive pieces of a part joined. `stored` is the same join with no vertex filter; `complete` and `held` as 4.3 D. A feature is skipped before clipping only when every piece is a whole outer ring that misses the square.

**J - MLT.** Frames, stream primitives, geometry and property columns, dictionaries in first-use order. Maps `LayerColumns.kind` and the offsets to MLT geometry types.

**K - PMTiles.** `ItemWriter` with run collapse and fill table; two-pass `join` with leaf sizing for an uncompressed root ≤ 16,257 B; read-back self-check; `Archive` reader (units by key, tiles, metadata); key file I/O.

**L - Bake run.** `item`: one item's quadtree descent; a node with no pieces of the layer's classes in node + margin is emitted as one run per zoom and not descended. Per zoom the descent lists the item's runs in Hilbert order; their units are computed in parallel (rayon, in fixed-size batches that bound the bytes held) and pushed to the `ItemWriter` in that order, so a small extract in one item uses every core as a planet with many items does, through one mechanism. A unit whose read set holds no cell is empty without being computed; its key is hashed from a per-rule prefix (build id and rule hash) computed once per zoom. `plan`: as report 26 §2.3; working set estimated from index counts in node + margin against `memory_mb / threads`. `run`: the item list saved once per run-hash and reused on resume (2.7), rayon over items, resume (done items skipped by `.entries`), `bake.join` over that list, the full report with per-layer sizes. `cache`: `unit_key`, lookup in the previous `Archive` by (tile_id, layer), byte copy on an equal key, the key file written by the join. `watch`: re-bake on a profile change with the archive just written as the cache.

**M - Checks.** `same`, `exact`, `union`, `decode` as section 5, archives read only through `kiln_pmtiles::Archive`. `exact` takes the ingest settings (`--settings`) and its own scratch work directory `<store>/.check-exact`, removed at the end; it selects whole features with `LayerZoomRule::selects` on their store rows and applies `part_threshold`, `vertex_threshold` and `clip_rect` itself, per world copy whose positions, east edge included, meet the clip square.

**N - Planet.** HTTP range source in `kiln_ingest::remote` (ureq; footer by two range reads; no raw Parquet kept): One file-handle type, `source::Handle` (a local `File` or an `HttpFile` whose length comes from the listing), implements parquet's `ChunkReader` and `Length`, so a release URL ingests through the same path as a local directory; `kiln release latest` from the Overture STAC catalog; `kiln_store::cut` (cells in the kept box at every read level, their ancestors' interior records, referenced rows; same codes). **Cut margin:** the kept box is the bbox grown by two tiles of zoom min(z0, 12), z0 the coarsest zoom with a tile wholly inside the bbox, x wrapping at the world's edge; with the profile caps of 2.6 a unit reads at most one tile beyond its tile, and a tile past z13 reads whole z13 cells, so every tile inside the bbox bakes equal to the full store's. Remote store access is not part of this build.

**X - Closing (phase after I6, not a package at start).** Closing joins nearby shapes that do not touch. It is a look choice per zoom, zero at high zooms, never a repair; low-zoom land needs neither joining nor closing, because country borders are exact twins that twin cancellation dissolves (research 29 §2.1). The mechanism (for example offset → union → inverse offset) and the profile key `closing_px_at` are chosen on rendered tiles, side by side at the low zooms, then the plan is updated and X is built.

### 4.4 Later steps (not scheduled)

- **Near-miss borders.** Borders in the source that touch within 2-50 cm without sharing vertices are not twins and can still crack (0.3-12% of touching length by layer, research 29 §4.5). Decided on rendered tiles; not designed now.
- **Mosaics of small same-class polygons** vanishing at low zoom: a possible optional derived dataset (research 29 §3); accepted behaviour for now.

---

## 5. Verification (minimum sufficient)

Every package ends with `cargo build --release`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check`. Four checks earn their place; each runs once at its milestone, and again only when code it covers changes.

| Check | What | Why it is needed | Runs |
|---|---|---|---|
| **C1 exact** (`kiln-check exact`) | For each unit, build the reference from `whole_features`: whole part on the grid, keep-zooms from the same ring and stretch rules (junctions from its own shared sort, not from the store), keep filters (2.6 thresholds), clip the whole part to `clip_rect` per world copy, close, snap. Compare it with `inspect_unit` (geometry after clip and snap, before merge, spans or label grid), in canonical form (rings rotated to the smallest vertex, features sorted by id, then geometry). Lines: the reference is the whole stroke from `whole_features`, compared by stroke id, then geometry. It never touches pieces, staircases, interiors or levels. | It is the largest risk, and only a whole-feature reference can show it | I2 (Paris, all zooms; Turkey water and land); I5 (lines) |
| **C2 union** (`kiln-check union`) | Our union against `i_overlay` on the same groups: both valid, symmetric-difference area ≤ a placeholder tolerance per unit, hole and island counts equal. Mismatches are written out as a corpus. | It is the second risk; an owned union fails on corner cases | I4 |
| **C3 same** (`kiln-check same`) | Byte equality of two stores or two archives. Between archives from two different builds, the `engine_build` metadata value is the one allowed difference: equal tiles (`Archive::tiles`) and equal metadata apart from `engine_build`. Key files are compared through `Archive::units`: the same (tile, layer) rows with equal bytes, and equal keys when the builds are equal (a key hashes the build id). | Every determinism and identity claim reduces to this, including the proof of any later storage, tile or archive form change | I1 (threads, budget); I5; I6 (P = 0 against P); I7 (threads, budget, resume, warm against cold); I8 (cut against planet); any change of a private format |
| **C4 decode** (`kiln-check decode` + `pmtiles verify`) | Every Paris tile decoded by `mlt-core` equals its pre-encode columns, and the archive passes the Go `pmtiles verify` | The MLT spec prose has gaps; the decoders define correctness | I3; again when `kiln_mlt` changes |

Visual checks by the owner (no automation): I3 (Paris on screen), I5 (roads z6..10), I4 and I6 (merged polygons, `earth`), and the closing choice. Timings come from the built-in report of each run; there are no separate benchmarks.

---

## 6. Known inefficiencies and layout ideas

Plain world-grid coordinates (8 B a vertex, about 9 B with the keep byte) are intentional for this build. Each idea below is a later change inside `kiln_store`, proven by C3; numbers from research 28.
- **Cell-local form:** i16 grid steps from the z13 cell centre, an escape list for vertices beyond half a cell, i32 for low levels; about 5.0 B a vertex, read cost as plain (§1, §2.3-2.4).
- **Packed form:** deltas on the grid, about 4.1 B a vertex, but 3.0-5.4 ns decode a vertex, roughly +15-25% of the bake kernel (§3.3).
- **Feature table:** drop `tiebreak`, one size fact per kind, derive `part_count`, u32 `first_part`; about -11% of store bytes (§4).
- **Piece table:** narrower `feature`, `vertex_start`, `part`, `left`/`right`, drop `class`; about -9% (§4).
- **String offsets:** u32 per heap or sparse non-null lists; about -3 to -5% (§4).

---

## 7. Needs the owner's decision

1. ~~Data for grade separation and range attributes.~~ Settled: a Paris extract with all columns is staged (`~/Library/Caches/kiln/extracts/2026-10-21.0/paris`).

---

## 8. Risks and where they are tested

| Risk | Tested in |
|---|---|
| Tiles from pieces, staircases, keep-zooms, the margin rule and interior nodes are not exact | I2 (C1) |
| Owned union fails on real corner cases, or is slow on land cover | I4 (C2, report) |
| Levels are not byte-identical to the base; P, earliest zooms and the quota are unknown; unnamed points take quota slots | I6 (C3, level census) |
| The shared pass: sort volume and time at planet scale; extra junctions on the planet | I1 (report), I8 |
| Snap-created invalid polygons (0.006% of buildings, 0.04% of land use in Paris) not all repaired by union | I4, I8 |
| Plain coordinates and wide rows make the store large (section 6) | I1 (bytes per dataset), I8 |
| Facts stored once means cells are not self-contained, so a unit reads feature rows outside its cells | I2 (time per unit), I8 (cut) |
| Uncompressed archive and directories: size, and the root fitting in 16 KB | I3, I7 |
| Residual cracks at junctions with free edges, and near-miss borders | I4, I6 (visual); later step 4.4 |
| Country polygons may not cover all land | I8 (coverage) |
| Grade separation at stroke joins; ends that pair only after the snap | I5 (with section 7), I8 |
| The 180° line (east edge its own position, 2.1) | I2 (world copies in read regions; Paris `earth` from country areas reaching the line), I8 (data) |
| Small same-class polygons vanish at low zoom (accepted behaviour) | I4, I6 (visual) |
| MLT corners (Present stream, RLE counts, zigzag) | I3 (C4) |

---

## 9. Cost rules (what a stage may spend)

The contracts above fix what each stage produces. These rules fix what it may cost. A change that breaks one is a design fault, not a tuning matter.

- **One decode.** Each input byte is decoded once.
- **One write.** Each record is written to disk at most once before the store. Work files are bounded by the size of the store and are gone when ingest ends.
- **One sort.** A record is sorted at most once, and only where order is needed.
- **All cores.** Every pass over the data is parallel; only the final join is sequential.
- **Batches, not items.** No allocation, file call or hash call per feature in a hot loop.
- **Cached means free.** A cached unit costs a key lookup and a copy, with no store read.
- **Cheap arithmetic first.** Plain integers on the common path; exact wide arithmetic only where a result is in doubt.

---

## 10. Data flow (target design)

The target of the serial rewrite of the data path. Sections 2-9 describe the engine as built; it stays the reference until the owner approves this section, and 10.9 lists what this section then replaces. Geometry rules, tile semantics, the grid and the profile do not change. Numbers are tagged **[M]** measured, **[D]** derived (arithmetic shown), **[G]** guess.

Three ideas carry the design:

1. **One byte form per boundary, the same in memory and on disk.** Flat little-endian arrays behind a small header: a *chunk* inside ingest, a *column* in the store. Writing is a copy and reading is a cast (`bytemuck`). Nothing is encoded or decoded between our own stages.
2. **Order is made once per table, on small keys.** The payload stays where it is while its keys are sorted; it is then copied once, in order, to its final file position, by all cores at once.
3. **The bake does not copy store data to look at it.** A unit scans borrowed piece rows (bounding box and keep) and touches the vertices of only the pieces that reach its square. Cache decisions are taken per archive and per (layer, zoom), from a few hashes in a key file that is only a header.

### 10.1 The flow at a glance

```
Parquet row groups
  │ map       parallel per row group; an Arrow batch (8,192 rows) is read through typed column refs: no row objects
  ▼
CHUNKS in the spool (memory first, one file per thread past the budget)     handle = (unit u32, local u32)
  ├ feature   FeatDesc 56 B · PartDesc 16 B · attribute columns             bucket of the first vertex
  ├ piece     PieceDesc 40 B · xy 8 B · keep 2 B (· index 4 B, lines)       bucket of the piece's z13 cell
  ├ interior  InteriorDesc 16 B                                             bucket of the node
  ├ raw       shared polygons before DP: parts, xy, attribute columns       bucket of the first vertex
  ├ seg       SegRec 24 B                                                   bucket of the smaller end
  └ line      LineDesc 40 B · xy · attribute columns · ranged values        z8 join cell
  │ shared    per bucket: sort SegRec -> MarkRec 32 B -> DP between junctions, cut -> feature + piece chunks
  │ strokes   per join cell: pair, walk, intern tuples, DP, cut           -> feature + piece + tuple chunks
  ▼
feature · piece · interior · tuple chunks
  │ write     per bucket group: sort keys (the one sort of each table), gather in order, pwrite at final offsets
  ▼
STORE base/      FeatureRow 40 B · PartRow 16 B · PieceRow 24 B + bbox 8 B · xy 8 B · keep 2 B · sparse attributes
  │ derive    part.keep, piece.keep, levels 0..P in files of their own; file roots; manifest
  ▼
STORE derived/
  │ bake      run key and rule keys against the old key header: reuse per archive, per (layer, zoom)
  │           task = (zoom, node): window of borrowed CellViews -> unit: scan bbox + keep -> hit pieces
  │           -> filter + rebase + clip + snap into one unit buffer (tile i32) -> MLT varints in the task buffer
  ▼
TASK OUTPUT      Entry 32 B per tile or run · new bytes (memory; spool past the budget)
  │ join      layout over entries (serial, no tile bytes) -> parallel pwrite: old archive -> new, new bytes -> new
  ▼
out.pmtiles + out.pmtiles.keys   (keys = header only: run key, one rule key per layer and zoom)
```

### 10.2 Boundary table

| # | Boundary | Producer | Form | Order | Lifetime | Consumer |
|---|---|---|---|---|---|---|
| 1 | Parquet -> batch | `parquet` reader, one row group per worker | Arrow `RecordBatch`; our code holds typed array refs, resolved once per batch | file order | one batch | map |
| 2 | batch -> chunks | map | chunk bytes (10.3.2), 8-byte aligned; memory = disk | none: append order is free, handles are source ordinals | until the last consumer below; the log is deleted then | shared, strokes, write |
| 3 | seg chunks -> mark chunks | shared (junctions) | `MarkRec` 32 B | none | deleted after shape | shared (shape) |
| 4 | raw + mark chunks -> feature, piece chunks | shared (shape) | as 2 | none | as 2 | write |
| 5 | line chunks -> feature, piece, tuple chunks | strokes | as 2 | none | line log deleted after strokes | write |
| 6 | chunks -> store base | write | columns (10.3.6); gather block = column bytes | features by (tiebreak, id, source_part); pieces by (cell, class, row, part, offset): **the one sort of each** | permanent, written once | derive, bake, cut |
| 7 | base -> derived | derive | columns in `derived/` | level tables in the same orders | replaced as a unit by a derive re-run | bake, cut |
| 8 | store -> unit | `kiln_store` views | borrowed slices of the mmapped columns: nothing copied | stored order | the bake | unit |
| 9 | unit -> frame | unit, `kiln_mlt` | unit buffer (tile `[i32; 2]`, u64 attribute columns) -> frame bytes appended to the task buffer | layer order (sort_by, tiebreak, id) on an index array | one unit | task |
| 10 | old archive -> task | `kiln_pmtiles` cursor | borrowed tile blobs and directory entries | TileID | the bake | task |
| 11 | tasks -> archive, keys | join | `Entry` 32 B + new bytes | plan order = TileID order; no sort | new bytes freed after the copy | the next bake |

### 10.3 Stages

**Memory and cores, for every stage.** All cores: each stage is one `rayon` parallel set whose workers return small metadata; no thread takes other workers' data in order. Memory: mapped files and spool files are not counted (page cache); counted memory is worker scratch plus the structures named per stage, held under `--memory-mb` by a byte semaphore that a task passes before it starts.

**Determinism.** Every output position is a function of sorted keys (ingest) or of plan order (bake). Nothing depends on arrival order, thread count, bucket size, wave size or whether the spool spilled. Float formulas are today's, unchanged.

#### 10.3.0 Shared pieces (kiln_core)

```rust
pub type Pos = [u32; 2];            // world position in grid steps: x in 0..=2^28 (east edge), y in 0..2^28. 8 B.
                                    // The one position type from projection to the store; kernels compute in
                                    // world units (steps << 4) inside, so every numeric result is today's.
pub struct Counts(pub [u64; N]);    // indexed by `enum Counter`; added per block; names of 2.2 in the report
pub struct Spool;                   // append-only work log: Spool::append(&self, kind, key: u32, bytes) -> ChunkRef
pub struct ChunkRef { pub log: u16, pub offset: u64, pub len: u32, pub key: u32 }   // key = bucket or join cell
impl Spool { pub fn get(&self, r: ChunkRef) -> &[u8]; pub fn drop_kind(&self, kind); }
```

- **Spool.** Chunks stay in memory until the stage's spool share of the budget is used; further appends go to one file per thread and are read back through one mmap per file. Either way a consumer gets `&[u8]`. One append per chunk: at most one write before the store. A kind is deleted after its last consumer; the work directory is removed when ingest ends. The bake uses the same type for new tile bytes.
- **Buckets.** A bucket is a z10 cell (`bucket_level = 10`, a resource setting): for a feature the top 20 bits of its tiebreak, for a piece its z13 cell `>> 6`, for an interior node its first z13 descendant `>> 6`. Stroke building uses the z8 join cell. Buckets only group work; consecutive buckets are merged into groups of about 256 MB of chunks. They never show in the store.
- **Handle.** A feature's handle is (unit, local): unit = ordinal of its row group in the plan (strokes: units after the last row group, one per join cell in Hilbert order), local = its ordinal inside the unit. It is fixed by the source, not by scheduling.

#### 10.3.1 plan

Lists files, reads footers, picks row groups by bbox statistics, checks listed attribute paths against the schema. It no longer decodes `subtype` and `class`: map carries a class dictionary per chunk and the global sorted dictionary is the union, built after map. Budget: footers only.

#### 10.3.2 map

One worker per row group, largest first. Per batch:

1. Resolve once: `id`, `geometry`, `subtype`, `class` and each listed attribute path to a typed Arrow array (struct fields walked once). Dictionary-coded class columns map dictionary key -> chunk-local class code once per batch.
2. Geometry loop over rows, with no heap allocation: id from hex bytes to `u128`; WKB into the worker's lon/lat scratch; `project` (formula unchanged) into a `Pos` arena; remove repeats, orient, unclose; facts (planar size in `i64` with a wide fallback, geodesic area by today's formula).
   - plain polygon or point: `dp_keep`, part keep, `cut` -> the piece builder of each piece's bucket; feature -> the feature builder of its home bucket. A part whose vertices share one z13 cell is one piece with no staircase work; `interior_nodes` runs only when the bbox holds a whole cell (exact test).
   - shared polygon: parts and xy -> raw builder; one `SegRec` per segment -> seg builder.
   - line: one `LineDesc` per part of at least 2 vertices -> line builder of its join cell.
   Each builder gets the row index in its selection vector.
3. Attributes, per builder and per column: gather the selected rows from the Arrow array into the builder's column. Strings are copied as bytes once; nothing becomes a `String`.

A builder is appended to the spool at 4 MiB or at the end of the unit. The worker returns its `ChunkRef`s, counts and class dictionary.

```rust
struct ChunkHead { kind: u8, dataset: u8, unit: u32, key: u32, counts: [u32; 6], sections: [u32; 12] }   // 80 B
struct FeatDesc  { id: [u64; 2], tiebreak: u64, fact: f64, local: u32, part: u32, parts: u32,
                   range: u32, ranges: u32, class: u16, flags: u16 }                                     // 56 B
                   // fact: area_m2 (polygon), length_m (line), 0 (point). class: chunk-local code.
struct PartDesc  { size: f64, polygon: u32, keep: i16, role: u8, _0: u8 }                                // 16 B
struct RangeDesc { start: u32, tuple: u32 }                    // tuple: id local to the join cell        //  8 B
struct PieceDesc { cell: u32, local: u32, part: u32, offset: u32, vertex: u32, count: u32,
                   left: u16, right: u16, class: u16, flags: u16, bbox: [i16; 4] }                       // 40 B
struct InteriorDesc { key: u64, local: u32, part: u32 }        // key = first z13 hilbert << 8 | level   // 16 B
struct SegRec    { a: Pos, b: Pos, ring: u32, index: u32 }     // ends wrapped, a < b; ring -> chunk table // 24 B
struct MarkRec   { handle: u64, part: u32, index: u32, token: u128 }                                     // 32 B
struct LineDesc  { id: [u64; 2], source_part: u32, vertex: u32, count: u32, ranged: u32, ranged_n: u32,
                   class: u16, _0: u16 }                                                                 // 40 B
// vertex arenas: xy [Pos], keep [i16], index [u32] (lines). Attribute column in a chunk: valid bits + packed
// non-null values (i64 | f64 | bits | u32 lengths + bytes; lists: u32 item counts + lengths + bytes).
```

- Memory: a worker reserves 3 x its row group's compressed bytes; builders are at most 4 MiB each.
- Budget: **350 ns CPU per input vertex** for plain polygons [D: Parquet + zstd + Arrow about 100 G; WKB, project (2 transcendentals), snap 55 G; geodesic area (5 transcendentals) 70 G; DP 30 G; clean, orient, cut, bbox 15; attribute gather 25; chunk copy 5; slack 50]. Spool bytes at most 1.1 x the store's.

#### 10.3.3 shared (polygon datasets of `shared_stretches`)

- **Junctions**, parallel per bucket group: concatenate the group's `SegRec`s (ring made group-wide), sort by (a, b). In a run of equal segments with more than one feature, each occurrence gets a partner token: the other feature's id when there is one partner (exact, no hash), blake3 of the sorted partner ids when there are more. Emit `MarkRec` to the home bucket of its ring (the ring table holds handle, part and home bucket).
- **Shape**, parallel per bucket group: sort the group's marks by (handle, part, index); a junction is a vertex whose two segments differ in token. Per raw feature: `dp_keep` with the junctions as anchors, part keep, `cut`, interiors -> feature and piece chunks, exactly as map's plain path from that point.
- One stated exception to "one write": when the spool spills, a shared polygon's vertices are spooled twice (raw, then pieces), because every partner must be known before DP. Bound: the shared datasets only (Turkey about 57 M of the polygon vertices [M, research 29]).
- Memory: one group's SegRecs (24 B each) or raw chunks. Budget: **+260 ns CPU per shared vertex** [D from M: 0.43 s x 10 cores / 17.8 M segments = 240 ns upper bound, + 18 ns stretch DP, research 29 §5].

#### 10.3.4 strokes (line datasets)

Parallel over join cells; a cell is a pure function of its line chunks. Lines are read in place from the chunks. Steps as 4.3 G (dedupe by (id, source_part), boundaries, pairing, walk, DP, cut). Changes of form only:

- A tuple is interned when its range is made: a table per join cell from the tuple's canonical value bytes to a cell-local id. Ranges carry ids; equal neighbours are equal ids. Each distinct tuple's values are written once, to the cell's tuple chunk (attribute columns as above). No hash call per range and no global tuple sort; a tuple row is `first_tuple[join cell] + local id` (decision 7).
- Stroke geometry is copied once, into stroke order, in the worker's arena; output is feature chunks (with `RangeDesc`s) and piece chunks (with `index`).
- Budget: **400 ns CPU per line vertex** [G; today about 900 D: 2.9 CPU s / 3.19 M Paris segment vertices].

Shared and strokes are independent and run side by side.

#### 10.3.5 write (chunks -> store base)

Per dataset, over bucket groups, four parallel sweeps with a serial prefix sum (a few numbers per group) between them:

1. **Feature order.** Sort the group's keys `(tiebreak, id, source_part, handle)`; rows equal in the first three are copies, the smallest handle stays (`dropped.duplicate_id`). Result: an order of (chunk, i), 8 B per feature, and exact counts per column.
2. **Feature write.** Prefix sums give each group its first row and its offset in every column. Each worker fills `rows[unit][local] = row` (`AtomicU32`, 4 B per feature, the only structure that grows with the input), gathers `FeatureRow`, `PartRow`, `RangeRow` (tuple id + the cell's first tuple) and each attribute column in order into a block, and writes the block with `write_all_at`. An attribute column moves by scatter: valid bits to their sorted positions, a popcount for the packed offsets, then values or bytes.
3. **Piece order.** Per piece: row = `rows[handle]` (a dropped copy drops its pieces), class = global code. Sort keys `(cell, class, row, part, offset)`, 24 B with the position.
4. **Piece write.** Prefix sums give offsets. Gather `PieceRow`, `bbox`, `xy`, `keep`, `index`, cell keys and rows, class runs; `write_all_at`. Interior rows the same way (key, row, part).

No ask or answer record exists; geometry is read once from its chunk and written once to its column. Tuple chunks are written by join cell in the same way.

- Memory: orders (8 B per feature or piece) for the groups in flight, 4 MiB blocks per column per worker, the rows table. If the orders of all groups exceed their share, the sweeps run in waves of groups.
- Budget: **300 ns CPU per feature + 30 ns per stored vertex** [G: key sort about 100 ns per row, about 20 attribute columns x 10 ns, piece sort about 100 ns per piece, 10 B per vertex at copy speed].

#### 10.3.6 Store layout and views (private to kiln_store)

```
<store>/manifest.toml                 format, release, extent, limits, per dataset: code, classes, attributes, counts,
                                      root of every file group (below)
  base/<dataset>/                     written once by `write`; never moved, copied or rehashed by derive
    feature.rows   FeatureRow { id: [u64; 2], tiebreak: u64, fact: f64, first_part: u32, class: u16, _0: u16 }  40 B
                   (one closing row; part count = next first_part - first_part)
    feature.first_range  u32 per feature + 1                                  line datasets
    part.rows      PartRow { size: f64, polygon: u32, role: u8, _0: [u8; 3] }                                16 B
    range.rows     RangeRow { start: u32, tuple: u32 }                                                        8 B
    attr/<path>.{valid, rank, val | off + bytes | list + off + bytes}        sparse: values for non-null rows only;
    tuple/<field>. same files, one row per tuple                              rank = u32 non-null count per 512 rows
    cell.key       u64 hilbert at z13, sorted                                 one row per non-empty cell
    cell.rows      CellRow { piece: u64, vertex: u64, run: u32, _0: u32 }    24 B; one closing row
    class.runs     ClassRun { class: u16, _0: u16, end: u32 }                 end = piece count of the cell so far
    piece.rows     PieceRow { feature: u32, part: u32, offset: u32, vertex: u32, left: u16, right: u16,
                              flags: u8, _0: [u8; 3] }                        24 B; vertex = start within the cell
    piece.bbox     [i16; 4]                                                   8 B
    vertex.xy      Pos    vertex.keep  i16    vertex.index  u32 (lines)       10 B a vertex, 14 B for lines
    interior.key   u64 = first z13 hilbert << 8 | level, sorted               interior.rows { feature: u32, part: u32 }
  derived/                            written by derive into derived.tmp, renamed as a unit
    <dataset>/part.keep  i16 per part       <dataset>/piece.keep  i16 per base piece
    level/<L>/<dataset>/  cell.key, cell.rows, class.runs, piece.rows, piece.bbox, piece.keep,
                          vertex.xy, vertex.keep, vertex.index, interior.key, interior.rows
```

- `flags`: bit 0 `whole` (the piece is its whole part: no staircase), bit 1 `local` (every piece of the feature is in this cell, in adjacent rows).
- `bbox`: min x, min y, max x, max y of every vertex of the piece, staircases included, in units of cell size / 16384 from the cell centre, rounded outward and saturated (a saturated side reads as unbounded).
- `piece.keep`: the larger of the part's keep and its outer ring's keep, so presence is one compare beside the bbox.
- Orders as 2.5: features by (tiebreak, id); pieces in a cell by (class, feature row, part, offset). Vertex layout, pins, part-vertex index, point layout and "not stored" are as 2.5.
- **Bytes.** Vertex 10 B (line 14 B) against 10 and 14 today. A feature of one part and one piece: 40 + 18 + 34 = 92 B plus its non-null attribute values [D], against about 100 B plus 8 B for every null attribute slot today. Cell-local 4 B coordinates stay a later private change (section 6).
- **Roots, not cell hashes.** After its files are closed, each file is hashed once from its bytes (blake3 over the blake3 of each 16 MiB block, blocks in parallel). The manifest keeps per dataset `base_root`, `keep_root` and `level_root[L]`; the store root is the hash of all of them. No hash call per feature, cell or tuple exists. A derive re-run rehashes `derived/` only. Budget: **0.7 ns per store byte**, one pass [G: 1.5 GB/s per core].

```rust
impl Store { pub fn open(dir) -> Result<Store>; pub fn manifest(&self) -> &Manifest;
             pub fn dataset(&self, ds: DatasetId) -> Option<DatasetView<'_>>; }    // resolved once per rule
impl<'a> DatasetView<'a> {
    pub fn cells(&self, read_level: u8, h: Range<u64>) -> impl Iterator<Item = CellView<'a>>;  // 2 binary searches
    pub fn pieces_in(&self, read_level: u8, h: Range<u64>) -> u64;                 // planner: from cell rows only
    pub fn interiors(&self, read_level: u8, node: Node) -> &'a [InteriorRow];
    pub fn feature(&self, row: u32) -> &'a FeatureRow;   pub fn parts(&self, row: u32) -> &'a [PartRow];
    pub fn part_keep(&self, row: u32) -> &'a [i16];      pub fn ranges(&self, row: u32) -> &'a [RangeRow];
    pub fn column(&self, path: &str) -> Option<Column<'a>>;        // called at rule build only
    pub fn tuple_column(&self, field: &str) -> Option<Column<'a>>;
}
pub struct CellView<'a> { pub hilbert: u64, pub level: u8, pub runs: &'a [ClassRun], pub pieces: &'a [PieceRow],
    pub bbox: &'a [[i16; 4]], pub piece_keep: &'a [i16],
    pub xy: &'a [Pos], pub keep: &'a [i16], pub index: &'a [u32] }                  // the cell's vertices
pub enum Column<'a> { Bool(..), Int(..), Float(..), Str(..), List(..), Map(..) }    // get(row) -> Option<value>;
                                                                                    // strings are &'a [u8]
pub struct StoreBuilder;   // create(dir, base); reserve(ds, counts) -> offsets; write_features(&self, ds, at, &FeatureBlock);
                           // write_cells(&self, ds, at, &CellBlock); finish() -> roots. `&self`: disjoint ranges, any thread.
pub struct DerivedBuilder; // same calls for derived/: keeps, levels
```

The views are the working form. A later storage change (cell-local coordinates) changes what `CellView.xy` yields, inside this crate.

#### 10.3.7 derive

- `part.keep`: one parallel map over `part.rows` (`from_area` / `from_length` of `size`); points by thinning, parallel over subtrees, top-K lists merged upward (rule as 4.3 H).
- `piece.keep`: one parallel pass over base pieces.
- Levels 0..P: parallel over level-P cells. A worker gates pieces by class earliest zoom and `piece.keep` before it touches a vertex, filters kept vertices straight from the base views into strands, sorts strands once by (row, part, offset) and writes the level-P cells as blocks. Each coarser level merges its four children's sorted strands and filters again. Blocks go to `derived/level/<L>/` through `DerivedBuilder` (count, prefix sum, `write_all_at`): no level work file. A dataset whose every class starts above P is skipped whole.
- Memory: the strands of the level-P cells in flight. Budget: **30 ns CPU per base piece + 200 ns per level vertex** [G].
- `kiln ingest --from-pass derive` runs this stage alone on an existing store.

#### 10.3.8 bake: keys, plan, reuse

```
<archive>.keys = magic "KILNKEY2" · bind [u8; 16] (archive length + head hash) · run_key [u8; 16]
                 · zooms (min, max) · bbox · layers: name, one rule_key [u8; 16] per zoom (zero = no rule)
rule_key(layer, z) = blake3-128( ENGINE (major.minor of the workspace version),
                                 the effective rule at z without the layer's position,
                                 per dataset: base_root, and keep_root (z > P) or level_root[z] (z <= P) )
run_key           = blake3-128( every rule_key in layer order, zooms, bbox, name, attribution, [metadata] )
```

`ENGINE` is the major.minor of the workspace version in `Cargo.toml`, bumped by hand when tiles come out different: a patch bump keeps every key, a minor or major bump makes every key stale. `--cold` ignores the old archive. No source hash and no build id enter a key.

Where a cache decision is taken:

| Level | Test | Cost when it holds |
|---|---|---|
| Archive | `run_key` equal, key file bound to the archive | read two small files, exit; the store is not opened |
| Zoom | layer names in order and every `rule_key` of the zoom equal | the zoom's directory entries and one byte range are copied |
| (layer, zoom) | that `rule_key` equal, tile inside the old zooms and bbox | the layer's frame is taken from the old tile; an old tile without that frame is the cached empty; a fill is reused as bytes. No store read |
| Unit | none: no key row per unit exists | - |
| Subtree, store changed | not built (decision 6): a dataset whose root changed re-bakes its layers | - |

- **Tasks.** `plan` descends the quadtree per zoom and stops at a node whose estimated work (pieces in node + margin, from `pieces_in`) is under a fixed bound, or that is quiet (no piece of the zoom's datasets in node + margin): a task is (zoom, node), its tiles one TileID range. All tasks of all zooms are one parallel set. A task of few heavy tiles (low zooms) runs its (tile, layer) units as nested parallel work.
- **Window.** A task first resolves, per dataset it needs, the cells of its node + margin at the read level into a table indexed by cell (x, y), per world copy, and the interior cells of its ancestors. Units index the table; no unit walks the quadtree or searches the index.
- **Per tile.** Layers in profile order: reuse the old frame (`kiln_mlt::frames` splits a tile blob by its length prefixes) or compute the unit. If every frame is the old one, the entry points at the old blob. A quiet node is computed once and written as a run. The old archive is read through one forward cursor per task.
- Memory: unit scratch per thread; new bytes in memory up to the budget, then the spool.

#### 10.3.9 bake: the unit

`unit(rule, tile, window, scratch) -> Empty | Fill | Data`, pure; geometry and attribute columns are left in `scratch.out`. Rules are built once with every store path resolved to a `Column`, every class set to a bitset over class codes, every match value typed, and each layer's class outputs as a dictionary.

1. **Scan.** For each window cell under the read region and each class run in the rule's bitset: `piece_keep <= part_t` and bbox meets the clip square. Two short arrays per piece, about 10 B, sequential. Hits are indices.
2. **Common path** (`local` feature of `whole` rings, bbox inside the square: most buildings): one fused loop per ring over `xy` and `keep`: keep filter, rebase to the tile, snap by shift (`(2·w·extent + size) >> (shift + 1)` in `i64`, equal to today's 128-bit division), drop repeats and spikes, rotate to the smallest vertex. Output goes straight into the unit buffer. Validity is today's predicate, run without a sort and in `i64` for small polygons.
3. **General path.** Hit pieces of one part are joined as today (consecutive pieces whose connecting kept segment is equal) into a chain scratch in frame coordinates, then `clip_close` / `clip_lines`, snap, into the unit buffer. Integer side tests come before the exact chord.
4. **Chains are defined as today, over the pieces of the part in the unit's read cells**, because a line layer emits one feature per (chain, span): when two hit pieces of a part are not neighbours among the hits, the unit looks up the pieces between them in the read cells (binary search in the class run) before it decides the chain. Rare; it keeps tile bytes equal.
5. **Slow path** (no kept chain crosses the square): 4.3 D's rule on every piece and interior record of that feature in the read cells, gathered then and only then.
6. **Attributes** after geometry, for surviving features only. Per output attribute one scratch column of u64 (number bits, or a code) with null bits. A string is a code into the unit's dictionary; a distinct string is copied once per unit into the dictionary arena. Line layers: clip first, find ranges by binary search on range starts, project each (rule, tuple) once per unit; equal neighbours are equal code rows.
7. **Order** on an index array by (sort_by keys, tiebreak, id). Merge layers group by code rows and call `union` (in `i64`, scratch reused).
8. **Encode.** `kiln_mlt::encode_layer(&LayerView, &mut EncodeScratch, out)` reads the unit buffer through `order` and writes varints into the task buffer; the frame body is written first and appended after its length. The dictionary is re-coded in first-use order, as today.

```rust
pub struct LayerView<'a> { pub name: &'a str, pub extent: u32, pub kind: GeomKind, pub order: &'a [u32],
    pub feat_end: &'a [u32], pub poly_end: &'a [u32], pub ring_end: &'a [u32], pub xy: &'a [[i32; 2]],
    pub attrs: &'a [AttrView<'a>] }
pub struct AttrView<'a> { pub name: &'a str, pub ty: OutType, pub nulls: &'a [u64], pub values: &'a [u64],
    pub dict: &'a [(u32, u32)], pub bytes: &'a [u8] }
```

Forms between store columns and frame bytes: one (the unit buffer) on the common path, two (chain scratch, unit buffer) on the general path; nine today.

- Budget: **0.6 µs CPU per output feature** for polygons inside their square [D: 8 vertices x 17 ns kernel M = 0.14; validity 0.1 G; attributes, order, framing 0.2 G; slack]; **3 µs** for line and merged-polygon features [G]; **1.5 ns per piece row scanned** [G]; 1 µs per tile [G].
- Why not read each cell once per task and route features to tiles: the scan costs 1.5 ns x 52 visits = 80 ns per building at z14-15 [D], against 2 x 0.6 µs of real work; a routed form would be a second copy of the pieces, and line chains are defined by the unit's own read cells (4).

#### 10.3.10 join (kiln_pmtiles)

```rust
pub struct Entry { tile_id: u64, offset: u64, len: u32, run: u32, src: u32, fill: u32 }   // 32 B
                   // src: 0 = old archive, 1 = this task's new bytes; fill: 1 + index of the task's fill hash, or 0
pub struct TaskOut { pub entries: Vec<Entry>, pub fills: Vec<[u8; 16]>, pub new: NewBytes }   // NewBytes: Vec or ChunkRef
pub fn join(tasks: &[TaskOut], old: Option<&Archive>, meta: &ArchiveMeta, keys: &KeyHead, out: &Path) -> Result<()>;
```

1. Layout, serial, entries only: concatenate tasks in plan order, merge neighbouring runs of one fill, place each distinct fill once, assign offsets, merge neighbouring copies from one source into range copies.
2. Directories from the entries; header, root, metadata, leaves written.
3. Tile data: range copies in jobs of about 64 MiB, parallel, `write_all_at`. A reused byte goes old archive -> new archive once; a new byte goes memory -> archive once (twice only past the budget).
4. Key file written once; both files renamed into place.

A fill is hashed once per distinct fill per task (a following equal fill is found by comparing bytes). Budget: **at least 1 GB/s wall** for the copy [G].

### 10.4 The two journeys

Counts are logical record operations before the store, as in `journey.md`; p pieces, i interiors, n source segments, r ranges, t distinct tuples (t <= r).

| | Building, today | Building, target | Stroke, today | Stroke, target |
|---|---|---|---|---|
| Formula, encodes | 2 + 7(p+i) | 1 + (p+i) | 2n + 2 + 7p + 4r | n + 1 + p + t |
| One-piece case (stroke: n = 2, r = 2) | | | | |
| Encodes (a chunk row built once counts as one) | 9 | 2 | 21 | 6 |
| Decodes | 6 | 0 (cast) | 12 | 0 |
| Work writes | 5 | 0 in memory, at most 2 spilled | 11 | 0, at most 6 spilled |
| Work reads | 6 | 2 | 12 | 6 |
| Sort participations | 4 | 2 (feature keys, piece keys) | 10 | 4 (2 lines in their cell, feature, piece; tuples none) |
| Hash calls for it alone | 0 | 0 | 2 tuple hashes | 0 |

| After the work files | Today | Target |
|---|---|---|
| Base geometry | written by merge, copied again by derive | written once |
| Hashing | canonical values, twice per referencing cell; a stroke's whole range table per cell | its file bytes once, in bulk |
| Derive, building | part keep revisited, base copied and rehashed | 2 B part keep, 2 B piece keep |
| Derive, motorway on 5 levels | 5 level records encoded, written, read, decoded, then converted | 5 level blocks written once |
| Cold bake, per unit that reads its cell | whole cell copied, rebased, sorted; two assemblies; nine buffers | 10 B of piece row scanned; vertices read only when the bbox meets the square; one buffer |
| Tile bytes | item write, item read, archive write | archive write |
| Re-bake, nothing changed | read set, key, lookup, copy, item write, read, archive write per unit | none: `run_key` equal |
| Re-bake, another layer edited | the same per unit | its frame copied inside its tile, or the tile range copied whole |

### 10.5 Budgets and implied totals

| Stage | CPU | Disk | Basis |
|---|---|---|---|
| map | 350 ns per input vertex (plain polygons) | spool <= 1.1 x store | D, parts G |
| shared | + 260 ns per shared vertex | 24 B a segment, transient | D from M |
| strokes | 400 ns per line vertex | - | G |
| write | 300 ns per feature + 30 ns per stored vertex | 10 B a vertex (lines 14), 92 B a simple feature + attribute values | G, D |
| derive | 30 ns per base piece + 200 ns per level vertex | 4 B a piece + levels | G |
| roots | 0.7 ns per store byte | - | G |
| **ingest, all stages** | **<= 600 ns per stored vertex** (3,000 today M) | work files 0 at the end; peak <= 1.3 x store D | D: 350 x 1.32 input per stored vertex + 30 + 300/6.3 + roots 20 + derive 10 = about 570 |
| unit | 0.6 µs per simple polygon feature; 3 µs per line or merged feature | - | D, G |
| join | one copy per byte, >= 1 GB/s wall | key file a few KB | G |

Stored vertices: Paris 17 M [M]; Turkey 190-290 M [D: 572 CPU s / 3,000 ns, and 28.6 M buildings x 6.3 + roads + 57 M shared; not measured]. Wall = CPU / 6-8 effective cores plus I/O [G].

| Run | Today | Target |
|---|---|---|
| Paris ingest | about 51 CPU s [D: 17 M x 3,000 ns] | 10 CPU s, 1.5-3 s wall [D: 17 M x 0.6 µs] |
| Paris cold bake | 6.4 s wall, 34 CPU s [M] | 4-7 CPU s, 0.6-1.2 s wall [D: 3.46 M features x about 1.2 µs + low-zoom units] |
| Paris re-bake, nothing changed | not measured | under 0.05 s |
| Paris re-bake, one layer's rule edited | not measured (every unit is revisited) | 0.2-0.6 s [D] |
| Turkey ingest | 203 s wall, 572 CPU s, peak 8.8 GB, 21 GB left behind [M] | 115-175 CPU s, 20-35 s wall, nothing left behind [D: 190-290 M x 0.6 µs] |
| Turkey cold bake | 87 s wall, 624 CPU s [M] | 70-90 CPU s, 9-15 s wall [D: 57 M x 0.6 + 7 M x 3 + scan 28.6 M x 52 x 1.5 ns + 1.92 M tiles x 1 µs + low zooms and merge 10-30] |
| Turkey re-bake, nothing changed | 38 s wall, 239 CPU s [M] | under 0.1 s |
| Turkey re-bake, one layer's rule edited | about 38 s or more | roads 3-6 s, buildings 5-8 s [D: the layer's units + 1.9 M tile walks + one 1.6 GB copy] |
| Turkey ingest + cold bake | 290 s wall, 1,196 CPU s; Planetiler 238 s, 1,416 CPU s [M] | 30-50 s wall, 185-265 CPU s [D] |

### 10.6 Thin slice, build order, house rules

**Reference, once, by the main session.** Tag the current commit `reference`; build it in a worktree beside the repository; bake its Paris archive for each stage profile below (and Turkey for the last). The rewrite replaces modules in place; later stages read the old logic in the worktree. `kiln-check same --tiles A B` (added by S1) compares tile ids and tile bytes with runs expanded, and metadata except `engine_build` and `store_root`; it ignores key files. Stage files live in `dev/stages/`: the default ingest settings and profile with what is not yet built removed. Before S5 the new engine ingests with `low_levels = 0`; tiles do not depend on P.

**The check of every stage, run once:** build, clippy and fmt clean; `kiln-check same --tiles` on Paris against the reference for the stage profile; the stage's budget read from the run report. A failure is fixed in one pass.

**S1, the thin slice: buildings, Parquet to archive, Paris.**

- Includes: release profile; `Pos`, `Counts`, `Spool`; plan without the class scan; map's plain polygon path with every attribute `building.polygon` lists; feature, piece and interior chunks; the four write sweeps; base layout, sparse attributes, views, roots, manifest; derive's `part.keep` and `piece.keep`; rules with column handles; tasks and window; the polygon unit with all three paths and repair; codes and dictionary; `LayerView` encode; `Entry`, join, key header, the archive-level `run_key` exit; `same --tiles`.
- Leaves out: points, lines, shared polygons, merge layers, levels, thinning, label grid, frame reuse, spill past the budget, remote source, `cut`, `watch`. It removes the old data-path modules from the build and reduces `kiln-check` to `same` (decision 8).
- Why this slice: it runs every risky form once: handles and the rows table, sorted gather into parallel positional writes, sparse columns, borrowed views with the bbox scan, the fused common path against `clip_close`, the view encoder, the one-copy join.
- Budgets it must meet on Paris buildings (11.0 M stored vertices [M, research 28]): ingest <= 600 ns CPU per stored vertex (<= 6.6 CPU s); no work file left; bake <= 1 µs CPU per output feature; a second bake exits on `run_key`.

**Serial order after the slice.** Each stage builds on the real output of the one before.

| Stage | Owns | Replaces (old, in the worktree) | Reuses unchanged | Budget | Check profile |
|---|---|---|---|---|---|
| S1 slice | `core/{pos,counts,spool}.rs`; `ingest/{lib,plan,source,chunk,map,write,derive}.rs`; `store/**`; `geom/{dp,cut,interior,clip,snap,valid}.rs` (forms and fast paths); `bake/{rule,plan,task,unit,polygon,attrs,order}.rs`; `mlt/**`; `pmtiles/**`; `check/same.rs`; `Cargo.toml` profile | `ingest/{map,runs,records,merge}`, `store/{reader,writer,hash,attrs,columns}`, `bake/{read,assemble,select,features,unit,item,run,cache,plan}`, `mlt/encode`, `pmtiles/{item,join,keys}` | `core` nodes, projection, KeepZoom; `settings`; the geometry rules of 4.3 C, D; PMTiles directory and header code; `source::Handle` | above | buildings |
| S2 points | point path in `ingest/map.rs`; thinning in `ingest/derive.rs`; `bake/points.rs` | point parts of `map`, `derive::thin`, `bake/points` | label grid rule, `point_rank` | map 0.4 µs per point [G]; unit 1 µs per output point [G] | + place and division point layers |
| S3 shared polygons, merge | `ingest/shared.rs`; `geom/union.rs` (`i64`, scratch); `bake/merge.rs` | `ingest/{shared,shape}`, `bake/merge` | junction rule (research 29), union algorithm, merge rule 2.6 | + 260 ns per shared vertex; 3 µs per merged feature | + earth, water, landcover, landuse |
| S4 lines | `ingest/strokes.rs`; `bake/{line,spans}.rs`; `bake/functions.rs` | `ingest/strokes`, `bake/spans` | pairing, walk, boundary insertion, span projection (4.3 G) | 400 ns per line vertex; 3 µs per line feature | + roads, transit, waterways, borders: the full default profile |
| S5 levels | levels in `ingest/derive.rs`; `DerivedBuilder` levels | `derive::{levels,write}`, `StoreWriter::levels` | the level rule (4.3 H) | 200 ns per level vertex | full profile with `low_levels = 8` |
| S6 reuse | `bake/reuse.rs`, `bake/watch.rs`; `mlt::frames`; old-archive cursor and range copies in `pmtiles`; the engine version in keys | `bake/cache`, the build id in keys | - | Paris: unchanged < 0.05 s; one layer edited < 0.6 s | after one rule edit, the warm archive equals a `--cold` one (`same`) |
| S7 scale | spool spill in bake; `ingest/remote.rs`; `store/cut.rs`; Turkey | `store/cut` | range reads, cut margin rule | 10.5 Turkey rows | Turkey against its reference; one more run at `--threads 1` and a small `--memory-mb`: stores and archives equal (`same`) |

After S7, one more stage (S8) ports `kiln-check decode` and `exact` to the new forms. Resume of a killed bake and re-baking only a changed area are later add-ons, not planned stages.

**Hot-path house rules (in every build brief).**

1. In a loop over features, pieces, vertices, tiles or units: no allocation (`Vec::new`, `to_vec`, `String`, `format!`, `collect`, clone of a container). Buffers live in the worker's scratch and are cleared.
2. In such a loop: no lookup by name or through a map. Resolve to an index or a handle before the loop.
3. No hash call, file call or lock per item. Hash and write whole blocks.
4. `i64` or `i32` first; `i128` only behind a magnitude test that shows it is needed.
5. Do not change a float formula or the order of its operations (projection, areas, keep-zooms, span projection). Tile bytes depend on them.
6. A fast path returns exactly what the general path returns.
7. Parallel work writes to positions computed beforehand. Nothing depends on arrival order; there is no ordered sink thread.
8. Counters are `Counts` fields, added once per block.
9. Workspace: `[profile.release] lto = "fat"`, `codegen-units = 1`, `panic = "abort"`; small hot functions used across crates are `#[inline]`.

### 10.7 Fault map

J = `journey.md`, F = `ingest-front.md`, B = `ingest-back-store.md`, K = `bake.md`, P = patterns of `read-through.md`.

| Fault | Removed by, or "stays" |
|---|---|
| J1, B2 row ids through a second geometry file and two sorts | handles and the rows table; a piece is sorted once, after its row is known (10.3.5) |
| J2 a cache hit costs a rebuilt read set | `run_key` and `rule_key` in the key header; no per-unit key (10.3.8) |
| J3, K1, K11 whole cells expanded and sorted per unit | borrowed `CellView`, class runs, `piece.keep`, bbox scan; vertices read on a hit only. Stays: 10 B of piece row scanned per reading unit |
| J4, B1 facts rehashed per cell, base hashed twice | file roots: each stored byte hashed once; derive rehashes `derived/` only (10.3.6) |
| J5, B4 derive replays levels and rewrites the base | `derived/` is separate files; level blocks written once at final offsets (10.3.7) |
| J6, B6 tuples through a feature re-read and an external join | interned per join cell when the range is made (10.3.4) |
| J7, B3, F1 records encoded to be counted, encoded again, runs rewritten | a chunk is its arena bytes: its size is its length; one spool append; consumers cast |
| J8, K10 tile bytes staged then copied; key rows three times | `Entry.src` points at the old archive; one copy; the key file is a header |
| J9, K7 nine buffers; stored chain built for every polygon | store -> unit buffer -> varints; stored geometry gathered on the slow path only |
| J10, B10 work files outlive ingest | each spool kind deleted after its last consumer; work dir removed at the end |
| F2 windows of row groups and a serial drain | workers append to the spool themselves and return metadata |
| F3 row object graphs | typed column refs per batch, arenas, selection-vector gather |
| F4 staircase machinery for every part | one-cell test first; scratch in the worker |
| F5 interiors rediscover the cut's cells | exact bbox pre-test; touched cells handed over in the cut's scratch |
| F6 53-byte segment records, serial pass | `SegRec` 24 B; parallel per bucket; token = partner id |
| F7 stroke geometry and tuples copied repeatedly | lines read in place; tuple ids; one copy into stroke order |
| F8 DP refines what is never stored | cut-off at the storage threshold, exact (S1, `dp.rs`) |
| B5 one writer, a put per value | block gather and `write_all_at` per bucket group, all cores |
| B7 pyramid sorts and serialises at each level | strands sorted once at level P; parents merge four sorted children; blocks written directly |
| B8 rejected geometry materialised in derive | class and `piece.keep` gate before any vertex |
| B9 cut reads twice and rehashes | spans copied by column with refs remapped; file roots (S7) |
| K2 no decision above the unit | archive, zoom and (layer, zoom) levels (10.3.8) |
| K3 empty and fill never cached | a valid old tile without the frame is the cached empty; fills reused as bytes |
| K4, P12 read set from the root per unit; repeated index scans | task window; cells by arithmetic; planner counts from cell rows |
| K5 line attributes before clipping, linear range walk | clip first; binary search on range starts; (rule, tuple) projected once per unit |
| K6, P1, P4 attributes by name into owned values; string clones | `Column` handles at rule build; u64 code columns; one dictionary arena per unit |
| K8, P7 wide arithmetic on every vertex | snap by shift in `i64`; side tests before the chord; small-ring validity without a sort; `i64` union |
| K9 parallel across tiles only | every task of every zoom in one parallel set; heavy tiles split by layer |
| K12, P2, P9 heap traffic per unit; counter maps | thread scratch; `Counts`; frame body then prefix |
| P3 owned decode and repeated encoding | chunks and columns are cast, never decoded |
| P5 repeated hashing | roots once; keys per (layer, zoom); one hash per distinct fill per task |
| P6 single-threaded sinks | positional writes at computed offsets; only the entry layout is serial |
| P8 extra writes and files never deleted | one append; lifetimes. Stays: shared polygons are spooled twice when the spool spills (10.3.3) |
| P10 `WorldXY` 16 B | `Pos` 8 B from projection to the store |
| P11 wide, dense attribute storage | sparse columns; the width itself is decision 1 |

### 10.8 Owner decisions

**Decided by the owner (2026-11-17); the questions below are kept as the record.**

| # | Decision |
|---|---|
| 1 | Attribute lists stay wide by default. |
| 2 | Stroke `length_m` is kept. |
| 3 | `--from-pass` keeps only `derive`. |
| 4 | Resume of a killed bake is dropped for now; a later add-on for planet runs. |
| 5 | Cache staleness: the engine's major.minor version, bumped by hand. Patch keeps the cache; minor or major invalidates it. No source hash. |
| 6 | A store change re-bakes whole datasets. Re-baking only the changed area is a later add-on. |
| 7 | Range tuples are stored once per z8 join cell. |
| 8 | During the rewrite only `same --tiles` against the reference; `decode` and `exact` are ported in S8. |
| 9 | Today's geodesic area formula is kept. |

1. **Default attribute lists: wide (today) or lean (the paths the default profile reads, wide by opt-in)?** Wide costs decode and gather for about 19 building and 21 place attributes and their stored values: roughly +20-40% ingest CPU and +30-50% store bytes [G]; S1's report gives the bytes per column. Lean also drops `version` and `names.common` from line tuples, which today split strokes into more ranges.
2. **Stroke `length_m`: keep or drop?** No bake rule reads it. Keeping costs about 40 ns per line vertex [G] and 8 B per stroke (it shares the `fact` field, so the bytes are free).
3. **`--from-pass`: keep only `derive`?** The earlier values need work files that outlive ingest, which the cost rule forbids. Keeping them costs a retained spool the size of the store and a persisted chunk directory; re-running the whole ingest is 20-35 s on Turkey.
4. **Resume of a killed bake: drop?** Keeping it costs durable task outputs and a journal, one more stage. Without it a killed Turkey bake starts again: 9-15 s.
5. **What makes cached tiles stale after a code edit: explicit `LOGIC` numbers, or a hash of the sources?** Numbers: no edit turns the cache cold unless it raises one; a forgotten raise serves old tiles until `--cold`. Source hash of the tile-shaping crates (core, geom, store, mlt, bake): safe, but every edit there turns every bake cold, as today.
6. **Re-bake after the store changes (new release, bbox change): whole datasets, or only the changed area?** Whole datasets needs nothing more: file roots, and a derive re-run already re-bakes only the layers whose keeps or levels changed. Changed area needs what exists today in another form: a value hash per cell, a digest per feature (about 150 ns each at ingest [G], 16 B), the tree, a tree snapshot in the key file and a diff in the planner: one more stage. Cold Turkey is 9-15 s either way.
7. **Range tuples stored once per z8 join cell instead of once per dataset?** Per cell needs no global sort and no table. Per dataset costs one sort of about 24 B per distinct tuple and one lookup table, and saves the tuples that repeat across cells (not measured).
8. **`kiln-check exact`, `union`, `decode`: port after the rewrite, or keep only `same` against the frozen reference?** They link against forms that go away. The reference covers the rewrite; it cannot judge a later change of tile rules. Porting is one stage, and `exact` needs a whole-feature reader on the new source code.
9. **Geodesic area by a shorter formula (`tanh` for the half-angle tangent)?** Saves about 30 of the 70 ns per polygon vertex [G], but the float differs in its last bits, so a feature exactly on an area threshold could change zoom. Not in the design; today's formula is kept.

### 10.9 Replaced contract statements

On approval, section 10 replaces these; everything else in sections 1-9 stands.

- **1 Overview**: the pass list `plan → map → shared → shape → strokes → merge → derive` (now plan, map, shared, strokes, write, derive); the `ITEM OUTPUTS` step (task outputs); "Build id ... The binary passes it to `Run::new`" as an input of cache keys (it stays in the metadata). Crates table: `memmap2` and `bytemuck` are also used by `core` and `ingest`.
- **2.1**: `WorldXY` as the working position type of ingest (`Pos`); `report::Counters` (`Counts`); "a stage's own peak is measured by running it alone (`--from-pass`)".
- **2.2**: stages `ingest.shape`, `ingest.merge` (now `ingest.write`), `bake.items` (`bake.tasks`), `bake.check`; `units.cached` now counts reused frames.
- **2.3**: `--from-pass` values other than `derive` (decision 3); `kiln-check same` gains `--tiles`; `exact`, `union`, `decode` per decision 8.
- **2.5**: the layout block; "All levels share one set of tables"; "A cell is (read level, level, hilbert, dataset)" as a row of one index (now piece cells per dataset and read level, and an interior table); "Derive replaces read levels 0..P" by rewriting tables (now `derived/`); "tuple rows are stored once per dataset" (decision 7); the "Content hash" bullet and `tree/`; manifest key `merkle_root` (now `root` and per-dataset roots); the Reader paragraph and `CellRange`, `Store::read`, `Store::cells`, `Batch`, `CellInfo`, `Piece`, `Interior`, `FeatureView`, `TupleView`; the Writer paragraph and `StoreWriter`.
- **2.6**: "functions ... are part of the build id" (the engine version covers them).
- **2.7**: `ItemId`, `plan`, `bake_item`, `Unit`, `compute_unit`, `inspect_unit`, `UnitInspect`, `unit_key`; geometry signatures on `WorldXY` and `PiecesInRegion` (now `Pos`, views and scratch); `LayerColumns`, `AttrColumn`, `AttrValues`, `encode_layer(&LayerColumns, ..)`; `ItemWriter`, `join(work, items, ..)`, `Archive::unit`, `Archive::units`; the blocks "Item outputs", "Key file" and "Unit key".
- **2.8**: all of it.
- **3**: packages built in parallel against a skeleton (now serial stages, 10.6).
- **4.3**: B, F (`runs`, `merge`, `records`, the work directory text), H ("one Hilbert-ordered pass ... through `StoreWriter::levels`", "`finish` writes hashes, tree and root"), I (`read`, `select`, `assemble`), K, L. The geometry and line rules in C, D, E, G and H stand.
- **5**: C3's key-file comparison ("equal keys when the builds are equal"); C1, C2, C4 per decision 8.
- **6**: the feature table, piece table and string offset items are done by 10.3.6; the cell-local and packed forms stay later ideas.

### 10.10 Unsure, and what the slice settles

| Unsure | Settled by |
|---|---|
| Parquet + zstd + Arrow share of map (100 ns per vertex is a guess, and outside our code) | S1 report |
| The scan at 1.5 ns per piece row, and its total at z14-15 | S1 report |
| The common path gives `clip_close`'s bytes for every ring inside its square; hit pieces alone give its bytes when a chain crosses | S1 tiles |
| Bytes per feature, and what the wide attribute lists cost | S1 report (decision 1) |
| Rows table at planet size: 4 B x about 4 G features = 16 GB in memory | S7; a file-backed table if needed |
| Chains over read cells reproduced from hits plus the look-up (10.3.9, 4) | S4 tiles |
| Turkey's stored vertex count and the Turkey totals built on it | S7 |
| blake3 and parallel positional write rates on this machine | S1, S7 reports |
| One thread per row group: a file with few huge row groups limits map | S7 report |
| Run boundaries of fills may differ from the reference while tiles are equal | `same --tiles` compares per tile id |

Checked against the code, where a review was wrong or incomplete:

- `bake.md` 1 says routing features to tiles from one read per item gives the same bytes. It does for polygons. For lines it does not: a line layer emits one feature per (chain, span) and a chain is a run of linked pieces among the cells the unit read (`unit.rs:317`, `assemble.rs:130`), so the read cells are part of the tile's definition. The design keeps that definition.
- `ingest-back-store.md` 1 and `read-through.md` (hash.rs:205) propose one digest per feature. That is one hash call per feature; with keys per (layer, zoom) no cell hash is needed at all, so none is taken.
- `journey.md` 2 and `bake.md` 2 propose provenance and a node-hash table in the key file. With no per-unit rows, frames are found by splitting the old tile, and the key file is a header.
- `read-through.md` (merge.rs:334) proposes a binary search of a sorted key list per piece: 28 B of identity on every piece. Handles need 8 B and one table read.
