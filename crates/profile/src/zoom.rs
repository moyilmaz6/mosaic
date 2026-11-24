use kiln_expr::{Level, Schema, Slot, Type};

const ZOOM: Slot = Slot(0);

// Zoom-only expressions: geometry settings and the label grid.
pub struct ZoomSchema;

impl Schema for ZoomSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        (name == "zoom").then_some((ZOOM, Type::Int, Level(0)))
    }
}
