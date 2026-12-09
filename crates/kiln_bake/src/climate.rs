use std::sync::LazyLock;

use kiln_core::{KOPPEN, Node, WorldXY, unproject};

const WIDTH: usize = 3600;
const HEIGHT: usize = 1800;

// Köppen–Geiger 1991–2020 (Beck et al. 2023) at 0.1°, made by tools/climate/make.py: row 0 at 90° N, column 0 at 180° W.
static GRID: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let png = include_bytes!("../data/climate.png");
    let (width, height, rgba) =
        kiln_png::decode(png, WIDTH as u32).expect("the climate grid is a PNG");
    assert_eq!(
        (width, height),
        (WIDTH as u32, HEIGHT as u32),
        "the climate grid's size"
    );
    let cells: Vec<u8> = rgba.iter().step_by(4).copied().collect();
    let classes = 1..=KOPPEN.len() as u8;
    assert!(
        cells.iter().all(|c| classes.contains(c)),
        "a climate cell holds no Köppen class"
    );
    cells
});

// The Köppen symbol at the tiebreak's position: a point's own, a line's or a polygon's first vertex.
pub(crate) fn climate(tiebreak: u64) -> &'static str {
    let node = Node::from_hilbert(31, tiebreak);
    let (lon, lat) = unproject(WorldXY {
        x: u64::from(node.x) << 1,
        y: node.y << 1,
    });
    let column = (((lon + 180.0) * 10.0) as usize).min(WIDTH - 1);
    let row = (((90.0 - lat) * 10.0) as usize).min(HEIGHT - 1);
    KOPPEN[usize::from(GRID[row * WIDTH + column]) - 1]
}
