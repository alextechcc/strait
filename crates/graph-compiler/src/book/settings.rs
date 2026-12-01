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
                let span = self.defs[i].span;
                self.check_settings(i, &[], &b, span)?;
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
            let at: Vec<String> = fields[1..].iter().map(|f| f.name.clone()).collect();
            self.check_settings(i, &at, &piece, c.span)?;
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

    /// That `v`, said at `at` of definition `i`'s `build` (`[]`: the whole `build`;
    /// `["memoize"]`: one setting; deeper, a part of one), is what the postlude says a setting
    /// is (`postlude.settings`): a struct of the settings it names, each in its set. Else an
    /// error naming the setting (`E-SETTING`).
    fn check_settings(&mut self, i: usize, at: &[String], v: &V, span: Span) -> R<()> {
        let name = self.defs[i].name.clone();
        let known = self.postlude_settings(span)?;
        let V::Struct(ks) = &known else { return Ok(()) };
        let names: Vec<String> = super::show::sorted_fields(ks.fields());
        let list = match names.as_slice() {
            [] => String::new(),
            [one] => format!("`{one}`"),
            [first @ .., last] => format!(
                "{} and `{last}`",
                first.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")
            ),
        };
        // (one setting, or a part of one: checked as the whole it is a part of would be)
        let (setting, value) = match at {
            [] => {
                let V::Struct(sv) = v else {
                    let shown = self.short_value(v).unwrap_or_else(|| self.set_text(v, 0));
                    return err(
                        "E-SETTING",
                        span,
                        format!("`{name}.build` is `{shown}`, but a definition's `build` is a struct of its settings: {list}"),
                    );
                };
                let sv = sv.clone();
                for f in super::show::sorted_fields(sv.fields()) {
                    let saved = self.save();
                    let x = self.field(&sv, &f, span);
                    self.restore(saved);
                    let x = x?;
                    self.check_settings(i, std::slice::from_ref(&f), &x, span)?;
                }
                return Ok(());
            }
            [f] => (f.clone(), v.clone()),
            [f, ..] => (f.clone(), V::Any),
        };
        if !names.contains(&setting) {
            let hint = match super::library::closest(&setting, &names) {
                Some(c) => format!(" (did you mean `{c}`?)"),
                None => String::new(),
            };
            return err(
                "E-SETTING",
                span,
                format!("`{name}.build.{setting}` is not a setting{hint}: the settings are {list}"),
            );
        }
        if at.len() > 1 {
            return Ok(());
        }
        // (whether the value is in the setting's set is the postlude's `fits`, an `is` test)
        let fits = self.postlude_part(
            "fits",
            vec![("name".to_string(), V::Val(crate::value::Value::Str(setting.clone().into()))), ("given".to_string(), value.clone())],
            span,
        )?;
        let saved = self.save();
        let set = self.field(ks, &setting, span);
        self.restore(saved);
        let set = set?;
        if !matches!(&fits, V::Val(b) if self.cx.as_bool(b) == Some(true)) {
            let shown = self.short_value(&value).unwrap_or_else(|| self.set_text(&value, 0));
            let set = self.set_text(&set, 0);
            return err(
                "E-SETTING",
                span,
                format!("`{name}.build.{setting}` is `{shown}`, which is not a setting's value: `{setting}` is in `{set}`"),
            );
        }
        Ok(())
    }

    /// The settings a definition's `build` may say, each in its set (`postlude.settings`).
    fn postlude_settings(&mut self, span: Span) -> R<V> {
        let e = ast::parse_expr_str("postlude.settings").map_err(|e| super::Error::new(e.code, span, e.message))?;
        let env = self.lib_env.clone();
        let saved = self.save();
        let r = self.eval(&e, &env).and_then(|v| self.need(v, span));
        self.restore(saved);
        r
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
        self.postlude_choice_with(part, Some(i), vec![], span)
    }

    /// The same, with more that the part is given (the facts it reads, `calls: 2`); with no
    /// definition, its settings are `{}`.
    pub(crate) fn postlude_choice_with(&mut self, part: &str, i: Option<usize>, more: Vec<(String, V)>, span: Span) -> R<V> {
        let fields = self.setting_fields();
        let field = fields.first().cloned().unwrap_or_else(|| "build".to_string());
        let build = match i {
            Some(i) => self.settings_of(i, &field)?,
            None => V::Struct(StructV::new(vec![], None, &self.made)),
        };
        self.postlude_given_with(part, &field, build, more, span)
    }

    /// `(postlude.{part}: { {field}: build }).value`.
    pub(crate) fn postlude_given(&mut self, part: &str, field: &str, build: V, span: Span) -> R<V> {
        self.postlude_given_with(part, field, build, vec![], span)
    }

    /// `(postlude.{part}: { {field}: build, …more }).value`.
    fn postlude_given_with(&mut self, part: &str, field: &str, build: V, more: Vec<(String, V)>, span: Span) -> R<V> {
        let mut given = vec![(field.to_string(), build)];
        given.extend(more);
        self.postlude_part(part, given, span)
    }

    /// `(postlude.{part}: { …given }).value`.
    fn postlude_part(&mut self, part: &str, given: Vec<(String, V)>, span: Span) -> R<V> {
        let e = ast::parse_expr_str(&format!("postlude.{part}"))
            .map_err(|e| super::Error::new(e.code, span, e.message))?;
        let env = self.lib_env.clone();
        let saved = self.save();
        let r = (|| {
            let p = self.eval(&e, &env)?;
            let pieces: Vec<Piece> = given.into_iter().map(|(name, val)| Piece::Given { name, val }).collect();
            let given = V::Struct(StructV::new(pieces, None, &self.made));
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

    /// Where a path at the top of a file says the setting `setting` of definition `i`
    /// (`App.build.parallel: Parallel;`), when one does.
    pub(crate) fn setting_said_at(&mut self, i: usize, setting: &str) -> Option<Span> {
        for ci in 0..self.conds.len() {
            if self.setting_said(ci) != Some(i) {
                continue;
            }
            let c = self.conds[ci].clone();
            let Some((_, fields)) = c.condition_path() else { continue };
            if fields.get(1).is_some_and(|f| f.name == setting) {
                return Some(c.span);
            }
        }
        None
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
/// for the tools that ask before compiling, as the compiler reads a name's settings
/// (`settings_text`): `x.build.visible: true;`, and `build: { visible: true }` in braces,
/// had by every name whose value has those braces' fields.
pub fn visible_in_text(program: &ast::Program) -> Vec<String> {
    settings_text(program, "visible")
        .into_iter()
        .filter(|(_, e)| matches!(e.kind, ast::ExprKind::Bool(true)))
        .map(|(n, _)| n)
        .collect()
}

/// The Rust types a program's text names for its sets, read from the text alone (for the
/// tools), as the compiler reads them (`settings_text`): each `x.build.rust: "…";`, and
/// `build: { rust: "…" }` in braces, by name.
pub fn rust_in_text(program: &ast::Program) -> Vec<(String, String)> {
    settings_text(program, "rust")
        .into_iter()
        .filter_map(|(n, e)| match &e.kind {
            ast::ExprKind::Text(t) => Some((n, t.clone())),
            _ => None,
        })
        .collect()
}

/// What a program's text says of the setting `setting` of each of its names, in the
/// program's order, read as the compiler reads a name's settings (`settings_of`), but from
/// the text alone: a path at the top of a file (`x.build.visible: true;`, `x.build: {
/// visible: true }`) is said about that name only; braces that write `build: { visible: true
/// }` are a field of the value, so a name whose value has those fields has it too: one that
/// narrows such a name (`B: A: { … }`, `B: A`) or copies its fields (`{ ..A, … }`), at any
/// depth. (A setting said by a value worked out, not written, is not seen here.)
pub fn settings_text<'a>(program: &'a ast::Program, setting: &str) -> Vec<(String, &'a ast::Expr)> {
    let props = super::library::library_properties();
    // the value braces `{ …, setting: v }` write
    fn said<'a>(e: &'a ast::Expr, setting: &str) -> Option<&'a ast::Expr> {
        let ast::ExprKind::Struct { entries } = &e.kind else { return None };
        entries.iter().find_map(|g| match g {
            ast::Entry::Statement(v) if v.left.as_name().is_some_and(|n| n.name == setting) => Some(&v.right),
            _ => None,
        })
    }
    // what a value that has `build: { setting: v }` has: braces that write it or copy it from
    // a name that has it, a name that has it, or a chain of `:`s one of whose parts does
    fn has<'a>(e: &'a ast::Expr, props: &[String], setting: &str, having: &[(String, &'a ast::Expr)]) -> Option<&'a ast::Expr> {
        match &e.kind {
            ast::ExprKind::Struct { entries } => entries.iter().find_map(|en| match en {
                ast::Entry::Statement(f) if f.left.as_name().is_some_and(|n| props.contains(&n.name)) => said(&f.right, setting),
                ast::Entry::Copy { from, .. } => has(from, props, setting, having),
                _ => None,
            }),
            ast::ExprKind::Name(n) => having.iter().find(|(h, _)| *h == n.name).map(|(_, v)| *v),
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
                has(left, props, setting, having).or_else(|| has(right, props, setting, having))
            }
            _ => None,
        }
    }
    // the statements at the top of each file: each definition (name, value), and what a path
    // says of a name, in the program's order
    enum Said<'a> {
        Def(String, &'a ast::Expr),
        Path(String, &'a ast::Expr),
    }
    fn walk<'a>(items: &'a [ast::Item], props: &[String], setting: &str, out: &mut Vec<Said<'a>>) {
        for it in items {
            match it {
                ast::Item::Statement(s) => match s.condition_path() {
                    Some((root, fields)) => {
                        let f: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
                        let v = match f.as_slice() {
                            [p, x] if props.iter().any(|q| q == p) && *x == setting => Some(&s.right),
                            [p] if props.iter().any(|q| q == p) => said(&s.right, setting),
                            _ => None,
                        };
                        if let Some(v) = v {
                            out.push(Said::Path(root.name.clone(), v));
                        }
                    }
                    None => {
                        if let Some(n) = s.left.as_name() {
                            out.push(Said::Def(n.name.clone(), &s.right));
                        }
                    }
                },
                ast::Item::Scope(sc) => walk(&sc.items, props, setting, out),
                _ => {}
            }
        }
    }
    let mut stmts = Vec::new();
    walk(&program.items, &props, setting, &mut stmts);
    // the names whose value has it, until no more are found
    let mut having: Vec<(String, &ast::Expr)> = Vec::new();
    loop {
        let mut more = Vec::new();
        for st in &stmts {
            let Said::Def(n, e) = st else { continue };
            if having.iter().any(|(h, _)| h == n) || more.iter().any(|(h, _): &(String, &ast::Expr)| h == n) {
                continue;
            }
            if let Some(v) = has(e, &props, setting, &having) {
                more.push((n.clone(), v));
            }
        }
        if more.is_empty() {
            break;
        }
        having.extend(more);
    }
    // in the program's order, each name once
    let mut out: Vec<(String, &ast::Expr)> = Vec::new();
    for st in &stmts {
        let (n, v) = match st {
            Said::Path(n, v) => (n, *v),
            Said::Def(n, _) => match having.iter().find(|(h, _)| h == n) {
                Some((_, v)) => (n, *v),
                None => continue,
            },
        };
        if !out.iter().any(|(o, _)| o == n) {
            out.push((n.clone(), v));
        }
    }
    out
}
