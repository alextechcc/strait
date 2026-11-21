//! Syntax tree and parser: Rust tokens to the grammar of specification
//! sections 2 and 3. No rule here depends on spacing.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use proc_macro2::{Delimiter, Spacing, Span, TokenStream, TokenTree};
use std::rc::Rc;

pub mod book;
pub mod surface;

#[derive(Debug, Clone)]
pub struct SynError {
    pub code: &'static str,
    pub msg: String,
    pub span: Span,
}

type R<T> = Result<T, SynError>;

fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> R<T> {
    Err(SynError { code, msg: msg.into(), span })
}

pub const RESERVED: &[&str] = &[
    "if", "then", "else", "where", "tag", "impl", "extern", "type", "export", "as", "include",
    "static", "fn", "any", "never", "_",
];

#[derive(Debug, Clone)]
pub struct Name {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    pub args: TokenStream,
    pub span: Span,
}

#[derive(Debug)]
pub struct Unit {
    pub items: Vec<Item>,
}

#[derive(Debug)]
pub enum Item {
    Tag(TagDecl),
    ExternType { name: Name, path: Option<TokenStream> },
    ExternFn { name: Name, ty: Expr, path: Option<TokenStream> },
    /// `include "file"`, or `include "file" as name` for the file as a module.
    Include { path: String, span: Span, as_name: Option<Name> },
    /// `impl Type {:name function ...}`: behaviours of a type that is not a tag.
    Impl { ty: Expr, impls: Expr },
    Export { attrs: Vec<Attr>, name: Name, as_name: Option<Name> },
    Stmt(Rc<Stmt>),
}

#[derive(Debug)]
pub struct TagDecl {
    pub attrs: Vec<Attr>,
    pub name: Name,
    pub payload: Option<Expr>,
    pub impls: Option<Expr>,
}

#[derive(Debug)]
pub struct Stmt {
    pub attrs: Vec<Attr>,
    /// The operands before the binder; at least one.
    pub operands: Vec<Expr>,
    pub binder: Binder,
    pub span: Span,
}

#[derive(Debug)]
pub enum Binder {
    Name(Name),
    Vec(Vec<Name>),
}

impl Binder {
    pub fn names(&self) -> Vec<&Name> {
        match self {
            Binder::Name(n) => vec![n],
            Binder::Vec(v) => v.iter().collect(),
        }
    }
}

pub type Expr = Rc<ExprNode>;

#[derive(Debug)]
pub struct ExprNode {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    Static,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Union,
    /// `A & B`: what passes both.
    Both,
}

#[derive(Debug)]
pub enum ExprKind {
    Name(String),
    Num(BigRational),
    F64(f64),
    F32(f32),
    Str(String),
    Keyword(String),
    Vector { elems: Vec<Expr>, rest: Option<Expr> },
    Map { entries: Vec<Entry>, rest: Option<Expr> },
    /// A parenthesized computation; with no statements it is grouping.
    Comp { stmts: Vec<Rc<Stmt>>, value: Expr },
    Cases(Rc<Vec<Arm>>),
    Pipeline(Vec<Expr>),
    If(Expr, Expr, Expr),
    Unary(UnOp, Expr),
    Binary(BinOp, Expr, Expr),
    Question(Expr),
    Bang(Expr),
    Ascribe(Expr, Expr),
    Call(Expr, Vec<Expr>),
    Singleton(Expr),
    FnType(Expr, Expr),
    Where(Expr, Expr),
    TypeKw,
    Any,
    Never,
    Underscore,
}

#[derive(Debug)]
pub enum Entry {
    Kw { key: String, optional: bool, value: Expr, span: Span },
    Typed { name: Name, ty: Expr },
    Computed { key: Expr, value: Expr },
}

#[derive(Debug)]
pub struct Arm {
    pub pat: Pat,
    /// `pattern if condition => ...`: the case is taken only when the condition holds.
    pub guard: Option<Expr>,
    pub body: Expr,
    /// The arms of a `match`: not tried in order, so no two may fit the same value.
    pub strict: bool,
}

#[derive(Debug)]
pub struct Pat {
    pub kind: PatKind,
    pub span: Span,
}

#[derive(Debug)]
pub enum PatKind {
    Wild,
    Name(String),
    TagApp(Name, Box<Pat>),
    Same(Expr),
    Lit(Expr),
    Vec { elems: Vec<Pat>, rest: Option<Option<Name>> },
    Map(Vec<MapPatEntry>),
    Typed(Box<Pat>, Expr),
}

#[derive(Debug)]
pub enum MapPatEntry {
    Kw(String, Pat, Span),
    Typed(Name, Expr),
}

fn old_form<T>(span: Span, was: &str, now: &str) -> R<T> {
    err("E-SYNTAX", span, format!("{was} is no longer written this way; write {now}"))
}

fn mk(kind: ExprKind, span: Span) -> Expr {
    Rc::new(ExprNode { kind, span })
}

