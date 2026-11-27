# The SDK

What an app says to the map and what it hears back. Written with MOY on 27 November 2026; every part here was agreed
by MOY before it was written. A part that is not here is not designed: it goes to MOY as a question and is never
assumed. `plans/mosaic.md` is the north star this file serves.

## Rules

1. **One shape, three languages.** Swift, Kotlin and TypeScript use the same names and differ only where a language
   forces it.
2. **The app states what it wants, whole.** It says "here are all my pins" or "here is my language order", and
   Mosaic works out what changed. The app keeps no add-and-remove bookkeeping.
3. **Nothing to wait for.** A map is usable from the moment it exists and draws what it has.
4. **What goes in:** where the tiles are, the look (`plans/look.md`), the config (language order, border view, day
   or night, limits), and the pins with their images.
5. **What comes out:** a pin was tapped, the map was tapped at a place, the camera moved.
6. **The camera can be read and set,** including an animated move to a place.
7. **The Rust core never talks to the network.** Each platform's SDK fetches bytes with the platform's own
   networking and hands them over. No networking library enters the Rust code.

It is display only: no search, no routing, and nothing about what is under a point beyond the place.

## Pins

- The app supplies every pin: where it is, its image and its importance.
- Pin images come from the app at runtime. They are not part of the look.

## Crowded pins

Mosaic groups pins that crowd together into count bubbles.

- A bubble shows how many venues it stands for, so every venue is counted on screen at every zoom.
- Bubbles split and merge smoothly as the camera zooms.
- The app sends its pins once. It supplies each pin's importance and the bubble's image.
- It is one behaviour, built once in Mosaic, the same on every platform.

## Exact calls

The exact names of every call, setting and event are fixed at build step 3, agreed by MOY, and then written into
this file. Until they are here, nobody assumes them. The rules above bound them.
