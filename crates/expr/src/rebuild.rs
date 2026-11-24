use crate::eval::{Eval, Frame};
use crate::node::{Const, Expr, Id, LetDef, Node, Op, Out, Program, Ty};
use crate::{Level, Row, Type, Value};

impl Program {
    // Partial evaluation: every node whose level is at most `upto` is folded using `known`.
    pub fn specialize(&self, known: &dyn Row, upto: Level) -> Program {
        let mut frame = Frame::new();
        let mut eval = self.row(known, &mut frame);
        let mut b = Rebuild::new(self, Some((&mut eval, upto)));
        let outputs = self
            .outputs
            .iter()
            .map(|o| Out {
                name: o.name.clone(),
                ty: o.ty,
                root: b.node(o.root),
            })
            .collect();
        b.finish(outputs)
    }

    // The top-level `&&` operands of an output, each with its level, for conservative hoisting.
    pub fn conjuncts(&self, output: usize) -> Vec<(Level, Expr)> {
        let mut parts = Vec::new();
        self.split(self.outputs[output].root, &mut parts);
        parts
            .into_iter()
            .map(|id| {
                let mut b = Rebuild::new(self, None);
                let root = b.node(id);
                let expr = Expr(b.finish(vec![Out {
                    name: String::new(),
                    ty: Type::Bool,
                    root,
                }]));
                (self.nodes[id as usize].level, expr)
            })
            .collect()
    }

    // The output as one expression.
    pub fn output_expr(&self, output: usize) -> Expr {
        let out = &self.outputs[output];
        let mut b = Rebuild::new(self, None);
        let root = b.node(out.root);
        Expr(b.finish(vec![Out {
            name: String::new(),
            ty: out.ty,
            root,
        }]))
    }

    fn split(&self, id: Id, out: &mut Vec<Id>) {
        match self.nodes[id as usize].op {
            Op::And(a, b) => {
                self.split(a, out);
                self.split(b, out);
            }
            _ => out.push(id),
        }
    }
}

struct Rebuild<'a, 'e> {
    old: &'a Program,
    new: Program,
    memo: Vec<Option<Id>>,
    lets: Vec<Option<Id>>,
    fold: Option<(&'e mut Eval<'a>, Level)>,
}

impl<'a, 'e> Rebuild<'a, 'e> {
    fn new(old: &'a Program, fold: Option<(&'e mut Eval<'a>, Level)>) -> Self {
        let new = Program {
            nodes: Vec::new(),
            edges: Vec::new(),
            pool: old.pool.clone(),
            sets: old.sets.clone(),
            ranges: old.ranges.clone(),
            tables: old.tables.clone(),
            functions: old.functions.clone(),
            labels: old.labels.clone(),
            lets: Vec::new(),
            outputs: Vec::new(),
            literals: old.literals.clone(),
            shared: old.shared.clone(),
        };
        Self {
            old,
            new,
            memo: vec![None; old.nodes.len()],
            lets: vec![None; old.lets.len()],
            fold,
        }
    }

    fn finish(mut self, outputs: Vec<Out>) -> Program {
        self.new.outputs = outputs;
        self.new
    }

    fn push(&mut self, op: Op, ty: Ty, level: Level) -> Id {
        let id = self.new.nodes.len() as Id;
        self.new.nodes.push(Node { op, ty, level });
        id
    }

    fn lv(&self, id: Id) -> Level {
        self.new.nodes[id as usize].level
    }

