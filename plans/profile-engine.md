> Kiln history. It says nothing about Mosaic; `plans/mosaic.md` is the north star for the renderer.

> Kiln history. Mosaic agents do not read this file; `plans/pipeline.md` is the index.

Status: draft v2. Codex (gpt-6.2-astra) reviewed v1 and its findings are folded in; the review is
at `work/review/codex-plan-review.md`. Nothing here is built yet.

## Goal

In the owner's words: an in-house, opinionated, Overture-only engine where "opinionated shouldn't mean
that it lacks features"; "reusable modular parts that are flexible so we can build it up"; code that
is "extensible, modular, clean, and dynamic"; and data that is "clean and minimal ... so that I can
actually paint it well" for a visual map in the style of Apple Maps, used like Snap Map, with no
routing or directions.

## Decisions already made (do not re-ask)

- Profiles use a small typed expression language, written as strings inside TOML.
- The same source model can be built from TOML or from Rust. Rust may register typed custom
  functions. There are no per-feature closures.
- Line layers filter per range at bake time. Subclass is not folded into the class at ingest.
- Overture is the only source, so there is no DEM, terrain or hillshade.
- The default profile carries no routing detail (oneway, access, speed, shields).

## Research inputs

`work/research/{overture,engines,kiln-engine,style}.md` (not committed). `kiln-engine.md` §2–3
holds the cost model and constraints, with file:line references.

## Hard constraints

1. The class key is fixed at ingest and is the only filter that skips runs without reading
   geometry (`bake/src/unit.rs:432`). Class codes are local to each shard (`bake/src/rule.rs:608`).
2. Strokes are joined by class at ingest. Every other line attribute is a per-range tuple. Stroke
   length and id live on the stroke row; tuples are rows that carry no class and no id
   (`bake/src/line.rs:474`).
3. Quiet-run sharing (`bake/src/task.rs:150`): generated geometry must be stored as pieces at ingest.
4. Keep zooms are fixed at ingest, so the bake can only coarsen.
5. Each tile is a pure function of store plus profile plus registered functions. Archive byte layout
   already varies with completion order (`pmtiles/src/writer.rs:19`), so equality is per tile id.
6. MLT needs one static type per output column. The encoder has four scalar types and serializes
   lists and maps as JSON strings (`bake/src/attrs.rs:21`).
7. Every extra output attribute reduces merging and splits line spans.
8. The bake budget is small: Paris spent 1.325 CPU-s in all bake tasks for 2.39 M point tests and
   202 k tuple projections (`tools/viewer/tiles/paris.pmtiles.report.json`). One extra µs per
   tested point would roughly triple the point cost.

## Architecture

### Crates and dependency direction (shared names: Build agents use exactly these)

```
kiln_core ─┬─ kiln_settings (ingest settings + persisted Limits; profile code moves out)
           ├─ kiln_expr (std only; no core types)
           ├─ kiln_overture (core, expr)
           ├─ kiln_profile (core, expr, overture)       source model, TOML loader, Rust builder,
           │                                             logical compile → Profile
           ├─ kiln_store (core, settings)                unchanged dependency, so there is no cycle
           ├─ kiln_ingest (core, settings, store, overture)
           ├─ kiln_bake (core, expr, profile, store)     binds Profile to &Store → BoundProfile
           └─ kiln (lib + bin: everything)               Job, run, CLI
```

- **Two-step compile.** `kiln_profile` turns source (TOML or builder) into a typed, logical
  `Profile`, validated against the `kiln_overture` vocabulary: paths, types, enum values, dataset
  kinds. `kiln_bake::bind(&Profile, &Store, &Registry) -> BoundProfile` then resolves paths against
  the manifest (absent paths, stored kinds), maps class names to per-shard codes, binds line paths
  to tuple columns, and applies keep floors and the store's maximum zoom.
- **`Job`** moves from `kiln_settings` to `kiln`.
- **Public types:**
  - `kiln_expr`: `Expr`, `Type`, `Value<'a>`, `Schema`, `Row`, `Function`, `Registry`, `Program`, `ExprError`
  - `kiln_profile`: `ProfileSource`, `Profile`, `Layer`, `Table`, `Builder`
  - `kiln_bake`: `BoundProfile`, `bind`
  - `kiln`: `Job`, `run`
