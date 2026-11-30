# Step 6, the polish round: the review's list

One Review of `2a7f84f..HEAD` at `cc53bdd`, on 29 November 2026. This file is the Follow-up's plan: it fixes the
issues below in one pass and writes no tests. Read `AGENTS.md` first; `plans/step6-finish.md`
holds what each piece was built to.

The main session takes every issue. "Verified" and "suspected" are the reviewer's words; a suspected issue is
confirmed before it is fixed, and reported back if it does not hold.

## Issues, most severe first

1. **Pins keep asking for frames after they fade out mid-regroup** (verified). `crates/mosaic/src/pins.rs`:
   `frame` returns early when `level <= 0.0`, before `gather` trims `moves`, so `busy()` stays true and the SDK
   redraws at full rate while pins are hidden. Fix: trim `moves` at the top of `frame` (or clear them in the early
   return).
2. **Pins at one place make a bubble that never opens** (verified by reasoning). The screen pass merges at every
   zoom, the top of the tree included. Two venues in one building: `axis` gives infinity, `fly` is `MAX_ZOOM`, they
   still overlap there, and neither can be tapped. Before the screen pass the top level drew both. Fix: no screen
   merge for a pair that cannot come apart by `MAX_ZOOM` (or when the shown level is the top), so both pins draw and
   the upper one takes the tap.
3. **A tap on a merged bubble can fly to a view with members off screen** (suspected). `apart` takes the scale the
   closest pair needs and the flight centres on the keeper. Fix: fly to the members' centre, with the zoom capped
   so the members' extent still fits the view.
4. **The screen pass is quadratic in the pins on screen, every frame** (suspected; one view measured). Each pass
   tests every item against every kept one and recomputes `picture()` inside the search. Fix: each kept box once a
   pass, candidates from a screen grid as the labels' `Grid` does, later passes only against keepers that grew.
   Measure a tilted view with a few thousand pins on screen before and after.
5. **Natural Earth's archives are fetched without a content pin** (verified). The fonts are pinned by hash; these
   five archives are not, and the ingest fingerprint hashes only the base URL. Fix: a BLAKE3 hash beside each name
   in `FILES` (`crates/ingest/src/natural_earth.rs`), checked when fetched and when read.
6. **The ZIP reader reserves by an untrusted count** (verified). `crates/ingest/src/zip.rs`:
   `Vec::with_capacity(unpacked)` takes up to `MEMBER_LIMIT` on the directory's word. Fix: reserve no more than
   Deflate could produce from the packed bytes (`packed * 1032`), the length check stays.
7. **Pins pop when the tree's zoom slide ends** (suspected). Sliding items are left out of the screen pass; when
   the slide ends they merge with no move, so a bubble appears at once. Fix: carry the items' clusters across the
   slide so `regroup` makes the move.
8. **The shapefile reader gives each hole to the polygon before it** (suspected). The format does not order rings.
   Fix: a hole goes to the outer ring that contains its first vertex.
9. **Two style colours are unused** (verified): `river` and `lake`, day and night, in `examples/look/style.toml`.
   Fix: delete them.
10. **Every river chunk is cloned for the stroke writer** (verified). `natural_earth.rs`: `chunks[i].clone()`, and
    `LineChunk` derives `Clone` only for it. Fix: move the chunks out and drop the derive.

## Tests the review proposes

MOY, shown the three: "Do the follow up only no tests!" None is written.

1. The ZIP reader on hostile archives (a cut end record, a directory past the end, a local name that disagrees,
   output longer than declared, a wrong CRC, ZIP64 markers): each an error, never a panic. Why: it parses bytes
   from the network.
2. `twins` on a ring that walks a shared segment there and back: both ends pinned. Why: the world's `verify`
   depends on it.
3. The screen merge keeps every venue counted: over random layouts the clusters' counts sum to the input's and no
   two kept pictures overlap by more than 2 px. Why: "every venue is counted" is the owner's contract.

## Found sound by the review

ZIP, shapefile and DBF bounds; `groups.rs` (indexing, termination, determinism); `clusters()` terminates; the merge
hysteresis does not flicker; `twins` on the traced cases; `darken` and `shaded` (no division by zero, nothing over
1); the join wedges and the WebGL2 limits; `relief_bytes`.

## Not reviewed

The Swift picture tools; the style's colours against Apple's; label side choice; `upper_case` and the shape cache
key; `attrs::gather_natural_earth` and `tuple::select_rows`; the polygon shaper that consumes `twins`' marks;
`rejoin` and `strokes` for Natural Earth lines; WebGL2 at run time (the device round covered it).

## Verification

Format, clippy on the workspace and the wasm target, and the tests. A world and a Rome bake on the server by the
main session if issues 5, 8 or 10 change the ingest (its tiles must not change, or the change is explained);
`mosaic shot` of the tilted pin views of `work/step6/views.sh` (o09, o10, o12) with the counts of lone pins,
bubbles and overlaps against `plans/step6-finish.md` "T6".
