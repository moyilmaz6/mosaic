use std::fmt::{self, Write};

use crate::lex::is_ident;
use crate::node::{Arith, Bounds, Cmp, Const, Expr, Id, Op, Program, Set};

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p = &self.0;
        write_node(p, p.outputs[0].root, f)
    }
}

fn write_str(bytes: &[u8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_char('\'')?;
    for c in String::from_utf8_lossy(bytes).chars() {
        match c {
            '\'' => f.write_str("\\'")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\t' => f.write_str("\\t")?,
            '\r' => f.write_str("\\r")?,
            c => f.write_char(c)?,
        }
    }
    f.write_char('\'')
}

fn write_const(p: &Program, c: Const, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match c {
        Const::Null => f.write_str("null"),
        Const::Bool(b) => write!(f, "{b}"),
        Const::Int(i) => write!(f, "{i}"),
        Const::Float(x) => write!(f, "{x:?}"),
        Const::Str(o, l) => write_str(p.bytes(o, l), f),
    }
}

fn write_node(p: &Program, id: Id, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let label = |l: u32| p.fixed.labels[l as usize].as_str();
    let binary = |a: Id, op: &str, b: Id, f: &mut fmt::Formatter<'_>| {
        f.write_char('(')?;
        write_node(p, a, f)?;
        write!(f, " {op} ")?;
        write_node(p, b, f)?;
        f.write_char(')')
    };
    match p.nodes[id as usize].op {
        Op::Const(c) => write_const(p, c, f),
        Op::Load(path) => f.write_str(label(path.label)),
        Op::MapGet(path, key) => {
            f.write_str(label(path.label))?;
            match p.nodes[key as usize].op {
                Op::Const(Const::Str(o, l))
                    if std::str::from_utf8(p.bytes(o, l)).is_ok_and(is_ident) =>
                {
                    write!(f, ".{}", String::from_utf8_lossy(p.bytes(o, l)))
                }
                _ => {
                    f.write_char('[')?;
                    write_node(p, key, f)?;
                    f.write_char(']')
                }
            }
        }
        Op::ListFirst(path) => write!(f, "first({})", label(path.label)),
        Op::ListAny(path) => write!(f, "has({})", label(path.label)),
        Op::ListHas(path, needle) => {
            f.write_char('(')?;
            write_node(p, needle, f)?;
            write!(f, " in {})", label(path.label))
        }
        Op::Let(i) => f.write_str(&p.lets[i as usize].name),
        Op::Not(x) => {
            f.write_char('!')?;
            write_node(p, x, f)
        }
        Op::Neg(x) => {
            f.write_char('-')?;
            write_node(p, x, f)
        }
        Op::Widen(x) => write_node(p, x, f),
        Op::Has(x) => {
            f.write_str("has(")?;
            write_node(p, x, f)?;
            f.write_char(')')
        }
        Op::Arith(op, a, b) => {
            let op = match op {
                Arith::Add => "+",
                Arith::Sub => "-",
                Arith::Mul => "*",
                Arith::Div => "/",
            };
            binary(a, op, b, f)
        }
        Op::Cmp(op, a, b) => {
            let op = match op {
                Cmp::Eq => "==",
                Cmp::Ne => "!=",
                Cmp::Lt => "<",
                Cmp::Le => "<=",
                Cmp::Gt => ">",
                Cmp::Ge => ">=",
            };
            binary(a, op, b, f)
        }
        Op::And(a, b) => binary(a, "&&", b, f),
        Op::Or(a, b) => binary(a, "||", b, f),
        Op::Coalesce(a, b) => binary(a, "??", b, f),
        Op::Cond(c, a, b) => {
            f.write_char('(')?;
            write_node(p, c, f)?;
            f.write_str(" ? ")?;
            write_node(p, a, f)?;
            f.write_str(" : ")?;
            write_node(p, b, f)?;
            f.write_char(')')
        }
        Op::InSet(x, s) => {
            f.write_char('(')?;
            write_node(p, x, f)?;
            f.write_str(" in [")?;
            match &p.fixed.sets[s as usize] {
                Set::Int(xs) => write_list(xs.iter(), |x, f| write!(f, "{x}"), f)?,
                Set::Float(xs) => write_list(xs.iter(), |x, f| write!(f, "{x:?}"), f)?,
                Set::Str(xs) => write_list(xs.iter(), |&(o, l), f| write_str(p.bytes(o, l), f), f)?,
            }
            f.write_str("])")
        }
        Op::InRange(x, r) => {
            f.write_char('(')?;
            write_node(p, x, f)?;
            match p.fixed.ranges[r as usize] {
                Bounds::Int(lo, hi, inclusive) => {
                    write!(f, " in {lo}..{}{hi})", if inclusive { "=" } else { "" })
                }
                Bounds::Float(lo, hi, inclusive) => {
                    write!(f, " in {lo:?}..{}{hi:?})", if inclusive { "=" } else { "" })
                }
            }
        }
        Op::Lookup(t, k) => {
            write!(f, "{}[", p.fixed.tables[t as usize].name)?;
            write_node(p, k, f)?;
            f.write_char(']')
        }
        Op::Call(func, start, len) => {
            write!(f, "{}(", p.fixed.functions[func as usize].name())?;
            let args = &p.edges[start as usize..(start + len) as usize];
            write_list(args.iter(), |&a, f| write_node(p, a, f), f)?;
            f.write_char(')')
        }
    }
}

fn write_list<T>(
    items: impl Iterator<Item = T>,
    mut one: impl FnMut(T, &mut fmt::Formatter<'_>) -> fmt::Result,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    for (i, item) in items.enumerate() {
        if i > 0 {
            f.write_str(", ")?;
        }
        one(item, f)?;
    }
    Ok(())
}
