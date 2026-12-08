# AGENTS

## Mosaic

Mosaic is our renderer; Kiln is the baker. Before any Mosaic work, read `plans/mosaic.md`: it is the north star and
names the other plan files. Nothing outside those files and this one is a decision.

## Commits

Commits follow Conventional Commits; the release version follows from them (`plans/release.md`).

## Principles

Fixed. Every change keeps them; none is traded against another.

1. Own the code: no outside dependencies we can avoid; no supply-chain risk.
2. Fast design loops: local, on-device iteration on our map stays quick.
3. Small and specialized: build what we need, opinionated, nothing general purpose.
4. Modern Rust: latest tooling and idioms, maintainable and modular.

## Trade-offs

Every decision is weighed on these four, named exactly this way.

- Efficiency: resources used: CPU time, memory, disk, network bytes, tile size.
- Performance: wall-clock speed: how fast ingest, bake and the design loop finish.
- Accuracy: correct, faithful, deterministic output: geometry, names, data true to Overture.
- Elegance: simple, idiomatic code with few concepts, easy to read and change.

We build every improvement that costs none of the four. A change that gains one at another's cost
goes to the owner as a decision, stated as a table over all four trade-offs. A change that would
break a principle is not built.

One pipeline, one build: no debug, development, staging or production variants. Behaviour that
might be wanted on or off (checks, caches, trims) is a config switch.

Byte-identical output is never a goal. We don't keep backwards compatibility: output may change
whenever accuracy holds.

## Future direction

Exactly one idea is shelved on purpose: replacing the Web Mercator quadtree with a cube-sphere grid
(six cube faces, S2-style quadratic projection, the whole Earth including the poles). It is built
once Kiln and Mosaic work end to end, and A/B tested against the working Mercator pipeline.

Only the owner shelves ideas. Agents never add to this section, never propose work as "later",
and never leave "future" or "TODO" notes. What is needed now is built now; anything else goes to
the owner as a question.
