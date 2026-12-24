use std::sync::Arc;

use kiln_core::{GRID_SHIFT, KeepZoom, Pos, along_steps};
use kiln_geom::{
    CutPiece, CutScratch, Part, TriScratch, clip_close, cut, feature_valid, snap, triangulate,
    union, winding_at,
};
use kiln_store::RangeRow;
use tessera::{
    END_CUT, Kind, LayerInfo, LineLayer, Manifest, Side, Tile, check_corner, check_seam, check_tile,
};

use super::raised::raise;
use super::*;
use crate::chain::{PieceRef, TilePart, join_part, tile_part};
use crate::line::{ChainRef, Drawing, Drawn, locate};
use crate::seams::{self, Block, Seams};
use crate::volume::Heights;

type Stroke = (Vec<Pos>, Vec<KeepZoom>, Vec<(u32, u8)>);

fn lines(strokes: &[Stroke], t: KeepZoom, node: Node) -> Tile {
    let r = node.rect();
    let frame = Frame {
        x: r.min_x,
        y: r.min_y,
    };
    let (ox, oy) = (-(frame.x >> GRID_SHIFT), -(frame.y >> GRID_SHIFT));
    let cells = CellBox::of(grow(r, (1i64 << 19) >> node.z));
    let grid = TileGrid::new(node, frame, EXTENT);
    let (mut out, mut counts) = (Drawing::default(), Counts::default());
    let inside = |p: &CutPiece| p.end - p.start - u32::from(p.left) - u32::from(p.right);
    for (xy, keep, classes) in strokes {
        let index: Vec<u32> = (0..xy.len() as u32).collect();
        let along: Vec<u32> = std::iter::once(0)
            .chain(xy.windows(2).scan(0, |a, w| {
                *a += along_steps(w[0], w[1]);
                Some(*a)
            }))
            .collect();
        let part = Part {
            xy,
            index: &index,
            keep,
            along: &along,
            closed: false,
        };
        let mut s = CutScratch::default();
        let (mut cxy, mut ckeep, mut calong) = (Vec::new(), Vec::new(), Vec::new());
        cut(part, BASE_LEVEL, &mut s, &mut cxy, &mut ckeep, &mut calong);
        let mut read: Vec<CutPiece> = s
            .pieces
            .iter()
            .filter(|p| {
                (cells.x0..=cells.x1).contains(&i64::from(p.cell[0]))
                    && (cells.y0..=cells.y1).contains(&p.cell[1])
            })
            .copied()
            .collect();
        read.sort_by_key(|p| (p.offset, inside(p)));
        let piece = |i: usize| {
            let p = &read[i];
            let v = p.start as usize..p.end as usize;
            PieceRef {
                xy: &cxy[v.clone()],
                keep: &ckeep[v.clone()],
                along: &calong[v],
                left: usize::from(p.left),
                right: usize::from(p.right),
                offset: p.offset,
                ox,
                oy,
            }
        };
        let ranges: Vec<RangeRow> = classes
            .iter()
            .map(|&(start, class)| RangeRow {
                start,
                tuple: u32::from(class),
            })
            .collect();
        let (mut links, mut chains) = (Vec::new(), Chains::default());
        let (mut ix, mut al) = (Vec::new(), Vec::new());
        join_part(
            read.len(),
            piece,
            false,
            t,
            &mut links,
            &mut chains,
            |i, _, a| {
                ix.push(i);
                al.push(a);
            },
        );
        let mut first = 0;
        for c in &chains.chains {
            let last = first
                + links[first..]
                    .iter()
                    .position(|&x| !x)
                    .unwrap_or(read.len() - 1 - first);
            let run = first..=last;
            first = last + 1;
            let span = c.xy.start as usize..c.xy.end as usize;
            let (xy, ix, along) = (&chains.xy[span.clone()], &ix[span.clone()], &al[span]);
            if xy.len() < 2 {
                continue;
            }
            let at = |v: u32| {
                let i = run.clone().rev().find(|&i| read[i].offset <= v)?;
                let h = Some(&read[i]).filter(|h| v < h.offset + inside(h))?;
                let p = piece(i);
                Some(p.at(p.left + (v - h.offset) as usize))
            };
            let end = read[last].offset + inside(&read[last]);
            let mut bounds = Vec::new();
            let j0 = locate(&ranges, ix, xy, end, at, |b| bounds.push(b));
            let drawn = |j: usize| {
                Some(Drawn {
                    level: 0,
                    class: classes[j].1,
                })
            };
            let chain = ChainRef {
                xy,
                along,
                goes_on: [piece(*run.start()).left != 0, piece(last).right != 0],
            };
            let starts = bounds.iter().map(|&b| (b, drawn(b.range as usize)));
            out.chain(&grid, chain, drawn(j0), starts, &mut counts);
        }
    }
    let points = out.write(node);
    Tile {
        layers: if points.is_empty() {
            Vec::new()
        } else {
            vec![tessera::Layer::Lines(LineLayer { layer: 0, points })]
        },
    }
}

