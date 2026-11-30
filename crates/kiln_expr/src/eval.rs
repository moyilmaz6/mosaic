use std::cell::{Cell, OnceCell, RefCell};
use std::mem;

use crate::node::{Arith, Cmp, Id, Op, Program, Ty};
use crate::{Row, Value};

const SLOTS: usize = 16;

// An append-only byte arena for strings built during one row. Each string keeps its own buffer;
// buffers return to a pool on `reset`, so a warmed-up arena does not allocate.
pub struct Scratch {
    slots: Box<[OnceCell<Vec<u8>>]>,
    used: Cell<usize>,
    pool: RefCell<Vec<Vec<u8>>>,
    more: OnceCell<Box<Scratch>>,
}

impl Default for Scratch {
    fn default() -> Self {
        Self::with_slots(SLOTS)
    }
}

impl Scratch {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_slots(n: usize) -> Self {
        Self {
            slots: (0..n).map(|_| OnceCell::new()).collect(),
            used: Cell::new(0),
            pool: RefCell::new(Vec::new()),
            more: OnceCell::new(),
        }
    }

    // Builds a string in a fresh buffer and keeps it until the next `reset`.
    pub fn write(&self, build: impl FnOnce(&mut Vec<u8>)) -> &[u8] {
        let i = self.used.get();
        let Some(slot) = self.slots.get(i) else {
            let more = self
                .more
                .get_or_init(|| Box::new(Scratch::with_slots(self.slots.len())));
            return more.write(build);
        };
        self.used.set(i + 1);
        let mut buf = self.pool.borrow_mut().pop().unwrap_or_default();
        build(&mut buf);
        let _ = slot.set(buf);
        slot.get().map_or(&[], Vec::as_slice)
    }

    pub fn push(&self, bytes: &[u8]) -> &[u8] {
        self.write(|b| b.extend_from_slice(bytes))
    }

    pub fn reset(&mut self) {
        let used = mem::take(self.used.get_mut());
        let pool = self.pool.get_mut();
        for slot in &mut self.slots[..used] {
            if let Some(mut buf) = slot.take() {
                buf.clear();
                pool.push(buf);
            }
        }
        if let Some(mut more) = self.more.take() {
            more.reset();
            pool.append(more.pool.get_mut());
            let n = self.slots.len() + more.slots.len();
            self.slots = (0..n).map(|_| OnceCell::new()).collect();
        }
    }
}

// Per-thread evaluation state: the scratch arena and the reusable let cache and argument stack.
#[derive(Default)]
pub struct Frame {
    scratch: Scratch,
    cache: Vec<Option<Value<'static>>>,
    args: Vec<Value<'static>>,
}

impl Frame {
    pub fn new() -> Self {
        Self::default()
    }
}

// Moves the allocation of an emptied vector to another lifetime; the in-place collect reuses it.
fn recycle<T, U>(mut v: Vec<T>) -> Vec<U> {
    v.clear();
    v.into_iter().filter_map(|_| None).collect()
}

// One row being evaluated: every output read through it shares the row's let cache.
pub struct Eval<'a> {
    program: &'a Program,
    row: &'a dyn Row,
    scratch: &'a Scratch,
    cache: Vec<Option<Value<'a>>>,
    args: Vec<Value<'a>>,
    home_cache: &'a mut Vec<Option<Value<'static>>>,
    home_args: &'a mut Vec<Value<'static>>,
}

impl Program {
    // Starts a row: resets the frame's scratch and let cache.
    pub fn row<'a>(&'a self, row: &'a dyn Row, frame: &'a mut Frame) -> Eval<'a> {
        let Frame {
            scratch,
            cache,
            args,
        } = frame;
        scratch.reset();
        let mut fresh = recycle(mem::take(cache));
        fresh.resize(self.lets.len(), None);
        Eval {
            program: self,
            row,
            scratch,
            cache: fresh,
            args: recycle(mem::take(args)),
            home_cache: cache,
            home_args: args,
        }
    }
}

// The let values of rows evaluated earlier, kept past their `Eval`: `Program::resume` starts a
// later `Eval` of the same program and row with them, so a let is not computed twice.
#[derive(Default)]
pub struct Saved {
    // Per saved row, its first entry.
    rows: Vec<u32>,
    entries: Vec<(u32, Held)>,
    bytes: Vec<u8>,
}