- **Static layer envelope.** A layer's `min_zoom`/`max_zoom` keys are constants and feed task
  planning and TileJSON. Feature-level `min_zoom`/`max_zoom` expressions may only narrow them.

### Job file (phase 0)

`store` moves to the top level and `[ingest]` becomes optional. Without `[ingest]`, kiln bakes the
existing store as it is, with no fingerprint check and no ingest. Baselines and bake-only loops use
this.

```toml
store = "../work/paris"
[ingest]          # omit to bake the existing store
source = "latest"
bbox = "..."
[bake]
out = "..."
```

### `kiln_expr` API (fixed; Build agents build to it)

`kiln_expr` is std only and generic. It knows nothing about Overture, stores or tiles.

- `Type { Bool, Int, Float, Str, StrList, StrMap }`. Every value is nullable.
- `Level(u8)`: a dependency level whose order the schema defines. Kiln uses
  0 = zoom, 1 = class key, 2 = stroke or feature row, 3 = tuple row. An expression's level is the
  maximum of its inputs; literals and tables are level 0.
- `trait Schema { fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> }`. `Slot` is an opaque
  `u32` that the schema chooses. Paths and built-in variables (`zoom`, `class`, ...) are both slots.
  A `StrMap` slot followed by one more path segment compiles to a map-key read.
- `trait Row { fn get(&self, slot: Slot) -> Value<'_>; fn map_get(&self, slot: Slot, key: &[u8]) -> Value<'_>;
  fn list_first(&self, slot: Slot) -> Value<'_>; fn list_contains(&self, slot: Slot, needle: &[u8]) -> Option<bool>; }`.
  Collections are never materialized; the compiler emits these calls.
- `Value<'a> { Null, Bool(bool), Int(i64), Float(f64), Str(&'a [u8]) }`.
- `trait Function: Send + Sync { fn name(&self) -> &str; fn signature(&self) -> Signature;
  fn call<'a>(&self, args: &[Value<'a>], scratch: &'a Scratch) -> Value<'a>; }`. This is the
  boundary contract: the function is pure and deterministic. `Scratch` is an append-only byte
  arena that is reset between rows.
- `Registry`: functions by name; `Registry::builtin()`.
- `Unit` is the compile input: tables, ordered `let`s and named outputs, each output with an
  expected `Type`. Compiling a `Unit` against a `Schema` and a `Registry` gives a `Program`:
  typed, with `let`s computed at most once per row.
- `Program::specialize(&self, known: &dyn Row, upto: Level) -> Program`: partial evaluation. Every
  node whose level is at most `upto` is folded using `known`. Bake uses it to fold per zoom, then
  per class code.
- `Program::conjuncts(output) -> Vec<(Level, Expr)>` splits a top-level `&&` for conservative
  hoisting.
- `Program::row(row, &mut frame) -> Eval<'a>`, then `Eval::eval(output) -> Value<'a>`: one `Eval` per
  row shares the `let` cache and the scratch across that row's outputs. There is no allocation per
  row after warm-up. This is the only way to evaluate a `Program`; `Expr::eval` is for a single
  output. (As built in `crates/expr`.)
- `ExprError` carries the byte span and a message. Parse, name, type and arity errors are all
  reported at compile time.

### The expression language

Grammar: a hand-written Pratt parser, no dependencies.

```
literal   1  2.5  'text'  true  false  null  ['a', 'b']  2..300000
path      height  names.primary  names.common.en
builtins  zoom  class  subtype  area_m2  length_m
ops       !  -  * /  + -  < <= > >=  == !=  in  &&  ||  ??  ?:
lookup    civic[class]
call      has(x)  first(list)  lower(x)  min  max  clamp  log2  round  clean_name(s)  script_ok(name, country)
```

**Semantics.** This is fixed before any public API exists.
- **Only `true` counts in a condition.** A `where` or a `?:` whose condition is null or false
  takes the drop or else branch.
- **Booleans are three-valued, Kleene logic.** `&&` and `||` are lazy: false && null = false,
  true || null = true. `!null` = null.