fn shape(rings: &[(Vec<Pos>, Vec<KeepZoom>)], t: KeepZoom, node: Node) -> Tile {
    let r = node.rect();
    let frame = Frame {
        x: r.min_x,
        y: r.min_y,
    };
    let square = frame.rect(r);
    let edge = TileSquare::new(square);
    let (ox, oy) = (-(frame.x >> GRID_SHIFT), -(frame.y >> GRID_SHIFT));
    let (mut kept, mut part) = (Chains::default(), PartScratch::default());
    let mut w = 0;
    for (xy, keep) in rings {
        let piece = PieceRef {
            xy,
            keep,
            along: &[],
            left: 0,
            right: 0,
            offset: 0,
            ox,
            oy,
        };
        tile_part(
            TilePart {
                n: 1,
                piece: |_| piece,
                ring: true,
            },
            &edge,
            t,
            &mut part,
            &mut kept,
            |_, _| {},
        );
        w += winding_at(GridXY::default(), piece.segments(true));
    }
    if kept.chains.is_empty() && w <= 0 {
        return Tile::default();
    }
    let mut out = Rings::default();
    let signed = clip_close(&kept, square, w, &mut ClipScratch::default(), &mut out);
    snap(&mut out, 0, &TileGrid::new(node, frame, EXTENT));
    if out.features[0].is_empty() {
        return Tile::default();
    }
    if signed || !feature_valid(&out, 0, &mut ValidScratch::default()) {
        let groups = RingGroups {
            rings: out.clone(),
            groups: std::iter::once(0..1).collect(),
        };
        let mut status = Vec::new();
        let us = &mut UnionScratch::default();
        union(&groups, true, Some(TILE_GRID), us, &mut out, &mut status);
        assert_ne!(status[0], Status::Failed, "{node:?}: {rings:?}");
    }
    let mut layer = ShapeLayer::default();
    let (mut corners, mut triangles) = (HashMap::new(), Vec::new());
    for p in out.features.first().cloned().unwrap_or_default() {
        let rings = out.polygons[p as usize].clone();
        triangles.clear();
        assert!(
            triangulate(
                &out.xy,
                &out.rings[rings.start as usize..rings.end as usize],
                &mut TriScratch::default(),
                &mut triangles,
            ),
            "{node:?}: {rings:?}"
        );
        for &k in &triangles {
            let q = out.xy[k as usize];
            let c = [q.x as u16, q.y as u16];
            let id = *corners.entry(c).or_insert_with(|| {
                layer.corners.push(c);
                layer.classes.push(0);
                layer.corners.len() as u32 - 1
            });
            layer.indices.push(id);
        }
    }
    Tile {
        layers: vec![tessera::Layer::Shapes(layer)],
    }
}

