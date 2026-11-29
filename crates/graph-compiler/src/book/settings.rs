//! A definition's settings: how it is made, never what it means (book, "What the compiler
//! makes"; DESIGN_OPTIMIZER.md section 5; OPEN_QUESTIONS 79, 117).
//!
//! The fields the postlude names (`postlude.properties`, `["build"]` in `graphlang.graph`) are
//! said to the compiler. A definition's `build` is a struct of such settings: `visible` (Rust
//! sees it), `rust` (the Rust type that keeps its values), `memoize`, `parallel`. Each is read
//! by a part of the postlude (`postlude.visible`, `postlude.rust`, `postlude.keeping`,
//! `postlude.parallel`), given the definition's settings and nothing else of the program.
//!
//! A definition's settings are found in two places, which combine as pieces of one value do:
//!
//! - **its own `build`**, when its value is a struct that has one, written in its braces
//!   (`App: { …, build: { memoize: Memoized } }`): a field like any other, so a struct made by
//!   narrowing `App` has it too (question 115, (a));
//! - **the paths at the top of a file that say them**: `X.build.…: v` for a name `X` the file
//!   sees, its own, an included file's or the library's. Such a path is said about the name,
//!   in the file's table of settings (question 117, (a)), not about its values: it narrows
//!   nothing and is not checked as a condition on them. So it reads the same for a struct, a
//!   set that is not a struct (`Count: in 0..=99`) and a name of an included file
//!   (`initial_current`), and a name made from `App` (`try: App: { n: 2 }`) does not get
//!   `App`'s: what Rust sees, and how a definition is made, are said of that definition.
//!
//! So `graph!`, `cargo graph lint` and `cargo graph run` read the same settings, wherever a
//! program says them.

use super::eval::{err, Ev, R};
use super::val::*;
use graph_syntax::book as ast;
use proc_macro2::Span;

/// A name Rust sees (`build.visible: true`), as the lowering found it: where it is said, and
/// the Rust type that keeps its values when `build.rust` names one.
#[derive(Debug, Clone)]
pub struct Visible {
    /// The name, at the place that says Rust sees it (the path's first name, or the
    /// definition's name).
    pub name: ast::Name,
    /// `build.rust`: the Rust type that keeps its values (its store), as Rust writes it.
    pub path: Option<ast::RustPath>,
}

/// The Rust type a text of `build.rust` names (`"graph_std::PoolVec<u16, 8>"`), at the place
/// of that text.
pub fn rust_path(text: &str, span: Span) -> Result<ast::RustPath, super::Error> {
    let tokens: proc_macro2::TokenStream = text.parse().map_err(|_| {
        super::Error::new("E-SETTING", span, format!("`build.rust` is `{text:?}`, which is not a Rust type"))
    })?;
    let tokens = respan(tokens, span);
    Ok(ast::RustPath { text: tokens.to_string(), tokens, span })
}

/// The tokens, each at `span` (so an error Rust gives about the type points at the setting).
fn respan(ts: proc_macro2::TokenStream, span: Span) -> proc_macro2::TokenStream {
    use proc_macro2::{Group, TokenTree};
    ts.into_iter()
        .map(|t| match t {
            TokenTree::Group(g) => {
                let mut n = Group::new(g.delimiter(), respan(g.stream(), span));
                n.set_span(span);
                TokenTree::Group(n)
            }
            mut t => {
                t.set_span(span);
                t
            }
        })
        .collect()
}

impl Ev {
    /// The fields the postlude names as settings (`postlude.properties`), read once.
    /// (They are read from the library's text, `library::library_properties`, so that a
    /// name's own definition can be told apart from its settings while it is worked out.)
    pub(crate) fn setting_fields(&mut self) -> Vec<String> {
        if let Some(s) = &self.setting_fields {
            return s.clone();
        }
        let s = super::library::library_properties();
        self.setting_fields = Some(s.clone());
        s
    }

