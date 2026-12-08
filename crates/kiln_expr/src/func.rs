use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::eval::Scratch;
use crate::lex::is_ident;
use crate::{ExprError, Type, Value};

// Number is Int or Float; one Float Number argument widens every Number argument and the return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    Type(Type),
    Number,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub params: Vec<Param>,
    // The last parameter may repeat any number of extra times.
    pub variadic: bool,
    pub returns: Param,
}

// Pure and cheap; arguments typed per the signature or Null, a mistyped result reads as Null.
pub trait Function: Send + Sync {
    fn name(&self) -> &str;
    fn signature(&self) -> Signature;
    fn call<'a>(&self, args: &[Value<'a>], scratch: &'a Scratch) -> Value<'a>;
}

#[derive(Clone, Default)]
pub struct Registry {
    functions: BTreeMap<String, (Arc<dyn Function>, Signature)>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn builtin() -> Self {
        let mut r = Self::new();
        for f in crate::builtin::BUILTINS {
            r.insert(Arc::new(*f));
        }
        r
    }

    pub fn register(&mut self, function: impl Function + 'static) -> Result<&mut Self, ExprError> {
        let name = function.name().to_string();
        let sig = function.signature();
        let fail = |message: String| {
            Err(ExprError {
                item: Some(format!("function {name}")),
                span: 0..0,
                message,
            })
        };
        if !is_ident(&name) {
            return fail("a function name must be an identifier".into());
        }
        if matches!(name.as_str(), "has" | "first") {
            return fail(format!("`{name}` is built into the language"));
        }
        if name == "transliterate" {
            return fail("`transliterate` reads the profile's [transliteration] tables".into());
        }
        if self.functions.contains_key(&name) {
            return fail(format!("`{name}` is already registered"));
        }
        let collection = |p: &Param| matches!(p, Param::Type(Type::StrList | Type::StrMap));
        if sig.params.iter().any(collection) || collection(&sig.returns) {
            return fail("lists and maps cannot be function parameters or results".into());
        }
        if sig.variadic && sig.params.is_empty() {
            return fail("a variadic function needs at least one parameter".into());
        }
        if sig.returns == Param::Number && !sig.params.contains(&Param::Number) {
            return fail("a Number result needs a Number parameter".into());
        }
        self.insert(Arc::new(function));
        Ok(self)
    }

    fn insert(&mut self, function: Arc<dyn Function>) {
        let sig = function.signature();
        self.functions
            .insert(function.name().to_string(), (function, sig));
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<&(Arc<dyn Function>, Signature)> {
        self.functions.get(name)
    }
}

impl fmt::Debug for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.functions.keys()).finish()
    }
}