- **Comparisons with null yield null.** So `x != y` is not "not equal" when either side is null;
  use `has()` to test for presence. A `where` that yields null drops the feature.
- **`??`, `?:`, `&&` and `||` short-circuit.** A table miss yields null. `in` works on a literal
  list, a range, or a `StrList` path.
- **Numbers.** Int is i64; overflow, division by zero and non-finite floats yield null. Int widens
  to Float.
- **Collections.** `StrList` and `StrMap` can be read (`in`, `first`, map keys) but are never output
  types; that is a type error. Output types are Bool, Int, Float and Str.
- **No `id` built-in.** There is no regex, locale, randomness or time. Strings compare as bytes.
- **Strings.** Intermediate strings (`lower`, `clean_name` inside predicates) use a reusable
  per-unit scratch arena; outputs append to the existing column arena. A `let` is computed once per
  feature, or once per tuple on lines.

**Dependency classes.** Every sub-expression is tagged with the narrowest class that determines it:
`zoom` < `class key` < `stroke row` < `tuple row` (lines) / `feature row` (points, polygons).
- **Zoom.** Folded at bind time, per zoom.
- **Class key.** Precomputed per class code: lookups such as `civic[class]` become per-code
  arrays, which keeps tables out of the hot path.
- **Hoisting is conservative.**
  - Only top-level `&&` conjuncts that depend on the class key alone clear class bits.
  - Class-key-only `min_zoom`/`max_zoom` gates also clear bits per zoom, as `may_show` does today
    (`rule.rs:625`).
  - Mixed `||`, negations and conditionals stay residual.
  - A class bit is cleared only if no row of that class can pass.
- **Lines.**
  - Tuple-only parts are cached once per distinct tuple per unit.
  - Mixed stroke × tuple parts are evaluated per (stroke, range).
  - A visibility change is a span boundary: keep/drop/keep leaves a gap even when the outputs on
    both sides match.
  - `sort` on line layers may depend only on the stroke row or the class key.
- **Sort keys** are evaluated once per output feature before ordering, never inside the comparator.
  The ordering is the evaluated value (bytewise for strings, nulls last), then the existing total
  tiebreak.

