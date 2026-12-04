//! Numbers written out (book, "Literals"): sugar for narrowing a literal maker with what was
//! written, as `a + b` is sugar for narrowing `a.add`.
//!
//! - `1.5` is the prelude's maker `numeral` given the text `"1.5"`, its `value` read (the
//!   number the text writes, `number_written["1.5"]`), always: it is
//!   looked for in the library's own scope, so a program's name `numeral` does not change
//!   what a number written out is.
//! - `5km` is the maker whose `suffix` is `"km"` given the text `"5"`, its `value` read (the
//!   language's own sugar, a protocol between it and a maker, as a pass's is). A maker is
//!   a definition at the top of a file whose braces write `suffix: "…"` (in the chain of
//!   `:`s on its right). A suffix is seen where the maker's file is: the file itself and the
//!   files that include it. A file's own maker hides one of an included file, in that file
//!   only; two included files with makers of one suffix make the literal an error that names
//!   both.
//!
//! Nothing here works out a value: the maker does, written in the language. The text of the
//! literal is known when compiling, so its value is known too; it is worked out once for
//! each maker and text, and kept.

use super::eval::{Ev, R};
use super::val::*;
use super::Error;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::HashMap;
use std::rc::Rc;

/// What the evaluator keeps about literals.
#[derive(Default)]
pub struct Literals {
    /// The value of each maker given each text: `(maker, text)`.
    values: HashMap<(usize, String), V>,
    /// The same by the literal as it is written, for one with no suffix (`numeral` makes it
    /// wherever it is written): looked up without making a key of its text.
    by_node: super::val::FastMap<(usize, usize), (usize, V, String)>,
    /// The expression each value is worked out from, kept for as long as the evaluator is
    /// (the evaluator keys some of what it keeps by the place of an expression).
    exprs: HashMap<(usize, String), Rc<ast::Expr>>,
    /// The makers each file writes, by suffix (index 0 is the program's own file), and the
    /// library's; worked out when the first suffix is read.
    makers: Option<Makers>,
}

struct Makers {
    files: Vec<HashMap<String, Vec<usize>>>,
    library: HashMap<String, Vec<usize>>,
}

/// The suffix a statement's right side says, when it is a chain of `:`s one of whose parts
/// is braces that write `suffix: "…"`.
fn written_suffix(e: &ast::Expr) -> Option<String> {
    match &e.kind {
        ast::ExprKind::Binary {
            op: ast::BinOp::Both,
            left,
            right,
            ..
        } => written_suffix(right).or_else(|| written_suffix(left)),
        ast::ExprKind::Struct { entries } => entries.iter().find_map(|en| match en {
            ast::Entry::Statement(s) => match (&s.left.as_name(), &s.right.kind) {
                (Some(n), ast::ExprKind::Text(t)) if n.name == "suffix" => Some(t.clone()),
                _ => None,
            },
            _ => None,
        }),
        _ => None,
    }
}

/// Where a maker was found for a suffix seen from one file.
enum Found {
    None,
    One(usize),
    /// Two or more makers, none hiding the others.
    Clash(Vec<usize>),
}

