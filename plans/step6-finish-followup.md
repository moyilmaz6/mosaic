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

## What the Follow-up did

One pass by one agent, with a second message for two things it found itself. No test was added, changed or
removed; `Cargo.toml` and `Cargo.lock` are unchanged. Format, clippy (workspace and wasm) and the 40 tests pass.

1. Fixed: finished moves are trimmed at the top of `Pins::frame`.
2. Fixed: `clearing` gives the zoom at which two pictures clear each other; a pair that never clears by `MAX_ZOOM`
   is not merged, so both pins draw and the upper one takes the tap.
3. Confirmed by trace, fixed: a bubble's flight (`Fly { lon, lat, zoom }`, from `flight`) goes to the centre of its
   members, at the zoom where every pair that can clear does, capped so each member's picture stays on screen.
   Reasoned, not run in an app.
4. Confirmed by measuring, fixed: each box once a pass, candidates from the labels' `Grid` (`Grid::near`), later
   passes only against boxes that changed. With 670 items on screen the pass fell from 2.7 ms to 0.25 ms and the
   frame from 8.4 ms to 5.9 ms; at the 36 items of `o12` it is the same within noise.
5. Fixed: a BLAKE3 hash beside each Natural Earth archive, checked where fetched bytes are accepted and where a
   held copy is read (`remote::pinned`); a wrong hash names the file and both hashes.
6. Fixed: the ZIP reader reserves no more than `packed * 1032`.
7. Confirmed by trace, fixed: items landing at the end of a tree slide are carried in the clusters, so `regroup`
   slides them into their bubble. The same pop at the start of a slide, found by the agent, is fixed the same way.
8. Fixed: a hole goes to the smallest outer ring that holds its first vertex (`kiln_geom::holds_point`). No hole
   moved in the files we read: lakes 231 holes, marine 481, regions 39, Daylight's `low.shp` 15,076.
9. Fixed: `river` and `lake` deleted from both colour tables.
10. Not fixed, the main session's choice: a river chunk can feed several cuts, so it cannot be moved; borrowing
    instead changes the stroke writer's signature on Overture's path, for a copy of a few megabytes once an ingest.

Also pinned, found by the agent: Daylight's `low.shp` and `low.dbf`, the same way.

Verified by the main session:

- The checks above, rerun. The tilted pin views o09, o10 and o12 are byte-identical to the shots before the pass
  (12/5/0, 8/2/0, 12/13/0 lone pins, bubbles, overlaps).
- Server: Rome's region re-ingested with the pinned files, its store 392,614,352 bytes as before; the three jobs
  rebaked. Compared tile by tile with the archives from before the pass: every tile equal but for bytes 8 to 15 of
  its header, the tileset's id, which follows the engine's build. Two bakes of the world by one build: all 5,461
  tiles and the metadata equal, the archive files 86 bytes apart (the order tiles are written in).
- Archives now: `world.pmtiles` 222,974,215 bytes, `rome-region.pmtiles` 148,322,264, `rome.pmtiles` 24,544,150.

## Taps, run in the iOS simulator after the pass

The demo rebuilt at `4970d8f`; one subagent tapped, the main session looked at its sheet
(`work/step6/devices/tap/sheet.jpg`).

- A bubble of 5 at zoom 15, flat: the map moves to it and zooms in; it comes apart into single pins and one bubble
  of 2 at the centre. A bubble of 97 at zoom 12: the map zooms in and it splits into smaller bubbles. Both are the
  tree's flight, one split a tap, as in step 4.
- A bubble of 2 in a view tilted 60 degrees: the map moves and zooms in with the tilt kept. Which pins were its two
  could not be told from the picture.
- A single pin: the status line shows `pin v01792`.
- The closest pair in the venue set, 2.19 m apart, at zoom 21: two pins, no bubble.
- Not shown by a picture: that every member of a tapped bubble is on screen after the flight.
