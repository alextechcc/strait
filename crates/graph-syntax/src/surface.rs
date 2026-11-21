//! The notation programs are written in. Everything is a statement `pattern: pattern`:
//! the left is narrowed to fit the right. There are two structures, lists `[ ]` and
//! structs `{ }`, and `match` to test what a value fits. Nothing is called.
//!
//! The parser builds the same tree as the core notation in `lib.rs` (which the built-in
//! library is still written in), so the rest of the compiler reads one tree.

use super::*;

/// Words of this notation that cannot be names.
pub const WORDS: &[&str] = &["match", "and", "or", "not", "export", "include", "extern", "tag", "as", "fn", "any", "never", "_"];

/// The name the two statements about one name are joined under: `a: Int32; a: 3;`.
pub const BOTH: &str = "__both";
/// `left: right` where the left is not a name: the left must fit the right.
pub const FITS: &str = "__fits";

thread_local! {
    static FRESH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn fresh(prefix: &str) -> String {
    let id = FRESH.with(|c| c.replace(c.get() + 1));
    format!("{prefix}{id}")
}

fn name_expr(n: &str, span: Span) -> Expr {
    mk(ExprKind::Name(n.to_string()), span)
}

fn call(f: &str, args: Vec<Expr>, span: Span) -> Expr {
    mk(ExprKind::Call(name_expr(f, span), args), span)
}

fn group(e: Expr) -> Expr {
    let span = e.span;
    mk(ExprKind::Comp { stmts: vec![], value: e }, span)
}

/// What stands on the left of `:`.
enum Left {
    Name(Name),
    Names(Vec<Name>),
    Fields(Vec<(String, Name)>),
    /// Anything else: a condition, as in `lo <= hi: true`.
    Value(Expr),
}

fn left_of(e: &Expr) -> Left {
    let as_name = |x: &Expr| match &x.kind {
        ExprKind::Name(n) => Some(Name { name: n.clone(), span: x.span }),
        _ => None,
    };
    match &e.kind {
        ExprKind::Name(n) => Left::Name(Name { name: n.clone(), span: e.span }),
        ExprKind::Vector { elems, rest: None } if !elems.is_empty() && elems.iter().all(|x| as_name(x).is_some()) => {
            Left::Names(elems.iter().filter_map(as_name).collect())
        }
        ExprKind::Map { entries, rest: None } if !entries.is_empty() => {
            let mut out = Vec::new();
            for en in entries {
                match en {
                    Entry::Kw { key, value, .. } => match as_name(value) {
                        Some(n) => out.push((key.clone(), n)),
                        None => return Left::Value(e.clone()),
                    },
                    _ => return Left::Value(e.clone()),
                }
            }
            Left::Fields(out)
        }
        _ => Left::Value(e.clone()),
    }
}

fn one_stmt(attrs: Vec<Attr>, name: Name, value: Expr, span: Span) -> Rc<Stmt> {
    Rc::new(Stmt { attrs, operands: vec![value], binder: Binder::Name(name), span })
}

fn copy_attrs(attrs: &[Attr]) -> Vec<Attr> {
    attrs.iter().map(|a| Attr { name: a.name.clone(), args: a.args.clone(), span: a.span }).collect()
}

/// Two statements about one name are one statement that both hold.
fn join_same_names(stmts: Vec<Rc<Stmt>>) -> Vec<Rc<Stmt>> {
    let mut out: Vec<Rc<Stmt>> = Vec::new();
    for s in stmts {
        let at = match &s.binder {
            Binder::Name(n) => out.iter().position(|o| matches!(&o.binder, Binder::Name(m) if m.name == n.name)),
            _ => None,
        };
        match at {
            Some(i) => {
                let old = out[i].clone();
                let Binder::Name(n) = &old.binder else { unreachable!() };
                let mut attrs = copy_attrs(&old.attrs);
                attrs.extend(copy_attrs(&s.attrs));
                let both = call(BOTH, vec![old.operands[0].clone(), s.operands[0].clone()], old.span);
                out[i] = one_stmt(attrs, n.clone(), both, old.span);
            }
            None => out.push(s),
        }
    }
    out
}

pub fn parse_unit(ts: TokenStream) -> R<Unit> {
    take_holes(0);
    let mut p = Parser::new(ts, Span::call_site());
    let mut items = Vec::new();
    let mut stmts: Vec<Rc<Stmt>> = Vec::new();
    while !p.at_end() {
        match p.s_item()? {
            Item::Stmt(s) => stmts.push(s),
            other => items.push(other),
        }
        // a statement may have been several: taking a list or a struct apart
        stmts.append(&mut p.extra);
        if !p.eat_punct(';') {
            return err("E-SYNTAX", p.span(), "expected `;` after a statement");
        }
    }
    items.extend(join_same_names(stmts).into_iter().map(Item::Stmt));
    Ok(Unit { items })
}

pub fn parse_expr(ts: TokenStream) -> R<Expr> {
    take_holes(0);
    let mut p = Parser::new(ts, Span::call_site());
    let e = p.s_expr()?;
    if !p.at_end() {
        return err("E-SYNTAX", p.span(), "unexpected tokens after the expression");
    }
    Ok(e)
}

impl Parser {
    fn s_is_word(&self, w: &str) -> bool {
        self.is_word(w)
    }

    fn s_name(&mut self) -> R<Name> {
        match self.peek() {
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                let span = i.span();
                if WORDS.contains(&s.as_str()) {
                    return err("E-SYNTAX", span, format!("`{s}` is a word of the language and cannot be a name"));
                }
                self.pos += 1;
                Ok(Name { name: s.strip_prefix("r#").unwrap_or(&s).to_string(), span })
            }
            _ => err("E-SYNTAX", self.span(), "expected a name"),
        }
    }

    fn s_item(&mut self) -> R<Item> {
        let attrs = self.attrs()?;
        if self.eat_word("tag") {
            let name = self.s_name()?;
            let payload = if self.punct_at(0, ';') { None } else { Some(self.s_expr()?) };
            return Ok(Item::Tag(TagDecl { attrs, name, payload, impls: None }));
        }
        if self.eat_word("extern") {
            if self.is_word("type") {
                self.pos += 1;
                let name = self.s_name()?;
                let path = self.rust_path()?;
                return Ok(Item::ExternType { name, path });
            }
            // a Rust function: `extern name: fn (A, B) => C = path;`. Its type is written
            // as Rust would have it, and it is used like any library entry, by `of`.
            let name = self.s_name()?;
            if !self.eat_punct(':') {
                return err("E-SYNTAX", self.span(), "expected `:` and the type of the Rust function");
            }
            if !self.eat_word("fn") {
                return err("E-SYNTAX", self.span(), "expected `fn (A, B) => C`");
            }
            let span = self.span();
            // `(A, B)` is the list of what the Rust function takes
            let input = if self.peek_group(Delimiter::Parenthesis) {
                let (ts, open, close) = self.take_group();
                let mut sub = Parser::new(ts, close);
                let list = sub.s_list(open)?;
                match &list.kind {
                    ExprKind::Vector { elems, rest: None } if elems.len() == 1 => elems[0].clone(),
                    _ => list,
                }
            } else {
                self.s_postfix()?
            };
            if !self.eat_op2('=', '>') {
                return err("E-SYNTAX", self.span(), "expected `=>` and the type of the result");
            }
            let result = self.s_postfix()?;
            let ty = mk(ExprKind::FnType(input, result), span);
            let path = self.rust_path()?;
            return Ok(Item::ExternFn { name, ty, path });
        }
        if self.is_word("include") {
            let span = self.span();
            self.pos += 1;
            let e = self.s_primary()?;
            let as_name = if self.eat_word("as") { Some(self.s_name()?) } else { None };
            return match &e.kind {
                ExprKind::Str(s) => Ok(Item::Include { path: s.clone(), span, as_name }),
                _ => err("E-SYNTAX", e.span, "expected the name of a file, in quotes, after `include`"),
            };
        }
        if self.eat_word("export") {
            let name = self.s_name()?;
            let as_name = if self.eat_word("as") {
                match self.peek() {
                    Some(TokenTree::Ident(i)) => {
                        let n = Name { name: i.to_string(), span: i.span() };
                        self.pos += 1;
                        Some(n)
                    }
                    _ => return err("E-SYNTAX", self.span(), "expected a name after `as`"),
                }
            } else {
                None
            };
            return Ok(Item::Export { attrs, name, as_name });
        }
        let mut stmts = self.s_statement(attrs)?;
        let first = stmts.remove(0);
        self.extra = stmts;
        Ok(Item::Stmt(first))
    }

    /// `left: right`, or the same written value first, `right -> name`. Taking a list or
    /// a struct apart gives one statement for each name.
    fn s_statement(&mut self, attrs: Vec<Attr>) -> R<Vec<Rc<Stmt>>> {
        let span = self.span();
        if let (Some(TokenTree::Ident(_)), true) = (self.peek(), self.binds_at(1)) {
            return err("E-SYNTAX", span, "a name is given its value with `:`, as in `name: value`; `=` is not used");
        }
        let left = self.s_expr()?;
        if self.eat_op2('-', '>') {
            let name = self.s_name()?;
            return Ok(vec![one_stmt(attrs, name, left, span)]);
        }
        if !self.op1(':', &[':']) {
            return err("E-SYNTAX", self.span(), "expected `:`; a statement is `name: value`");
        }
        self.pos += 1;
        let right = self.s_expr()?;
        Ok(match left_of(&left) {
            Left::Name(n) => vec![one_stmt(attrs, n, right, span)],
            Left::Names(ns) => vec![Rc::new(Stmt { attrs, operands: vec![right], binder: Binder::Vec(ns), span })],
            Left::Fields(fs) => {
                let whole = Name { name: fresh("__apart"), span };
                let mut out = vec![one_stmt(attrs, whole.clone(), right, span)];
                for (key, n) in fs {
                    let read = group(mk(ExprKind::Pipeline(vec![name_expr(&whole.name, n.span), mk(ExprKind::Keyword(key), n.span)]), n.span));
                    out.push(one_stmt(vec![], n.clone(), read, n.span));
                }
                out
            }
            Left::Value(l) => {
                let cond = fits(l, right);
                let check = call("__require", vec![cond, mk(ExprKind::Str("this statement".into()), span)], span);
                vec![one_stmt(attrs, Name { name: fresh("__holds"), span }, check, span)]
            }
        })
    }

    pub(crate) fn s_expr(&mut self) -> R<Expr> {
        let mut l = self.s_and()?;
        while self.s_is_word("or") {
            let span = self.span();
            self.pos += 1;
            let r = self.s_and()?;
            l = mk(ExprKind::Binary(BinOp::Or, l, r), span);
        }
        Ok(l)
    }

    fn s_and(&mut self) -> R<Expr> {
        let mut l = self.s_not()?;
        while self.s_is_word("and") {
            let span = self.span();
            self.pos += 1;
            let r = self.s_not()?;
            l = mk(ExprKind::Binary(BinOp::And, l, r), span);
        }
        Ok(l)
    }

    fn s_not(&mut self) -> R<Expr> {
        if self.s_is_word("not") {
            let span = self.span();
            self.pos += 1;
            let e = self.s_not()?;
            return Ok(mk(ExprKind::Unary(UnOp::Not, e), span));
        }
        self.s_union()
    }

    // `a | b`: the set of either. `a & b`: the set of what is in both.
    fn s_union(&mut self) -> R<Expr> {
        let mut l = self.s_inter()?;
        loop {
            let span = self.span();
            if self.op2('|', '|') {
                return err("E-SYNTAX", span, "`||` is not used; write `or` for two Bools, and `|` for a set of either");
            }
            if !self.punct_at(0, '|') {
                break;
            }
            self.pos += 1;
            let r = self.s_inter()?;
            l = mk(ExprKind::Binary(BinOp::Union, l, r), span);
        }
        Ok(l)
    }

    fn s_inter(&mut self) -> R<Expr> {
        let mut l = self.s_cmp(false)?;
        loop {
            let span = self.span();
            if self.op2('&', '&') {
                return err("E-SYNTAX", span, "`&&` is not used; write `and` for two Bools, and `&` for what is in both sets");
            }
            if !self.punct_at(0, '&') {
                break;
            }
            self.pos += 1;
            let r = self.s_cmp(true)?;
            l = mk(ExprKind::Binary(BinOp::Both, l, r), span);
        }
        Ok(l)
    }

    /// A comparison, or a bound: `> 0` is the set of everything greater than zero. After
    /// `&` a bound is the bare test, so that `Int & > 0` is `Int` with that test.
    fn s_cmp(&mut self, after_both: bool) -> R<Expr> {
        if let Some((op, n)) = self.cmp_op() {
            let span = self.span();
            self.pos += n;
            let r = self.s_add()?;
            let h = fresh(HOLE_PREFIX);
            let test = lambda(vec![(h.clone(), span)], mk(ExprKind::Binary(op, name_expr(&h, span), r), span));
            return Ok(if after_both { test } else { mk(ExprKind::Where(mk(ExprKind::Any, span), test), span) });
        }
        let l = self.s_add()?;
        if let Some((op, n)) = self.cmp_op() {
            let span = self.span();
            self.pos += n;
            let r = self.s_add()?;
            if self.cmp_op().is_some() {
                return err("E-SYNTAX", self.span(), "comparisons do not chain; use `and`");
            }
            return Ok(mk(ExprKind::Binary(op, l, r), span));
        }
        Ok(l)
    }

    fn s_add(&mut self) -> R<Expr> {
        let mut l = self.s_mul()?;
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
            let r = self.s_mul()?;
            l = mk(ExprKind::Binary(op, l, r), span);
        }
        Ok(l)
    }

    fn s_mul(&mut self) -> R<Expr> {
        let mut l = self.s_unary()?;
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
            let r = self.s_unary()?;
            l = mk(ExprKind::Binary(op, l, r), span);
        }
        Ok(l)
    }

    fn s_unary(&mut self) -> R<Expr> {
        let span = self.span();
        if self.op1('-', &['>']) {
            self.pos += 1;
            let e = self.s_unary()?;
            return Ok(mk(ExprKind::Unary(UnOp::Neg, e), span));
        }
        if self.op1('!', &['=']) {
            return err("E-SYNTAX", span, "`!` is not used; write `not`");
        }
        self.s_postfix()
    }

    /// `value.name` reads a field; `list.0` reads a position.
    fn s_postfix(&mut self) -> R<Expr> {
        let mut e = self.s_primary()?;
        loop {
            if let Some(i) = self.field_at() {
                let span = e.span;
                self.pos += 2;
                let key = mk(ExprKind::Keyword(i.to_string()), i.span());
                e = group(mk(ExprKind::Pipeline(vec![e, key]), span));
                continue;
            }
            if self.punct_at(0, '.') && !self.op2('.', '.') {
                if let Some(TokenTree::Literal(l)) = self.toks.get(self.pos + 1).cloned() {
                    if let Ok(n) = l.to_string().parse::<i64>() {
                        let span = l.span();
                        self.pos += 2;
                        e = mk(ExprKind::Call(e, vec![mk(ExprKind::Num(BigRational::from_integer(n.into())), span)]), span);
                        continue;
                    }
                }
            }
            if self.peek_group(Delimiter::Parenthesis) {
                return err("E-SYNTAX", self.span(), "nothing is called. To use a struct, make a new one that includes it and says more: `{ field: value, ..it }`, then read the field you want");
            }
            break;
        }
        Ok(e)
    }

    fn s_primary(&mut self) -> R<Expr> {
        let span = self.span();
        match self.peek().cloned() {
            None => err("E-SYNTAX", span, "unexpected end; expected a value"),
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                match s.as_str() {
                    "_" | "any" => {
                        self.pos += 1;
                        Ok(mk(ExprKind::Any, span))
                    }
                    "never" => {
                        self.pos += 1;
                        Ok(mk(ExprKind::Never, span))
                    }
                    "match" => {
                        self.pos += 1;
                        self.s_match(span)
                    }
                    "if" => err("E-SYNTAX", span, "`if` is not used; write `match condition { true => a, false => b }`"),
                    w if WORDS.contains(&w) => err("E-SYNTAX", span, format!("unexpected `{w}`: it is a word of the language, and not a name")),
                    _ => {
                        self.pos += 1;
                        Ok(name_expr(s.strip_prefix("r#").unwrap_or(&s), span))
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
            Some(TokenTree::Punct(p)) => err("E-SYNTAX", span, format!("unexpected `{}`", p.as_char())),
            Some(TokenTree::Group(g)) => {
                if g.delimiter() == Delimiter::Brace && self.no_brace {
                    return err("E-SYNTAX", span, "a struct written here needs parentheses around it");
                }
                self.pos += 1;
                let mut sub = Parser::new(g.stream(), g.span_close());
                match g.delimiter() {
                    Delimiter::Parenthesis | Delimiter::None => {
                        if sub.at_end() {
                            return err("E-SYNTAX", span, "empty parentheses; the empty list is `[]`");
                        }
                        let e = sub.s_expr()?;
                        if sub.punct_at(0, ',') {
                            return err("E-SYNTAX", sub.span(), "parentheses only group; a list is `[a, b]` and a struct is `{ x: a, y: b }`");
                        }
                        if !sub.at_end() {
                            return err("E-SYNTAX", sub.span(), "unexpected tokens inside the parentheses");
                        }
                        Ok(group(e))
                    }
                    Delimiter::Bracket => sub.s_list(span),
                    Delimiter::Brace => sub.s_struct(span),
                }
            }
        }
    }

    /// `[a, b, c]`, `[first, ..rest]`, and `[..T]` for any number of `T`.
    fn s_list(&mut self, span: Span) -> R<Expr> {
        let (mut elems, mut rest) = (Vec::new(), None);
        while !self.at_end() {
            if self.eat_op2('.', '.') {
                rest = Some(if self.at_end() || self.punct_at(0, ',') { mk(ExprKind::Any, span) } else { self.s_expr()? });
                self.eat_punct(',');
                if !self.at_end() {
                    return err("E-SYNTAX", self.span(), "`..` comes last");
                }
                break;
            }
            elems.push(self.s_expr()?);
            if !self.at_end() && !self.eat_punct(',') {
                return err("E-SYNTAX", self.span(), "expected `,`");
            }
        }
        Ok(mk(ExprKind::Vector { elems, rest }, span))
    }

    /// `{ name: value, ..included }`. A field said twice is both statements; a statement
    /// whose left is not a name is a condition on the struct.
    fn s_struct(&mut self, span: Span) -> R<Expr> {
        let mut fields: Vec<(Name, Expr)> = Vec::new();
        let mut conds: Vec<Expr> = Vec::new();
        let mut rest = None;
        while !self.at_end() {
            if self.eat_op2('.', '.') {
                rest = Some(if self.at_end() || self.punct_at(0, ',') { mk(ExprKind::Any, span) } else { self.s_expr()? });
                self.eat_punct(',');
                if !self.at_end() {
                    return err("E-SYNTAX", self.span(), "`..` comes last");
                }
                break;
            }
            if let (Some(TokenTree::Ident(_)), true) = (self.peek(), self.binds_at(1)) {
                return err("E-SYNTAX", self.span(), "a field is written `name: value`; `=` is not used");
            }
            let left = self.s_expr()?;
            if !self.op1(':', &[':']) {
                return err("E-SYNTAX", self.span(), "expected `:`; a field is `name: value`");
            }
            self.pos += 1;
            let right = self.s_expr()?;
            match left_of(&left) {
                Left::Name(n) => match fields.iter_mut().find(|f| f.0.name == n.name) {
                    Some(f) => f.1 = call(BOTH, vec![f.1.clone(), right], n.span),
                    None => fields.push((n, right)),
                },
                _ => conds.push(fits(left, right)),
            }
            if !self.at_end() && !self.eat_punct(',') {
                return err("E-SYNTAX", self.span(), "expected `,` between fields");
            }
        }
        let entries = fields.into_iter().map(|(n, v)| Entry::Kw { key: n.name, optional: false, value: v, span: n.span }).collect();
        let map = mk(ExprKind::Map { entries, rest }, span);
        if conds.is_empty() {
            return Ok(map);
        }
        // conditions ride on the struct as the core notation writes them: `(fields): (c, d)`
        Ok(mk(ExprKind::Ascribe(map, mk(ExprKind::Vector { elems: conds, rest: None }, span)), span))
    }

    /// `match value { pattern => result, ... }`. The arms are not tried in order: no two
    /// may fit the same value, and `_` is taken when no other arm fits.
    fn s_match(&mut self, span: Span) -> R<Expr> {
        let saved = self.no_brace;
        self.no_brace = true;
        let subject = self.s_expr();
        self.no_brace = saved;
        let subject = subject?;
        if !self.peek_group(Delimiter::Brace) {
            return err("E-SYNTAX", self.span(), "expected `{` and the arms of the match");
        }
        let (ts, _, close) = self.take_group();
        let mut sub = Parser::new(ts, close);
        let mut arms: Vec<(Expr, Expr)> = Vec::new();
        while !sub.at_end() {
            let pat = sub.s_expr()?;
            if !sub.eat_op2('=', '>') {
                return err("E-SYNTAX", sub.span(), "expected `=>` after the pattern");
            }
            let body = sub.s_expr()?;
            arms.push((pat, body));
            if !sub.at_end() && !sub.eat_punct(',') {
                return err("E-SYNTAX", sub.span(), "expected `,` between arms");
            }
        }
        if arms.is_empty() {
            return err("E-SYNTAX", span, "a match needs at least one arm");
        }
        // `_` is the default: it is read last, wherever it is written
        let is_default = |e: &Expr| matches!(e.kind, ExprKind::Any);
        if arms.iter().filter(|a| is_default(&a.0)).count() > 1 {
            return err("E-SYNTAX", span, "a match has one `_` arm at most");
        }
        arms.sort_by_key(|a| is_default(&a.0));
        // a test of a Bool
        let named = |e: &Expr, w: &str| matches!(&e.kind, ExprKind::Name(n) if n == w);
        if arms.len() == 2 {
            let (a, b) = (&arms[0], &arms[1]);
            let pick = if named(&a.0, "true") && (named(&b.0, "false") || is_default(&b.0)) {
                Some((a.1.clone(), b.1.clone()))
            } else if named(&a.0, "false") && (named(&b.0, "true") || is_default(&b.0)) {
                Some((b.1.clone(), a.1.clone()))
            } else {
                None
            };
            if let Some((yes, no)) = pick {
                return Ok(mk(ExprKind::If(subject, yes, no), span));
            }
        }
        let mut out = Vec::new();
        for (p, body) in arms {
            out.push(Arm { pat: pattern_of(&p)?, guard: None, body, strict: true });
        }
        Ok(group(mk(ExprKind::Pipeline(vec![subject, mk(ExprKind::Cases(Rc::new(out)), span)]), span)))
    }
}

/// `left: right` as a test. `: true` is the left itself.
fn fits(left: Expr, right: Expr) -> Expr {
    if matches!(&right.kind, ExprKind::Name(n) if n == "true") {
        return left;
    }
    let span = left.span;
    call(FITS, vec![left, right], span)
}

/// A pattern is written as the set it stands for. This reads which parts of it take a
/// value apart and name the pieces, and leaves the rest as a set to test against.
pub fn pattern_of(e: &Expr) -> R<Pat> {
    let span = e.span;
    let pat = |kind| Ok(Pat { kind, span });
    match &e.kind {
        ExprKind::Any => pat(PatKind::Wild),
        ExprKind::Name(n) => pat(PatKind::Name(n.clone())),
        ExprKind::Num(_) | ExprKind::F64(_) | ExprKind::F32(_) | ExprKind::Str(_) | ExprKind::Keyword(_) => pat(PatKind::Lit(e.clone())),
        ExprKind::Unary(UnOp::Neg, x) if matches!(x.kind, ExprKind::Num(_) | ExprKind::F64(_) | ExprKind::F32(_)) => pat(PatKind::Lit(e.clone())),
        ExprKind::Comp { stmts, value } if stmts.is_empty() && matches!(value.kind, ExprKind::Any | ExprKind::Name(_) | ExprKind::Vector { .. } | ExprKind::Map { .. }) => {
            pattern_of(value)
        }
        ExprKind::Vector { elems, rest } => {
            let rest = match rest {
                None => None,
                Some(r) => match &r.kind {
                    ExprKind::Any => Some(None),
                    ExprKind::Name(n) => Some(Some(Name { name: n.clone(), span: r.span })),
                    _ => return err("E-SYNTAX", r.span, "after `..` in a pattern comes a name for the rest, or nothing"),
                },
            };
            let elems = elems.iter().map(pattern_of).collect::<R<Vec<Pat>>>()?;
            pat(PatKind::Vec { elems, rest })
        }
        ExprKind::Map { entries, rest } => {
            // `{ of: p, ..Tag }`: a tagged value, and what it carries
            if let (Some(r), [Entry::Kw { key, value, .. }]) = (rest, entries.as_slice()) {
                if let (ExprKind::Name(tag), "of") = (&r.kind, key.as_str()) {
                    return pat(PatKind::TagApp(Name { name: tag.clone(), span: r.span }, Box::new(pattern_of(value)?)));
                }
            }
            if let Some(r) = rest {
                if !matches!(r.kind, ExprKind::Any) {
                    return pat(PatKind::Typed(Box::new(Pat { kind: PatKind::Wild, span }), e.clone()));
                }
            }
            let mut out = Vec::new();
            for en in entries {
                match en {
                    Entry::Kw { key, value, span, .. } => out.push(MapPatEntry::Kw(key.clone(), pattern_of(value)?, *span)),
                    _ => return err("E-SYNTAX", span, "a field of a pattern is `name: pattern`"),
                }
            }
            pat(PatKind::Map(out))
        }
        // `n & > 5`, `n & Int32 & > 5`: a name for the value, and the sets it must be in
        ExprKind::Binary(BinOp::Both, ..) if leftmost_name(e).is_some() => {
            let (n, nspan, rest) = leftmost_name(e).unwrap();
            pat(PatKind::Typed(Box::new(Pat { kind: PatKind::Name(n), span: nspan }), rest))
        }
        // anything else is a set: the arm fits what is in it
        _ => pat(PatKind::Typed(Box::new(Pat { kind: PatKind::Wild, span }), e.clone())),
    }
}

/// The right of `&` was read as a bare test; alone it is a set.
fn as_set(e: &Expr) -> Expr {
    match &e.kind {
        ExprKind::Pipeline(ops) if matches!(&ops[0].kind, ExprKind::Name(n) if n.starts_with(HOLE_PREFIX)) => {
            mk(ExprKind::Where(mk(ExprKind::Any, e.span), e.clone()), e.span)
        }
        _ => e.clone(),
    }
}

/// `n & A & B` as the name `n` and the set `A & B`.
fn leftmost_name(e: &Expr) -> Option<(String, Span, Expr)> {
    let ExprKind::Binary(BinOp::Both, l, r) = &e.kind else { return None };
    match &l.kind {
        ExprKind::Name(n) => Some((n.clone(), l.span, as_set(r))),
        ExprKind::Binary(BinOp::Both, ..) => {
            let (n, span, rest) = leftmost_name(l)?;
            Some((n, span, mk(ExprKind::Binary(BinOp::Both, rest, r.clone()), e.span)))
        }
        _ => None,
    }
}
