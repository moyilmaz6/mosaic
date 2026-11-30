use std::ops::Range;

use crate::ExprError;
use crate::lex::{Tok, Token, lex};

pub(crate) type Span = Range<usize>;

#[derive(Clone, Debug)]
pub(crate) struct Ast {
    pub kind: AstKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) enum AstKind {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Vec<u8>),
    Path(Vec<String>),
    List(Vec<Ast>),
    Range(Box<Ast>, Box<Ast>, bool),
    Unary(UnOp, Box<Ast>),
    Binary(BinOp, Box<Ast>, Box<Ast>),
    Cond(Box<Ast>, Box<Ast>, Box<Ast>),
    Index(Box<Ast>, Box<Ast>),
    Call(String, Span, Vec<Ast>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnOp {
    Not,
    Neg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    And,
    Or,
    Coalesce,
    Range,
    RangeEq,
}

impl BinOp {
    fn compares(self) -> bool {
        matches!(
            self,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::In
        )
    }

    fn ranges(self) -> bool {
        matches!(self, BinOp::Range | BinOp::RangeEq)
    }
}

const TERNARY: u8 = 2;
const PREFIX: u8 = 17;
const POSTFIX: u8 = 19;
const MAX_DEPTH: u32 = 128;

// Binding powers, loosest first: ?: || && comparisons ?? .. + - * / prefix postfix.
fn infix(tok: &Tok) -> Option<(BinOp, u8, u8)> {
    Some(match tok {
        Tok::OrOr => (BinOp::Or, 3, 4),
        Tok::AndAnd => (BinOp::And, 5, 6),
        Tok::EqEq => (BinOp::Eq, 7, 8),
        Tok::Ne => (BinOp::Ne, 7, 8),
        Tok::Lt => (BinOp::Lt, 7, 8),
        Tok::Le => (BinOp::Le, 7, 8),
        Tok::Gt => (BinOp::Gt, 7, 8),
        Tok::Ge => (BinOp::Ge, 7, 8),
        Tok::In => (BinOp::In, 7, 8),
        Tok::Coalesce => (BinOp::Coalesce, 10, 9),
        Tok::DotDot => (BinOp::Range, 11, 12),
        Tok::DotDotEq => (BinOp::RangeEq, 11, 12),
        Tok::Plus => (BinOp::Add, 13, 14),
        Tok::Minus => (BinOp::Sub, 13, 14),
        Tok::Star => (BinOp::Mul, 15, 16),
        Tok::Slash => (BinOp::Div, 15, 16),
        _ => return None,
    })
}

pub(crate) fn parse(src: &str) -> Result<Ast, ExprError> {
    let mut p = Parser {
        src,
        tokens: lex(src)?,
        pos: 0,
        depth: 0,
    };
    let ast = p.expr(0)?;
    if p.peek() != &Tok::Eof {
        return Err(p.unexpected());
    }
    Ok(ast)
}

struct Parser<'s> {
    src: &'s str,
    tokens: Vec<Token>,
    pos: usize,
    depth: u32,
}

fn node(kind: AstKind, span: Span) -> Ast {
    Ast { kind, span }
}