    fn known(&self, id: Id) -> Option<Value<'_>> {
        match self.new.nodes[id as usize].op {
            Op::Const(c) => Some(self.new.value(c)),
            _ => None,
        }
    }

    fn is_null(&self, id: Id) -> bool {
        self.known(id) == Some(Value::Null)
    }

    fn konst(&mut self, v: Value<'_>, ty: Ty) -> Id {
        let c = match v {
            Value::Null => Const::Null,
            Value::Bool(b) => Const::Bool(b),
            Value::Int(i) => Const::Int(i),
            Value::Float(f) => Const::Float(f),
            Value::Str(s) => self.new.intern(s),
        };
        self.push(Op::Const(c), ty, Level(0))
    }

    fn null(&mut self, ty: Ty) -> Id {
        self.push(Op::Const(Const::Null), ty, Level(0))
    }

    fn node(&mut self, id: Id) -> Id {
        if let Some(n) = self.memo[id as usize] {
            return n;
        }
        let node = self.old.nodes[id as usize];
        let new = match &mut self.fold {
            Some((eval, upto)) if node.level <= *upto => {
                let v = eval.node(id);
                self.konst(v, node.ty)
            }
            _ => self.rebuild(node),
        };
        self.memo[id as usize] = Some(new);
        new
    }

    // Copies a node over its rebuilt children and simplifies what folding made constant.
    fn rebuild(&mut self, node: Node) -> Id {
        let ty = node.ty;
        match node.op {
            Op::Const(c) => self.push(Op::Const(c), ty, Level(0)),
            Op::Load(_) | Op::ListFirst(_) | Op::ListAny(_) => self.push(node.op, ty, node.level),
            Op::MapGet(p, k) => {
                let k = self.node(k);
                if self.is_null(k) {
                    return self.null(ty);
                }
                let level = p.level.max(self.lv(k));
                self.push(Op::MapGet(p, k), ty, level)
            }
            Op::ListHas(p, x) => {
                let x = self.node(x);
                if self.is_null(x) {
                    return self.null(ty);
                }
                let level = p.level.max(self.lv(x));
                self.push(Op::ListHas(p, x), ty, level)
            }
            Op::Let(i) => self.let_ref(i),
            Op::Not(x) => {
                let x = self.node(x);
                match self.known(x) {
                    Some(Value::Bool(b)) => self.konst(Value::Bool(!b), ty),
                    Some(_) => self.null(ty),
                    None => self.push(Op::Not(x), ty, self.lv(x)),
                }
            }
            Op::Has(x) => {
                let x = self.node(x);
                match self.known(x) {
                    Some(v) => self.konst(Value::Bool(v != Value::Null), ty),
                    None => self.push(Op::Has(x), ty, self.lv(x)),
                }
            }
            Op::Neg(x) | Op::Widen(x) => {
                let x = self.node(x);
                if self.is_null(x) {
                    return self.null(ty);
                }
                let op = match node.op {
                    Op::Neg(_) => Op::Neg(x),
                    _ => Op::Widen(x),
                };
                self.push(op, ty, self.lv(x))
            }
            Op::InSet(x, s) | Op::InRange(x, s) => {
                let x = self.node(x);
                if self.is_null(x) {
                    return self.null(ty);
                }
                let op = match node.op {
                    Op::InSet(..) => Op::InSet(x, s),
                    _ => Op::InRange(x, s),
                };
                self.push(op, ty, self.lv(x))
            }
            Op::Lookup(t, k) => {
                let k = self.node(k);
                if self.is_null(k) {
                    return self.null(ty);
                }
                self.push(Op::Lookup(t, k), ty, self.lv(k))
            }
            Op::Arith(_, a, b) | Op::Cmp(_, a, b) => {
                let (a, b) = (self.node(a), self.node(b));
                if self.is_null(a) || self.is_null(b) {
                    return self.null(ty);
                }
                let op = match node.op {
                    Op::Arith(o, ..) => Op::Arith(o, a, b),
                    Op::Cmp(o, ..) => Op::Cmp(o, a, b),
                    _ => unreachable!(),
                };
                self.push(op, ty, self.lv(a).max(self.lv(b)))
            }
            Op::And(a, b) | Op::Or(a, b) => {
                let and = matches!(node.op, Op::And(..));
                let (a, b) = (self.node(a), self.node(b));
                let (ka, kb) = (self.known(a), self.known(b));
                // Kleene: false absorbs `&&` and true absorbs `||`; the other constant is neutral.
                let absorb = Value::Bool(!and);
                let neutral = Value::Bool(and);
                if ka == Some(absorb) || kb == Some(absorb) {
                    return self.konst(absorb, ty);
                }
                if ka == Some(neutral) {
                    return b;
                }
                if kb == Some(neutral) {
                    return a;
                }
                let op = if and { Op::And(a, b) } else { Op::Or(a, b) };
                self.push(op, ty, self.lv(a).max(self.lv(b)))
            }
            Op::Coalesce(a, b) => {
                let (a, b) = (self.node(a), self.node(b));
                match self.known(a) {
                    Some(Value::Null) => b,
                    Some(_) => a,
                    None if self.is_null(b) => a,
                    None => self.push(Op::Coalesce(a, b), ty, self.lv(a).max(self.lv(b))),
                }
            }
            Op::Cond(c, a, b) => {
                let c = self.node(c);
                match self.known(c) {
                    Some(Value::Bool(true)) => self.node(a),
                    Some(_) => self.node(b),
                    None => {
                        let (a, b) = (self.node(a), self.node(b));
                        let level = self.lv(c).max(self.lv(a)).max(self.lv(b));
                        self.push(Op::Cond(c, a, b), ty, level)
                    }
                }
            }
            Op::Call(f, start, len) => {
                let old = self.old;
                let args: Vec<Id> = old.edges[start as usize..(start + len) as usize]
                    .iter()
                    .map(|&a| self.node(a))
                    .collect();
                let level = args.iter().map(|&a| self.lv(a)).max().unwrap_or_default();
                let start = self.new.edges.len() as u32;
                self.new.edges.extend_from_slice(&args);
                self.push(Op::Call(f, start, len), ty, level)
            }
        }
    }

    fn let_ref(&mut self, i: u32) -> Id {
        if let Some(id) = self.lets[i as usize] {
            return id;
        }
        let def = &self.old.lets[i as usize];
        let (name, root) = (def.name.clone(), def.root);
        let body = self.node(root);
        let id = if self.known(body).is_some() {
            body
        } else {
            let index = self.new.lets.len() as u32;
            self.new.lets.push(LetDef { name, root: body });
            let node = self.new.nodes[body as usize];
            self.push(Op::Let(index), node.ty, node.level)
        };
        self.lets[i as usize] = Some(id);
        id
    }
}
