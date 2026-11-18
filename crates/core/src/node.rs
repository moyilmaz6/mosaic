use crate::world::{WorldRect, WorldXY};

pub const BASE_LEVEL: u8 = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Node {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl Node {
    pub fn root() -> Node {
        Node { z: 0, x: 0, y: 0 }
    }

    // The node of level z that holds p: half-open, except that the east edge belongs to the last column.
    #[inline]
    pub fn at(z: u8, p: WorldXY) -> Node {
        let shift = 32 - u32::from(z);
        Node {
            z,
            x: (p.x >> shift).min((1 << z) - 1) as u32,
            y: (u64::from(p.y) >> shift) as u32,
        }
    }

    // Index along the Hilbert curve at zoom z (= PMTiles order).
    pub fn hilbert(self) -> u64 {
        let n = 1u64 << self.z;
        let (mut x, mut y) = (u64::from(self.x), u64::from(self.y));
        let mut d = 0;
        let mut s = n >> 1;
        while s > 0 {
            let rx = u64::from(x & s != 0);
            let ry = u64::from(y & s != 0);
            d += s * s * ((3 * rx) ^ ry);
            if ry == 0 {
                if rx == 1 {
                    x = n - 1 - x;
                    y = n - 1 - y;
                }
                (x, y) = (y, x);
            }
            s >>= 1;
        }
        d
    }

    pub fn from_hilbert(z: u8, h: u64) -> Node {
        let (mut x, mut y, mut t) = (0u64, 0u64, h);
        let mut s = 1u64;
        while s < 1 << z {
            let rx = (t >> 1) & 1;
            let ry = (t ^ rx) & 1;
            if ry == 0 {
                if rx == 1 {
                    x = s - 1 - x;
                    y = s - 1 - y;
                }
                (x, y) = (y, x);
            }
            x += s * rx;
            y += s * ry;
            t >>= 2;
            s <<= 1;
        }
        Node {
            z,
            x: x as u32,
            y: y as u32,
        }
    }

    // PMTiles v3 TileID.
    pub fn tile_id(self) -> u64 {
        (((1u64 << (2 * self.z)) - 1) / 3) + self.hilbert()
    }

    pub fn from_tile_id(id: u64) -> Node {
        let mut z = 0;
        let mut rest = id;
        while rest >= 1 << (2 * z) {
            rest -= 1 << (2 * z);
            z += 1;
        }
        Node::from_hilbert(z, rest)
    }

    pub fn parent(self) -> Option<Node> {
        (self.z > 0).then(|| Node {
            z: self.z - 1,
            x: self.x >> 1,
            y: self.y >> 1,
        })
    }

    // In Hilbert order.
    pub fn children(self) -> [Node; 4] {
        let h = self.hilbert() * 4;
        std::array::from_fn(|i| Node::from_hilbert(self.z + 1, h + i as u64))
    }

    pub fn ancestor(self, z: u8) -> Node {
        let up = self.z.saturating_sub(z);
        Node {
            z: self.z - up,
            x: self.x >> up,
            y: self.y >> up,
        }
    }

    // Half-open: max is the next tile's min.
    pub fn rect(self) -> WorldRect {
        let size = 1i64 << (32 - u32::from(self.z));
        let (min_x, min_y) = (i64::from(self.x) * size, i64::from(self.y) * size);
        WorldRect {
            min_x,
            min_y,
            max_x: min_x + size,
            max_y: min_y + size,
        }
    }
}

// A work item: every tile under `node` from `start_zoom` to `end_zoom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ItemId {
    pub node: Node,
    pub start_zoom: u8,
    pub end_zoom: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_values() {
        let ids = [
            (0, 0, 0, 0),
            (1, 0, 0, 1),
            (1, 0, 1, 2),
            (1, 1, 1, 3),
            (1, 1, 0, 4),
            (2, 0, 0, 5),
        ];
        for (z, x, y, id) in ids {
            let node = Node { z, x, y };
            assert_eq!(node.tile_id(), id);
            assert_eq!(Node::from_tile_id(id), node);
        }
    }

    #[test]
    fn corners_round_trip_z0_to_15() {
        for z in 0..=15u8 {
            let n = (1u32 << z) - 1;
            let start = ((1u64 << (2 * z)) - 1) / 3;
            for (x, y) in [(0, 0), (n, 0), (0, n), (n, n), (n / 2, n / 3)] {
                let node = Node { z, x, y };
                assert_eq!(Node::from_tile_id(node.tile_id()), node);
                assert_eq!(Node::from_hilbert(z, node.hilbert()), node);
            }
            assert_eq!(Node { z, x: 0, y: 0 }.tile_id(), start);
            let last = Node { z, x: n, y: 0 };
            assert_eq!(last.tile_id(), start + (1u64 << (2 * z)) - 1);
        }
    }

    #[test]
    fn children_follow_hilbert_order() {
        let node = Node { z: 5, x: 11, y: 7 };
        let kids = node.children();
        assert!(
            kids.windows(2)
                .all(|w| w[0].tile_id() + 1 == w[1].tile_id())
        );
        assert!(
            kids.iter()
                .all(|k| k.parent() == Some(node) && k.ancestor(5) == node)
        );
    }

    // The 180° rule: longitude +180 sits at x = 2^32 and must land in the last column at every level.
    #[test]
    fn east_edge_falls_in_the_last_column() {
        let east = crate::project(180.0, 0.0);
        assert_eq!(east.x, 1 << 32);
        for z in [0u8, 13, 30] {
            let node = Node::at(z, east);
            assert_eq!(node.x, (1u32 << z) - 1, "level {z}");
        }
    }
}