// Holes. `_` in an expression stands for an input: the smallest piece of the program
// around it that is more than the hole itself (an argument, an element, a parenthesized
// expression, a step of a pipeline, a statement) is a function of it. `plus(1, _)`,
// `_ * 2` and `_ -> f -> g` are functions; several holes are several inputs, in order.
thread_local! {
    static HOLES: std::cell::RefCell<Vec<(String, Span)>> = const { std::cell::RefCell::new(Vec::new()) };
    static HOLE_ID: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub const HOLE_PREFIX: &str = "__hole";

fn hole(span: Span) -> Expr {
    if legacy() {
        return mk(ExprKind::Underscore, span);
    }
    let id = HOLE_ID.with(|c| c.replace(c.get() + 1));
    let name = format!("{HOLE_PREFIX}{id}");
    HOLES.with(|h| h.borrow_mut().push((name.clone(), span)));
    mk(ExprKind::Name(name), span)
}

fn hole_mark() -> usize {
    HOLES.with(|h| h.borrow().len())
}

fn take_holes(mark: usize) -> Vec<(String, Span)> {
    HOLES.with(|h| h.borrow_mut().split_off(mark))
}

fn lambda(holes: Vec<(String, Span)>, body: Expr) -> Expr {
    let span = body.span;
    let mut names: Vec<Expr> = holes.into_iter().map(|(n, s)| mk(ExprKind::Name(n), s)).collect();
    let head = if names.len() == 1 { names.pop().unwrap() } else { mk(ExprKind::Vector { elems: names, rest: None }, span) };
    mk(ExprKind::Pipeline(vec![head, mk(ExprKind::Comp { stmts: vec![], value: body }, span)]), span)
}

/// The end of a piece that can be a function of its holes. A piece that is only a hole
/// leaves it to the piece around it.
fn close_holes(e: Expr, mark: usize) -> Expr {
    let bare = matches!(&e.kind, ExprKind::Name(n) if n.starts_with(HOLE_PREFIX)) && hole_mark() == mark + 1;
    if bare || hole_mark() == mark {
        return e;
    }
    lambda(take_holes(mark), e)
}

/// The notation programs are written in (see `surface`).
pub fn parse_unit(ts: TokenStream) -> R<Unit> {
    surface::parse_unit(ts)
}

/// The core notation, which the built-in library is written in.
pub fn parse_core_unit(ts: TokenStream) -> R<Unit> {
    take_holes(0);
    let mut p = Parser::new(ts, Span::call_site());
    let mut items = Vec::new();
    while !p.at_end() {
        items.push(p.item()?);
        if !p.eat_punct(';') {
            return err("E-SYNTAX", p.span(), "expected `;` after item");
        }
    }
    Ok(Unit { items })
}

/// Parse a single expression (used by tests and tools).
pub fn parse_expr(ts: TokenStream) -> R<Expr> {
    take_holes(0);
    let mut p = Parser::new(ts, Span::call_site());
    let e = p.expr()?;
    let e = close_holes(e, 0);
    if !p.at_end() {
        return err("E-SYNTAX", p.span(), "unexpected tokens after expression");
    }
    Ok(e)
}

struct Parser {
    toks: Vec<TokenTree>,
    pos: usize,
    end_span: Span,
    /// D5: inside the value of a map entry a colon is never an ascription.
    no_ascribe: bool,
    /// The subject of a `match`: a `{` here opens the arms, not a struct.
    no_brace: bool,
    /// Further statements made by the one just read.
    extra: Vec<Rc<Stmt>>,
}

impl Parser {
    fn new(ts: TokenStream, end_span: Span) -> Self {
        Parser { toks: ts.into_iter().collect(), pos: 0, end_span, no_ascribe: false, no_brace: false, extra: Vec::new() }
    }
    fn at_end(&self) -> bool {
        self.pos >= self.toks.len()
    }
    fn span(&self) -> Span {
        self.toks.get(self.pos).map(|t| t.span()).unwrap_or(self.end_span)
    }
    fn peek(&self) -> Option<&TokenTree> {
        self.toks.get(self.pos)
    }
    fn punct_at(&self, i: usize, c: char) -> bool {
        matches!(self.toks.get(self.pos + i), Some(TokenTree::Punct(p)) if p.as_char() == c)
    }
    fn joint_at(&self, i: usize) -> bool {
        matches!(self.toks.get(self.pos + i), Some(TokenTree::Punct(p)) if p.spacing() == Spacing::Joint)
    }
    /// A two-character operator whose characters are joined.
    fn op2(&self, a: char, b: char) -> bool {
        self.punct_at(0, a) && self.joint_at(0) && self.punct_at(1, b)
    }
    /// A single-character operator not joined into one of the listed two-character ones.
    fn op1(&self, a: char, not_before: &[char]) -> bool {
        self.punct_at(0, a) && !(self.joint_at(0) && not_before.iter().any(|b| self.punct_at(1, *b)))
    }
    fn eat_punct(&mut self, c: char) -> bool {
        if self.punct_at(0, c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_op2(&mut self, a: char, b: char) -> bool {
        if self.op2(a, b) {
            self.pos += 2;
            true
        } else {
            false
        }
    }
    fn peek_ident(&self) -> Option<String> {
        match self.peek() {
            Some(TokenTree::Ident(i)) => Some(i.to_string()),
            _ => None,
        }
    }
    fn is_word(&self, w: &str) -> bool {
        self.peek_ident().as_deref() == Some(w)
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if self.is_word(w) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn peek_group(&self, d: Delimiter) -> bool {
        matches!(self.peek(), Some(TokenTree::Group(g)) if g.delimiter() == d)
    }
    fn take_group(&mut self) -> (TokenStream, Span, Span) {
        match self.toks[self.pos].clone() {
            TokenTree::Group(g) => {
                self.pos += 1;
                (g.stream(), g.span_open(), g.span_close())
            }
            _ => unreachable!(),
        }
    }
    /// An identifier that is a name (not reserved). Raw identifiers are names.
    fn name(&mut self) -> R<Name> {
        match self.peek() {
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                let span = i.span();
                if RESERVED.contains(&s.as_str()) {
                    return err("E-SYNTAX", span, format!("`{s}` is a reserved word and cannot be a name"));
                }
                self.pos += 1;
                Ok(Name { name: s.strip_prefix("r#").unwrap_or(&s).to_string(), span })
            }
            _ => err("E-SYNTAX", self.span(), "expected a name"),
        }
    }
    fn is_name(&self) -> bool {
        matches!(self.peek_ident(), Some(s) if !RESERVED.contains(&s.as_str()))
    }

    fn attrs(&mut self) -> R<Vec<Attr>> {
        let mut out = Vec::new();
        while self.punct_at(0, '#') {
            let span = self.span();
            self.pos += 1;
            if !self.peek_group(Delimiter::Bracket) {
                return err("E-SYNTAX", self.span(), "expected `[` after `#`");
            }
            let (ts, _, close) = self.take_group();
            let mut it = ts.into_iter();
            let name = match it.next() {
                Some(TokenTree::Ident(i)) => i.to_string(),
                _ => return err("E-SYNTAX", span, "expected an attribute name"),
            };
            let args = match it.next() {
                None => TokenStream::new(),
                Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis => g.stream(),
                Some(t) => return err("E-SYNTAX", t.span(), "malformed attribute"),
            };
            if it.next().is_some() {
                return err("E-SYNTAX", close, "malformed attribute");
            }
            out.push(Attr { name, args, span });
        }
        Ok(out)
    }

    fn rust_path(&mut self) -> R<Option<TokenStream>> {
        if !self.op1('=', &['=', '>']) {
            return Ok(None);
        }
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            match self.peek() {
                Some(TokenTree::Ident(_)) => {
                    out.push(self.toks[self.pos].clone());
                    self.pos += 1;
                }
                _ => return err("E-SYNTAX", self.span(), "expected a Rust path"),
            }
            if self.op2(':', ':') {
                out.push(self.toks[self.pos].clone());
                out.push(self.toks[self.pos + 1].clone());
                self.pos += 2;
            } else {
                break;
            }
        }
        Ok(Some(out.into_iter().collect()))
    }

    fn item(&mut self) -> R<Item> {
        let attrs = self.attrs()?;
        if self.eat_word("tag") {
            let name = self.name()?;
            let payload =
                if self.punct_at(0, ';') || self.is_word("impl") { None } else { Some(self.atom()?) };
            let impls = if self.eat_word("impl") {
                if !self.peek_group(Delimiter::Brace) && !self.peek_group(Delimiter::Parenthesis) {
                    return err("E-SYNTAX", self.span(), "expected a map after `impl`");
                }
                Some(self.primary()?)
            } else {
                None
            };
            return Ok(Item::Tag(TagDecl { attrs, name, payload, impls }));
        }
        if self.eat_word("impl") {
            // the type is a name or a parenthesized expression, so that the map of
            // behaviours after it is not read as its inputs
            let ty = if self.peek_group(Delimiter::Parenthesis) || matches!(self.toks.get(self.pos + 1), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis) {
                self.primary()?
            } else {
                self.atom()?
            };
            if !self.peek_group(Delimiter::Brace) && !self.peek_group(Delimiter::Parenthesis) {
                return err("E-SYNTAX", self.span(), "expected a map of behaviours after the type");
            }
            let impls = self.primary()?;
            return Ok(Item::Impl { ty, impls });
        }
        if self.eat_word("extern") {
            if self.eat_word("type") {
                let name = self.name()?;
                let path = self.rust_path()?;
                return Ok(Item::ExternType { name, path });
            }
            let name = self.name()?;
            if !self.eat_punct(':') {
                return err("E-SYNTAX", self.span(), "expected `:` and a function type");
            }
            let ty = self.atom()?;
            let path = self.rust_path()?;
            return Ok(Item::ExternFn { name, ty, path });
        }
        if self.is_word("include") {
            let span = self.span();
            self.pos += 1;
            let e = self.primary()?;
            let as_name = if self.eat_word("as") { Some(self.name()?) } else { None };
            return match &e.kind {
                ExprKind::Str(s) => Ok(Item::Include { path: s.clone(), span, as_name }),
                _ => err("E-SYNTAX", e.span, "expected a string after `include`"),
            };
        }
        if self.eat_word("export") {
            let name = self.name()?;
            let as_name = if self.eat_word("as") {
                match self.peek() {
                    Some(TokenTree::Ident(i)) => {
                        let n = Name { name: i.to_string(), span: i.span() };
                        self.pos += 1;
                        Some(n)
                    }
                    _ => return err("E-SYNTAX", self.span(), "expected an identifier after `as`"),
                }
            } else {
                None
            };
            return Ok(Item::Export { attrs, name, as_name });
        }
        let span = self.span();
        let mark = hole_mark();
        let e = match self.leading_binder()? {
            Some(b) => self.bound(b)?,
            None if !legacy() => return old_form(span, "a binding `value -> name;`", "`name = value;`"),
            None => self.pipeline()?,
        };
        Ok(Item::Stmt(Rc::new(to_stmt(attrs, e, span, mark)?)))
    }

    // expr ::= pipeline ("where" pipeline)?
    fn expr(&mut self) -> R<Expr> {
        let e = self.pipeline()?;
        if self.is_word("where") {
            let span = self.span();
            if !legacy() {
                return old_form(span, "`T where condition`", "`T & condition`");
            }
            self.pos += 1;
            let p = self.pipeline()?;
            return Ok(mk(ExprKind::Where(e, p), span));
        }
        Ok(e)
    }

    fn pipeline(&mut self) -> R<Expr> {
        let mark = hole_mark();
        let first = self.operand()?;
        if !self.op2('-', '>') {
            return Ok(first);
        }
        let first = close_holes(first, mark);
        let span = first.span;
        let mut ops = vec![first];
        while self.eat_op2('-', '>') {
            let mark = hole_mark();
            let o = self.operand()?;
            ops.push(close_holes(o, mark));
        }
        Ok(mk(ExprKind::Pipeline(ops), span))
    }

    fn operand(&mut self) -> R<Expr> {
        if self.is_word("if") {
            let span = self.span();
            self.pos += 1;
            let c = self.or_expr()?;
            if !self.eat_word("then") {
                return err("E-SYNTAX", self.span(), "expected `then`");
            }
            let a = self.or_expr()?;
            if !self.eat_word("else") {
                return err("E-SYNTAX", self.span(), "expected `else`");
            }
            let b = self.operand()?;
            return Ok(mk(ExprKind::If(c, a, b), span));
        }
        self.or_expr()
    }

    // `a | b` and `a & b`: "or" and "and" of two Bools, and of two predicates (the set of
    // what passes either, or both). `&` binds tighter than `|`; both bind looser than a
    // comparison. The earlier `||`, `&&` and tightly binding `|` are read by the converter.
    fn or_expr(&mut self) -> R<Expr> {
        let mut l = self.and_expr()?;
        loop {
            let span = self.span();
            if self.op2('|', '|') {
                if !legacy() {
                    return old_form(span, "`a || b`", "`a | b`");
                }
                self.pos += 2;
                let r = self.and_expr()?;
                l = mk(ExprKind::Binary(BinOp::Or, l, r), span);
            } else if !legacy() && self.op1('|', &['|']) {
                self.pos += 1;
                let r = self.and_expr()?;
                l = mk(ExprKind::Binary(BinOp::Union, l, r), span);
            } else {
                break;
            }
        }
        Ok(l)
    }

    fn and_expr(&mut self) -> R<Expr> {
        let mut l = self.cmp_expr()?;
        loop {
            let span = self.span();
            if self.op2('&', '&') {
                if !legacy() {
                    return old_form(span, "`a && b`", "`a & b`");
                }
                self.pos += 2;
                let r = self.cmp_expr()?;
                l = mk(ExprKind::Binary(BinOp::And, l, r), span);
            } else if !legacy() && self.op1('&', &['&']) {
                self.pos += 1;
                let r = self.cmp_expr()?;
                l = mk(ExprKind::Binary(BinOp::Both, l, r), span);
            } else {
                break;
            }
        }
        Ok(l)
    }

    fn cmp_op(&self) -> Option<(BinOp, usize)> {
        if self.op2('=', '=') {
            Some((BinOp::Eq, 2))
        } else if self.op2('!', '=') {
            Some((BinOp::Ne, 2))
        } else if self.op2('<', '=') {
            Some((BinOp::Le, 2))
        } else if self.op2('>', '=') {
            Some((BinOp::Ge, 2))
        } else if self.punct_at(0, '<') {
            Some((BinOp::Lt, 1))
        } else if self.punct_at(0, '>') {
            Some((BinOp::Gt, 1))
        } else {
            None
        }
    }

    fn cmp_expr(&mut self) -> R<Expr> {
        let l = self.uni_expr()?;
        if let Some((op, n)) = self.cmp_op() {
            let span = self.span();
            self.pos += n;
            let r = self.uni_expr()?;
            if self.cmp_op().is_some() {
                return err("E-SYNTAX", self.span(), "comparison operators do not associate; use parentheses");
            }
            return Ok(mk(ExprKind::Binary(op, l, r), span));
        }
        Ok(l)
    }

    fn uni_expr(&mut self) -> R<Expr> {
        let mut l = self.add_expr()?;
        loop {
            // only the converter reads `|` and `&` at this tighter level
            if !legacy() {
                break;
            }
            let op = if self.op1('|', &['|']) {
                BinOp::Union
            } else if self.op1('&', &['&']) {
                BinOp::Both
            } else {
                break;
            };
            let span = self.span();
            self.pos += 1;
            let r = self.add_expr()?;
            l = mk(ExprKind::Binary(op, l, r), span);
        }
        Ok(l)
    }

    fn add_expr(&mut self) -> R<Expr> {
        let mut l = self.mul_expr()?;
        loop {
            let op = if self.punct_at(0, '+') {
                BinOp::Add
            } else if self.op1('-', &['>']) {
                BinOp::Sub
            } else {
                break;
            };
            let span = self.span();
            self.pos += 1;
            let r = self.mul_expr()?;
            l = mk(ExprKind::Binary(op, l, r), span);
        }
        Ok(l)
    }

    fn mul_expr(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = if self.punct_at(0, '*') {
                BinOp::Mul
            } else if self.punct_at(0, '/') {
                BinOp::Div
            } else if self.punct_at(0, '%') {
                BinOp::Rem
            } else {
                break;
            };
            let span = self.span();
            self.pos += 1;
            let r = self.unary()?;
            l = mk(ExprKind::Binary(op, l, r), span);
        }
        Ok(l)
    }

    fn unary(&mut self) -> R<Expr> {
        let span = self.span();
        if self.op1('-', &['>']) {
            self.pos += 1;
            let e = self.unary()?;
            return Ok(mk(ExprKind::Unary(UnOp::Neg, e), span));
        }
        if self.op1('!', &['=']) {
            self.pos += 1;
            let e = self.unary()?;
            return Ok(mk(ExprKind::Unary(UnOp::Not, e), span));
        }
        if self.eat_word("static") {
            let e = self.unary()?;
            return Ok(mk(ExprKind::Unary(UnOp::Static, e), span));
        }
        self.postfix()
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.atom()?;
        loop {
            let span = self.span();
            if self.punct_at(0, '?') {
                self.pos += 1;
                e = mk(ExprKind::Question(e), span);
            } else if self.op1('!', &['=']) {
                self.pos += 1;
                e = mk(ExprKind::Bang(e), span);
            } else if !self.no_ascribe && self.op1(':', &[':']) {
                self.pos += 1;
                let t = if legacy() { self.atom()? } else { self.or_expr()? };
                e = mk(ExprKind::Ascribe(e, t), span);
            } else {
                break;
            }
        }
        Ok(e)
    }

    /// `.name` here: a dot that is not `..`, then a name.
    fn field_at(&self) -> Option<proc_macro2::Ident> {
        if !self.punct_at(0, '.') || self.op2('.', '.') {
            return None;
        }
        match self.toks.get(self.pos + 1) {
            Some(TokenTree::Ident(i)) => Some(i.clone()),
            _ => None,
        }
    }

    fn atom(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            // `p.name`: the field `name` of `p`
            if let Some(i) = self.field_at() {
                let span = e.span;
                self.pos += 2;
                let key = mk(ExprKind::Keyword(i.to_string()), i.span());
                e = mk(ExprKind::Comp { stmts: vec![], value: mk(ExprKind::Pipeline(vec![e, key]), span) }, span);
                continue;
            }
            if !self.peek_group(Delimiter::Parenthesis) {
                break;
            }
            let (ts, open, close) = self.take_group();
            let mut sub = Parser::new(ts, close);
            let mut args = Vec::new();
            let mut named = Vec::new();
            while !sub.at_end() {
                let mark = hole_mark();
                // `f(x = 1, y = 2)`: inputs by name, sent as one map
                if let (Some(TokenTree::Ident(i)), true) = (sub.peek().cloned(), sub.binds_at(1)) {
                    sub.pos += 2;
                    let value = sub.pipeline()?;
                    named.push(Entry::Kw { key: i.to_string(), optional: false, value: close_holes(value, mark), span: i.span() });
                    if !sub.at_end() && !sub.eat_punct(',') {
                        return err("E-SYNTAX", sub.span(), "expected `,` between arguments");
                    }
                    continue;
                }
                let a = sub.pipeline()?;
                args.push(close_holes(a, mark));
                if sub.is_word("where") {
                    return err("E-SYNTAX", sub.span(), "`where` must be parenthesized here");
                }
                if !sub.at_end() && !sub.eat_punct(',') {
                    return err("E-SYNTAX", sub.span(), "expected `,` between arguments");
                }
            }
            // Inputs given with a name go by name; the others go by position, in order.
            // Together they are one mapping: positions and names.
            if !named.is_empty() {
                let mut entries: Vec<Entry> = args
                    .drain(..)
                    .enumerate()
                    .map(|(i, a)| Entry::Computed { key: mk(ExprKind::Num(BigRational::from_integer((i as i64).into())), a.span), value: a })
                    .collect();
                entries.append(&mut named);
                args.push(mk(ExprKind::Map { entries, rest: None }, open));
            }
            e = mk(ExprKind::Call(e, args), open);
        }
        Ok(e)
    }

    fn primary(&mut self) -> R<Expr> {
        let span = self.span();
        let saved = self.no_ascribe;
        match self.peek().cloned() {
            None => err("E-SYNTAX", span, "unexpected end of input; expected a term"),
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                self.pos += 1;
                match s.as_str() {
                    "type" => Ok(mk(ExprKind::TypeKw, span)),
                    "any" => Ok(mk(ExprKind::Any, span)),
                    "never" => Ok(mk(ExprKind::Never, span)),
                    "_" => Ok(hole(span)),
                    "fn" => {
                        let mut input = self.primary()?;
                        // `fn (A, B) => C`: the parentheses are the tuple of inputs
                        if let ExprKind::Comp { stmts, value } = &input.kind {
                            if stmts.is_empty() && matches!(value.kind, ExprKind::Vector { .. } | ExprKind::Map { .. }) {
                                input = value.clone();
                            }
                        }
                        if !self.eat_op2('=', '>') {
                            return err("E-SYNTAX", self.span(), "expected `=>` in function type");
                        }
                        let result = self.atom()?;
                        Ok(mk(ExprKind::FnType(input, result), span))
                    }
                    w if RESERVED.contains(&w) => {
                        err("E-SYNTAX", span, format!("unexpected reserved word `{w}`"))
                    }
                    _ => {
                        // `a::b` is `b` of the module `a`: a module is a map, so this is `a -> :b`
                        let mut e = mk(ExprKind::Name(s.strip_prefix("r#").unwrap_or(&s).to_string()), span);
                        while self.op2(':', ':') {
                            if !legacy() {
                                return old_form(self.span(), "`a::b`", "`a.b`");
                            }
                            let Some(TokenTree::Ident(i)) = self.toks.get(self.pos + 2).cloned() else {
                                return err("E-SYNTAX", self.span(), "expected a name after `::`");
                            };
                            self.pos += 3;
                            let key = mk(ExprKind::Keyword(i.to_string()), i.span());
                            e = mk(ExprKind::Comp { stmts: vec![], value: mk(ExprKind::Pipeline(vec![e, key]), span) }, span);
                        }
                        Ok(e)
                    }
                }
            }
            Some(TokenTree::Literal(l)) => {
                self.pos += 1;
                parse_literal(&l.to_string(), span)
            }
            Some(TokenTree::Punct(p)) if p.as_char() == '.' && self.field_at().is_some() => {
                let i = self.field_at().unwrap();
                self.pos += 2;
                Ok(mk(ExprKind::Keyword(i.to_string()), i.span()))
            }
            Some(TokenTree::Punct(p)) => {
                if p.as_char() == ':' && !self.op2(':', ':') {
                    if !legacy() {
                        return old_form(span, "a field `:name`", "`.name`, or `value.name` to read it");
                    }
                    self.pos += 1;
                    match self.peek() {
                        Some(TokenTree::Ident(i)) => {
                            // the span of the name, so that tooling can find the keyword
                            let (k, span) = (i.to_string(), i.span());
                            self.pos += 1;
                            Ok(mk(ExprKind::Keyword(k), span))
                        }
                        _ => err("E-SYNTAX", self.span(), "expected an identifier after `:`"),
                    }
                } else if self.op1('=', &['=', '>']) {
                    if !legacy() {
                        return old_form(span, "the set of one value `=v`", "`only(v)`, or `a | b` for a set of several");
                    }
                    self.pos += 1;
                    let e = self.primary()?;
                    Ok(mk(ExprKind::Singleton(e), span))
                } else {
                    err("E-SYNTAX", span, format!("unexpected `{}`", p.as_char()))
                }
            }
            Some(TokenTree::Group(g)) => {
                self.pos += 1;
                let mut sub = Parser::new(g.stream(), g.span_close());
                let r = match g.delimiter() {
                    Delimiter::Parenthesis => sub.group_body(span),
                    Delimiter::Bracket if !legacy() => old_form(span, "a tuple `[a b]`", "`(a, b)`"),
                    Delimiter::Brace if !legacy() => old_form(span, "a map `{:x 1}`", "`(x = 1)`"),
                    Delimiter::Bracket => sub.vector_body(span),
                    Delimiter::Brace => sub.map_body(span),
                    Delimiter::None => {
                        let e = sub.expr()?;
                        if !sub.at_end() {
                            return err("E-SYNTAX", sub.span(), "unexpected tokens");
                        }
                        Ok(e)
                    }
                };
                self.no_ascribe = saved;
                r
            }
        }
    }

    /// A lone `=` at this offset: not `==` and not `=>`.
    fn binds_at(&self, i: usize) -> bool {
        match self.toks.get(self.pos + i) {
            Some(TokenTree::Punct(p)) if p.as_char() == '=' => {
                p.spacing() == Spacing::Alone || !matches!(self.toks.get(self.pos + i + 1), Some(TokenTree::Punct(q)) if matches!(q.as_char(), '=' | '>'))
            }
            _ => false,
        }
    }

    /// `name = ...` or `(a, b) = ...` or `[a b] = ...`: the names a statement binds,
    /// written first. Returns the binder as an expression and moves past the `=`.
    fn leading_binder(&mut self) -> R<Option<Expr>> {
        let span = self.span();
        match self.peek().cloned() {
            Some(TokenTree::Ident(i)) if self.binds_at(1) && !RESERVED.contains(&i.to_string().as_str()) => {
                self.pos += 2;
                Ok(Some(mk(ExprKind::Name(i.to_string()), span)))
            }
            Some(TokenTree::Group(g)) if self.binds_at(1) && matches!(g.delimiter(), Delimiter::Parenthesis | Delimiter::Bracket) => {
                let mut names = Vec::new();
                for t in g.stream() {
                    match t {
                        TokenTree::Ident(i) => names.push(mk(ExprKind::Name(i.to_string()), i.span())),
                        TokenTree::Punct(p) if p.as_char() == ',' => {}
                        other => return err("E-SYNTAX", other.span(), "the left of `=` is a name, or names in parentheses"),
                    }
                }
                self.pos += 2;
                Ok(Some(mk(ExprKind::Vector { elems: names, rest: None }, span)))
            }
            _ => Ok(None),
        }
    }

    fn top_level(&self, c: char) -> bool {
        self.toks[self.pos..].iter().any(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == c))
    }

    /// The right of a binding, with its binder put last, as `... -> name` has it.
    fn bound(&mut self, binder: Expr) -> R<Expr> {
        let e = self.expr()?;
        let span = e.span;
        Ok(match &e.kind {
            ExprKind::Pipeline(ops) => {
                let mut ops = ops.clone();
                ops.push(binder);
                mk(ExprKind::Pipeline(ops), span)
            }
            _ => mk(ExprKind::Pipeline(vec![e, binder]), span),
        })
    }

    fn has_top_level_fat_arrow(&self) -> bool {
        (0..self.toks.len()).any(|i| {
            matches!(&self.toks[i], TokenTree::Punct(p) if p.as_char() == '=' && p.spacing() == Spacing::Joint)
                && matches!(self.toks.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '>')
        })
    }

    fn group_body(&mut self, span: Span) -> R<Expr> {
        // D1
        if !self.is_word("fn") && self.has_top_level_fat_arrow() {
            let mut arms = Vec::new();
            while !self.at_end() {
                let pat = self.pattern()?;
                let guard = if self.eat_word("if") { Some(self.or_expr()?) } else { None };
                if !self.eat_op2('=', '>') {
                    return err("E-SYNTAX", self.span(), "expected `=>` after pattern");
                }
                let mark = hole_mark();
                let body = self.expr()?;
                let body = close_holes(body, mark);
                arms.push(Arm { pat, guard, body, strict: false });
                if !self.at_end() && !self.eat_punct(',') {
                    return err("E-SYNTAX", self.span(), "expected `,` between cases");
                }
            }
            return Ok(mk(ExprKind::Cases(Rc::new(arms)), span));
        }
        // `(a, b)` is a vector and `(x = 1, y = 2)` is a map: commas, or one `name = value`,
        // with no `;`. A block has statements ended by `;` and then a value.
        // `()` is the empty tuple, which is also the empty map.
        if self.at_end() {
            return Ok(mk(ExprKind::Vector { elems: vec![], rest: None }, span));
        }
        if !self.top_level(';') && (self.top_level(',') || self.op2('.', '.') || (self.peek_ident().is_some() && self.binds_at(1))) {
            let (mut elems, mut entries, mut rest) = (Vec::new(), Vec::new(), None);
            while !self.at_end() {
                // `..more` last: the rest of the tuple or map
                if self.eat_op2('.', '.') {
                    rest = Some(self.atom()?);
                    self.eat_punct(',');
                    if !self.at_end() {
                        return err("E-SYNTAX", self.span(), "`..` must come last");
                    }
                    break;
                }
                let mark = hole_mark();
                match (self.peek().cloned(), self.binds_at(1)) {
                    (Some(TokenTree::Ident(i)), true) => {
                        self.pos += 2;
                        let value = self.pipeline()?;
                        entries.push(Entry::Kw { key: i.to_string(), optional: false, value: close_holes(value, mark), span: i.span() });
                    }
                    _ => {
                        let e = self.pipeline()?;
                        elems.push(close_holes(e, mark));
                    }
                }
                if !self.at_end() && !self.eat_punct(',') {
                    return err("E-SYNTAX", self.span(), "expected `,`");
                }
            }
            // still a parenthesized body: as a step of a pipeline it opens what is sent to it
            let body = |value: Expr| Ok(mk(ExprKind::Comp { stmts: vec![], value }, span));
            // beside named values, `name: Predicate` is a field still to be given
            if !entries.is_empty() && !elems.is_empty() {
                let mut open = Vec::new();
                for e in &elems {
                    match &e.kind {
                        ExprKind::Ascribe(x, t) => match &x.kind {
                            ExprKind::Name(n) => open.push(Entry::Typed { name: Name { name: n.clone(), span: x.span }, ty: t.clone() }),
                            _ => break,
                        },
                        _ => break,
                    }
                }
                if open.len() == elems.len() {
                    elems.clear();
                    open.append(&mut entries);
                    entries = open;
                }
            }
            return match (elems.is_empty(), entries.is_empty()) {
                (_, true) => body(mk(ExprKind::Vector { elems, rest }, span)),
                (true, false) => body(mk(ExprKind::Map { entries, rest }, span)),
                // values without a name are at positions, the rest at their names
                _ => {
                    let mut all: Vec<Entry> = elems
                        .into_iter()
                        .enumerate()
                        .map(|(i, a)| Entry::Computed { key: mk(ExprKind::Num(BigRational::from_integer((i as i64).into())), a.span), value: a })
                        .collect();
                    all.append(&mut entries);
                    body(mk(ExprKind::Map { entries: all, rest }, span))
                }
            };
        }
        let mut stmts = Vec::new();
        loop {
            if self.at_end() {
                return err(
                    "E-SYNTAX",
                    self.span(),
                    if stmts.is_empty() {
                        "empty parentheses"
                    } else {
                        "a computation must end with a value, not a semicolon"
                    },
                );
            }
            let sspan = self.span();
            let attrs = self.attrs()?;
            let mark = hole_mark();
            let named = self.leading_binder()?;
            let was_named = named.is_some();
            let e = match named {
                Some(b) => self.bound(b)?,
                None => self.expr()?,
            };
            if self.eat_punct(';') {
                if !was_named && !legacy() {
                    return old_form(sspan, "a binding `value -> name;`", "`name = value;`");
                }
                if matches!(e.kind, ExprKind::Where(..)) {
                    return err("E-SYNTAX", e.span, "`where` must be parenthesized in a statement");
                }
                stmts.push(Rc::new(to_stmt(attrs, e, sspan, mark)?));
            } else if self.at_end() {
                if !attrs.is_empty() {
                    return err("E-SYNTAX", sspan, "attributes apply to statements only");
                }
                let e = close_holes(e, mark);
                return Ok(mk(ExprKind::Comp { stmts, value: e }, span));
            } else {
                return err("E-SYNTAX", self.span(), "expected `;` or `)`");
            }
        }
    }

    fn vector_body(&mut self, span: Span) -> R<Expr> {
        let mut elems = Vec::new();
        let mut rest = None;
        while !self.at_end() {
            if self.eat_op2('.', '.') {
                rest = Some(self.atom()?);
                self.eat_punct(',');
                if !self.at_end() {
                    return err("E-SYNTAX", self.span(), "`..` must come last");
                }
                break;
            }
            let mark = hole_mark();
            let e = self.pipeline()?;
            elems.push(close_holes(e, mark));
            if self.is_word("where") {
                return err("E-SYNTAX", self.span(), "`where` must be parenthesized here");
            }
            self.eat_punct(',');
        }
        Ok(mk(ExprKind::Vector { elems, rest }, span))
    }

    fn map_body(&mut self, span: Span) -> R<Expr> {
        let mut entries = Vec::new();
        let mut rest = None;
        while !self.at_end() {
            if self.eat_op2('.', '.') {
                rest = Some(self.atom()?);
                self.eat_punct(',');
                if !self.at_end() {
                    return err("E-SYNTAX", self.span(), "`..` must come last");
                }
                break;
            }
            // D4
            if self.punct_at(0, ':') && !self.op2(':', ':') {
                self.pos += 1;
                let (key, espan) = match self.peek() {
                    Some(TokenTree::Ident(i)) => (i.to_string(), i.span()),
                    _ => return err("E-SYNTAX", self.span(), "expected an identifier after `:`"),
                };
                self.pos += 1;
                let optional = self.eat_punct('?');
                let value = self.entry_value()?;
                entries.push(Entry::Kw { key, optional, value, span: espan });
            } else if self.is_name() && self.punct_at(1, ':') {
                let name = self.name()?;
                self.pos += 1;
                let ty = self.atom()?;
                entries.push(Entry::Typed { name, ty });
            } else {
                let key = self.atom()?;
                let value = self.entry_value()?;
                entries.push(Entry::Computed { key, value });
            }
            self.eat_punct(',');
        }
        Ok(mk(ExprKind::Map { entries, rest }, span))
    }

    fn entry_value(&mut self) -> R<Expr> {
        if self.at_end() {
            return err("E-SYNTAX", self.span(), "expected a value for this map entry");
        }
        let saved = self.no_ascribe;
        self.no_ascribe = true;
        let mark = hole_mark();
        let v = self.pipeline().map(|v| close_holes(v, mark));
        self.no_ascribe = saved;
        if self.is_word("where") {
            return err("E-SYNTAX", self.span(), "`where` must be parenthesized here");
        }
        v
    }

    fn pattern(&mut self) -> R<Pat> {
        let p = self.ppat()?;
        if self.op1(':', &[':']) {
            let span = self.span();
            self.pos += 1;
            let t = if legacy() { self.atom()? } else { self.or_expr()? };
            return Ok(Pat { kind: PatKind::Typed(Box::new(p), t), span });
        }
        Ok(p)
    }

    fn ppat(&mut self) -> R<Pat> {
        let span = self.span();
        match self.peek().cloned() {
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                if s == "_" {
                    self.pos += 1;
                    return Ok(Pat { kind: PatKind::Wild, span });
                }
                let name = self.name()?;
                if self.peek_group(Delimiter::Parenthesis) {
                    let (ts, _, close) = self.take_group();
                    let mut sub = Parser::new(ts, close);
                    let inner = sub.pattern()?;
                    if !sub.at_end() {
                        return err("E-SYNTAX", sub.span(), "expected one pattern inside the tag");
                    }
                    return Ok(Pat { kind: PatKind::TagApp(name, Box::new(inner)), span });
                }
                Ok(Pat { kind: PatKind::Name(name.name), span })
            }
            Some(TokenTree::Punct(p)) if p.as_char() == '=' && self.op1('=', &['=', '>']) => {
                if !legacy() {
                    return old_form(span, "the pattern `=value`", "the name of the value, or `_: only(value)`");
                }
                self.pos += 1;
                let e = self.primary()?;
                Ok(Pat { kind: PatKind::Same(e), span })
            }
            Some(TokenTree::Punct(p)) if p.as_char() == '-' => {
                self.pos += 1;
                let e = self.primary()?;
                match &e.kind {
                    ExprKind::Num(_) | ExprKind::F64(_) | ExprKind::F32(_) => {
                        Ok(Pat { kind: PatKind::Lit(mk(ExprKind::Unary(UnOp::Neg, e), span)), span })
                    }
                    _ => err("E-SYNTAX", span, "expected a number after `-` in a pattern"),
                }
            }
            Some(TokenTree::Punct(p)) if p.as_char() == ':' => {
                let e = self.primary()?;
                Ok(Pat { kind: PatKind::Lit(e), span })
            }
            Some(TokenTree::Literal(_)) => {
                let e = self.primary()?;
                Ok(Pat { kind: PatKind::Lit(e), span })
            }
            // `(a, b)`, `(first, ..rest)`, `()` and `(x = pattern, y = pattern)`; `(p)` is `p`
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis => {
                self.pos += 1;
                let mut sub = Parser::new(g.stream(), g.span_close());
                let single = !sub.top_level(',') && !sub.op2('.', '.') && !sub.at_end() && !(sub.peek_ident().is_some() && sub.binds_at(1));
                if single {
                    let p = sub.pattern()?;
                    if !sub.at_end() {
                        return err("E-SYNTAX", sub.span(), "unexpected tokens in a pattern");
                    }
                    return Ok(p);
                }
                let (mut elems, mut entries, mut rest) = (Vec::new(), Vec::new(), None);
                while !sub.at_end() {
                    if sub.eat_op2('.', '.') {
                        rest = Some(if sub.is_name() { Some(sub.name()?) } else { None });
                        if !sub.at_end() {
                            return err("E-SYNTAX", sub.span(), "`..` must come last");
                        }
                        break;
                    }
                    match (sub.peek().cloned(), sub.binds_at(1)) {
                        (Some(TokenTree::Ident(i)), true) => {
                            sub.pos += 2;
                            entries.push(MapPatEntry::Kw(i.to_string(), sub.pattern()?, i.span()));
                        }
                        _ => elems.push(sub.pattern()?),
                    }
                    sub.eat_punct(',');
                }
                if !entries.is_empty() {
                    if !elems.is_empty() || rest.is_some() {
                        return err("E-SYNTAX", span, "either values, as in `(a, b)`, or named values, as in `(x = a, y = b)`");
                    }
                    return Ok(Pat { kind: PatKind::Map(entries), span });
                }
                Ok(Pat { kind: PatKind::Vec { elems, rest }, span })
            }
            Some(TokenTree::Group(g)) if g.delimiter() != Delimiter::Parenthesis && !legacy() => {
                old_form(span, "a pattern in `[ ]` or `{ }`", "`(a, b)` or `(x = a)`")
            }
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Bracket => {
                self.pos += 1;
                let mut sub = Parser::new(g.stream(), g.span_close());
                let mut elems = Vec::new();
                let mut rest = None;
                while !sub.at_end() {
                    if sub.eat_op2('.', '.') {
                        rest = Some(if sub.is_name() { Some(sub.name()?) } else { None });
                        if !sub.at_end() {
                            return err("E-SYNTAX", sub.span(), "`..` must come last");
                        }
                        break;
                    }
                    elems.push(sub.pattern()?);
                    sub.eat_punct(',');
                }
                Ok(Pat { kind: PatKind::Vec { elems, rest }, span })
            }
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => {
                self.pos += 1;
                let mut sub = Parser::new(g.stream(), g.span_close());
                let mut entries = Vec::new();
                while !sub.at_end() {
                    if sub.punct_at(0, ':') {
                        sub.pos += 1;
                        let (key, kspan) = match sub.peek() {
                            Some(TokenTree::Ident(i)) => (i.to_string(), i.span()),
                            _ => return err("E-SYNTAX", sub.span(), "expected an identifier after `:`"),
                        };
                        sub.pos += 1;
                        entries.push(MapPatEntry::Kw(key, sub.pattern()?, kspan));
                    } else {
                        let name = sub.name()?;
                        if !sub.eat_punct(':') {
                            return err("E-SYNTAX", sub.span(), "expected `:` after the name");
                        }
                        entries.push(MapPatEntry::Typed(name, sub.atom()?));
                    }
                    sub.eat_punct(',');
                }
                Ok(Pat { kind: PatKind::Map(entries), span })
            }
            _ => err("E-SYNTAX", span, "expected a pattern"),
        }
    }
}