    /// The definition a name written at the top of the file of `scope` means: one of the
    /// file's own, of a file it includes, or the library's.
    pub(crate) fn def_seen(&self, name: &str, scope: usize) -> Option<usize> {
        if scope == 0 {
            return self.by_name.get(name).copied();
        }
        self.scope_seen
            .get(scope)
            .and_then(|s| s.get(name))
            .or_else(|| self.lib_by_name.get(name))
            .copied()
    }

    /// Whether the condition `ci` at the top of a file says a setting (`X.build.…: v`, a path
    /// from a name the file sees through a field the postlude names): the definition it is
    /// about.
    pub(crate) fn setting_said(&mut self, ci: usize) -> Option<usize> {
        let c = self.conds[ci].clone();
        let (root, fields) = c.condition_path()?;
        let f = fields.first()?;
        if !self.setting_fields().contains(&f.name) {
            return None;
        }
        self.def_seen(&root.name, self.cond_scopes[ci])
    }

    /// The settings of definition `i` under the field `field` (`build`): a struct, `{}` when
    /// nothing says any. Its own `build`, when its value is a struct with one, met with what
    /// the paths at the top of a file say of it (the module's doc). A path that says
    /// otherwise than the others is told as a condition that does not hold.
    pub(crate) fn settings_of(&mut self, i: usize, field: &str) -> R<V> {
        let mut acc = V::Struct(StructV::new(vec![], None, &self.made));
        // (a library name's own settings are the library's to read, `library::rust_types`;
        // what a program says of one is read below)
        if !self.defs[i].lib {
            let saved = self.save();
            let v = self.name_value(i);
            let own = match v {
                Ok(V::Struct(sv)) if sv.has(field) => self.field(&sv, field, Span::call_site()).map(Some),
                Ok(_) => Ok(None),
                Err(e) => Err(e),
            };
            self.restore(saved);
            if let Some(b) = own? {
                acc = b;
            }
        }
        for ci in 0..self.conds.len() {
            if self.setting_said(ci) != Some(i) {
                continue;
            }
            let c = self.conds[ci].clone();
            let Some((_, fields)) = c.condition_path() else { continue };
            if fields[0].name != field {
                continue;
            }
            let file = self.scope_envs[self.cond_scopes[ci]].clone();
            let saved = self.save();
            let x = self.eval(&c.right, &file).and_then(|x| self.need(x, c.right.span));
            self.restore(saved);
            let mut piece = x?;
            for g in fields[1..].iter().rev() {
                piece = V::Struct(StructV::new(
                    vec![Piece::Given { name: g.name.clone(), val: piece }],
                    None,
                    &self.made,
                ));
            }
            let met = self.meet(acc.clone(), piece, c.span)?;
            if met.is_never() || (fields.len() > 1 && self.leaves_setting_empty(&met, &fields[1..])) {
                let name = self.defs[i].name.clone();
                let path: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
                let at = format!("{name}.{}", path.join("."));
                let was = self.setting_at(&acc, &fields[1..]).and_then(|v| self.short_value(&v));
                let why = match was {
                    Some(w) => format!(": `{at}` is `{w}`, but it needs to be in the set {}", super::eval::quoted(&c.right)),
                    None => format!(": `{at}` says otherwise elsewhere"),
                };
                return err(
                    "E-NEVER",
                    c.span,
                    format!("the condition `{}` does not hold{why}", super::condition_text(&c)),
                );
            }
            acc = met;
        }
        Ok(acc)
    }

    /// The value at `path` of the settings `v`, as far as `v` says it.
    fn setting_at(&mut self, v: &V, path: &[&ast::Name]) -> Option<V> {
        let mut at = v.clone();
        for f in path {
            let V::Struct(sv) = &at else { return None };
            if !sv.has(&f.name) {
                return None;
            }
            let saved = self.save();
            let x = self.field(sv, &f.name, Span::call_site());
            self.restore(saved);
            at = x.ok()?;
        }
        Some(at)
    }

