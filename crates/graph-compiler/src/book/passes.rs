//! The postlude's passes asked from Rust (`DESIGN_OPTIMIZER.md` §3): a pass is a part of
//! `postlude` (`graphlang.graph`) that a generator narrows with what it asks about (a
//! definition's settings, the facts it found) and reads `value` of: the choices it obeys.
//! A pass may also give `warnings` (`[PassWarning; _]`: a code, the path of what it is about,
//! a message, what to do), which the compiler tells at that path's line, as any other
//! warning (a `// silence: W-…` comment there silences it).
//!
//! The lowering asks with the evaluator it compiled the program with (`Ev::pass_answer`);
//! the event generator, which reads the program as written, asks through a `Postlude`: the
//! program made without being checked (its names worked out only when a pass reads them,
//! through `main`), the facts given as a text of the language.

use super::eval::{Ev, Source, R};
use super::events::Data;
use super::val::{Piece, StructV, V};
use super::{BookProgram, Checks};
use crate::value::Value;
use crate::Error;
use graph_syntax::book as ast;
use proc_macro2::Span;

/// A warning a pass gave (`PassWarning` in the postlude).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassWarning {
    /// Its code: one of the compiler's warnings (`silence::WARNINGS`).
    pub code: &'static str,
    /// The path of what it is about: a field (`["log", "lines"]`) or a setting
    /// (`["Report", "build", "parallel"]`).
    pub at: Vec<String>,
    pub message: String,
    pub help: String,
}

impl PassWarning {
    /// The warning, told at `at`.
    pub fn error(&self, at: Span) -> Error {
        Error::new(self.code, at, self.message.clone()).with_help(self.help.clone())
    }
}

impl Ev {
    /// `(postlude.{part}: { …given })`: its `value`, and its `warnings` when it gives any,
    /// read in the library's own scope.
    pub(crate) fn pass_answer(&mut self, part: &str, given: Vec<(String, V)>, span: Span) -> R<(V, Vec<PassWarning>)> {
        let e = ast::parse_expr_str(&format!("postlude.{part}")).map_err(|e| Error::new(e.code, span, e.message.clone()))?;
        let env = self.lib_env.clone();
        let saved = self.save();
        let r = (|| {
            let p = self.eval(&e, &env)?;
            let pieces: Vec<Piece> = given.into_iter().map(|(name, val)| Piece::Given { name: graph_syntax::book::Sym::from(name), val }).collect();
            let given = V::Struct(StructV::new(pieces, None, &self.made));
            let m = self.meet(p, given, span)?;
            self.answer_of(part, m, span)
        })();
        self.restore(saved);
        r
    }

    /// `(postlude.{part}: {given})`, the facts written as a value of the language (`{
    /// readers: [ … ] }`): its `value` as data, and its warnings.
    pub(crate) fn pass_answer_text(&mut self, part: &str, given: &str, span: Span) -> R<(Data, Vec<PassWarning>)> {
        let text = format!("(postlude.{part}: {given})");
        let e = ast::parse_expr_str(&text).map_err(|e| Error::new(e.code, span, format!("the facts given to `postlude.{part}` do not read: {}", e.message)))?;
        // (the evaluator knows a literal by where its tree is: the tree lives as long as the
        // evaluator, as a host's asked expressions do)
        let e = std::rc::Rc::new(e);
        self.pass_givens.push(e.clone());
        let env = self.lib_env.clone();
        let saved = self.save();
        let r = (|| {
            let m = self.eval(&e, &env)?;
            let (v, w) = self.answer_of(part, m, span)?;
            Ok((super::events::data_of(self, v, 0)?, w))
        })();
        self.restore(saved);
        r
    }

    /// A fact handed to a pass, written as a value of the language (`{ back: [1, 2], other:
    /// false, from: 0 }`), worked out in the library's own scope.
    pub(crate) fn fact_value(&mut self, text: &str, span: Span) -> R<V> {
        let e = ast::parse_expr_str(text).map_err(|e| Error::new(e.code, span, format!("a fact given to a pass does not read: {}", e.message)))?;
        // (the evaluator knows a literal by where its tree is: kept as long as the evaluator)
        let e = std::rc::Rc::new(e);
        self.pass_givens.push(e.clone());
        let env = self.lib_env.clone();
        self.eval(&e, &env)
    }