fn to_stmt(attrs: Vec<Attr>, e: Expr, span: Span, mark: usize) -> R<Stmt> {
    let ops = match &e.kind {
        ExprKind::Pipeline(ops) => ops,
        _ => return err("E-SYNTAX", e.span, "a statement must end by naming its result: `… -> name;`"),
    };
    let last = ops.last().unwrap();
    let binder = match &last.kind {
        ExprKind::Name(n) => Binder::Name(Name { name: n.clone(), span: last.span }),
        ExprKind::Vector { elems, rest: None } if !elems.is_empty() => {
            let mut names = Vec::new();
            for el in elems {
                match &el.kind {
                    ExprKind::Name(n) => names.push(Name { name: n.clone(), span: el.span }),
                    _ => return err("E-SYNTAX", el.span, "a binder is a name or a vector of names"),
                }
            }
            Binder::Vec(names)
        }
        _ => return err("E-SYNTAX", last.span, "a statement must end by naming its result: `… -> name;`"),
    };
    let mut operands = ops[..ops.len() - 1].to_vec();
    // `_ -> f -> g -> name;` names the function made by the holes of its operands
    let holes = take_holes(mark);
    if !holes.is_empty() {
        let body = if operands.len() == 1 { operands.pop().unwrap() } else { mk(ExprKind::Pipeline(operands), span) };
        operands = vec![lambda(holes, body)];
    }
    Ok(Stmt { attrs, operands, binder, span })
}