#[test]
fn neighbouring_tiles_agree_exactly_with_no_excuse() {
    const Z: u8 = 12;
    let size = 1u32 << (32 - GRID_SHIFT - u32::from(Z));
    let (tx, ty) = (1000, 1000);
    let mut seed: u64 = 0x1234_5678_9abc_def1;
    let mut rng = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let manifest = Manifest::new(
        1,
        vec![LayerInfo {
            name: "earth".to_owned(),
            kind: Kind::Shapes,
            min_zoom: 0,
            max_zoom: 15,
            classes: vec!["land".to_owned()],
            disputed: Default::default(),
            spacing_px: None,
            cells: None,
        }],
    );
    let t = KeepZoom(50);
    for _ in 0..1500 {
        let coord = |v: u64, base: u32| {
            base + match v % 4 {
                0 => size * ((v >> 8) % 4) as u32,
                1 => (size / 2) * ((v >> 8) % 7) as u32,
                _ => ((v >> 8) % u64::from(4 * size)) as u32,
            } - size / 4
        };
        let mut rings = Vec::new();
        for _ in 0..1 + rng() % 3 {
            let mut xy: Vec<Pos> = Vec::new();
            for _ in 0..3 + rng() % 8 {
                let p = match xy.len() {
                    k if k >= 2 && rng() % 5 == 0 => xy[(rng() % (k as u64 - 1)) as usize],
                    _ => [coord(rng(), tx * size), coord(rng(), ty * size)],
                };
                if xy.last() != Some(&p) {
                    xy.push(p);
                }
            }
            while xy.len() > 1 && xy.last() == xy.first() {
                xy.pop();
            }
            if xy.len() < 3 {
                continue;
            }
            let keep = xy
                .iter()
                .map(|_| KeepZoom(if rng() % 3 == 0 { 100 } else { 0 }))
                .collect();
            rings.push((xy, keep));
        }
        let tiles: Vec<Vec<Tile>> = (0..3)
            .map(|i| {
                (0..3)
                    .map(|j| {
                        let node = Node {
                            z: Z,
                            x: tx + i,
                            y: ty + j,
                        };
                        shape(&rings, t, node)
                    })
                    .collect()
            })
            .collect();
        for i in 0..3 {
            for j in 0..3 {
                let pairs = [(i + 1, j, Side::East), (i, j + 1, Side::South)];
                for (k, l, side) in pairs.into_iter().filter(|p| p.0 < 3 && p.1 < 3) {
                    let seam = check_seam(&manifest, &tiles[i][j], side, &tiles[k][l]);
                    assert!(seam.is_ok(), "{i},{j} {side:?}: {seam:?} for {rings:?}");
                }
            }
        }
    }

    const LZ: u8 = 13;
    let size = 1i64 << (32 - GRID_SHIFT - u32::from(LZ));
    let (tx, ty) = (4000i64, 4095i64);
    let raw = |x: i64, y: i64| [(tx * size + x) as u32, (ty * size + y) as u32];
    let at = |u: i64, v: i64| raw(4 * u, 4 * v);
    let kept = |n: usize| vec![KeepZoom(0); n];
    let manifest = Manifest::new(
        1,
        vec![LayerInfo {
            name: "transport".to_owned(),
            kind: Kind::Lines,
            min_zoom: 0,
            max_zoom: 15,
            classes: vec!["road".to_owned(), "rail".to_owned()],
            disputed: Default::default(),
            spacing_px: None,
            cells: None,
        }],
    );
    let (edge, hairpin) = (2 * size, 4 * 12000);
    let cases: [(&str, Vec<Stroke>); 4] = [
        (
            "a segment along an edge",
            vec![(
                vec![
                    at(4000, 1000),
                    at(8192, 3000),
                    at(8192, 20000),
                    at(12000, 23000),
                ],
                kept(4),
                vec![(0, 0)],
            )],
        ),
        (
            "a line through a corner",
            vec![
                (
                    vec![at(1000, 1000), at(15000, 15000)],
                    kept(2),
                    vec![(0, 0)],
                ),
                (vec![at(16000, 384), at(384, 16000)], kept(2), vec![(0, 0)]),
            ],
        ),
        (
            "a hairpin that collapses on snap across a piece boundary",
            [false, true]
                .map(|back| {
                    let mut xy = vec![
                        at(20000, 4000),
                        raw(edge - 1, hairpin - 1),
                        raw(edge + 1, hairpin + 1),
                        raw(edge - 1, hairpin + 1),
                        at(-80000, 13000),
                    ];
                    if back {
                        xy.reverse();
                    }
                    (xy, kept(5), vec![(0, 0)])
                })
                .into(),
        ),
        (
            "a class change at an edge",
            vec![
                (
                    vec![at(3000, 20000), at(8192, 20500), at(19000, 21000)],
                    kept(3),
                    vec![(0, 0), (1, 1)],
                ),
                (
                    vec![at(3000, 23000), at(8192, 23500), at(19000, 24000)],
                    vec![KeepZoom(0), KeepZoom(100), KeepZoom(0)],
                    vec![(0, 0), (1, 1)],
                ),
            ],
        ),
    ];
    for (name, strokes) in &cases {
        let tiles: Vec<Vec<Tile>> = (0..3)
            .map(|i| {
                (0..3)
                    .map(|j| {
                        let node = Node {
                            z: LZ,
                            x: (tx + i) as u32,
                            y: (ty + j) as u32,
                        };
                        lines(strokes, t, node)
                    })
                    .collect()
            })
            .collect();
        let cuts = tiles.iter().flatten().flat_map(|t| &t.layers).any(|l| {
            matches!(l, tessera::Layer::Lines(l) if l.points.iter().any(|p| p.end & END_CUT != 0))
        });
        assert!(cuts, "{name}: no line crosses a tile edge");
        for i in 0..3 {
            for j in 0..3 {
                let tile = check_tile(&manifest, &tiles[i][j]);
                assert!(tile.is_ok(), "{name}: {i},{j}: {tile:?}");
                let pairs = [(i + 1, j, Side::East), (i, j + 1, Side::South)];
                for (k, l, side) in pairs.into_iter().filter(|p| p.0 < 3 && p.1 < 3) {
                    let seam = check_seam(&manifest, &tiles[i][j], side, &tiles[k][l]);
                    assert!(seam.is_ok(), "{name}: {i},{j} {side:?}: {seam:?}");
                }
                if i < 2 && j < 2 {
                    let four = [
                        &tiles[i][j],
                        &tiles[i + 1][j],
                        &tiles[i][j + 1],
                        &tiles[i + 1][j + 1],
                    ];
                    let corner = check_corner(&manifest, four);
                    assert!(
                        corner.is_ok(),
                        "{name}: corner {},{}: {corner:?}",
                        i + 1,
                        j + 1
                    );
                }
            }
        }
    }
}

