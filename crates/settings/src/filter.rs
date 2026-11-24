use kiln_core::DatasetId;
use kiln_expr::{Frame, Level, Program, Registry, Row, Schema, Slot, Type, Unit, Value, caret};
use kiln_overture::{LogicalSchema, rejected_literals};

// A dataset's `where`: a boolean over the class level, `class` and `subtype`, and nothing else.
#[derive(Clone, Debug)]
pub struct ClassFilter {
    program: Program,
    class: Option<Slot>,
    subtype: Option<Slot>,
}

// The two class-level names of a dataset's Overture schema.
struct ClassSchema(LogicalSchema);

impl ClassSchema {
    const NAMES: [&'static str; 2] = ["class", "subtype"];
}

impl Schema for ClassSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        Self::NAMES
            .contains(&name)
            .then(|| self.0.slot(name))
            .flatten()
    }
}

struct ClassRow<'a> {
    filter: &'a ClassFilter,
    class: Option<&'a [u8]>,
    subtype: Option<&'a [u8]>,
}

impl Row for ClassRow<'_> {
    fn get(&self, slot: Slot) -> Value<'_> {
        let text = if Some(slot) == self.filter.class {
            self.class
        } else if Some(slot) == self.filter.subtype {
            self.subtype
        } else {
            None
        };
        text.map_or(Value::Null, Value::Str)
    }

    fn map_get(&self, _: Slot, _: &[u8]) -> Value<'_> {
        Value::Null
    }

    fn list_first(&self, _: Slot) -> Value<'_> {
        Value::Null
    }

    fn list_contains(&self, _: Slot, _: &[u8]) -> Option<bool> {
        None
    }
}

impl ClassFilter {
    // Types `source` against the dataset's class and subtype and checks its literals against the Overture vocabulary.
    pub fn compile(dataset: DatasetId, source: &str) -> Result<ClassFilter, String> {
        let schema = LogicalSchema::new(dataset)
            .map(ClassSchema)
            .ok_or_else(|| format!("{dataset} is not an Overture dataset"))?;
        let mut unit = Unit::new();
        unit.output("where", Type::Bool, source);
        let program = Program::compile(&unit, &schema, &Registry::builtin())
            .map_err(|e| blame(source, &e.message, &e.span))?;
        if let Some((site, message)) = rejected_literals(dataset, &schema, &program).first() {
            return Err(blame(source, message, &site.span));
        }
        let slot = |name| schema.slot(name).map(|(slot, ..)| slot);
        Ok(ClassFilter {
            class: slot("class"),
            subtype: slot("subtype"),
            program,
        })
    }

    // Only `true` keeps a class; false and null drop it.
    pub fn keep(&self, class: Option<&[u8]>, subtype: Option<&[u8]>) -> bool {
        let row = ClassRow {
            filter: self,
            class,
            subtype,
        };
        let mut frame = Frame::new();
        let mut eval = self.program.row(&row, &mut frame);
        matches!(eval.eval(0), Value::Bool(true))
    }
}

fn blame(source: &str, message: &str, span: &std::ops::Range<usize>) -> String {
    let mut out = format!("{message} (bytes {}..{})", span.start, span.end);
    if let Some(lines) = caret(source, span) {
        out.push('\n');
        out.push_str(&lines);
    }
    out
}