**Functions.** `Function` is the boundary contract: implementations must be pure, deterministic and
cheap, and kiln cannot enforce this. Built-ins register like user functions:
- `squash_spaces` (today's `clean_name` semantics)
- `clean_name` (the Planetiler rules)
- `script_ok` (in-house Unicode block table)
- `first`, `lower`, and the numeric helpers.

### Profile model (TOML)

```toml
name = "Kiln basemap"
max_zoom = 15

[tables.civic]                             # keyed by class: place.point's class is taxonomy.primary
hospital = "health_care"
museum = "arts_and_entertainment"

[tables.civic_rank]
hospital = 90
museum = 70

[[layer]]
name = "landmarks"
from = "place.point"
min_zoom = 13                              # static envelope
max_zoom = 15
where = "has(civic[class]) && has(name) && script_ok(name, first(addresses.country))"
sort = "-rank"                             # ascending, nulls last: -rank sorts descending
label_grid = { size_px = 64, limit = 6 }   # zoom-only; per-feature limits deferred

[layer.let]                                # acyclic; not output
name = "clean_name(names.primary)"
rank = "civic_rank[class] ?? 0"

[layer.attributes]                         # output columns; nothing is implicit, not even class
kind = "civic[class]"
name = "name"
```

- Ordered class rules, `match`, `require`, `min_zoom_by`, `min_zoom_by_area`, `area_m2`, `_at` maps,
  `fn:` and `$class_order` are removed; expressions and tables replace them.
- Geometry settings (`buffer_px`, `tolerance_px`, `min_size_px`) accept zoom-only expressions.
- Feature-level `min_zoom`/`max_zoom` narrow the static envelope.
- Label grid `size_px` stays a zoom-only power of two. Allow 128 and 256 as well; they also nest
  (`validate.rs:52`).
- `buffer_px` on a point layer is a load error, and the examples are fixed first.

### Rust front end

`Builder` produces the same `ProfileSource` model as the TOML loader, and the same compiler runs after it.
Canonical TOML is printed from `ProfileSource`; `kiln explain` prints the `BoundProfile` (hoisted class
sets, dependency classes, column types). Custom functions are added to the `Registry` that is passed
to `bind`.

`kiln::run` uses a scoped Rayon pool (`ThreadPool::install`) rather than the global pool, so a
library caller can run it more than once (`cli/src/main.rs:145`).

## Ingest identity and store format

- **Two identities.** Keep the full engine `BUILD_ID` for provenance in reports and the manifest.
  Add an **ingest identity** for reuse, hashing:
  - store format version
  - toolchain and `Cargo.lock`
  - sources of the store-affecting crates (`core`, `geom`, `store`, `ingest`, `settings`, `overture`). After the split, `settings` holds only ingest types, so this list is exact.
  - canonically serialized, validated ingest settings (field and attribute order preserved)
  - the resolved release URL or canonical directory
  - the bbox
- **Local directory sources** are identified by path and assumed immutable. This is documented.
- **Removing dead `Limits` fields.** `earliest_zoom` and the thinning keys (`point_quota`,
  `point_grid_px`, `thinning_ceiling`, `point_rank`) are serialized with `deny_unknown_fields`,
  so removing them bumps the store format. Old stores are rebuilt, not read.
- **`earliest_zoom`.** Delete it; the profile's static envelopes replace the guard.

## Ingest: multiple geometries per type, new data, label points

1. **Multi-geometry routing (prerequisite).** The planner feeds a file to its first non-line
   dataset and one line dataset (`ingest/src/plan.rs:92`). Route each geometry kind of a type to
   its own dataset, so `water.polygon`, `water.line` and `water.point` coexist.
2. **New data**, curated for a visual map:
   - `land_cover.polygon`: pick one level-of-detail tier per zoom via its
     `cartography.min_zoom`/`max_zoom`.
   - `bathymetry.polygon`: its `sort_key` grows with depth.
   - `land.point`, `water.point` (physical), `water.line`: peaks with elevation, and sea, bay and
     strait names. These are labels only.
   - `infrastructure.*` (curated).
   - `building_part.polygon`.
   - `sources.dataset` on buildings.

   Not now: addresses, `routes`, `width_rules`, `access_restrictions`, `speed_limits`, connectors.
3. **Label points** (its own phase). A derived point dataset with an explicit identity that
   coexists with native points: `DatasetId` gains a role, written `water.polygon.label`.
   - **One anchor per source feature:** the largest component's best interior cell centre, with
     deterministic tie-breaks (area, then Hilbert index), holes respected.
   - **Fallback:** a thin polygon first tries interior cells up to three levels finer, then a
     bounded polylabel search (over a simplified copy of a large polygon, its result checked
     against the polygon), then the middle of the widest span.
   - **The row carries the parent's class, attributes and `area_m2`.** Today's point ingest writes
     `fact = 0` (`ingest/src/map.rs:887`).
   - **Anchors are computed on the cleaned full geometry before shaping.** Shaping never moves
     coordinates, so shared-stretch polygons, which take the deferred path, get the same anchor.

## Tooling

- `kiln explain <job.toml>`.
- `[[layer.example]]` blocks: an input feature and the expected output or drop, checked at load
  with `--check`. These come after the vertical slice.
- Per-layer drop tallies in the bake report come after the vertical slice.

## Phases

| # | Work | Depends on |
|---|---|---|
| 0 | **Oracle.** Freeze the current Paris store, archive, report and resolved release URL into `work/baseline/`, and pin the release in a baseline job file. Repair `crates/check`: workspace inheritance (`check/Cargo.toml:3`) and the missing `Archive::units()` (`same.rs:119`). Add a logical compare (per tile id: ordered layers, features, geometry, ids, properties, metadata) and a payload compare (per tile id, for runs at 1 and N threads). | none |
| 1 | **Vertical slice.** A minimal `kiln_expr` with the full semantics above, a minimal `kiln_profile` `ProfileSource` → `Profile`, and `kiln_bake::bind`, all against the existing store. Port `examples/green-menu.toml` as a compatibility profile: `squash_spaces` naming, rule priority as a `sort` table, the same grid cutoff and tie order. It must cover one civic point filter, one polygon area gate and one range-filtered line. Gate: a logical compare against the phase 0 baseline is identical, and bake CPU on the warm frozen store stays within +10%. | 0 |
| 2 | **Broaden.** Full function set, `kiln_overture` vocabulary validation, `Builder`, `explain`, canonical TOML printing, examples, drop tallies. | 1 |
| 3 | **Identity and format.** Ingest identity, removal of dead `Limits` fields, a store format bump, and point `buffer_px` validation. | 1 |
| 4 | **Library.** The `kiln` facade with a scoped thread pool, and a thin CLI. | 2 |
| 5 | **Multi-geometry ingest and new datasets.** | 3 |
| 6 | **Label points.** | 5 |
| 7 | **New default profile** for the minimal visual map. Merge parameters, small-patch dissolve and smoothing are added only when a concrete default layer needs them. | 6 |

Phases 2 and 3 can run in parallel; they touch disjoint crates.

## Verification strategy

- Every phase: `cargo build`, `clippy`, `fmt --check`, and the existing tests.
- Phase 1 gate:
  - a logical compare against the frozen Paris baseline, with an identical result expected
  - one warm, repeated bake on the frozen store to compare CPU, which is how the residual predicate
    cost and the per-tuple cost are measured
  - a payload compare at 1 thread and at N threads, for determinism
- Phases 5–6: a small label-point fixture (a hole, several components, a quiet tile), then one
  Paris and one Turkey bake, and one look in `tools/viewer`. The planet bake runs only on a cloud
  machine.
- Tests are proposed after the diff review. Candidates:
  - hoisted versus residual results with nulls and a mixed `||`
  - two strokes sharing a tuple
  - keep/drop/keep spans
  - ingest identity reuse versus invalidation
  - the parser and type checker

## Open questions

1. Line outputs that read a range column (`subclass`) split spans. Should the default profile avoid
   them?
2. Map keys (`names.common.en`) are read at bake time first. Should they move to an ingest
   extraction if dense tiles measure slow?
3. Per-feature label-grid limits: what are the slot semantics when a candidate is rejected?
   Deferred until a profile needs it.
4. Overture issue #698 may move `road_flags`, `rail_flags`, `level_rules` and some building and
   division columns, possibly in the 2026-12-16 or 2027-03-24 releases. Path names live only in
   `kiln_overture`, so a move is a one-file change.

## Phase 7b: engine refinements found while building the default (decided overnight)

Found while building and viewing the default profile (Paris, Istanbul). Each is small and keeps the
existing model.

1. **Integer columns decode as BigInt in GL JS 6.19's MLT decoder**, so `["get","rank"]` comparisons
   silently fail. Decision: per tile, an `Int` output column is encoded as INT_32 when every value
   in that tile fits, else INT_64. Styles then work with plain `get`; the rare tile with a huge value
   still decodes exactly.
2. **Profile-level shared lets.** A top-level `[let]` table of named expressions that any layer may
   use. Each layer compiles only the shared lets it references (transitively), type-checked against
   that layer's schema, so a shared let that reads a column some layer lacks is an error only where
   it is used. A layer `let` of the same name shadows nothing: it is an error (one meaning per name).
3. **A layer's schema is the union of its datasets' schemas.** A name present in at least one of the
   layer's datasets reads as null on the others; a name in none is still an error, and a name with
   conflicting types across datasets is an error. The per-feature fact (`area_m2`, `length_m`)
   follows the same rule. This lets one label layer take polygon labels and native points (marine
   names with water labels, peaks with natural labels) without per-dataset expressions.
4. **Profile:** use 2 and 3 to drop the repeated formulas and merge layers where it reads better;
   thin rail yards and short road pieces at low zooms with `length_m` gates; add ferry routes if
   segments of subtype water are ingested.

Not done, for the owner: everyday POIs need `class_from = "basic_category"` on places (cost model:
only a class key skips runs), which changes the Green Menu keys. Dual-carriageway merging and
duplicate-POI removal are engine features left for later.

## Review follow-up (approved list)

From the single branch review. Fix in one pass; numbers refer to the review.

1. **Signed zero.** Canonicalise `-0.0` to `+0.0` in `conform` (`expr/src/eval.rs`), so `min`/`max`/
   `clamp` give the same column bits on every platform.
2. **Line gates by level.** Split each zoom-specialized line `where` into conjuncts at or below
   `ROW_LEVEL` (checked per stroke in `select`) and the rest (checked per range). Compute
   `stroke_rows` per rule and zoom from whether the specialized range outputs read the fact
   (`Program::reads(slot)`), not once per layer.
3. **One let evaluation per feature.** The gate and the columns of a kept feature share one let
   cache, as the plan says ("A let is computed once per feature").
4. **Supply chain and identity.** `crates/check` leaves the workspace again (excluded, its own
   lockfile), so its dependencies are not in the engine's lockfile. `INGEST_CODE_ID` hashes only the
   lock entries in the dependency closure of `STORE_CRATES`, so a bump elsewhere does not re-ingest.
5. **Label fallback cost.** Try finer interior-cell levels before polylabel, and run polylabel on a
   simplified copy of the ring, so the cost no longer grows with vertices × probes.
6. **Fold to a fixpoint.** `rebuild` re-folds a node that becomes constant once its children fold.
7. **Layering.** The portable math moves to a std-only `kiln_math` crate (added to `STORE_CRATES`), so
   `kiln_expr` stays std-only. `kiln_settings` keeps the `where` text only; ingest compiles and
   validates `ClassFilter`, so settings and store no longer depend on expr or the vocabulary.
8. **Program sharing.** The immutable parts of a `Program` sit behind one `Arc`; specialized programs
   drop `literals`.
9. **Diagnostics.** A path the store lacks says it is not ingested (or absent from the release) and
   names the datasets. `ExprError::render(source)` in `kiln_expr` replaces `caret` and both `blame`s.
10. **API and semantics.** The facade re-exports `Value`, `Scratch`, `Signature`, `Param`, `Type`. A let
    may not take a name the schema resolves (`zoom`, `class`, a path). Duplicate layer names are an
    error. `sort` stops stripping a leading `-`: a descending numeric sort is the expression `-rank`.
11. **Cleanup.** Remove dead `kiln_core::ClassKey`, `map_held`, unused `RELEASE`/`SCHEMA` (or use
    `RELEASE` in the ingest report), the unread manifest `index`. Share the zoom slot constant
    between profile and bake. Build `ZoomNote` text only for `explain`. Name drop tallies for what
    they count. Fix the `asin` comment.

Kept as is: a null `label_grid` knob turns the grid off at that zoom (the default uses it at z15);
unused shared lets are only syntax-checked; label datasets still copy the parent's columns (one
write path; a per-label attribute subset is the option if store size matters at planet scale);
the infrastructure `where` stays written out three times.

