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