    /// The `value` and `warnings` of a pass narrowed with what it is asked about.
    fn answer_of(&mut self, part: &str, m: V, span: Span) -> R<(V, Vec<PassWarning>)> {
        let v = self.get_field(m.clone(), "value", span)?;
        let v = self.need(v, span)?;
        let mut warnings = Vec::new();
        let has = matches!(&m, V::Struct(sv) if sv.has("warnings"));
        if has {
            let ws = self.get_field(m, "warnings", span)?;
            let ws = self.need(ws, span)?;
            for w in self.list_items(&ws, span)?.unwrap_or_default() {
                warnings.push(self.pass_warning(part, w, span)?);
            }
        }
        Ok((v, warnings))
    }

    fn pass_warning(&mut self, part: &str, w: V, span: Span) -> R<PassWarning> {
        let bad = |why: String| Error::new("E-POSTLUDE", span, format!("`postlude.{part}` gives a warning that {why}"));
        let text = |ev: &mut Ev, f: &str| -> R<String> {
            let x = ev.get_field(w.clone(), f, span)?;
            let x = ev.need(x, span)?;
            match ev.as_text(x, span)? {
                V::Val(Value::Str(s)) => Ok(s.to_string()),
                other => Err(bad(format!("has a `{f}` of `{}`, not a text", ev.set_text(&other, 0)))),
            }
        };
        let code = text(self, "code")?;
        let message = text(self, "message")?;
        let help = text(self, "help")?;
        let at = self.get_field(w.clone(), "at", span)?;
        let at = self.need(at, span)?;
        let mut path = Vec::new();
        for x in self.list_items(&at, span)?.unwrap_or_default() {
            let x = self.need(x, span)?;
            match self.as_text(x, span)? {
                V::Val(Value::Str(s)) => path.push(s.to_string()),
                other => return Err(bad(format!("is at `{}`, not a path of names", self.set_text(&other, 0)))),
            }
        }
        // (a warning the compiler gives is one the book lists: `silence::WARNINGS`)
        let Some(&(code, _)) = super::silence::WARNINGS.iter().find(|(c, _)| *c == code) else {
            return Err(bad(format!("the compiler does not give, `{code}` (it is not among `silence::WARNINGS`)")));
        };
        Ok(PassWarning { code, at: path, message, help })
    }

    /// Where the program says what `path` is about: the path at the top of a file that says
    /// it (`Report.build.parallel: Parallel;`), else the field the path leads to in the
    /// braces of the name's statements, as far as they write it.
    pub(crate) fn span_of_path(&mut self, path: &[String]) -> Option<Span> {
        let first = path.first()?;
        for c in &self.conds {
            if let Some((root, fields)) = c.condition_path() {
                if &root.name == first && fields.len() + 1 == path.len() && fields.iter().zip(&path[1..]).all(|(f, p)| &f.name == p) {
                    return Some(c.left.span());
                }
            }
        }
        let i = *self.by_name.get(first.as_str())?;
        let mut best = None;
        for s in &self.defs[i].sources {
            let (Source::Stmt(st) | Source::Pat(st)) = s;
            let at = field_in(&st.right, &path[1..]).unwrap_or_else(|| st.left.span());
            if best.is_none() {
                best = Some(at);
            }
            if field_in(&st.right, &path[1..]).is_some() {
                return Some(at);
            }
        }
        best
    }

