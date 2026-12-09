use std::collections::BTreeMap;
use std::mem;
use std::sync::Arc;

use crate::func::{Function, Param, Registry, Signature};
use crate::lex::is_ident;
use crate::node::{
    Arith, Bounds, Cmp, Const, Fixed, Id, KeyFrom, LetDef, Literal, Node, Op, Out, Path, Program,
    Set, Table, Ty,
};
use crate::parse::{Ast, AstKind, BinOp, Span, UnOp, parse};
use crate::translit::Transliteration;
use crate::{ExprError, Level, Schema, Type, Value};

#[derive(Clone, Debug, PartialEq)]
enum Lit {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Vec<u8>),
}

impl From<Value<'_>> for Lit {
    fn from(v: Value<'_>) -> Self {
        match v {
            Value::Null => Lit::Null,
            Value::Bool(b) => Lit::Bool(b),
            Value::Int(i) => Lit::Int(i),
            Value::Float(f) => Lit::Float(f),
            Value::Str(s) => Lit::Str(s.to_vec()),
        }
    }
}

// Tables keyed by string, acyclic `let`s computed at most once per row, and typed named outputs.
#[derive(Clone, Debug, Default)]
pub struct Unit {
    tables: Vec<(String, Vec<(String, Lit)>)>,
    lets: Vec<LetSource>,
    outputs: Vec<(String, Option<Type>, String)>,
    transliteration: Option<Arc<Transliteration>>,
}

#[derive(Clone, Debug)]
struct LetSource {
    name: String,
    source: String,
    shared: bool,
}

impl Unit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn table<'v, K: Into<String>>(
        &mut self,
        name: impl Into<String>,
        entries: impl IntoIterator<Item = (K, Value<'v>)>,
    ) -> &mut Self {
        let entries = entries
            .into_iter()
            .map(|(k, v)| (k.into(), Lit::from(v)))
            .collect();
        self.tables.push((name.into(), entries));
        self
    }

    pub fn define(&mut self, name: impl Into<String>, source: impl Into<String>) -> &mut Self {
        self.lets.push(LetSource {
            name: name.into(),
            source: source.into(),
            shared: false,
        });
        self
    }

    // Compiled only when the unit reads it; it sees the tables, the schema and other shared lets.
    pub fn share(&mut self, name: impl Into<String>, source: impl Into<String>) -> &mut Self {
        self.lets.push(LetSource {
            name: name.into(),
            source: source.into(),
            shared: true,
        });
        self
    }

    pub fn output(
        &mut self,
        name: impl Into<String>,
        ty: Type,
        source: impl Into<String>,
    ) -> &mut Self {
        self.outputs.push((name.into(), Some(ty), source.into()));
        self
    }

    // An output whose type is inferred from its expression.
    pub fn output_any(&mut self, name: impl Into<String>, source: impl Into<String>) -> &mut Self {
        self.outputs.push((name.into(), None, source.into()));
        self
    }

    // Without the tables the unit cannot call `transliterate(text, country)`.
    pub fn transliteration(&mut self, t: Arc<Transliteration>) -> &mut Self {
        self.transliteration = Some(t);
        self
    }
}

