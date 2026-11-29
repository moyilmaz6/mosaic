# Step 6: follow-up

The one Follow-up pass for the step 6 work up to `2a7f84f`: relief, stars and atmosphere (`plans/step6.md`), land
cover (`plans/step6-landcover.md`), labels and hierarchy (`plans/step6-polish.md`). It follows the review of
`8b9303b..2a7f84f` on 28 November 2026. Building light, Natural Earth names and points of interest are later
chunks and are not in it.

## Agreed by MOY

On 28 November 2026:

- Asked whether all six proposed tests should be written, MOY: "choose minimal". The main session's choice: tests
  1, 2 and 3, the two readers of bytes from outside and the tile byte format. Tests 4, 5 and 6 are not written.
- Fixes 1 to 12 are all made in the same pass. That is the main session's order: they are bugs, hardening and
  tidying with no trade-off.

## Done

The pass is in at `092f2e0`, on 28 November 2026. Fixes 1 to 10 and 12 are closed and tests 1, 2 and 3 are written.

- Checks after it: format, clippy on the workspace and the wasm target, and 40 tests pass. `Cargo.lock` did not
  change.
- Test 1 failed on the old reader (a surplus body was accepted, about 200 MB at its peak); test 2's header of 0
  panicked on the old code. Both pass now.
- Fixes 3 and 6 share one change: the shaping cache is keyed by text, language, face, spacing and case, so a name
  is shaped once for each; 2,000 lookups on a held name made no allocation.
- Two stills, the world at zoom 6 and Rome at zoom 15, are byte-identical before and after.
- **Fix 11 is not made.** `tessera` would have to depend on `kiln_core`, which does not build for the web
  (`getrusage`). `MAX_CELLS` stays in `tessera`.
- **Fix 4 is not yet seen on real data.** Rome's region was run again on the server, but its store was current, so
  the ingest was skipped; both Rome archives baked with every label count unchanged. The store sheds its unnamed
  label rows (about 127 MB) at its next ingest, which the points-of-interest piece brings.

## Fixes

Line numbers are at `2a7f84f`.

1. **A hostile PNG takes gigabytes.** `crates/png/src/lib.rs:57-60`: inflating has no output limit and the buffer
   is sized from the header before any data is checked. Measured by the review: a 521 KB file with a 256 by 256
   header and a 512 MB body decodes and peaks at 543 MB. `decode` takes the largest width and height the caller
   accepts and refuses a larger header before inflating; it inflates at most the expected bytes plus one and
   refuses a surplus. Ingest (`crates/ingest/src/elevation.rs:77`) and the bake (`crates/bake/src/relief.rs:112`)
   pass 256.
2. **A short dBase header panics.** `crates/ingest/src/shapefile.rs:73,81`: a header length under 33 is refused.
3. **Upper case ignores the language.** `crates/mosaic/src/labels/mod.rs:771`: in Turkish and Azeri `i` becomes
   `İ` before upper-casing, so "Beşiktaş" reads "BEŞİKTAŞ"; in Greek the accented vowels lose their accents in
   capitals. The label's language tag decides.
4. **Label points for unnamed features.** `crates/ingest/src/map.rs:1091`: a label point is stored only when the
   row's `names.primary` is not null. Every label layer over a `*.polygon.label` dataset names its features by it,
   and the bake drops candidates without a name. Rome's store holds 1,098,697 building label rows, 126,848,192
   bytes, for 4,552 named ones. The settings comment at `crates/settings/defaults/ingest.toml:45` changes with it.
5. **Two runs share a `.part` name.** `crates/ingest/src/elevation.rs:90-93`, `crates/ingest/src/landcover.rs:63-66`:
   the part name gains the process id.
6. **Upper-casing on every pass.** `labels/mod.rs:765-772`: the shaping cache is keyed by the text and the case;
   the upper-cased text is made only on a miss.