    /// The program's `passes` names only passes (`postlude.unknown_passes`): a name that is
    /// none is `E-SETTING`, at the line that says it.
    pub(crate) fn check_passes(&mut self, span: Span) -> R<()> {
        let e = ast::parse_expr_str("postlude.unknown_passes").map_err(|e| Error::new(e.code, span, e.message.clone()))?;
        let env = self.lib_env.clone();
        let saved = self.save();
        let r = (|| {
            let v = self.eval(&e, &env)?;
            let v = self.need(v, span)?;
            let mut out = Vec::new();
            for x in self.list_items(&v, span)?.unwrap_or_default() {
                let x = self.need(x, span)?;
                if let V::Val(Value::Str(s)) = self.as_text(x, span)? {
                    out.push(s.to_string());
                }
            }
            Ok(out)
        })();
        self.restore(saved);
        let unknown = r?;
        if let Some(name) = unknown.first() {
            let at = self.span_of_path(&["passes".to_string(), name.clone()]).unwrap_or(span);
            return Err(Error::new("E-SETTING", at, format!("`passes.{name}` names no pass: the passes a program may switch or tune are `kept`, `parallel` and `inlining`"))
                .with_because("`passes` says, for a pass of the postlude, `false` to switch it off or a struct of its own settings")
                .with_help("name one of `kept`, `parallel`, `inlining`"));
        }
        Ok(())
    }

    /// A pass's warnings as the compiler's, each at the line its path says.
    pub(crate) fn pass_warnings(&mut self, ws: &[PassWarning], fallback: Span) -> Vec<Error> {
        ws.iter().map(|w| { let at = self.span_of_path(&w.at).unwrap_or(fallback); w.error(at) }).collect()
    }
}

/// The place of the field `path` leads to inside `e` (`{ lines: … }`, through narrowings and
/// nested braces), when `e` writes it.
fn field_in(e: &ast::Expr, path: &[String]) -> Option<Span> {
    let first = path.first()?;
    let mut found: Option<Span> = None;
    e.each(&mut |x| {
        if found.is_some() {
            return;
        }
        if let ast::ExprKind::Struct { entries } = &x.kind {
            for en in entries {
                if let ast::Entry::Statement(s) = en {
                    if s.left.as_name().is_some_and(|n| &n.name == first) {
                        found = Some(field_in(&s.right, &path[1..]).unwrap_or_else(|| s.left.span()));
                        return;
                    }
                }
            }
        }
    });
    found
}

/// Where the program says what `path` is about, read from its text (as written, its
/// `include`s read in place): the path at the top of a file that says it, else the field it
/// leads to in the braces of the name's statement.
pub fn span_of_path(program: &ast::Program, path: &[String]) -> Option<Span> {
    fn items_of<'p>(items: &'p [ast::Item], out: &mut Vec<&'p ast::Statement>) {
        for it in items {
            match it {
                ast::Item::Statement(s) => out.push(s),
                ast::Item::Scope(sc) => items_of(&sc.items, out),
                _ => {}
            }
        }
    }
    let first = path.first()?;
    let mut stmts = Vec::new();
    items_of(&program.items, &mut stmts);
    for st in &stmts {
        if let Some((root, fields)) = st.condition_path() {
            if &root.name == first && fields.len() + 1 == path.len() && fields.iter().zip(&path[1..]).all(|(f, p)| &f.name == p) {
                return Some(st.left.span());
            }
        }
    }
    let mut best = None;
    for st in stmts.iter().filter(|s| s.left.as_name().is_some_and(|n| &n.name == first)) {
        if let Some(at) = field_in(&st.right, &path[1..]) {
            return Some(at);
        }
        best = best.or(Some(st.left.span()));
    }
    best
}

/// A program's postlude, for a generator that reads the program as written: the program made
/// with nothing checked (its names worked out when a pass reads them, through `main`).
pub struct Postlude {
    bp: BookProgram,
}

impl Postlude {
    /// The postlude of `program` (its `include`s read in place already, as the event
    /// generator reads it).
    pub fn new(program: &ast::Program) -> Result<Postlude, Error> {
        let bp = super::compile_parsed_checking(program, None, super::include::Files::Refused, false, Checks::None, |_| Ok(()))?;
        bp.ev.borrow_mut().check_passes(Span::call_site())?;
        Ok(Postlude { bp })
    }

    /// `(postlude.{part}: {given})`, the facts written as a value of the language: its
    /// `value`, as data, and its warnings.
    pub fn ask(&self, part: &str, given: &str) -> Result<(Data, Vec<PassWarning>), Error> {
        let mut ev = self.bp.ev.borrow_mut();
        ev.pass_answer_text(part, given, Span::call_site())
    }
}

/// A text as the language writes it (`"a \"b\""`), for facts given as text.
pub fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