fn parse_literal(s: &str, span: Span) -> R<Expr> {
    let b = s.as_bytes();
    if b[0] == b'"' {
        return Ok(mk(ExprKind::Str(unescape(&s[1..s.len() - 1], span)?), span));
    }
    if b[0] == b'r' && (s.starts_with("r\"") || s.starts_with("r#")) {
        let hashes = s[1..].bytes().take_while(|c| *c == b'#').count();
        return Ok(mk(ExprKind::Str(s[2 + hashes..s.len() - 1 - hashes].to_string()), span));
    }
    if !b[0].is_ascii_digit() {
        return err("E-LITERAL", span, "character, byte and C-string literals are not part of the language");
    }
    let clean: String = s.chars().filter(|c| *c != '_').collect();
    let radix = match clean.get(..2) {
        Some("0x") => 16,
        Some("0o") => 8,
        Some("0b") => 2,
        _ => 10,
    };
    if radix != 10 {
        let body = &clean[2..];
        let end = body.find(|c: char| !c.is_digit(radix)).unwrap_or(body.len());
        if end != body.len() {
            return err("E-LITERAL", span, format!("unsupported literal suffix `{}`", &body[end..]));
        }
        let n = BigInt::parse_bytes(body.as_bytes(), radix)
            .ok_or_else(|| SynError { code: "E-LITERAL", msg: "malformed number".into(), span })?;
        return Ok(mk(ExprKind::Num(BigRational::from_integer(n)), span));
    }
    // decimal: digits [. digits] [e [+-] digits] suffix
    let cb = clean.as_bytes();
    let mut i = 0;
    while i < cb.len() && cb[i].is_ascii_digit() {
        i += 1;
    }
    let int_end = i;
    let mut frac = "";
    if i < cb.len() && cb[i] == b'.' {
        let st = i + 1;
        i = st;
        while i < cb.len() && cb[i].is_ascii_digit() {
            i += 1;
        }
        frac = &clean[st..i];
    }
    let mut exp: i64 = 0;
    if i < cb.len() && (cb[i] == b'e' || cb[i] == b'E') {
        let mut j = i + 1;
        if j < cb.len() && (cb[j] == b'+' || cb[j] == b'-') {
            j += 1;
        }
        let ds = j;
        while j < cb.len() && cb[j].is_ascii_digit() {
            j += 1;
        }
        if j > ds {
            exp = clean[i + 1..j].parse().map_err(|_| SynError {
                code: "E-LITERAL",
                msg: "exponent out of range".into(),
                span,
            })?;
            i = j;
        }
    }
    let num_text = &clean[..i];
    let suffix = &clean[i..];
    match suffix {
        "" => {
            let mant = BigInt::parse_bytes(format!("{}{}", &clean[..int_end], frac).as_bytes(), 10).unwrap();
            let scale = exp - frac.len() as i64;
            if scale.abs() > 100_000 {
                return err("E-LITERAL", span, "exponent out of range");
            }
            let ten = BigInt::from(10);
            let mut r = BigRational::from_integer(mant);
            let p = num_traits::pow(ten, scale.unsigned_abs() as usize);
            if scale >= 0 {
                r *= BigRational::from_integer(p);
            } else {
                r /= BigRational::from_integer(p);
            }
            Ok(mk(ExprKind::Num(r), span))
        }
        "f64" => match num_text.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(mk(ExprKind::F64(f), span)),
            _ => err("E-LITERAL-RANGE", span, "literal has no finite value in Float64"),
        },
        "f32" => match num_text.parse::<f32>() {
            Ok(f) if f.is_finite() => Ok(mk(ExprKind::F32(f), span)),
            _ => err("E-LITERAL-RANGE", span, "literal has no finite value in Float32"),
        },
        other => err("E-LITERAL", span, format!("unsupported literal suffix `{other}`")),
    }
}