7. **The points grid is allocated every pass.** `labels/mod.rs:723`: it is kept and cleared.
8. **Relief bytes are summed every frame.** `crates/mosaic/src/map.rs:795`: a running total, changed on decode and
   on removal.
9. **The relief report prints its bytes twice.** `crates/bake/src/task.rs:474-476`: `ReliefStats.raw` goes.
10. **A held side is tried twice.** `labels/mod.rs:961`: it is left out of the two lists that follow it.
11. **`kiln_profile` depends on `tessera` for one number.** `crates/profile/src/profile.rs:438`: `MAX_CELLS` moves
    to `kiln_core`, beside `TERRARIUM_MAX_ZOOM`; `tessera` reads it from there.
12. **Comments.** Two-line comments become one: `crates/bake/src/relief.rs:31-32`, `:82-83`,
    `crates/cli/src/job.rs:43-44`, `crates/ingest/src/shapefile.rs:11-12`. Comments on private fields go:
    `relief.rs:18,94`, `Walk::relief` in `task.rs`, `Edges::relief` in `seams.rs`, `LayerLook::hidden` in `look.rs`.

Left as it is: `crates/mosaic/src/relief.rs:10` stores heights above the tile's lowest post in 16-bit floats, so a
tile with both deep sea and land holds the land in 4 m steps. At zoom 4 one step, exaggerated 16 times, is 64 m
over a 10 km texel: a slope of 0.006, below anything the shade shows. Tiles at city zooms span under 2,048 m and
stay exact.

## Tests

Proposed by the review. Each carries one line saying why it exists. Written: 1, 2 and 3.

1. `kiln_png::decode` refuses a body that inflates past the header's size, and a 16,384-square header on a tiny
   body, with bounded memory: it reads bytes from outside.
2. `Shapefile::open` and `records` return an error and never panic on a dBase header of 0, a part start past the
   points, a point count too large for its record, and a record length past the file's end: it reads bytes from
   outside.
3. A Tessera relief layer at the i16 extremes encodes and decodes exactly, and a body shorter than its posts is
   refused: the byte layout is the contract between Kiln and Mosaic.
4. `relief::unit` on made-up terrarium tiles: neighbours across the antimeridian and at the top row share equal
   post lines: the no-seam rule.
5. `before` and `after` on empty text, a missing separator, a separator at either end and an empty separator: the
   profiles depend on their null rules.
6. The manifest refuses a relief layer's `cells` that is not a power of two, is above 256, or sits on another kind
   of layer: the format contract.

## Checked by the review, no issue

- The relief codec round-trips alternating `i16::MIN` and `i16::MAX`, a constant −11,034 m and random heights.
- The relief decoder's post count comes from the manifest's checked `cells`; the body length is checked.
- Posts depend only on the global post index, so neighbouring tiles share post lines at tile edges, the
  antimeridian and the poles. The shader samples inside the apron.
- The Shapefile reader bounds record lengths, part starts and point counts.
- Style range checks refuse NaN. `log2` is guarded; the rank stays at most 949,999.
- `Cargo.lock` gained only `kiln_png`.

## For the sign-off

The north-star files the code now differs from:

- `plans/mosaic.md:35`: the data line lacks Daylight land cover (and Natural Earth, once built).
- `plans/look.md:34,42`: the Labels row has no `case`, `tracking`, `wrap` or icon `until`.
- `plans/look.md:43`: the Relief row says "Light direction"; relief uses `[light]`, and `[atmosphere]` and `stars`
  are new.
- `plans/tessera.md:136-137`: relief multiplies the fills drawn before it; the text says it shades shapes drawn
  over it.
- `plans/tessera.md`: the version history ends at 4; the code is at 5.

## Verification

Run once, after the pass: format, clippy on the workspace and the wasm target, `cargo test --workspace`. Fix 4
changes what ingest stores, so Rome's region is ingested and baked once more on the server and its archive
compared: the label candidates per layer and zoom must not change.
