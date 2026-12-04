//! Warnings read from the program as written, before anything is worked out.
//!
//! - `W-RANGE-MEMBER`: `[e..]` in a pattern is a list of one member, which is in the range
//!   `e..` (from `e` up, with no end), and most likely meant `[e, ..]`, a list of one member
//!   or more (book: Lists, "Taking apart"). The warning says what it is and gives the comma.

use super::eval::{Ev, Meaning, Source};
use super::val::{Env, Root};
use super::Error;
use graph_syntax::book as ast;

impl Ev {
    /// `W-VALUE-READ` (OPEN_QUESTIONS 157): `(D: { … }).value`, where `D` is a definition of the
    /// program (or of a file it includes) that writes `value` and other fields, narrowed in place
    /// with its inputs and read for its answer by the name `value`. A computation is a rule read
    /// at its inputs (`D[{ … }]`) or a member of the value it is about (139). Not for an event
    /// handler, whose `value` is its state, nor for the language's own reads (a literal's maker).
    pub(crate) fn lint_value_read(&mut self, base: &ast::Expr, env: &Env) {
        if self.making_literal > 0 || matches!(env.root, Root::Library | Root::Other) {
            return;
        }
        let ast::ExprKind::Binary { left, .. } = &base.kind else { return };
        let ast::ExprKind::Name(n) = &left.kind else { return };
        let mut narrowed = None;
        let Meaning::Def { i, .. } = self.meaning_narrowed(n, env, 0, &mut narrowed) else { return };
        if narrowed.is_some() || self.defs[i].lib {
            return;
        }
        // (the fields its braces write, along the chain of `:`s of each statement)
        let mut written: Vec<String> = Vec::new();
        let def = self.defs[i].clone();
        for s in def.sources.iter() {
            let Source::Stmt(st) = s else { continue };
            braces_written(&st.right, &mut written);
        }
        if !written.iter().any(|f| f == "value") || written.len() < 2 {
            return;
        }
        // (an event handler's `value` is its state, not an answer worked out from its inputs)
        if let Some(&h) = self.lib_by_name.get("EventHandler") {
            let (dv, hv) = (self.name_value(i), self.name_value(h));
            if let (Ok(dv), Ok(hv)) = (dv, hv) {
                self.lenient += 1;
                let handler = self.includes(&dv, &hv);
                self.lenient -= 1;
                if handler.unwrap_or(false) {
                    return;
                }
            }
        }
        let inputs: Vec<&String> = written.iter().filter(|f| *f != "value").collect();
        let key = inputs.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", ");
        self.warn(
            Error::new(
                "W-VALUE-READ",
                base.span,
                format!("`{0}` is narrowed with what it is given here and read for its `value`: a computation is a rule read at its inputs", n.name),
            )
            .with_because("a struct narrowed in place and read for a field named `value` is the form question 139 replaced (OPEN_QUESTIONS 157)")
            .with_help(format!("write `{0}[{{ {key} }}]: …` (what `value` was) and read `{0}[{{ … }}]`, or a member of the value it is about", n.name)),
        );
    }
}

/// The names of the fields written by the braces of `e`, a chain of `:`s.
fn braces_written(e: &ast::Expr, out: &mut Vec<String>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
            braces_written(left, out);
            braces_written(right, out);
        }
        ast::ExprKind::Struct { entries } => {
            for en in entries {
                if let ast::Entry::Statement(st) = en {
                    if let Some(n) = st.left.as_name() {
                        if !out.iter().any(|f| f == n.name.as_str()) {
                            out.push(n.name.to_string());
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// The warnings of the program's items, those of the files it includes too.
pub(crate) fn lint(items: &[ast::Item]) -> Vec<Error> {
    let mut out = Vec::new();
    for it in items {
        match it {
            ast::Item::Statement(st) => statement(st, &mut out),
            ast::Item::Scope(s) => out.extend(lint(&s.items)),
            _ => {}
        }
    }
    out
}

fn statement(st: &ast::Statement, out: &mut Vec<Error>) {
    if let ast::Left::Pattern(p) = &st.left {
        pattern(p, out);
    }
    let mut each = |e: &ast::Expr| match &e.kind {
        ast::ExprKind::Is { pattern: p, .. } => pattern(p, out),
        ast::ExprKind::Match { arms, .. } => arms.iter().for_each(|a| pattern(&a.pattern, out)),
        ast::ExprKind::ListFor(f) | ast::ExprKind::StructFor(f) => {
            for c in &f.clauses {
                pattern(&c.pattern, out);
            }
        }
        ast::ExprKind::Struct { entries } => {
            for en in entries {
                if let ast::Entry::Statement(st) = en {
                    let ast::Left::Pattern(p) = &st.left else { continue };
                    pattern(p, out);
                }
            }
        }
        _ => {}
    };
    st.right.each(&mut each);
    // (the expressions of the left: a set a pattern names may hold a `match` of its own)
    if let ast::Left::Pattern(p) = &st.left {
        p.each_expr(&mut each);
    }
}

/// The lints of one pattern and the patterns inside it.
fn pattern(p: &ast::Pattern, out: &mut Vec<Error>) {
    match &p.kind {
        ast::PatternKind::List { items, rest } => {
            for m in items {
                member(m, out);
                pattern(m, out);
            }
            if let Some(r) = rest {
                pattern(r, out);
            }
        }
        ast::PatternKind::Seq { parts } => {
            for part in parts {
                if let ast::Part::One(m) = part {
                    member(m, out);
                }
                pattern(part.inner(), out);
            }
        }
        ast::PatternKind::Within { pattern: inner, .. } => pattern(inner, out),
        ast::PatternKind::Struct { fields } => fields.iter().for_each(|f| pattern(&f.pattern, out)),
        ast::PatternKind::Name(_) | ast::PatternKind::Any | ast::PatternKind::Test(_) => {}
    }
}

/// A member of a list pattern that is a range with no end, `e..`.
fn member(m: &ast::Pattern, out: &mut Vec<Error>) {
    let ast::PatternKind::Test(e) = &m.kind else { return };
    let ast::ExprKind::Range { from, to: None } = &e.kind else { return };
    out.push(
        Error::new(
            "W-RANGE-MEMBER",
            e.span,
            format!("`{from}..` here is one member, in the range from `{from}` up, not `{from}` and the rest of the list"),
        )
        .with_because("`..` straight after a member is a range: `[e..]` is a list of one member, at least `e`")
        .with_help(format!("for the first member and any rest, write a comma: `{from}, ..`; for one member in the range, `_: {from}..`"))
        .with_fix(graph_syntax::Fix {
            at: e.span,
            text: format!("{from}, .."),
            insert: false,
            remove_comma: false,
        }),
    );
}