pub(crate) fn unescape(s: &str, span: Span) -> R<String> {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('x') => {
                let h: String = it.by_ref().take(2).collect();
                let v = u8::from_str_radix(&h, 16)
                    .map_err(|_| SynError { code: "E-LITERAL", msg: "bad \\x escape".into(), span })?;
                out.push(v as char);
            }
            Some('u') => {
                it.next();
                let h: String = it.by_ref().take_while(|c| *c != '}').filter(|c| *c != '_').collect();
                let v = u32::from_str_radix(&h, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| SynError { code: "E-LITERAL", msg: "bad \\u escape".into(), span })?;
                out.push(v);
            }
            Some('\n') => {
                while matches!(it.peek(), Some(c) if c.is_whitespace()) {
                    it.next();
                }
            }
            _ => return err("E-LITERAL", span, "unknown escape in string"),
        }
    }
    Ok(out)
}

/// The names an expression mentions (free or not); used for the dependency graph of 4.2.
/// A file included `as name`: its statements become one statement binding `name` to the
/// map of the names they bind (those not starting with `_`). Other items stay at unit level.
pub fn as_module(items: Vec<Item>, name: &Name) -> Vec<Item> {
    let (mut stmts, mut out, mut entries) = (Vec::new(), Vec::new(), Vec::new());
    for item in items {
        match item {
            Item::Stmt(s) => {
                for n in s.binder.names() {
                    if !n.name.starts_with('_') {
                        entries.push(Entry::Kw { key: n.name.clone(), optional: false, value: mk(ExprKind::Name(n.name.clone()), n.span), span: n.span });
                    }
                }
                stmts.push(s);
            }
            other => out.push(other),
        }
    }
    let value = mk(ExprKind::Map { entries, rest: None }, name.span);
    let body = mk(ExprKind::Comp { stmts, value }, name.span);
    out.push(Item::Stmt(Rc::new(Stmt { attrs: vec![], operands: vec![body], binder: Binder::Name(name.clone()), span: name.span })));
    out
}