impl Program {
    pub fn compile(
        unit: &Unit,
        schema: &dyn Schema,
        registry: &Registry,
    ) -> Result<Program, ExprError> {
        let mut c = Compiler {
            unit,
            schema,
            registry,
            fixed: Fixed::default(),
            program: Program::default(),
            item: String::new(),
            lets: vec![LetState::Todo; unit.lets.len()],
            let_index: BTreeMap::new(),
            table_index: BTreeMap::new(),
            function_index: BTreeMap::new(),
            label_index: BTreeMap::new(),
            in_shared: false,
        };
        c.tables()?;
        for (i, LetSource { name, .. }) in unit.lets.iter().enumerate() {
            c.item = format!("let {name}");
            if !is_ident(name) {
                return c.fail(&(0..0), "a let name must be an identifier");
            }
            if c.table_index.contains_key(name.as_str()) {
                return c.fail(&(0..0), format!("`{name}` is also a table"));
            }
            if schema.slot(name).is_some() {
                return c.fail(
                    &(0..0),
                    format!("`{name}` already names a field or built-in here; a let needs a name of its own"),
                );
            }
            if c.let_index.insert(name.as_str(), i).is_some() {
                return c.fail(&(0..0), format!("`{name}` is defined twice"));
            }
        }
        for (i, l) in unit.lets.iter().enumerate().filter(|(_, l)| !l.shared) {
            c.item = format!("let {}", l.name);
            c.ensure_let(i, &(0..0))?;
        }
        for (name, ty, src) in &unit.outputs {
            c.item = format!("output {name}");
            let whole = 0..src.len();
            if matches!(ty, Some(Type::StrList | Type::StrMap)) {
                return c.fail(&whole, "lists and maps cannot be output types");
            }
            if c.program.outputs.iter().any(|o| &o.name == name) {
                return c.fail(&whole, format!("output `{name}` is defined twice"));
            }
            let ast = c.parse(src)?;
            let root = c.lower(&ast)?;
            let (root, ty) = match ty {
                Some(ty) => (c.coerce(root, (*ty).into(), &ast.span, "this output")?, *ty),
                None => match c.ty(root).output() {
                    Some(ty) => (root, ty),
                    None => return c.fail(&whole, "this output is only null, so it has no type"),
                },
            };
            c.program.outputs.push(Out {
                name: name.clone(),
                ty,
                root,
            });
        }
        c.fixed.shared = unit
            .lets
            .iter()
            .zip(&c.lets)
            .filter(|(l, state)| l.shared && !matches!(state, LetState::Todo))
            .map(|(l, _)| l.name.clone())
            .collect();
        Ok(Program {
            fixed: Arc::new(c.fixed),
            ..c.program
        })
    }
}

#[derive(Clone, Copy)]
enum LetState {
    Todo,
    Busy,
    Node(Id),
    List(Path),
    Map(Path),
}

#[derive(Clone, Copy)]
enum Ref {
    Node(Id),
    List(Path),
    Map(Path),
}

struct Compiler<'u> {
    unit: &'u Unit,
    schema: &'u dyn Schema,
    registry: &'u Registry,
    fixed: Fixed,
    program: Program,
    item: String,
    lets: Vec<LetState>,
    let_index: BTreeMap<&'u str, usize>,
    table_index: BTreeMap<&'u str, u32>,
    function_index: BTreeMap<String, u32>,
    label_index: BTreeMap<String, u32>,
    in_shared: bool,
}

impl<'u> Compiler<'u> {
    fn fail<T>(&self, span: &Span, message: impl Into<String>) -> Result<T, ExprError> {
        Err(ExprError {
            item: Some(self.item.clone()),
            span: span.clone(),
            message: message.into(),
        })
    }

    fn parse(&self, src: &str) -> Result<Ast, ExprError> {
        parse(src).map_err(|e| ExprError {
            item: Some(self.item.clone()),
            ..e
        })
    }

    fn push(&mut self, op: Op, ty: Ty, level: Level) -> Id {
        let id = self.program.nodes.len() as Id;
        self.program.nodes.push(Node { op, ty, level });
        id
    }

    fn konst(&mut self, c: Const, ty: Ty) -> Id {
        self.push(Op::Const(c), ty, Level(0))
    }

    fn ty(&self, id: Id) -> Ty {
        self.program.nodes[id as usize].ty
    }

    fn lv(&self, id: Id) -> Level {
        self.program.nodes[id as usize].level
    }

    fn through_lets(&self, mut id: Id) -> Id {
        while let Op::Let(i) = self.program.nodes[id as usize].op {
            id = self.program.lets[i as usize].root;
        }
        id
    }

    fn table_name(&self, t: u32) -> String {
        self.fixed.tables[t as usize].name.clone()
    }