#[derive(Clone, Copy)]
enum Held {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(u32, u32),
}

impl Saved {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.entries.clear();
        self.bytes.clear();
    }
}

impl Program {
    // As `row`, with the lets that `Eval::save` kept as `id` already computed.
    pub fn resume<'a>(
        &'a self,
        row: &'a dyn Row,
        frame: &'a mut Frame,
        saved: &'a Saved,
        id: u32,
    ) -> Eval<'a> {
        let mut e = self.row(row, frame);
        let start = saved.rows[id as usize] as usize;
        let end = saved
            .rows
            .get(id as usize + 1)
            .map_or(saved.entries.len(), |&r| r as usize);
        for &(i, held) in &saved.entries[start..end] {
            e.cache[i as usize] = Some(match held {
                Held::Null => Value::Null,
                Held::Bool(b) => Value::Bool(b),
                Held::Int(i) => Value::Int(i),
                Held::Float(f) => Value::Float(f),
                Held::Str(o, l) => Value::Str(&saved.bytes[o as usize..(o + l) as usize]),
            });
        }
        e
    }
}

impl Drop for Eval<'_> {
    fn drop(&mut self) {
        *self.home_cache = recycle(mem::take(&mut self.cache));
        *self.home_args = recycle(mem::take(&mut self.args));
    }
}

// `v` as a `ty`, else null; a float zero is +0.0, as `min` and `max` may return either zero.
#[inline]
pub(crate) fn conform(v: Value<'_>, ty: Ty) -> Value<'_> {
    match (ty, v) {
        (Ty::Bool, Value::Bool(_)) | (Ty::Int, Value::Int(_)) | (Ty::Str, Value::Str(_)) => v,
        (Ty::Float, Value::Float(f)) if f.is_finite() => Value::Float(f + 0.0),
        (Ty::Float, Value::Int(i)) => Value::Float(i as f64),
        _ => Value::Null,
    }
}

#[inline]
fn arith(op: Arith, a: Value<'_>, b: Value<'_>) -> Value<'static> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => {
            let r = match op {
                Arith::Add => x.checked_add(y),
                Arith::Sub => x.checked_sub(y),
                Arith::Mul => x.checked_mul(y),
                Arith::Div => x.checked_div(y),
            };
            r.map_or(Value::Null, Value::Int)
        }
        (Value::Float(x), Value::Float(y)) => {
            let r = match op {
                Arith::Add => x + y,
                Arith::Sub => x - y,
                Arith::Mul => x * y,
                Arith::Div => x / y,
            };
            if r.is_finite() {
                Value::Float(r)
            } else {
                Value::Null
            }
        }
        _ => Value::Null,
    }
}

#[inline]
fn compare(op: Cmp, a: Value<'_>, b: Value<'_>) -> Value<'static> {
    let ord = match (a, b) {
        (Value::Int(x), Value::Int(y)) => x.cmp(&y),
        (Value::Float(x), Value::Float(y)) => match x.partial_cmp(&y) {
            Some(o) => o,
            None => return Value::Null,
        },
        (Value::Str(x), Value::Str(y)) => x.cmp(y),
        (Value::Bool(x), Value::Bool(y)) => x.cmp(&y),
        _ => return Value::Null,
    };
    Value::Bool(match op {
        Cmp::Eq => ord.is_eq(),
        Cmp::Ne => ord.is_ne(),
        Cmp::Lt => ord.is_lt(),
        Cmp::Le => ord.is_le(),
        Cmp::Gt => ord.is_gt(),
        Cmp::Ge => ord.is_ge(),
    })
}