/// A type declared as data. `{:type (i > 5) :value i} -> Positive;` is a map with
/// placeholders: a name that stands alone as the value of an entry and is bound nowhere.
/// The statement declares four things:
///
/// * `__type_Positive`, the type itself: a function from a value to a `Bool`;
/// * `__make_Positive`, the data with `:type` in it, from the fields;
/// * `Positive`, the constructor: a function of the placeholders that requires the
///   `:type` condition to hold and gives the data;
/// * `__set_Positive`, the set of such values, which is what `Positive` means where a
///   type is expected.
pub fn as_constructor(st: &Stmt, unbound: &dyn Fn(&str) -> bool) -> Option<Vec<Rc<Stmt>>> {
    let (Binder::Name(name), [operand]) = (&st.binder, st.operands.as_slice()) else { return None };
    // `Name = (type = ..., value = i)`: the parentheses are only grouping
    let mut operand = operand;
    while let ExprKind::Comp { stmts, value } = &operand.kind {
        if !stmts.is_empty() {
            return None;
        }
        operand = value;
    }
    // `(fields): condition`: a predicate attached to the whole value. The fields are names
    // in it (`lo <= hi`), several conditions may be listed in parentheses, and a function
    // or a named predicate is asked of the value.
    let mut whole: Option<Expr> = None;
    if let ExprKind::Ascribe(inner, cond) = &operand.kind {
        if !matches!(inner.kind, ExprKind::Name(_)) {
            whole = Some(cond.clone());
            operand = inner;
            while let ExprKind::Comp { stmts, value } = &operand.kind {
                if !stmts.is_empty() {
                    return None;
                }
                operand = value;
            }
        }
    }
    // `(x: A, y: B)` alone: every field is open
    let lifted: Vec<Entry>;
    let entries: &Vec<Entry> = match &operand.kind {
        ExprKind::Map { entries, rest: None } => entries,
        // `(x: A)`: one open field
        ExprKind::Ascribe(x, t) => {
            let ExprKind::Name(n) = &x.kind else { return None };
            if !unbound(n) {
                return None;
            }
            lifted = vec![Entry::Typed { name: Name { name: n.clone(), span: x.span }, ty: t.clone() }];
            &lifted
        }
        ExprKind::Vector { elems, rest: None } if !elems.is_empty() => {
            let mut out = Vec::new();
            for e in elems {
                let ExprKind::Ascribe(x, t) = &e.kind else { return None };
                let ExprKind::Name(n) = &x.kind else { return None };
                if !unbound(n) {
                    return None;
                }
                out.push(Entry::Typed { name: Name { name: n.clone(), span: x.span }, ty: t.clone() });
            }
            lifted = out;
            &lifted
        }
        _ => return None,
    };
    let span = operand.span;
    // a placeholder: `name`, or `(name: Type)` to say what the field holds
    fn placeholder(e: &Expr) -> Option<(&String, Option<&Expr>, Span)> {
        match &e.kind {
            ExprKind::Name(n) => Some((n, None, e.span)),
            ExprKind::Ascribe(x, t) => match &x.kind {
                ExprKind::Name(n) => Some((n, Some(t), x.span)),
                _ => None,
            },
            ExprKind::Comp { stmts, value } if stmts.is_empty() => placeholder(value).filter(|p| p.1.is_some()),
            _ => None,
        }
    }
    let mut holes: Vec<(String, String, Span)> = Vec::new();
    let mut types: Vec<Option<Expr>> = Vec::new();
    let mut type_expr = None;
    for e in entries {
        // `name: Predicate` is an open field: the name is its own placeholder
        if let Entry::Typed { name: n, ty } = e {
            if !holes.iter().any(|h| h.1 == n.name) {
                holes.push((n.name.clone(), n.name.clone(), n.span));
                types.push(Some(ty.clone()));
            }
            continue;
        }
        let Entry::Kw { key, value, optional: false, .. } = e else { return None };
        match placeholder(value) {
            Some((n, t, sp)) if unbound(n) && key != "type" => {
                if !holes.iter().any(|h| &h.1 == n) {
                    holes.push((key.clone(), n.clone(), sp));
                    types.push(t.cloned());
                }
            }
            _ if key == "type" => type_expr = Some(value.clone()),
            _ => {}
        }
    }
    if holes.is_empty() {
        return None;
    }
    let nm = |s: &str, sp: Span| mk(ExprKind::Name(s.to_string()), sp);
    let stmt = |operands: Vec<Expr>, binder: &str, sp: Span, attrs: Vec<Attr>| {
        Rc::new(Stmt { attrs, operands, binder: Binder::Name(Name { name: binder.to_string(), span: sp }), span: sp })
    };
    let (t_name, make_name, set_name) = (format!("__type_{}", name.name), format!("__make_{}", name.name), format!("__set_{}", name.name));
    let mut type_expr = type_expr.unwrap_or_else(|| nm("true", span));
    if let Some(cond) = whole {
        let mut conds: Vec<Expr> = Vec::new();
        let mut c = &cond;
        while let ExprKind::Comp { stmts, value } = &c.kind {
            if !stmts.is_empty() {
                break;
            }
            c = value;
        }
        match &c.kind {
            ExprKind::Vector { elems, rest: None } => conds.extend(elems.iter().cloned()),
            _ => conds.push(cond.clone()),
        }
        for c in conds {
            let mut ns = Vec::new();
            mentioned_names(&c, &mut ns);
            let about_fields = ns.iter().any(|n| holes.iter().any(|h| &h.1 == n));
            // a condition written with the fields' names, or a predicate asked of the value
            let asked = if about_fields {
                mk(ExprKind::Comp { stmts: vec![], value: c.clone() }, c.span)
            } else {
                let fields = mk(
                    ExprKind::Map { entries: holes.iter().map(|h| Entry::Kw { key: h.0.clone(), optional: false, value: nm(&h.1, h.2), span: h.2 }).collect(), rest: None },
                    c.span,
                );
                mk(ExprKind::Call(mk(ExprKind::Comp { stmts: vec![], value: c.clone() }, c.span), vec![fields]), c.span)
            };
            type_expr = mk(ExprKind::Binary(BinOp::Both, mk(ExprKind::Comp { stmts: vec![], value: type_expr }, span), asked), span);
        }
    }
    // A field whose predicate mentions another field, as in `hi: Int32 & (_ >= lo)`,
    // cannot be checked on its own. Its predicate is asked of it as part of the type's
    // condition, and the part of it that stands alone is what the field holds.
    let depends = |t: &Expr| {
        let mut ns = Vec::new();
        mentioned_names(t, &mut ns);
        ns.iter().any(|n| holes.iter().any(|h| &h.1 == n))
    };
    for i in 0..holes.len() {
        let Some(t) = types[i].clone() else { continue };
        if !depends(&t) {
            continue;
        }
        let asked = mk(ExprKind::Call(mk(ExprKind::Comp { stmts: vec![], value: t.clone() }, t.span), vec![nm(&holes[i].1, holes[i].2)]), t.span);
        type_expr = mk(ExprKind::Binary(BinOp::Both, mk(ExprKind::Comp { stmts: vec![], value: type_expr }, span), asked), span);
        let mut base = t.clone();
        while let ExprKind::Binary(BinOp::Both, l, _) = &base.clone().kind {
            base = l.clone();
        }
        types[i] = if depends(&base) { None } else { Some(base) };
    }
    // `m -> :key -> placeholder;` for each placeholder
    let fields = || -> Vec<Rc<Stmt>> {
        // a block opens the map sent into it, so a placeholder named as its key is already bound
        holes.iter().filter(|(k, n, _)| k != n).map(|(k, n, sp)| stmt(vec![nm("__m", *sp), mk(ExprKind::Keyword(k.clone()), *sp)], n, *sp, vec![])).collect()
    };
    let block = |value: Expr| mk(ExprKind::Comp { stmts: fields(), value }, span);
    let kw = |key: &str, value: Expr, sp: Span| Entry::Kw { key: key.to_string(), optional: false, value, span: sp };
    // the data: every entry as written, with `:type` holding the type
    let mut worked: Vec<Rc<Stmt>> = Vec::new();
    let mut data = vec![kw("type", nm(&t_name, span), span)];
    for e in entries {
        if let Entry::Typed { name: n, .. } = e {
            data.push(kw(&n.name, nm(&n.name, n.span), n.span));
        }
        if let Entry::Kw { key, value, span: sp, .. } = e {
            if key != "type" {
                // a placeholder's field is the placeholder, without its type
                let value = match holes.iter().find(|h| &h.0 == key) {
                    Some(h) => nm(&h.1, h.2),
                    // any other field is a name of the block the map is built in, so that
                    // fields can be worked out from one another: `(r: T, area = r * r, big = area > 9)`
                    None if !matches!(&value.kind, ExprKind::Name(_)) && !holes.iter().any(|h| &h.1 == key) => {
                        worked.push(stmt(vec![value.clone()], key, *sp, vec![]));
                        nm(key, *sp)
                    }
                    None => value.clone(),
                };
                data.push(kw(key, value, *sp));
            }
        }
    }
    let field_map = |value: &dyn Fn(&(String, String, Span)) -> Expr| {
        mk(ExprKind::Map { entries: holes.iter().map(|h| kw(&h.0, value(h), h.2)).collect(), rest: None }, span)
    };
    // The constructor's inputs are untyped, so it is checked where it is used: there the
    // field types and the `:type` condition are obligations on the values given.
    let typed = |h: &(String, String, Span)| {
        let i = holes.iter().position(|x| x.0 == h.0).unwrap();
        match &types[i] {
            Some(t) => mk(ExprKind::Comp { stmts: vec![], value: mk(ExprKind::Ascribe(nm(&h.1, h.2), t.clone()), h.2) }, h.2),
            None => nm(&h.1, h.2),
        }
    };
    // listed in a group, so that each is a field still to be said whatever else has its name
    let head = mk(ExprKind::Comp { stmts: vec![], value: mk(ExprKind::Vector { elems: holes.iter().map(|h| nm(&h.1, h.2)).collect(), rest: None }, span) }, span);
    let made = mk(ExprKind::Call(nm(&make_name, span), vec![field_map(&typed)]), span);
    // the condition must hold: decided for known values, proven or tested for others
    let checked = mk(ExprKind::Call(nm("__require", span), vec![type_expr.clone(), mk(ExprKind::Str(name.name.clone()), name.span)]), name.span);
    let then = mk(ExprKind::Pipeline(vec![nm("__ok", span), mk(ExprKind::Comp { stmts: vec![], value: made }, span)]), span);
    let body = mk(ExprKind::Comp { stmts: vec![], value: mk(ExprKind::Pipeline(vec![checked, then]), span) }, span);
    let field_type = |h: &(String, String, Span)| {
        let i = holes.iter().position(|x| x.0 == h.0).unwrap();
        types[i].clone().unwrap_or_else(|| mk(ExprKind::Any, h.2))
    };
    // exactly these fields: `any: never` closes the record, so it has a fixed shape
    let mut set_entries: Vec<Entry> = holes.iter().map(|h| kw(&h.0, field_type(h), h.2)).collect();
    set_entries.push(Entry::Computed { key: mk(ExprKind::Any, span), value: mk(ExprKind::Never, span) });
    let set = mk(ExprKind::Where(mk(ExprKind::Map { entries: set_entries, rest: None }, span), nm(&t_name, span)), span);
    Some(vec![
        stmt(vec![nm("__m", span), block(type_expr.clone())], &t_name, span, vec![]),
        stmt(
            vec![nm("__m", span), {
                let mut stmts = fields();
                stmts.extend(worked);
                mk(ExprKind::Comp { stmts, value: mk(ExprKind::Map { entries: data, rest: None }, span) }, span)
            }],
            &make_name,
            span,
            vec![],
        ),
        Rc::new(Stmt { attrs: st.attrs.iter().map(|a| Attr { name: a.name.clone(), args: a.args.clone(), span: a.span }).collect(), operands: vec![head, body], binder: Binder::Name(name.clone()), span: st.span }),
        stmt(vec![set], &set_name, span, vec![]),
    ])
}