    fn tables(&mut self) -> Result<(), ExprError> {
        let unit = self.unit;
        for (name, entries) in &unit.tables {
            self.item = format!("table {name}");
            let whole = 0..0;
            if !is_ident(name) {
                return self.fail(&whole, "a table name must be an identifier");
            }
            let mut ty = Ty::Null;
            for (key, lit) in entries {
                let t = match lit {
                    Lit::Null => return self.fail(&whole, format!("`{key}` is null")),
                    Lit::Bool(_) => Ty::Bool,
                    Lit::Int(_) => Ty::Int,
                    Lit::Float(f) if f.is_finite() => Ty::Float,
                    Lit::Float(_) => return self.fail(&whole, format!("`{key}` is not finite")),
                    Lit::Str(_) => Ty::Str,
                };
                ty = match (ty, t) {
                    (a, b) if a == b => a,
                    (Ty::Null, b) => b,
                    (Ty::Int, Ty::Float) | (Ty::Float, Ty::Int) => Ty::Float,
                    (a, b) => {
                        return self
                            .fail(&whole, format!("values mix {a} and {b}; `{key}` is a {b}"));
                    }
                };
            }
            let mut sorted: Vec<&(String, Lit)> = entries.iter().collect();
            sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            if let Some(w) = sorted.windows(2).find(|w| w[0].0 == w[1].0) {
                return self.fail(&whole, format!("key `{}` appears twice", w[0].0));
            }
            let mut keys = Vec::with_capacity(sorted.len());
            let mut values = Vec::with_capacity(sorted.len());
            for (key, lit) in sorted {
                let Const::Str(o, l) = self.fixed.intern(key.as_bytes()) else {
                    unreachable!()
                };
                keys.push((o, l));
                let value = match lit {
                    Lit::Int(i) if ty == Ty::Float => Const::Float(*i as f64),
                    lit => self.lit_const(lit),
                };
                values.push(value);
            }
            let index = self.fixed.tables.len() as u32;
            if self.table_index.insert(name.as_str(), index).is_some() {
                return self.fail(&whole, format!("table `{name}` is defined twice"));
            }
            self.fixed.tables.push(Table {
                name: name.clone(),
                ty,
                keys,
                values,
            });
        }
        Ok(())
    }

    fn lit_const(&mut self, lit: &Lit) -> Const {
        match lit {
            Lit::Null => Const::Null,
            Lit::Bool(b) => Const::Bool(*b),
            Lit::Int(i) => Const::Int(*i),
            Lit::Float(f) => Const::Float(*f),
            Lit::Str(s) => self.fixed.intern(s),
        }
    }

    fn ensure_let(&mut self, i: usize, span: &Span) -> Result<Ref, ExprError> {
        match self.lets[i] {
            LetState::Node(id) => Ok(Ref::Node(id)),
            LetState::List(p) => Ok(Ref::List(p)),
            LetState::Map(p) => Ok(Ref::Map(p)),
            LetState::Busy => {
                let name = &self.unit.lets[i].name;
                self.fail(span, format!("let `{name}` is part of a cycle"))
            }
            LetState::Todo => {
                self.lets[i] = LetState::Busy;
                let LetSource {
                    name,
                    source,
                    shared,
                } = &self.unit.lets[i];
                let saved = mem::replace(&mut self.item, format!("let {name}"));
                let scope = mem::replace(&mut self.in_shared, *shared);
                let ast = self.parse(source)?;
                let r = self.lower_ref(&ast)?;
                self.item = saved;
                self.in_shared = scope;
                let (state, r) = match r {
                    Ref::Node(body) => {
                        let index = self.program.lets.len() as u32;
                        self.program.lets.push(LetDef {
                            name: name.clone(),
                            root: body,
                        });
                        let id = self.push(Op::Let(index), self.ty(body), self.lv(body));
                        (LetState::Node(id), Ref::Node(id))
                    }
                    Ref::List(p) => (LetState::List(p), r),
                    Ref::Map(p) => (LetState::Map(p), r),
                };
                self.lets[i] = state;
                Ok(r)
            }
        }
    }

    fn path_of(&mut self, slot: crate::Slot, level: Level, name: &str) -> Path {
        let label = match self.label_index.get(name) {
            Some(&i) => i,
            None => {
                let i = self.fixed.labels.len() as u32;
                self.fixed.labels.push(name.to_string());
                self.label_index.insert(name.to_string(), i);
                i
            }
        };
        Path { slot, level, label }
    }