impl<'a> Eval<'a> {
    pub fn eval(&mut self, output: usize) -> Value<'a> {
        self.node(self.program.outputs[output].root)
    }

    // Keeps the lets computed so far in `saved`; returns the id `Program::resume` takes.
    pub fn save(&self, saved: &mut Saved) -> u32 {
        let id = saved.rows.len() as u32;
        saved.rows.push(saved.entries.len() as u32);
        for (i, v) in self.cache.iter().enumerate() {
            let Some(v) = *v else {
                continue;
            };
            let held = match v {
                Value::Null => Held::Null,
                Value::Bool(b) => Held::Bool(b),
                Value::Int(i) => Held::Int(i),
                Value::Float(f) => Held::Float(f),
                Value::Str(s) => {
                    let o = saved.bytes.len() as u32;
                    saved.bytes.extend_from_slice(s);
                    Held::Str(o, s.len() as u32)
                }
            };
            saved.entries.push((i as u32, held));
        }
        id
    }

    pub(crate) fn node(&mut self, id: Id) -> Value<'a> {
        let p = self.program;
        let row = self.row;
        let node = p.nodes[id as usize];
        match node.op {
            Op::Const(c) => p.value(c),
            Op::Load(path) => conform(row.get(path.slot), node.ty),
            Op::MapGet(path, key) => match self.node(key) {
                Value::Str(k) => conform(row.map_get(path.slot, k), Ty::Str),
                _ => Value::Null,
            },
            Op::ListFirst(path) => conform(row.list_first(path.slot), Ty::Str),
            Op::ListHas(path, needle) => match self.node(needle) {
                Value::Str(n) => row
                    .list_contains(path.slot, n)
                    .map_or(Value::Null, Value::Bool),
                _ => Value::Null,
            },
            Op::ListAny(path) => Value::Bool(row.list_first(path.slot) != Value::Null),
            Op::Let(i) => {
                if let Some(v) = self.cache[i as usize] {
                    return v;
                }
                let v = self.node(p.lets[i as usize].root);
                self.cache[i as usize] = Some(v);
                v
            }
            Op::Not(x) => match self.node(x) {
                Value::Bool(b) => Value::Bool(!b),
                _ => Value::Null,
            },
            Op::Neg(x) => match self.node(x) {
                Value::Int(i) => i.checked_neg().map_or(Value::Null, Value::Int),
                Value::Float(f) => Value::Float(-f),
                _ => Value::Null,
            },
            Op::Widen(x) => conform(self.node(x), Ty::Float),
            Op::Has(x) => Value::Bool(self.node(x) != Value::Null),
            Op::Arith(op, a, b) => match self.node(a) {
                Value::Null => Value::Null,
                a => arith(op, a, self.node(b)),
            },
            Op::Cmp(op, a, b) => match self.node(a) {
                Value::Null => Value::Null,
                a => compare(op, a, self.node(b)),
            },
            Op::And(a, b) => match self.node(a) {
                Value::Bool(false) => Value::Bool(false),
                l => match self.node(b) {
                    Value::Bool(false) => Value::Bool(false),
                    Value::Bool(true) if l == Value::Bool(true) => Value::Bool(true),
                    _ => Value::Null,
                },
            },
            Op::Or(a, b) => match self.node(a) {
                Value::Bool(true) => Value::Bool(true),
                l => match self.node(b) {
                    Value::Bool(true) => Value::Bool(true),
                    Value::Bool(false) if l == Value::Bool(false) => Value::Bool(false),
                    _ => Value::Null,
                },
            },
            Op::Coalesce(a, b) => match self.node(a) {
                Value::Null => self.node(b),
                v => v,
            },
            Op::Cond(c, a, b) => match self.node(c) {
                Value::Bool(true) => self.node(a),
                _ => self.node(b),
            },
            Op::InSet(x, s) => p.fixed.sets[s as usize].contains(&p.fixed, self.node(x)),
            Op::InRange(x, r) => p.fixed.ranges[r as usize].contains(self.node(x)),
            Op::Lookup(t, k) => match self.node(k) {
                Value::Str(k) => p.fixed.tables[t as usize].get(&p.fixed, k),
                _ => Value::Null,
            },
            Op::Call(f, start, len) => {
                let base = self.args.len();
                for &arg in &p.edges[start as usize..(start + len) as usize] {
                    let v = self.node(arg);
                    self.args.push(v);
                }
                let r = p.fixed.functions[f as usize].call(&self.args[base..], self.scratch);
                self.args.truncate(base);
                conform(r, node.ty)
            }
        }
    }
}