impl Ev {
    /// The value of a number written out (book, "Literals").
    pub fn literal_value(&mut self, n: &ast::NumberLit, span: Span, env: &Env) -> R<V> {
        // (by where it is written and how long its text is: the node is the program's, kept)
        let node = (n as *const ast::NumberLit as usize, n.text.len());
        if n.suffix.is_none() {
            let found = self.literals.by_node.get(&node).filter(|(_, _, t)| *t == n.text).map(|(m, v, _)| (*m, v.clone()));
            if let Some((maker, v)) = found {
                return self.literal_given(v, n, maker, span);
            }
        }
        let maker = match &n.suffix {
            None => match self.lib_by_name.get("numeral") {
                Some(i) => *i,
                None => {
                    return Err(Error::new(
                        "E-NAME",
                        span,
                        "the library has no `numeral`, which makes a number written out",
                    ))
                }
            },
            Some(s) => self.suffix_maker(&s.name, n, span, env)?,
        };
        let key = (maker, n.text.clone());
        if let Some(v) = self.literals.values.get(&key).cloned() {
            if n.suffix.is_none() {
                self.literals.by_node.insert(node, (maker, v.clone(), n.text.clone()));
            }
            return self.literal_given(v, n, maker, span);
        }
        let expr = match self.literals.exprs.get(&key) {
            Some(e) => e.clone(),
            None => {
                let e = Rc::new(made_by(&self.defs[maker].name, &n.text, span));
                self.literals.exprs.insert(key.clone(), e.clone());
                e
            }
        };
        let def = self.defs[maker].clone();
        let at = if def.lib {
            self.lib_env.clone()
        } else {
            self.scope_envs[def.scope].clone()
        };
        // worked out as a name of the file is: apart from the place the literal is written
        let saved = self.save();
        let uses = self.uses.take();
        self.making_literal += 1;
        let r = self.eval(&expr, &at);
        self.making_literal -= 1;
        self.uses = uses;
        self.restore(saved);
        match r {
            Ok(v) => {
                self.literals.values.insert(key, v.clone());
                self.literal_given(v, n, maker, span)
            }
            Err(mut e) => {
                if e.code != "E-TOO-BIG" {
                    let made = match &n.suffix {
                        Some(s) => format!(
                            "`{}` is made by `{}`, whose `suffix` is \"{}\"",
                            n.written(),
                            def.name,
                            s.name
                        ),
                        None => format!("`{}` is made by the library's `numeral`", n.written()),
                    };
                    let place = if e.has_place() && e.at.byte_range() != span.byte_range() {
                        format!(" (line {})", e.line())
                    } else {
                        String::new()
                    };
                    e = e.with_because(format!("{made}{place}"));
                    e.at = span;
                }
                Err(e)
            }
        }
    }

    /// A literal's value where it is written: given as a name's value is at each use
    /// (`top_ref`); a maker that gives nothing for the text is an error at the literal.
    fn literal_given(&mut self, v: V, n: &ast::NumberLit, maker: usize, span: Span) -> R<V> {
        if v.is_never() {
            let who = match &n.suffix {
                Some(_) => format!("`{}`", self.defs[maker].name),
                None => "the library's `numeral`".to_string(),
            };
            let msg = format!(
                "`{}` has no value: its maker {who} gives none for the text \"{}\"",
                n.written(),
                n.text
            );
            return self.empty_needed(span, msg);
        }
        Ok(self.top_ref(v))
    }

    /// The maker of `suffix` seen from the file the literal is written in.
    fn suffix_maker(&mut self, suffix: &str, n: &ast::NumberLit, span: Span, env: &Env) -> R<usize> {
        if self.literals.makers.is_none() {
            let makers = self.find_makers();
            self.literals.makers = Some(makers);
        }
        let file = file_of(env);
        let found = match file {
            Some(k) => self.found_in(k, suffix, &mut Vec::new()),
            None => Found::None,
        };
        let found = match found {
            Found::None => {
                let lib = self.literals.makers.as_ref().unwrap().library.get(suffix);
                match lib.map(|v| v.as_slice()) {
                    Some([i]) => Found::One(*i),
                    Some(more @ [_, _, ..]) => Found::Clash(more.to_vec()),
                    _ => Found::None,
                }
            }
            f => f,
        };
        match found {
            Found::One(i) => {
                self.defs[i].used.set(true);
                Ok(i)
            }
            Found::None => Err(Error::new(
                "E-SUFFIX",
                span,
                format!("`{}`: no literal maker with the suffix `{suffix}` is here", n.written()),
            )
            .with_help(format!(
                "a maker is a definition that writes `suffix: \"{suffix}\"` in its braces, in this file or in a file it includes: `{suffix}: {{ ..Literal, suffix: \"{suffix}\", value: … }}`"
            ))),
            Found::Clash(is) => {
                let names: Vec<String> = is
                    .iter()
                    .map(|i| {
                        let d = &self.defs[*i];
                        let line = ast::line(d.span);
                        match self.scope_modules.get(d.scope).cloned().flatten() {
                            Some(m) if d.scope != 0 => format!("`{}` of {m}.graph (line {line})", d.name),
                            _ => format!("`{}` (line {line})", d.name),
                        }
                    })
                    .collect();
                Err(Error::new(
                    "E-SUFFIX",
                    span,
                    format!(
                        "`{}`: two literal makers have the suffix `{suffix}`: {}",
                        n.written(),
                        names.join(" and ")
                    ),
                )
                .with_help(format!(
                    "write a maker of your own with `suffix: \"{suffix}\"` in this file (it hides the others here), or write the value the long way"
                )))
            }
        }
    }