#[test]
fn yielding_footprints_meet_their_neighbours_whichever_tile_finds_the_border() {
    // A yielding building cut by a grounded volume on a tile border must pass the seam check whichever tile's scan finds that border.
    const Z: u8 = 15;
    let manifest = Manifest::new(
        1,
        vec![LayerInfo {
            name: "buildings".to_owned(),
            kind: Kind::Volumes,
            min_zoom: 0,
            max_zoom: 15,
            classes: vec!["building".to_owned()],
            disputed: Default::default(),
            spacing_px: None,
            cells: None,
        }],
    );
    let e = EXTENT as i32;
    let building = Heights {
        class: 0,
        base: 0,
        top: 100,
    };
    let part = Heights {
        top: 150,
        ..building
    };
    let (b, c) = ((e / 4, 3 * e / 4), (3 * e / 8, 5 * e / 8));
    let cases = [
        ("both in the first tile", (e / 2, e), (3 * e / 4, e)),
        ("both in the second tile", (e, 3 * e / 2), (e, 5 * e / 4)),
        (
            "the building crosses, the part in the first",
            (e / 2, 3 * e / 2),
            (3 * e / 4, e),
        ),
        (
            "the building crosses, the part in the second",
            (e / 2, 3 * e / 2),
            (e, 5 * e / 4),
        ),
    ];
    let first = Node {
        z: Z,
        x: 1000,
        y: 1000,
    };
    for (name, across_b, across_c) in cases {
        let feats = [
            (across_b, b, building, Role::Yields),
            (across_c, c, part, Role::Grounded),
        ];
        for (side, sides, second) in [
            (Side::East, [2, 1], Node { x: 1001, ..first }),
            (Side::South, [8, 4], Node { y: 1001, ..first }),
        ] {
            for seen in [[true, false], [false, true], [true, true]] {
                let edges = [0, 1].map(|t: usize| {
                    let from = t as i32 * e;
                    let mut s = UnitScratch::default();
                    for &((u0, u1), (v0, v1), h, role) in &feats {
                        let holder = match (u0 == e, u1 == e) {
                            (_, true) => Some(0),
                            (true, _) => Some(1),
                            _ => None,
                        };
                        if let Some(holder) = holder.filter(|_| seen[t]) {
                            s.borders.push(Border {
                                side: sides[t],
                                lo: v0 as u16,
                                hi: v1 as u16,
                                inward: holder == t,
                                key: seam_key(h),
                                role,
                            });
                        }
                        let (u0, u1) = (u0.max(from) - from, u1.min(from + e) - from);
                        if u0 >= u1 {
                            continue;
                        }
                        let f = s.out.features.len() as u32;
                        let at = |u: i32, v: i32| match side {
                            Side::East => GridXY { x: u, y: v },
                            _ => GridXY { x: v, y: u },
                        };
                        let x0 = s.out.xy.len() as u32;
                        let mut ring = [at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)];
                        if side != Side::East {
                            ring.reverse();
                        }
                        s.out.xy.extend(ring);
                        s.out.rings.push(x0..x0 + 4);
                        s.out.polygons.push(f..f + 1);
                        s.out.features.push(f..f + 1);
                        s.rows.push(VolumeRow {
                            f,
                            h,
                            yields: role == Role::Yields,
                        });
                        if holder == Some(t) {
                            s.walls.push((f, sides[t], v0 as u16, v1 as u16));
                        }
                    }
                    border_records(0, &s.borders, &mut s.on_edge);
                    let volumes = raise(0, true, 0, &mut s, &mut Counts::default());
                    let tile = Tile {
                        layers: vec![tessera::Layer::Volumes(volumes.expect(name))],
                    };
                    Arc::new(seams::edges(&manifest, &tile, &s.on_edge))
                });
                let [a, b] = edges;
                let check = Seams::new(&manifest, None, None).add(
                    vec![(Block::of(first, Z), a), (Block::of(second, Z), b)],
                    &mut Counts::default(),
                );
                assert!(check.is_ok(), "{name}, {side:?}, seen {seen:?}: {check:?}");
            }
        }
    }
}
