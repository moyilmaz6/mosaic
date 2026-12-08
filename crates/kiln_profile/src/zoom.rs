use kiln_expr::{Level, Schema, Slot, Type};

// Zoom-only expressions: the buffer, the label grid and the line merge length.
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

// Expressions over the zoom and the class key, evaluated once per class: the tolerance and the minimum size.
pub struct ClassSchema;

impl ClassSchema {
    pub const CLASS: Slot = Slot(1);
    pub const SUBTYPE: Slot = Slot(2);
    pub const LEVEL: Level = Level(1);
}

impl Schema for ClassSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        match name {
            "class" => Some((Self::CLASS, Type::Str, Self::LEVEL)),
            "subtype" => Some((Self::SUBTYPE, Type::Str, Self::LEVEL)),
            _ => ZoomSchema.slot(name),
        }
    }
}