    fn map_key(&mut self, path: Path, key: &str) -> Id {
        let c = self.fixed.intern(key.as_bytes());
        let key = self.konst(c, Ty::Str);
        self.push(Op::MapGet(path, key), Ty::Str, path.level)
    }

    fn lower_ref(&mut self, ast: &Ast) -> Result<Ref, ExprError> {
        match &ast.kind {
            AstKind::Path(segments) => self.path(segments, &ast.span),
            AstKind::Index(base, key) => self.index(base, key).map(Ref::Node),
            _ => self.lower(ast).map(Ref::Node),
        }
    }

    fn path(&mut self, segments: &[String], span: &Span) -> Result<Ref, ExprError> {
        let first = segments[0].as_str();
        if let Some(&i) = self.let_index.get(first)
            && (self.unit.lets[i].shared || !self.in_shared)
        {
            let r = self.ensure_let(i, span)?;
            return match (r, segments.len()) {
                (r, 1) => Ok(r),
                (Ref::Map(p), 2) => Ok(Ref::Node(self.map_key(p, &segments[1]))),
                _ => self.fail(span, format!("`{first}` has no field `{}`", segments[1])),
            };
        }
        if segments.len() == 1 && self.table_index.contains_key(first) {
            return self.fail(
                span,
                format!("table `{first}` needs a key, as in `{first}[class]`"),
            );
        }
        let full = segments.join(".");
        if let Some((slot, ty, level)) = self.schema.slot(&full) {
            let path = self.path_of(slot, level, &full);
            return Ok(match ty {
                Type::StrList => Ref::List(path),
                Type::StrMap => Ref::Map(path),
                t => Ref::Node(self.push(Op::Load(path), t.into(), level)),
            });
        }
        if let [prefix @ .., key] = segments
            && !prefix.is_empty()
        {
            let prefix = prefix.join(".");
            if let Some((slot, Type::StrMap, level)) = self.schema.slot(&prefix) {
                let path = self.path_of(slot, level, &prefix);
                return Ok(Ref::Node(self.map_key(path, key)));
            }
        }
        let message = self
            .schema
            .missing(&full)
            .unwrap_or_else(|| format!("unknown name `{full}`"));
        self.fail(span, message)
    }

    fn index(&mut self, base: &Ast, key: &Ast) -> Result<Id, ExprError> {
        if let AstKind::Path(segments) = &base.kind
            && let [name] = segments.as_slice()
            && let Some(&t) = self.table_index.get(name.as_str())
        {
            let k = self.lower(key)?;
            let k = self.coerce(k, Ty::Str, &key.span, "a table key")?;
            let ty = self.fixed.tables[t as usize].ty;
            if let Op::Load(path) = self.program.nodes[k as usize].op {
                for i in 0..self.fixed.tables[t as usize].keys.len() {
                    let (o, l) = self.fixed.tables[t as usize].keys[i];
                    let value = String::from_utf8_lossy(self.fixed.bytes(o, l)).into_owned();
                    self.program.literals.push(Literal {
                        slot: path.slot,
                        item: self.item.clone(),
                        value,
                        span: 0..0,
                    });
                }
            }
            let from = match self.program.nodes[self.through_lets(k) as usize].op {
                Op::Load(path) => Some(KeyFrom::Slot(path.slot)),
                Op::Lookup(from, _) => Some(KeyFrom::Table(self.table_name(from))),
                _ => None,
            };
            if let Some(from) = from {
                self.program.keyed.push((name.clone(), from));
            }
            return Ok(self.push(Op::Lookup(t, k), ty, self.lv(k)));
        }
        match self.lower_ref(base)? {
            Ref::Map(p) => {
                let k = self.lower(key)?;
                let k = self.coerce(k, Ty::Str, &key.span, "a map key")?;
                let level = p.level.max(self.lv(k));
                Ok(self.push(Op::MapGet(p, k), Ty::Str, level))
            }
            _ => self.fail(&base.span, "only tables and maps can be indexed"),
        }
    }

