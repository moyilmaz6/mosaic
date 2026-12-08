# AGENTS

## Owner's Note

The main purpose of this repository is to built our in-house map tile baking engine to own our code and avoid supply chain issues we've recently had after one of Planetiler's outside Maven dependency became unavailable and we had to halt everything for a day. Second purpose is to make the iteration loop faster for local on-device processing so that design loops are shorter and more efficient when we work on our custom vector map. We don't want to rewrite Planetiler for the sake of it but rather build our custom, specialized, and opiniated in-hour engine written in Rust with GPU acceleration for our own use. We take our data from Overture and server PMTiles for our applications. We just want to take Planetiler outside of this cycle for reasones mentioned above. Intentionally we want to keep things smaller and only build what we need and not something general purpose. We want to use the latest Rust tooling, conventions, and follow the best and the most elegant Rust idioms and engineering principles for a maintainable and modular codebaes. Initial GPU suppport is wgpu for cross-compatibility. We will study the whole pipeline starting from Overture releases and format until the final PMTiles and optimize and change anything we can for our benefit!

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
