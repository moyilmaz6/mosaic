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

#[cfg(test)]
mod tests {
    use kiln_core::{project_pos, tiebreak};

    use super::climate;

    #[test]
    fn climate_grid_reads_true_in_both_hemispheres_and_both_longitude_signs() {
        // Pins the grid's orientation: a flipped row or column order would plant the wrong trees everywhere.
        let at = |lon: f64, lat: f64| climate(tiebreak(project_pos(lon, lat)));
        assert_eq!(at(12.4924, 41.8902), "Csa", "Rome");
        assert_eq!(at(103.8198, 1.3521), "Af", "Singapore");
        assert_eq!(at(151.2093, -33.8688), "Cfa", "Sydney");
        assert_eq!(at(-122.4194, 37.7749), "Csb", "San Francisco");
    }
}