    fn lower(&mut self, ast: &Ast) -> Result<Id, ExprError> {
        let span = &ast.span;
        Ok(match &ast.kind {
            AstKind::Null => self.konst(Const::Null, Ty::Null),
            AstKind::Bool(b) => self.konst(Const::Bool(*b), Ty::Bool),
            AstKind::Int(i) => self.konst(Const::Int(*i), Ty::Int),
            AstKind::Float(f) => self.konst(Const::Float(*f), Ty::Float),
            AstKind::Str(s) => {
                let c = self.fixed.intern(s);
                self.konst(c, Ty::Str)
            }
            AstKind::Path(_) | AstKind::Index(..) => match self.lower_ref(ast)? {
                Ref::Node(id) => id,
                Ref::List(_) => {
                    return self.fail(
                        span,
                        "this is a list; read it with `in`, `first()` or `has()`",
                    );
                }
                Ref::Map(_) => {
                    return self.fail(span, "this is a map; read a key with `.key` or `[key]`");
                }
            },
            AstKind::List(_) => return self.fail(span, "a list literal can only follow `in`"),
            AstKind::Range(..) => return self.fail(span, "a range can only follow `in`"),
            AstKind::Unary(UnOp::Not, x) => {
                let x = self.lower(x)?;
                let x = self.coerce(x, Ty::Bool, span, "`!`")?;
                self.push(Op::Not(x), Ty::Bool, self.lv(x))
            }
            AstKind::Unary(UnOp::Neg, x) => {
                let id = self.lower(x)?;
                let node = self.program.nodes[id as usize];
                match (node.ty, node.op) {
                    (Ty::Int, Op::Const(Const::Int(i))) => match i.checked_neg() {
                        Some(n) => self.konst(Const::Int(n), Ty::Int),
                        None => return self.fail(span, "integer out of range"),
                    },
                    (Ty::Float, Op::Const(Const::Float(f))) => {
                        self.konst(Const::Float(-f), Ty::Float)
                    }
                    (Ty::Int | Ty::Float | Ty::Null, _) => {
                        self.push(Op::Neg(id), node.ty, node.level)
                    }
                    (t, _) => return self.fail(span, format!("`-` needs a number, found {t}")),
                }
            }
            AstKind::Binary(op, a, b) => self.binary(*op, a, b, span)?,
            AstKind::Cond(c, a, b) => {
                let c = self.lower(c)?;
                let c = self.coerce(c, Ty::Bool, span, "the condition of `?:`")?;
                let (a, b, ty) = self.unify(a, b, span, "the branches of `?:`")?;
                let level = self.lv(c).max(self.lv(a)).max(self.lv(b));
                self.push(Op::Cond(c, a, b), ty, level)
            }
            AstKind::Call(name, name_span, args) => self.call(name, name_span, args, span)?,
        })
    }

    fn widen(&mut self, id: Id) -> Id {
        let node = self.program.nodes[id as usize];
        match (node.ty, node.op) {
            (Ty::Int, Op::Const(Const::Int(i))) => self.konst(Const::Float(i as f64), Ty::Float),
            (Ty::Int, _) => self.push(Op::Widen(id), Ty::Float, node.level),
            _ => id,
        }
    }

    fn coerce(&mut self, id: Id, want: Ty, span: &Span, what: &str) -> Result<Id, ExprError> {
        let t = self.ty(id);
        if t == want || t == Ty::Null {
            Ok(id)
        } else if t == Ty::Int && want == Ty::Float {
            Ok(self.widen(id))
        } else {
            self.fail(span, format!("{what} expects {want}, found {t}"))
        }
    }

    fn unify(
        &mut self,
        a: &Ast,
        b: &Ast,
        span: &Span,
        what: &str,
    ) -> Result<(Id, Id, Ty), ExprError> {
        let a = self.lower(a)?;
        let b = self.lower(b)?;
        let (ta, tb) = (self.ty(a), self.ty(b));
        Ok(match (ta, tb) {
            _ if ta == tb => (a, b, ta),
            (Ty::Null, t) | (t, Ty::Null) => (a, b, t),
            (Ty::Int, Ty::Float) => (self.widen(a), b, Ty::Float),
            (Ty::Float, Ty::Int) => (a, self.widen(b), Ty::Float),
            _ => {
                return self.fail(
                    span,
                    format!("{what} need matching types, found {ta} and {tb}"),
                );
            }
        })
    }