    /// Whether the settings `v` have no value at `path` (a setting two paths say apart).
    fn leaves_setting_empty(&mut self, v: &V, path: &[&ast::Name]) -> bool {
        self.setting_at(v, path).is_some_and(|x| x.is_never())
    }

    /// The postlude's answer for definition `i`: `(postlude.{part}: { build: <its settings>
    /// }).value`, read in the library's own scope.
    pub(crate) fn postlude_choice(&mut self, part: &str, i: usize, span: Span) -> R<V> {
        let fields = self.setting_fields();
        let field = fields.first().cloned().unwrap_or_else(|| "build".to_string());
        let build = self.settings_of(i, &field)?;
        self.postlude_given(part, &field, build, span)
    }

    /// `(postlude.{part}: { {field}: build }).value`.
    pub(crate) fn postlude_given(&mut self, part: &str, field: &str, build: V, span: Span) -> R<V> {
        let e = ast::parse_expr_str(&format!("postlude.{part}"))
            .map_err(|e| super::Error::new(e.code, span, e.message))?;
        let env = self.lib_env.clone();
        let saved = self.save();
        let r = (|| {
            let p = self.eval(&e, &env)?;
            let given = V::Struct(StructV::new(
                vec![Piece::Given { name: field.to_string(), val: build }],
                None,
                &self.made,
            ));
            let m = self.meet(p, given, span)?;
            let v = self.get_field(m, "value", span)?;
            self.need(v, span)
        })();
        self.restore(saved);
        r
    }

    /// The names of the program Rust sees (`postlude.visible` of each), with the Rust type
    /// that keeps each one's values when its `build.rust` names one. (Asked once the names'
    /// values are worked out: a setting two places say apart is an error here.)
    pub(crate) fn visible_names(&mut self) -> R<Vec<Visible>> {
        let mut out = Vec::new();
        for i in 0..self.n_user {
            if self.defs[i].lib || !self.writes_settings(i) {
                continue;
            }
            let span = self.defs[i].span;
            let visible = self.postlude_choice("visible", i, span)?;
            if !matches!(&visible, V::Val(v) if self.cx.as_bool(v) == Some(true)) {
                continue;
            }
            let name = ast::Name { name: self.defs[i].name.clone(), span: self.said_at(i) };
            let path = self.rust_setting(i, span)?;
            out.push(Visible { name, path });
        }
        Ok(out)
    }