## Phase 8: a two-column class key per dataset (option C)

Goal: any dataset may key its rows by two columns, so filters on either are decided once per
class group at bake and ingest. The tool stays general; places are only the first user
(`basic_category` broad, `taxonomy.primary` detailed). In Paris (2026-11-18.0), all 1,500
`taxonomy.primary` values map to exactly one of 266 `basic_category` values, so the key adds no
groups there; if a release breaks that, groups multiply and output stays correct.

1. **Settings.** `class_from` becomes a `key` table per dataset: `key = { subtype = "basic_category",
   class = "taxonomy.primary" }`. Each role defaults to the Overture column of that name, so most
   datasets set nothing. Datasets of one type must agree on `key` (as `class_from` did). `key` is in
   `canonical()`, so it changes ingest identity.
2. **Ingest.** Both key columns are read as dictionaries (as the class column is today) and form
   the existing (subtype, class) code table. The ingest `where` sees both.
3. **Names in expressions.** A key column is readable by its role (`subtype`, `class`) and by its
   source path (`basic_category`, `taxonomy.primary`). Both resolve to the class level slot, so
   neither costs per row. `kiln_overture` holds the vocabulary for each key column, so literals
   compared with either name are checked with "did you mean".
4. **Unchanged.** Store format (unless the manifest must record the key's source paths), Green Menu
   output (tile for tile), the default profile's output.

## Phase 9: scale-aware road generalisation

Goal: a calm road network at every zoom without fragments or doubled lines. Two parts that ship
together: selection by stroke importance (profile) and collapse of divided roads (ingest).
Starts after phase 8 lands (both touch ingest).

Shared names (fixed): role `Centre`, id suffix `.centre` (e.g. `segment.line.centre`), the Int
attribute `split_zoom`, the dataset setting `centre`.

1. **Collapse at ingest.** For a line dataset with `centre` set, match strokes of the same class
   that run anti-parallel, are both one-way, carry the same name when both are named, and stay
   within the class's `max_gap_m` over a contiguous run of at least `min_run_m`. Matching works
   on portions: a run starts and ends where the distance or direction test fails, so partial
   overlaps match only their overlapping part. Anything uncertain stays unmatched (never worse
   than today). One-way comes from Overture's access restrictions and is read for matching only,
   never stored or output.
2. **Centre lines.** Each matched run yields one centre line (midpoints of both sides resampled by
   arc length) in the derived dataset `<type>.line.centre`, carrying the class and the attributes
   of the side with the lower GERS id, `length_m`, and `split_zoom`. `split_zoom` is the first zoom
   at which the run's mean gap is at least 1.5 px at its latitude. The matched ranges of both
   originals carry the same `split_zoom` as a per-range attribute; unmatched ranges have none.
3. **Settings.** `centre = { classes = { motorway = 80, trunk = 60, primary = 40, secondary = 30 },
   min_run_m = 200 }` (gaps in metres), part of `canonical()`. On by default for `segment.line`.
4. **Profile.** `roads` reads `["segment.line", "segment.line.centre"]`: centre lines below
   `split_zoom`, originals from it (`split_zoom ?? 0`). Selection by stroke importance replaces
   the 4 px gate: `rank` from a class weight and `log2(length_m)` sets each stroke's first zoom,
   as for labels. The rest of the default stays.
5. **Determinism.** Candidates in GERS id order; ties by id; integer arithmetic on grid
   coordinates where possible; `kiln_math` for anything transcendental.
6. **Verification.** Paris and Istanbul re-ingests; pairs matched per class; a sample of matches
   and non-matches checked in the viewer at z10–14 (Istanbul E-5, D-100, coastal roads; Paris
   Périphérique, A1, A86); Green Menu output unchanged; bake CPU and archive size; 1 vs N threads.

## Deferred: duplicate places

Skipped for now; revisit if duplicates show up as a rendering issue. If built: conflation at
ingest (shared identifier or same core name within a per-kind radius), one deterministic survivor
per cluster carrying `cluster_size`, opt-in per dataset.

## Phase 8 leftovers (close before phase 9)

1. **Overridden keys at profile check.** Profile-stage literal checks use the keys of the run's
   ingest settings when the job has them, else `kiln_overture`'s defaults; bind keeps using the
   manifest. A typo is still caught before any ingest work.
2. **Reproducible vocabularies.** `tools/vocab.sh` regenerates `crates/overture/src/taxonomy.rs`
   for `kiln_overture::RELEASE` (duckdb over the release's places), so moving `RELEASE` is one
   command.

## Phase 9b: finish road generalisation (decided)

Phase 9 collapses divided roads and ranks strokes, but the default network is still gappy at
z8–10 and the Périphérique stays doubled. Three changes close it:

1. **Route refs pair named sides.** Two named sides are compatible when their names are equal or
   they share a route ref (Overture `routes`), so "Périphérique Intérieur/Extérieur" (BP) and
   "1. Çevre Yolu / 1. İstanbul Çevre Yolu" (O-1) match without dropping the name test.
2. **Links never pair.** Strokes of subclass `link` are left out of matching, instead of relying
   on the gap limit to keep interchange ramps apart.
3. **Merge, then filter.** Per-stroke selection drops short connectors between longer roads, so
   the network breaks. A line layer may set `merge = { min_length_px = N }`. In each tile, lines
   with identical output rows whose ends coincide on the tile grid are joined (deterministically,
   within the tile and its buffer). Then a joined line shorter than N px is dropped unless it ties
   the network together: both ends meet other lines or the tile edge, and its touching group
   reaches the edge or is at least N px long. Short connectors stay; spurs and lone pieces go.
   At 0 px only the join runs. This is the "merge parameters" the plan deferred until a default
   layer needed them; the default uses 8 px below z12 and join only from z12.
