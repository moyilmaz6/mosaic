// One shape layer, as the three arrays the GPU takes as they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShapeLayer {
    // Index into the manifest's layer list.
    pub layer: u16,
    pub corners: Vec<[u16; 2]>,
    pub classes: Vec<u32>,
    pub indices: Vec<u32>,
}

// Layers ascend by manifest index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub layers: Vec<ShapeLayer>,
}
