use kiln_expr::Value;

// A gate output of a layer's program, and what lets a feature through it at a zoom.
#[derive(Clone, Copy, Debug)]
pub enum Check {
    Filter,
    MinZoom,
    MaxZoom,
}

impl Check {
    // Only true passes `where`; a null feature zoom hides the row.
    #[inline]
    pub fn pass(self, v: Value<'_>, z: u8) -> bool {
        let z = i64::from(z);
        match self {
            Check::Filter => v == Value::Bool(true),
            Check::MinZoom => matches!(v, Value::Int(m) if m <= z),
            Check::MaxZoom => matches!(v, Value::Int(m) if m >= z),
        }
    }
}