    /// The maker of `suffix` that file `k` sees: its own, else the one each file it includes
    /// sees (section 3: a file's own name hides an included one, in that file only).
    fn found_in(&self, k: usize, suffix: &str, visiting: &mut Vec<usize>) -> Found {
        if visiting.contains(&k) {
            return Found::None;
        }
        visiting.push(k);
        let makers = self.literals.makers.as_ref().unwrap();
        match makers.files.get(k).and_then(|m| m.get(suffix)).map(|v| v.as_slice()) {
            Some([i]) => return Found::One(*i),
            Some(more @ [_, _, ..]) => return Found::Clash(more.to_vec()),
            _ => {}
        }
        let mut seen: Vec<usize> = Vec::new();
        for u in self.scope_uses.get(k).cloned().unwrap_or_default() {
            match self.found_in(u, suffix, visiting) {
                Found::None => {}
                Found::One(i) => {
                    if !seen.contains(&i) {
                        seen.push(i);
                    }
                }
                Found::Clash(is) => return Found::Clash(is),
            }
        }
        match seen.as_slice() {
            [] => Found::None,
            [i] => Found::One(*i),
            _ => Found::Clash(seen),
        }
    }

    /// The makers each file writes, and the library's, by suffix.
    fn find_makers(&self) -> Makers {
        let mut files: Vec<HashMap<String, Vec<usize>>> =
            vec![HashMap::new(); self.scope_names.len().max(1)];
        let mut library: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, d) in self.defs.iter().enumerate() {
            let suffix = d.sources.iter().find_map(|s| match s {
                super::eval::Source::Stmt(st) => written_suffix(&st.right),
                _ => None,
            });
            let Some(suffix) = suffix else { continue };
            let table = if d.lib {
                &mut library
            } else {
                if files.len() <= d.scope {
                    files.resize(d.scope + 1, HashMap::new());
                }
                &mut files[d.scope]
            };
            table.entry(suffix).or_default().push(i);
        }
        Makers { files, library }
    }
}

/// The file an expression is written in: 0 for the program's own, an included file's
/// scope, or `None` for the library.
pub(crate) fn file_of(env: &Env) -> Option<usize> {
    match env.root {
        Root::File | Root::Other => Some(0),
        Root::Scope(k) => Some(k as usize),
        Root::Library => None,
    }
}

/// The maker given the literal's `text`, its `value` read, every part at the literal's place.
fn made_by(maker: &str, text: &str, span: Span) -> ast::Expr {
    let mk = |kind| ast::Expr { kind, span };
    let name = |s: &str| ast::Name {
        name: graph_syntax::book::Sym::from(s.to_string()),
        span,
    };
    let given = ast::Entry::statement(ast::Statement {
        left: ast::Left::Pattern(ast::Pattern {
            kind: ast::PatternKind::Name(name("text")),
            span,
        }),
        right: mk(ast::ExprKind::Text(text.to_string())),
        span,
        doc: None,
    });
    mk(ast::ExprKind::Field {
        base: Box::new(mk(ast::ExprKind::Binary {
            op: ast::BinOp::Both,
            op_span: span,
            left: Box::new(mk(ast::ExprKind::Name(name(maker)))),
            right: Box::new(mk(ast::ExprKind::Struct {
                entries: vec![given],
            })),
        })),
        name: name("value"),
    })
}