    fn note_literal(&mut self, id: Id, lit: &Ast) {
        if let (Op::Load(path), AstKind::Str(s)) = (self.program.nodes[id as usize].op, &lit.kind) {
            self.program.literals.push(Literal {
                slot: path.slot,
                item: self.item.clone(),
                value: String::from_utf8_lossy(s).into_owned(),
                span: lit.span.clone(),
            });
        }
    }

    fn binary(&mut self, op: BinOp, a: &Ast, b: &Ast, span: &Span) -> Result<Id, ExprError> {
        let sym = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::In => "in",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::Coalesce => "??",
            BinOp::Range | BinOp::RangeEq => "..",
        };
        match op {
            BinOp::And | BinOp::Or => {
                let what = format!("`{sym}`");
                let a = self.lower(a)?;
                let a = self.coerce(a, Ty::Bool, span, &what)?;
                let b = self.lower(b)?;
                let b = self.coerce(b, Ty::Bool, span, &what)?;
                let op = if op == BinOp::And {
                    Op::And(a, b)
                } else {
                    Op::Or(a, b)
                };
                Ok(self.push(op, Ty::Bool, self.lv(a).max(self.lv(b))))
            }
            BinOp::Coalesce => {
                let (a, b, ty) = self.unify(a, b, span, "the sides of `??`")?;
                Ok(self.push(Op::Coalesce(a, b), ty, self.lv(a).max(self.lv(b))))
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                let a = self.lower(a)?;
                let b = self.lower(b)?;
                let mut ty = Ty::Int;
                for id in [a, b] {
                    match self.ty(id) {
                        Ty::Float => ty = Ty::Float,
                        Ty::Int | Ty::Null => {}
                        t => return self.fail(span, format!("`{sym}` needs numbers, found {t}")),
                    }
                }
                let (a, b) = if ty == Ty::Float {
                    (self.widen(a), self.widen(b))
                } else {
                    (a, b)
                };
                let arith = match op {
                    BinOp::Add => Arith::Add,
                    BinOp::Sub => Arith::Sub,
                    BinOp::Mul => Arith::Mul,
                    _ => Arith::Div,
                };
                Ok(self.push(Op::Arith(arith, a, b), ty, self.lv(a).max(self.lv(b))))
            }
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                if matches!(a.kind, AstKind::Null) || matches!(b.kind, AstKind::Null) {
                    return self.fail(span, "comparing with null always yields null; use has()");
                }
                let (ia, ib, ty) = self.unify(a, b, span, "the sides of a comparison")?;
                if matches!(op, BinOp::Eq | BinOp::Ne) {
                    self.note_literal(ia, b);
                    self.note_literal(ib, a);
                }
                let (a, b) = (ia, ib);
                let ordered = !matches!(op, BinOp::Eq | BinOp::Ne);
                if ordered && ty == Ty::Bool {
                    return self.fail(span, format!("`{sym}` cannot order booleans"));
                }
                let cmp = match op {
                    BinOp::Eq => Cmp::Eq,
                    BinOp::Ne => Cmp::Ne,
                    BinOp::Lt => Cmp::Lt,
                    BinOp::Le => Cmp::Le,
                    BinOp::Gt => Cmp::Gt,
                    _ => Cmp::Ge,
                };
                Ok(self.push(Op::Cmp(cmp, a, b), Ty::Bool, self.lv(a).max(self.lv(b))))
            }
            BinOp::In => self.member(a, b),
            BinOp::Range | BinOp::RangeEq => self.fail(span, "a range can only follow `in`"),
        }
    }

    fn literal(&self, ast: &Ast) -> Result<Lit, ExprError> {
        Ok(match &ast.kind {
            AstKind::Bool(b) => Lit::Bool(*b),
            AstKind::Int(i) => Lit::Int(*i),
            AstKind::Float(f) => Lit::Float(*f),
            AstKind::Str(s) => Lit::Str(s.clone()),
            AstKind::Unary(UnOp::Neg, x) => match x.kind {
                AstKind::Int(i) => Lit::Int(-i),
                AstKind::Float(f) => Lit::Float(-f),
                _ => return self.fail(&ast.span, "expected a literal"),
            },
            _ => return self.fail(&ast.span, "expected a literal"),
        })
    }

    fn member(&mut self, a: &Ast, b: &Ast) -> Result<Id, ExprError> {
        let needle = self.lower(a)?;
        let nt = self.ty(needle);
        match &b.kind {
            AstKind::List(items) => {
                let lits = items
                    .iter()
                    .map(|i| self.literal(i).map(|l| (l, i.span.clone())))
                    .collect::<Result<Vec<_>, _>>()?;
                let strings = match nt {
                    Ty::Str => true,
                    Ty::Int | Ty::Float => false,
                    Ty::Null => matches!(lits.first(), Some((Lit::Str(_), _))),
                    t => {
                        return self.fail(
                            &a.span,
                            format!("`in` needs a string or a number, found {t}"),
                        );
                    }
                };
                let set = if strings {
                    let mut keys = Vec::with_capacity(lits.len());
                    for (lit, span) in &lits {
                        let Lit::Str(s) = lit else {
                            return self.fail(span, "expected a string");
                        };
                        keys.push(s.clone());
                    }
                    keys.sort();
                    keys.dedup();
                    let keys = keys
                        .iter()
                        .map(|k| match self.fixed.intern(k) {
                            Const::Str(o, l) => (o, l),
                            _ => unreachable!(),
                        })
                        .collect();
                    Set::Str(keys)
                } else {
                    let mut float = nt == Ty::Float;
                    for (lit, span) in &lits {
                        match lit {
                            Lit::Float(_) => float = true,
                            Lit::Int(_) => {}
                            _ => return self.fail(span, "expected a number"),
                        }
                    }
                    let number = |l: &Lit| match l {
                        Lit::Int(i) => *i as f64,
                        Lit::Float(f) => *f,
                        _ => 0.0,
                    };
                    if float {
                        Set::Float(lits.iter().map(|(l, _)| number(l)).collect())
                    } else {
                        let mut xs: Vec<i64> = lits
                            .iter()
                            .filter_map(|(l, _)| match l {
                                Lit::Int(i) => Some(*i),
                                _ => None,
                            })
                            .collect();
                        xs.sort_unstable();
                        xs.dedup();
                        Set::Int(xs)
                    }
                };
                let needle = if matches!(set, Set::Float(_)) {
                    self.widen(needle)
                } else {
                    needle
                };
                for item in items {
                    self.note_literal(needle, item);
                }
                let index = self.fixed.sets.len() as u32;
                self.fixed.sets.push(set);
                Ok(self.push(Op::InSet(needle, index), Ty::Bool, self.lv(needle)))
            }
            AstKind::Range(lo, hi, inclusive) => {
                if !matches!(nt, Ty::Int | Ty::Float | Ty::Null) {
                    return self.fail(&a.span, format!("a range holds numbers, not {nt}"));
                }
                let lo = self.literal(lo).and_then(|l| self.number(l, &lo.span))?;
                let hi = self.literal(hi).and_then(|l| self.number(l, &hi.span))?;
                let bounds = match (lo, hi, nt) {
                    (Lit::Int(lo), Lit::Int(hi), Ty::Int | Ty::Null) => {
                        Bounds::Int(lo, hi, *inclusive)
                    }
                    (lo, hi, _) => {
                        let f = |l: Lit| match l {
                            Lit::Int(i) => i as f64,
                            Lit::Float(f) => f,
                            _ => 0.0,
                        };
                        Bounds::Float(f(lo), f(hi), *inclusive)
                    }
                };
                let needle = if matches!(bounds, Bounds::Float(..)) {
                    self.widen(needle)
                } else {
                    needle
                };
                let index = self.fixed.ranges.len() as u32;
                self.fixed.ranges.push(bounds);
                Ok(self.push(Op::InRange(needle, index), Ty::Bool, self.lv(needle)))
            }
            _ => match self.lower_ref(b)? {
                Ref::List(p) => {
                    let needle = self.coerce(needle, Ty::Str, &a.span, "`in` on a list")?;
                    let level = p.level.max(self.lv(needle));
                    Ok(self.push(Op::ListHas(p, needle), Ty::Bool, level))
                }
                _ => self.fail(&b.span, "`in` needs a list literal, a range or a list"),
            },
        }
    }

    fn number(&self, lit: Lit, span: &Span) -> Result<Lit, ExprError> {
        match lit {
            Lit::Int(_) | Lit::Float(_) => Ok(lit),
            _ => self.fail(span, "expected a number"),
        }
    }

    fn call(
        &mut self,
        name: &str,
        name_span: &Span,
        args: &[Ast],
        span: &Span,
    ) -> Result<Id, ExprError> {
        if matches!(name, "has" | "first") {
            let [arg] = args else {
                return self.fail(
                    span,
                    format!("`{name}` takes 1 argument, found {}", args.len()),
                );
            };
            let r = self.lower_ref(arg)?;
            return match (name, r) {
                ("has", Ref::Node(n)) => Ok(self.push(Op::Has(n), Ty::Bool, self.lv(n))),
                ("has", Ref::List(p)) => Ok(self.push(Op::ListAny(p), Ty::Bool, p.level)),
                ("has", Ref::Map(_)) => self.fail(
                    &arg.span,
                    "has() on a map needs a key, as in has(names.common.en)",
                ),
                (_, Ref::List(p)) => Ok(self.push(Op::ListFirst(p), Ty::Str, p.level)),
                _ => self.fail(&arg.span, "first() takes a list"),
            };
        }
        let (function, sig): (Arc<dyn Function>, Signature) = if name == "transliterate" {
            let Some(t) = &self.unit.transliteration else {
                return self.fail(
                    name_span,
                    "`transliterate` needs [transliteration] tables in the profile",
                );
            };
            (t.clone(), t.signature())
        } else {
            let Some((function, sig)) = self.registry.lookup(name) else {
                return self.fail(name_span, format!("unknown function `{name}`"));
            };
            (function.clone(), sig.clone())
        };
        let n = sig.params.len();
        let fits = if sig.variadic {
            args.len() >= n
        } else {
            args.len() == n
        };
        if !fits {
            let plural = if n == 1 { "" } else { "s" };
            let least = if sig.variadic { "at least " } else { "" };
            return self.fail(
                span,
                format!(
                    "`{name}` takes {least}{n} argument{plural}, found {}",
                    args.len()
                ),
            );
        }
        let param = |i: usize| sig.params[i.min(n - 1)];
        let mut ids = Vec::with_capacity(args.len());
        let mut number = Ty::Int;
        for (i, arg) in args.iter().enumerate() {
            let id = self.lower(arg)?;
            if param(i) == Param::Number {
                match self.ty(id) {
                    Ty::Float => number = Ty::Float,
                    Ty::Int | Ty::Null => {}
                    t => {
                        return self.fail(
                            &arg.span,
                            format!("argument {} of `{name}` must be a number, found {t}", i + 1),
                        );
                    }
                }
            }
            ids.push(id);
        }
        let mut level = Level(0);
        for (i, arg) in args.iter().enumerate() {
            let want = match param(i) {
                Param::Type(t) => t.into(),
                Param::Number => number,
            };
            let what = format!("argument {} of `{name}`", i + 1);
            ids[i] = self.coerce(ids[i], want, &arg.span, &what)?;
            level = level.max(self.lv(ids[i]));
        }
        if let Some(&first) = ids.first()
            && let Op::Lookup(t, _) = self.program.nodes[self.through_lets(first) as usize].op
        {
            let table = self.table_name(t);
            self.program.passed.push((name.to_owned(), table));
        }
        let ret = match sig.returns {
            Param::Type(t) => t.into(),
            Param::Number => number,
        };
        let next = self.fixed.functions.len() as u32;
        let f = *self.function_index.entry(name.to_string()).or_insert(next);
        if f == next {
            self.fixed.functions.push(function);
        }
        let start = self.program.edges.len() as u32;
        self.program.edges.extend_from_slice(&ids);
        Ok(self.push(Op::Call(f, start, ids.len() as u32), ret, level))
    }
}