/// The names an expression binds inside itself: the inputs listed in parentheses before
/// `->`, the names bound in a block, and the names a pattern introduces.
pub fn inner_names(e: &Expr, out: &mut Vec<String>) {
    let each = |xs: &[&Expr], out: &mut Vec<String>| xs.iter().for_each(|x| inner_names(x, out));
    match &e.kind {
        ExprKind::Pipeline(ops) => {
            // `(a, b) -> ...` and `(a: T) -> ...`
            if let Some(ExprKind::Comp { stmts, value }) = ops.first().map(|o| &o.kind) {
                if stmts.is_empty() {
                    let listed: Vec<&Expr> = match &value.kind {
                        ExprKind::Vector { elems, rest: None } => elems.iter().collect(),
                        _ => vec![value],
                    };
                    let names: Vec<Option<&String>> = listed
                        .iter()
                        .map(|x| match &x.kind {
                            ExprKind::Name(n) => Some(n),
                            ExprKind::Ascribe(y, _) => match &y.kind {
                                ExprKind::Name(n) => Some(n),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect();
                    if names.iter().all(|n| n.is_some()) {
                        out.extend(names.into_iter().flatten().cloned());
                    }
                }
            }
            ops.iter().for_each(|o| inner_names(o, out));
        }
        ExprKind::Comp { stmts, value } => {
            for s in stmts {
                out.extend(s.binder.names().into_iter().map(|n| n.name.clone()));
                s.operands.iter().for_each(|o| inner_names(o, out));
            }
            inner_names(value, out);
        }
        ExprKind::Cases(arms) => {
            for a in arms.iter() {
                pat_names(&a.pat, out);
                a.guard.iter().for_each(|g| inner_names(g, out));
                inner_names(&a.body, out);
            }
        }
        ExprKind::Map { entries, rest } => {
            for en in entries {
                match en {
                    Entry::Kw { value, .. } => inner_names(value, out),
                    Entry::Typed { ty, .. } => inner_names(ty, out),
                    Entry::Computed { key, value } => each(&[key, value], out),
                }
            }
            rest.iter().for_each(|r| inner_names(r, out));
        }
        ExprKind::Vector { elems, rest } => {
            elems.iter().for_each(|x| inner_names(x, out));
            rest.iter().for_each(|r| inner_names(r, out));
        }
        ExprKind::If(a, b, c) => each(&[a, b, c], out),
        ExprKind::Unary(_, a) | ExprKind::Question(a) | ExprKind::Bang(a) | ExprKind::Singleton(a) => inner_names(a, out),
        ExprKind::Binary(_, a, b) | ExprKind::Ascribe(a, b) | ExprKind::FnType(a, b) | ExprKind::Where(a, b) => each(&[a, b], out),
        ExprKind::Call(f, args) => {
            inner_names(f, out);
            args.iter().for_each(|x| inner_names(x, out));
        }
        _ => {}
    }
}

/// The names that records written inside an expression give to their fields.
pub fn record_keys(e: &Expr, out: &mut Vec<String>) {
    let each = |xs: &[&Expr], out: &mut Vec<String>| xs.iter().for_each(|x| record_keys(x, out));
    match &e.kind {
        ExprKind::Map { entries, rest } => {
            for en in entries {
                match en {
                    Entry::Kw { key, value, .. } => {
                        out.push(key.clone());
                        record_keys(value, out);
                    }
                    Entry::Typed { ty, .. } => record_keys(ty, out),
                    Entry::Computed { key, value } => each(&[key, value], out),
                }
            }
            rest.iter().for_each(|r| record_keys(r, out));
        }
        ExprKind::Vector { elems, rest } => {
            elems.iter().for_each(|x| record_keys(x, out));
            rest.iter().for_each(|r| record_keys(r, out));
        }
        ExprKind::Comp { stmts, value } => {
            stmts.iter().for_each(|s| s.operands.iter().for_each(|o| record_keys(o, out)));
            record_keys(value, out);
        }
        ExprKind::Cases(arms) => arms.iter().for_each(|a| record_keys(&a.body, out)),
        ExprKind::Pipeline(ops) => ops.iter().for_each(|o| record_keys(o, out)),
        ExprKind::If(a, b, c) => each(&[a, b, c], out),
        ExprKind::Unary(_, a) | ExprKind::Question(a) | ExprKind::Bang(a) | ExprKind::Singleton(a) => record_keys(a, out),
        ExprKind::Binary(_, a, b) | ExprKind::Ascribe(a, b) | ExprKind::FnType(a, b) | ExprKind::Where(a, b) => each(&[a, b], out),
        ExprKind::Call(f, args) => {
            record_keys(f, out);
            args.iter().for_each(|x| record_keys(x, out));
        }
        _ => {}
    }
}

pub fn mentioned_names(e: &Expr, out: &mut Vec<String>) {
    match &e.kind {
        ExprKind::Name(n) => out.push(n.clone()),
        ExprKind::Vector { elems, rest } => {
            elems.iter().for_each(|x| mentioned_names(x, out));
            if let Some(r) = rest {
                mentioned_names(r, out)
            }
        }
        ExprKind::Map { entries, rest } => {
            for en in entries {
                match en {
                    Entry::Kw { value, .. } => mentioned_names(value, out),
                    Entry::Typed { name, ty } => {
                        out.push(name.name.clone());
                        mentioned_names(ty, out)
                    }
                    Entry::Computed { key, value } => {
                        mentioned_names(key, out);
                        mentioned_names(value, out)
                    }
                }
            }
            if let Some(r) = rest {
                mentioned_names(r, out)
            }
        }
        ExprKind::Comp { stmts, value } => {
            for s in stmts {
                s.operands.iter().for_each(|x| mentioned_names(x, out));
            }
            mentioned_names(value, out)
        }
        ExprKind::Cases(arms) => {
            for a in arms.iter() {
                pat_names(&a.pat, out);
                mentioned_names(&a.body, out)
            }
        }
        ExprKind::Pipeline(ops) => ops.iter().for_each(|x| mentioned_names(x, out)),
        ExprKind::If(a, b, c) => {
            mentioned_names(a, out);
            mentioned_names(b, out);
            mentioned_names(c, out)
        }
        ExprKind::Unary(_, a) | ExprKind::Question(a) | ExprKind::Bang(a) | ExprKind::Singleton(a) => {
            mentioned_names(a, out)
        }
        ExprKind::Binary(_, a, b) | ExprKind::Ascribe(a, b) | ExprKind::FnType(a, b) | ExprKind::Where(a, b) => {
            mentioned_names(a, out);
            mentioned_names(b, out)
        }
        ExprKind::Call(f, args) => {
            mentioned_names(f, out);
            args.iter().for_each(|x| mentioned_names(x, out))
        }
        _ => {}
    }
}

fn pat_names(p: &Pat, out: &mut Vec<String>) {
    match &p.kind {
        PatKind::Name(n) => out.push(n.clone()),
        PatKind::TagApp(n, p) => {
            out.push(n.name.clone());
            pat_names(p, out)
        }
        PatKind::Same(e) | PatKind::Lit(e) => mentioned_names(e, out),
        PatKind::Vec { elems, .. } => elems.iter().for_each(|x| pat_names(x, out)),
        PatKind::Map(es) => {
            for e in es {
                match e {
                    MapPatEntry::Kw(_, p, _) => pat_names(p, out),
                    MapPatEntry::Typed(_, t) => mentioned_names(t, out),
                }
            }
        }
        PatKind::Typed(p, t) => {
            pat_names(p, out);
            mentioned_names(t, out)
        }
        PatKind::Wild => {}
    }
}

pub fn rational_is_whole(r: &BigRational) -> bool {
    r.denom().is_one()
}

pub fn zero() -> BigRational {
    BigRational::zero()
}

// ---------------------------------------------------------------- canonical text
//
// The text of a piece of program with everything that does not change its meaning left
// out: positions, and (through `name`) the names of the things it refers to. Two pieces
// with the same canonical text, referring to the same things, are the same definition.

pub fn canon_expr(e: &Expr, name: &mut dyn FnMut(&str) -> String, out: &mut String) {
    use std::fmt::Write;
    let list = |xs: &[Expr], name: &mut dyn FnMut(&str) -> String, out: &mut String| {
        for x in xs {
            canon_expr(x, name, out);
            out.push(',');
        }
    };
    match &e.kind {
        // `here` is the one thing whose meaning is where it is written
        ExprKind::Name(n) if n == "here" => {
            let at = e.span.start();
            write!(out, "here@{}:{}", at.line, at.column).unwrap()
        }
        ExprKind::Name(n) => {
            let n = name(n);
            out.push_str(&n)
        }
        ExprKind::Num(r) => write!(out, "#{r}").unwrap(),
        ExprKind::F64(x) => write!(out, "#f64:{:x}", x.to_bits()).unwrap(),
        ExprKind::F32(x) => write!(out, "#f32:{:x}", x.to_bits()).unwrap(),
        ExprKind::Str(s) => write!(out, "{s:?}").unwrap(),
        ExprKind::Keyword(k) => write!(out, ":{k}").unwrap(),
        ExprKind::Vector { elems, rest } => {
            out.push('[');
            list(elems, name, out);
            if let Some(r) = rest {
                out.push_str("..");
                canon_expr(r, name, out);
            }
            out.push(']');
        }
        ExprKind::Map { entries, rest } => {
            out.push('{');
            for en in entries {
                match en {
                    Entry::Kw { key, optional, value, .. } => {
                        write!(out, ":{key}{} ", if *optional { "?" } else { "" }).unwrap();
                        canon_expr(value, name, out);
                    }
                    Entry::Typed { name: n, ty } => {
                        let n = name(&n.name);
                        write!(out, "{n}: ").unwrap();
                        canon_expr(ty, name, out);
                    }
                    Entry::Computed { key, value } => {
                        canon_expr(key, name, out);
                        out.push_str(" => ");
                        canon_expr(value, name, out);
                    }
                }
                out.push(',');
            }
            if let Some(r) = rest {
                out.push_str("..");
                canon_expr(r, name, out);
            }
            out.push('}');
        }
        ExprKind::Comp { stmts, value } => {
            out.push('(');
            for s in stmts {
                canon_stmt(s, name, out);
                out.push(';');
            }
            canon_expr(value, name, out);
            out.push(')');
        }
        ExprKind::Cases(arms) => {
            out.push_str("(cases ");
            canon_arms(arms, name, out);
            out.push(')');
        }
        ExprKind::Pipeline(ops) => {
            out.push_str("(|> ");
            list(ops, name, out);
            out.push(')');
        }
        ExprKind::If(a, b, c) => {
            out.push_str("(if ");
            list(&[a.clone(), b.clone(), c.clone()], name, out);
            out.push(')');
        }
        ExprKind::Unary(op, a) => {
            write!(out, "({op:?} ").unwrap();
            canon_expr(a, name, out);
            out.push(')');
        }
        ExprKind::Binary(op, a, b) => {
            write!(out, "({op:?} ").unwrap();
            list(&[a.clone(), b.clone()], name, out);
            out.push(')');
        }
        ExprKind::Question(a) | ExprKind::Bang(a) | ExprKind::Singleton(a) => {
            out.push_str(match &e.kind {
                ExprKind::Question(_) => "(? ",
                ExprKind::Bang(_) => "(! ",
                _ => "(= ",
            });
            canon_expr(a, name, out);
            out.push(')');
        }
        ExprKind::Ascribe(a, b) | ExprKind::FnType(a, b) | ExprKind::Where(a, b) => {
            out.push_str(match &e.kind {
                ExprKind::Ascribe(..) => "(: ",
                ExprKind::FnType(..) => "(fn ",
                _ => "(where ",
            });
            list(&[a.clone(), b.clone()], name, out);
            out.push(')');
        }
        ExprKind::Call(f, args) => {
            out.push_str("(call ");
            canon_expr(f, name, out);
            out.push(' ');
            list(args, name, out);
            out.push(')');
        }
        ExprKind::TypeKw => out.push_str("type"),
        ExprKind::Any => out.push_str("any"),
        ExprKind::Never => out.push_str("never"),
        ExprKind::Underscore => out.push('_'),
    }
}

pub fn canon_arms(arms: &[Arm], name: &mut dyn FnMut(&str) -> String, out: &mut String) {
    for a in arms {
        canon_pat(&a.pat, name, out);
        if let Some(g) = &a.guard {
            out.push_str(" if ");
            canon_expr(g, name, out);
        }
        out.push_str(" => ");
        canon_expr(&a.body, name, out);
        out.push(',');
    }
}

pub fn canon_stmt(s: &Stmt, name: &mut dyn FnMut(&str) -> String, out: &mut String) {
    for o in &s.operands {
        canon_expr(o, name, out);
        out.push_str(" -> ");
    }
    for n in s.binder.names() {
        out.push_str(&n.name);
        out.push(' ');
    }
}

pub fn canon_pat(p: &Pat, name: &mut dyn FnMut(&str) -> String, out: &mut String) {
    match &p.kind {
        PatKind::Wild => out.push('_'),
        PatKind::Name(n) => {
            let n = name(n);
            out.push_str(&n)
        }
        PatKind::TagApp(n, inner) => {
            let n = name(&n.name);
            out.push_str(&n);
            out.push('(');
            canon_pat(inner, name, out);
            out.push(')');
        }
        PatKind::Same(e) | PatKind::Lit(e) => {
            out.push_str(if matches!(p.kind, PatKind::Same(_)) { "(= " } else { "(lit " });
            canon_expr(e, name, out);
            out.push(')');
        }
        PatKind::Vec { elems, rest } => {
            out.push('[');
            for e in elems {
                canon_pat(e, name, out);
                out.push(',');
            }
            match rest {
                Some(Some(r)) => {
                    out.push_str("..");
                    out.push_str(&r.name)
                }
                Some(None) => out.push_str(".."),
                None => {}
            }
            out.push(']');
        }
        PatKind::Map(es) => {
            out.push('{');
            for e in es {
                match e {
                    MapPatEntry::Kw(k, p, _) => {
                        out.push(':');
                        out.push_str(k);
                        out.push(' ');
                        canon_pat(p, name, out);
                    }
                    MapPatEntry::Typed(n, t) => {
                        out.push_str(&n.name);
                        out.push_str(": ");
                        canon_expr(t, name, out);
                    }
                }
                out.push(',');
            }
            out.push('}');
        }
        PatKind::Typed(inner, t) => {
            out.push_str("(: ");
            canon_pat(inner, name, out);
            out.push(' ');
            canon_expr(t, name, out);
            out.push(')');
        }
    }
}

// ---------------------------------------------------------------- the converter
//
// Prints a program in the one current notation: `name = value` bindings, parentheses for
// tuples, maps, blocks and cases, `.name` for a field, `only(v)` for the set of one value.
// With `legacy` on, the parser also reads the forms this replaces, which is how programs
// written with them are converted.

thread_local! {
    static LEGACY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Read the superseded forms too (`[a b]`, `{:k v}`, `:k`, `=v`, `v -> name;`, `a::b`),
/// and leave holes as written. Only the converter turns this on.
pub fn set_legacy(on: bool) {
    LEGACY.with(|l| l.set(on));
}

pub fn legacy() -> bool {
    LEGACY.with(|l| l.get())
}

fn num_text(r: &BigRational) -> String {
    if rational_is_whole(r) {
        return r.numer().to_string();
    }
    // a terminating decimal is written as one; anything else as a division
    let mut d = r.denom().clone();
    let (two, five, ten) = (num_bigint::BigInt::from(2), num_bigint::BigInt::from(5), num_bigint::BigInt::from(10));
    let zero = num_bigint::BigInt::from(0);
    let (mut twos, mut fives) = (0usize, 0usize);
    while &d % &two == zero {
        d /= &two;
        twos += 1;
    }
    while &d % &five == zero {
        d /= &five;
        fives += 1;
    }
    if d != num_bigint::BigInt::from(1) {
        return format!("{} / {}", r.numer(), r.denom());
    }
    let places = twos.max(fives);
    let mut scale = num_bigint::BigInt::from(1);
    for _ in 0..places {
        scale *= &ten;
    }
    let n = (r.numer() * &scale) / r.denom();
    let neg = n < zero;
    let digits = if neg { (-n).to_string() } else { n.to_string() };
    let digits = format!("{digits:0>width$}", width = places + 1);
    let (int, frac) = digits.split_at(digits.len() - places);
    format!("{}{int}.{frac}", if neg { "-" } else { "" })
}

fn items_text(xs: &[String], rest: Option<String>) -> String {
    let mut parts: Vec<String> = xs.to_vec();
    if let Some(r) = rest {
        parts.push(format!("..{r}"));
    }
    if parts.len() == 1 && !parts[0].starts_with("..") && !parts[0].contains(" = ") {
        return format!("({},)", parts[0]);
    }
    format!("({})", parts.join(", "))
}

pub fn print_expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Name(n) => n.clone(),
        ExprKind::Num(r) => num_text(r),
        ExprKind::F64(x) => format!("{x:?}f64"),
        ExprKind::F32(x) => format!("{x:?}f32"),
        ExprKind::Str(s) => format!("{s:?}"),
        ExprKind::Keyword(k) => format!(".{k}"),
        ExprKind::Vector { elems, rest } => items_text(&elems.iter().map(print_expr).collect::<Vec<_>>(), rest.as_ref().map(print_expr)),
        ExprKind::Map { entries, rest } => {
            // a map of typed names is the inputs of a function: a tuple of them
            let typed = !entries.is_empty() && entries.iter().all(|e| matches!(e, Entry::Typed { .. }));
            let parts: Vec<String> = entries
                .iter()
                .map(|en| match en {
                    Entry::Kw { key, optional, value, .. } => format!("{key}{} = {}", if *optional { "?" } else { "" }, print_expr(value)),
                    Entry::Typed { name, ty } => format!("{}: {}", name.name, print_expr(ty)),
                    Entry::Computed { key, value } => format!("{} => {}", print_expr(key), print_expr(value)),
                })
                .collect();
            if typed && parts.len() == 1 && rest.is_none() {
                return format!("({})", parts[0]);
            }
            if parts.is_empty() && rest.is_none() {
                return "()".into();
            }
            let mut parts = parts;
            if let Some(r) = rest {
                parts.push(format!("..{}", print_expr(r)));
            }
            format!("({})", parts.join(", "))
        }
        ExprKind::Comp { stmts, value } => {
            if stmts.is_empty() && matches!(value.kind, ExprKind::Vector { .. } | ExprKind::Map { .. } | ExprKind::Cases(_)) {
                return print_expr(value);
            }
            if stmts.is_empty() {
                let inner = print_expr(value);
                let plain = inner.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
                if plain && inner.contains('.') && !inner.starts_with('.') {
                    return inner;
                }
            }
            let mut s = String::from("(");
            for st in stmts {
                s += &print_stmt(st);
                s += "; ";
            }
            s += &print_expr(value);
            s.push(')');
            s
        }
        ExprKind::Cases(arms) => {
            let parts: Vec<String> = arms
                .iter()
                .map(|a| {
                    let g = a.guard.as_ref().map(|g| format!(" if {}", print_expr(g))).unwrap_or_default();
                    format!("{}{g} => {}", print_pat(&a.pat), print_expr(&a.body))
                })
                .collect();
            format!("({})", parts.join(", "))
        }
        ExprKind::Pipeline(ops) => {
            // `p -> .x` reads better as `p.x`
            let mut out = String::new();
            let mut dotted = false;
            for (i, o) in ops.iter().enumerate() {
                match &o.kind {
                    ExprKind::Keyword(k) if i > 0 && dotted => {
                        out.push('.');
                        out.push_str(k);
                    }
                    _ => {
                        if i > 0 {
                            out.push_str(" -> ");
                        }
                        out.push_str(&print_expr(o));
                        dotted = i == 0 && matches!(o.kind, ExprKind::Name(_) | ExprKind::Call(..)) && !matches!(&o.kind, ExprKind::Name(n) if n.starts_with('_'));
                    }
                }
            }
            out
        }
        ExprKind::If(c, a, b) => format!("if {} then {} else {}", print_expr(c), print_expr(a), print_expr(b)),
        ExprKind::Unary(op, a) => match op {
            UnOp::Neg => format!("-{}", print_expr(a)),
            UnOp::Not => format!("!{}", print_expr(a)),
            UnOp::Static => format!("static {}", print_expr(a)),
        },
        ExprKind::Binary(op, a, b) => {
            let sym = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
                BinOp::Rem => "%",
                BinOp::Eq => "==",
                BinOp::Ne => "!=",
                BinOp::Lt => "<",
                BinOp::Le => "<=",
                BinOp::Gt => ">",
                BinOp::Ge => ">=",
                BinOp::And => "&",
                BinOp::Or => "|",
                BinOp::Union => "|",
                BinOp::Both => "&",
            };
            // the earlier `|` bound tighter than comparisons and arithmetic did not: keep
            // what it grouped
            let side = |x: &Expr| {
                let s = print_expr(x);
                let loose = matches!(x.kind, ExprKind::Binary(BinOp::Union | BinOp::Both, ..));
                if loose && !matches!(op, BinOp::Union | BinOp::Both | BinOp::Or | BinOp::And) { format!("({s})") } else { s }
            };
            format!("{} {sym} {}", side(a), side(b))
        }
        ExprKind::Question(a) => format!("{}?", print_expr(a)),
        ExprKind::Bang(a) => format!("{}!", print_expr(a)),
        ExprKind::Singleton(a) => format!("only({})", print_expr(a)),
        ExprKind::Ascribe(a, t) => format!("{}: {}", print_expr(a), print_expr(t)),
        ExprKind::Call(f, args) => {
            // one map of named values is written as named inputs: `f(x = 1, y = 2)`
            if let [one] = args.as_slice() {
                let one = match &one.kind {
                    ExprKind::Comp { stmts, value } if stmts.is_empty() => value,
                    _ => one,
                };
                if let ExprKind::Map { entries, rest: None } = &one.kind {
                    if !entries.is_empty() && entries.iter().all(|e| matches!(e, Entry::Kw { optional: false, .. })) {
                        let inner = print_expr(one);
                        return format!("{}{}", print_expr(f), inner);
                    }
                }
            }
            format!("{}({})", print_expr(f), args.iter().map(print_expr).collect::<Vec<_>>().join(", "))
        }
        ExprKind::FnType(a, b) => format!("fn {} => {}", print_expr(a), print_expr(b)),
        ExprKind::Where(a, b) => {
            let (l, r) = (print_expr(a), print_expr(b));
            let l = if matches!(a.kind, ExprKind::Binary(..)) { format!("({l})") } else { l };
            format!("{l} & ({r})")
        }
        ExprKind::TypeKw => "type".into(),
        ExprKind::Any => "any".into(),
        ExprKind::Never => "never".into(),
        ExprKind::Underscore => "_".into(),
    }
}

pub fn print_pat(p: &Pat) -> String {
    match &p.kind {
        PatKind::Wild => "_".into(),
        PatKind::Name(n) => n.clone(),
        PatKind::TagApp(n, inner) => format!("{}({})", n.name, print_pat(inner)),
        PatKind::Same(e) => match &e.kind {
            ExprKind::Name(n) => format!("_: only({n})"),
            _ => format!("_: only({})", print_expr(e)),
        },
        PatKind::Lit(e) => print_expr(e),
        PatKind::Vec { elems, rest } => {
            let rest = rest.as_ref().map(|r| r.as_ref().map(|n| n.name.clone()).unwrap_or_default());
            items_text(&elems.iter().map(print_pat).collect::<Vec<_>>(), rest)
        }
        PatKind::Map(es) => {
            let parts: Vec<String> = es
                .iter()
                .map(|e| match e {
                    MapPatEntry::Kw(k, p, _) => format!("{k} = {}", print_pat(p)),
                    MapPatEntry::Typed(n, t) => format!("{0} = {0}: {1}", n.name, print_expr(t)),
                })
                .collect();
            format!("({})", parts.join(", "))
        }
        PatKind::Typed(inner, t) => format!("{}: {}", print_pat(inner), print_expr(t)),
    }
}

fn print_attrs(attrs: &[Attr]) -> String {
    attrs.iter().map(|a| if a.args.is_empty() { format!("#[{}] ", a.name) } else { format!("#[{}({})] ", a.name, a.args) }).collect()
}

pub fn print_stmt(s: &Stmt) -> String {
    let binder = match &s.binder {
        Binder::Name(n) => n.name.clone(),
        Binder::Vec(ns) => format!("({})", ns.iter().map(|n| n.name.clone()).collect::<Vec<_>>().join(", ")),
    };
    let body = s.operands.iter().map(print_expr).collect::<Vec<_>>().join(" -> ");
    format!("{}{binder} = {body}", print_attrs(&s.attrs))
}

/// Each item of a unit with the line it started on, in the current notation.
pub fn print_unit(u: &Unit) -> Vec<(usize, String)> {
    let path = |p: &Option<TokenStream>| p.as_ref().map(|p| format!(" = {}", p.to_string().replace(' ', ""))).unwrap_or_default();
    u.items
        .iter()
        .map(|item| match item {
            Item::Tag(t) => {
                let payload = t.payload.as_ref().map(|p| format!(" {}", print_expr(p))).unwrap_or_default();
                let impls = t.impls.as_ref().map(|p| format!(" impl {}", print_expr(p))).unwrap_or_default();
                (t.name.span.start().line, format!("{}tag {}{payload}{impls};", print_attrs(&t.attrs), t.name.name))
            }
            Item::ExternType { name, path: p } => (name.span.start().line, format!("extern type {}{};", name.name, path(p))),
            Item::ExternFn { name, ty, path: p } => (name.span.start().line, format!("extern {}: {}{};", name.name, print_expr(ty), path(p))),
            Item::Include { path, span, as_name } => {
                (span.start().line, format!("include {path:?}{};", as_name.as_ref().map(|n| format!(" as {}", n.name)).unwrap_or_default()))
            }
            Item::Impl { ty, impls } => {
                let t = print_expr(ty);
                let t = if matches!(ty.kind, ExprKind::Name(_)) { t } else { format!("({t})") };
                (ty.span.start().line, format!("impl {t} {};", print_expr(impls)))
            }
            Item::Export { attrs, name, as_name } => (
                name.span.start().line,
                format!("{}export {}{};", print_attrs(attrs), name.name, as_name.as_ref().map(|n| format!(" as {}", n.name)).unwrap_or_default()),
            ),
            Item::Stmt(s) => (s.span.start().line, format!("{};", print_stmt(s))),
        })
        .collect()
}
