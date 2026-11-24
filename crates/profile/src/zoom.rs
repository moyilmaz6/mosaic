use kiln_expr::{Level, Schema, Slot, Type};

// Zoom-only expressions: geometry settings and the label grid.
pub struct ZoomSchema;

impl ZoomSchema {
    // The slot of `zoom`; a row that evaluates these expressions holds the zoom there.
    pub const ZOOM: Slot = Slot(0);
}

impl Schema for ZoomSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        (name == "zoom").then_some((Self::ZOOM, Type::Int, Level(0)))
    }
}