    /// The Rust type `build.rust` names for definition `i` (`postlude.rust`), when it names one.
    pub(crate) fn rust_setting(&mut self, i: usize, span: Span) -> R<Option<ast::RustPath>> {
        if !self.writes_settings(i) {
            return Ok(None);
        }
        match self.postlude_choice("rust", i, span)? {
            V::Val(crate::value::Value::Str(s)) => {
                let at = self.said_at(i);
                rust_path(&s, at).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// The names of the program, and of the library, whose `build.rust` the program names
    /// (`Window.build.rust: "…";`, `List.build.rust: "…";`), each with that Rust type.
    pub(crate) fn rust_settings(&mut self) -> R<Vec<(usize, ast::RustPath)>> {
        let mut defs: Vec<usize> = (0..self.n_user).filter(|i| !self.defs[*i].lib).collect();
        for ci in 0..self.conds.len() {
            if let Some(i) = self.setting_said(ci) {
                if !defs.contains(&i) {
                    defs.push(i);
                }
            }
        }
        let mut out = Vec::new();
        for i in defs {
            let span = self.defs[i].span;
            if let Some(p) = self.rust_setting(i, span)? {
                out.push((i, p));
            }
        }
        Ok(out)
    }

    /// Whether anything may say a setting of definition `i`: a path at the top of a file
    /// about it, or a statement of it that writes a field the postlude names, in its braces
    /// or in those of a definition it narrows. (Only names: nothing is worked out.)
    fn writes_settings(&mut self, i: usize) -> bool {
        if (0..self.conds.len()).any(|ci| self.setting_said(ci) == Some(i)) {
            return true;
        }
        if self.defs[i].lib {
            return false;
        }
        // a struct whose value has the field: its own braces, or a definition it narrows
        let fields = self.setting_fields();
        let saved = self.save();
        let r = self.name_value(i);
        self.restore(saved);
        matches!(r, Ok(V::Struct(sv)) if fields.iter().any(|f| sv.has(f)))
    }

    /// Where the program says a setting of definition `i`: the first name of the first path
    /// about it, else the definition's own name.
    fn said_at(&mut self, i: usize) -> Span {
        for ci in 0..self.conds.len() {
            if self.setting_said(ci) == Some(i) {
                if let Some((root, _)) = self.conds[ci].condition_path() {
                    return root.span;
                }
            }
        }
        self.defs[i].span
    }
}

/// The names a program's text says Rust sees, read from the text alone (nothing worked out),
/// for the tools that ask before compiling: a path at the top of a file, `x.build.visible:
/// true;`, and a statement whose braces write `build: { visible: true }`. A name the
/// compiler finds visible only through a definition it narrows is not here.
pub fn visible_in_text(program: &ast::Program) -> Vec<String> {
    let props = super::library::library_properties();
    // `{ visible: true }`
    fn visible(e: &ast::Expr) -> bool {
        matches!(&e.kind, ast::ExprKind::Struct { entries } if entries.iter().any(|g| matches!(g,
            ast::Entry::Statement(v) if v.left.as_name().is_some_and(|n| n.name == "visible")
                && matches!(v.right.kind, ast::ExprKind::Bool(true)))))
    }
    // `{ …, build: { visible: true } }`, or a chain of `:`s one of whose parts is
    fn says(e: &ast::Expr, props: &[String]) -> bool {
        match &e.kind {
            ast::ExprKind::Struct { entries } => entries.iter().any(|en| match en {
                ast::Entry::Statement(f) => f.left.as_name().is_some_and(|n| props.contains(&n.name)) && visible(&f.right),
                _ => false,
            }),
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => says(left, props) || says(right, props),
            _ => false,
        }
    }
    fn walk(items: &[ast::Item], props: &[String], out: &mut Vec<String>) {
        for it in items {
            match it {
                ast::Item::Statement(s) => {
                    let name = match s.condition_path() {
                        Some((root, fields)) => {
                            let f: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
                            let yes = match f.as_slice() {
                                [p, "visible"] => props.iter().any(|x| x == p) && matches!(s.right.kind, ast::ExprKind::Bool(true)),
                                [p] => props.iter().any(|x| x == p) && visible(&s.right),
                                _ => false,
                            };
                            yes.then(|| root.name.clone())
                        }
                        None => s.left.as_name().filter(|_| says(&s.right, props)).map(|n| n.name.clone()),
                    };
                    if let Some(n) = name {
                        if !out.contains(&n) {
                            out.push(n);
                        }
                    }
                }
                ast::Item::Scope(sc) => walk(&sc.items, props, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&program.items, &props, &mut out);
    out
}

/// The Rust types a program's text names for its sets, read from the text alone (for the
/// tools): each `x.build.rust: "…";` at the top of a file, by name.
pub fn rust_in_text(program: &ast::Program) -> Vec<(String, String)> {
    let props = super::library::library_properties();
    let mut out = Vec::new();
    fn walk(items: &[ast::Item], props: &[String], out: &mut Vec<(String, String)>) {
        for it in items {
            match it {
                ast::Item::Statement(s) => {
                    let Some((root, fields)) = s.condition_path() else { continue };
                    if let ([p, r], ast::ExprKind::Text(t)) = (fields.as_slice(), &s.right.kind) {
                        if props.contains(&p.name) && r.name == "rust" {
                            out.push((root.name.clone(), t.clone()));
                        }
                    }
                }
                ast::Item::Scope(sc) => walk(&sc.items, props, out),
                _ => {}
            }
        }
    }
    walk(&program.items, &props, &mut out);
    out
}