impl Parser<'_> {
    fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }

    fn span(&self) -> Span {
        self.tokens[self.pos].span.clone()
    }

    fn bump(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn unexpected(&self) -> ExprError {
        let span = self.span();
        if span.is_empty() {
            ExprError::new(span, "unexpected end of expression")
        } else {
            let text = &self.src[span.clone()];
            ExprError::new(span, format!("unexpected `{text}`"))
        }
    }

    fn expect(&mut self, tok: Tok, what: &str) -> Result<Span, ExprError> {
        if self.peek() == &tok {
            Ok(self.bump().span)
        } else {
            let span = self.span();
            Err(ExprError::new(span, format!("expected `{what}`")))
        }
    }

    fn expr(&mut self, min: u8) -> Result<Ast, ExprError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ExprError::new(self.span(), "expression nests too deeply"));
        }
        let mut lhs = self.prefix()?;
        loop {
            let tok = self.peek().clone();
            if tok == Tok::LBracket {
                if POSTFIX < min {
                    break;
                }
                self.bump();
                let key = self.expr(0)?;
                let end = self.expect(Tok::RBracket, "]")?.end;
                let span = lhs.span.start..end;
                lhs = node(AstKind::Index(Box::new(lhs), Box::new(key)), span);
                continue;
            }
            if tok == Tok::Question {
                if TERNARY < min {
                    break;
                }
                self.bump();
                let then = self.expr(0)?;
                self.expect(Tok::Colon, ":")?;
                let other = self.expr(TERNARY)?;
                let span = lhs.span.start..other.span.end;
                lhs = node(
                    AstKind::Cond(Box::new(lhs), Box::new(then), Box::new(other)),
                    span,
                );
                continue;
            }
            let Some((op, l, r)) = infix(&tok) else {
                break;
            };
            if l < min {
                break;
            }
            self.bump();
            let rhs = self.expr(r)?;
            let span = lhs.span.start..rhs.span.end;
            lhs = if op.ranges() {
                let inclusive = op == BinOp::RangeEq;
                node(
                    AstKind::Range(Box::new(lhs), Box::new(rhs), inclusive),
                    span,
                )
            } else {
                node(AstKind::Binary(op, Box::new(lhs), Box::new(rhs)), span)
            };
            if let Some((next, ..)) = infix(self.peek()) {
                if op.compares() && next.compares() {
                    return Err(ExprError::new(
                        self.span(),
                        "comparisons cannot be chained; add parentheses",
                    ));
                }
                if op.ranges() && next.ranges() {
                    return Err(ExprError::new(self.span(), "ranges cannot be chained"));
                }
            }
        }
        self.depth -= 1;
        Ok(lhs)
    }

    fn prefix(&mut self) -> Result<Ast, ExprError> {
        let t = self.bump();
        let span = t.span.clone();
        let kind = match t.tok {
            Tok::Int(v) => AstKind::Int(v),
            Tok::Float(v) => AstKind::Float(v),
            Tok::Str(s) => AstKind::Str(s),
            Tok::True => AstKind::Bool(true),
            Tok::False => AstKind::Bool(false),
            Tok::Null => AstKind::Null,
            Tok::Ident => return self.name(span),
            Tok::LParen => {
                let inner = self.expr(0)?;
                let end = self.expect(Tok::RParen, ")")?.end;
                return Ok(node(inner.kind, span.start..end));
            }
            Tok::LBracket => {
                let (items, end) = self.items(Tok::RBracket, "]")?;
                return Ok(node(AstKind::List(items), span.start..end));
            }
            Tok::Bang | Tok::Minus => {
                let op = if t.tok == Tok::Bang {
                    UnOp::Not
                } else {
                    UnOp::Neg
                };
                let operand = self.expr(PREFIX)?;
                let span = span.start..operand.span.end;
                return Ok(node(AstKind::Unary(op, Box::new(operand)), span));
            }
            _ => {
                self.pos -= usize::from(t.tok != Tok::Eof);
                return Err(self.unexpected());
            }
        };
        Ok(node(kind, span))
    }

    fn name(&mut self, first: Span) -> Result<Ast, ExprError> {
        let name = self.src[first.clone()].to_string();
        if self.peek() == &Tok::LParen {
            self.bump();
            let (args, end) = self.items(Tok::RParen, ")")?;
            return Ok(node(
                AstKind::Call(name, first.clone(), args),
                first.start..end,
            ));
        }
        let mut segments = vec![name];
        let mut end = first.end;
        while self.peek() == &Tok::Dot {
            self.bump();
            let t = self.bump();
            match t.tok {
                Tok::Ident | Tok::True | Tok::False | Tok::Null | Tok::In => {
                    segments.push(self.src[t.span.clone()].to_string());
                    end = t.span.end;
                }
                _ => {
                    return Err(ExprError::new(t.span, "expected a name after `.`"));
                }
            }
        }
        if self.peek() == &Tok::LParen {
            return Err(ExprError::new(
                first.start..end,
                "only plain names can be called",
            ));
        }
        Ok(node(AstKind::Path(segments), first.start..end))
    }

    fn items(&mut self, close: Tok, what: &str) -> Result<(Vec<Ast>, usize), ExprError> {
        let mut items = Vec::new();
        loop {
            if self.peek() == &close {
                return Ok((items, self.bump().span.end));
            }
            items.push(self.expr(0)?);
            if self.peek() == &Tok::Comma {
                self.bump();
            } else {
                let end = self.expect(close, what)?.end;
                return Ok((items, end));
            }
        }
    }
}
