use kiln_expr::Value;

#[derive(Clone, Copy, Debug)]
pub enum Check {
    Filter,
    MinZoom,
    MaxZoom,
}

impl Check {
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
