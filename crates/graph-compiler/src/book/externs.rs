//! `extern` items as the evaluator sees them (book section 12, "Files and Rust items").
//!
//! - `extern name: fn (A, B) => C = path;` is a struct with one field to give, `of`, and one
//!   to read, `value`: `{ of: [A, B], value: C }`, whose `value` is the Rust function applied
//!   to `of` as the program runs (`Term::Extern`). It is never worked out when compiling: the
//!   compiler does not run Rust.
//! - `extern Name;` or `extern Name = path;` for a name with no definition in the program: the
//!   set of the values of that Rust type. They can be carried and given to Rust, but not looked
//!   inside (no field of one can be read).
//!
//! The Rust boundary (`lower`) registers the items with `register` before any name is worked
//! out; the evaluator finds a name here when nothing in the program or the language has it
//! (`Ev::extern_name`).

use super::eval::{unsupported, Ev, R};
use super::val::*;
use crate::cx::{ExternFn, Term};
use crate::value::{Desc, ExternTy};
use graph_syntax::book as ast;
use proc_macro2::{Span, TokenStream};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What the program says about one `extern` name.
#[derive(Clone)]
enum Item {
    /// A Rust function: its index in `Cx::extern_fns`, the struct literal it is, and the set
    /// of its `value`. The literal is held here for as long as the program's items are, so
    /// its address (by which the evaluator knows a literal, `Ev::lit`) stays its own.
    Fn(usize, Rc<ast::Expr>, V, Vec<V>),
    /// A Rust type with no definition in the program.
    Ty(Rc<Desc>),
}

thread_local! {
    // The items of the program being compiled. One program is compiled at a time on a thread:
    // `register` starts afresh, and `clear` forgets them when a compile for Rust ends
    // (`super::ProgramScope`), since they hold the program's tokens.
    static ITEMS: RefCell<HashMap<String, Item>> = RefCell::new(HashMap::new());
}

fn path_tokens(name: &ast::Name, path: &Option<ast::RustPath>) -> TokenStream {
    match path {
        Some(p) => p.tokens.clone(),
        None => TokenStream::from(proc_macro2::TokenTree::Ident(proc_macro2::Ident::new(
            &name.name, name.span,
        ))),
    }
}

/// Registers the program's Rust functions, and its Rust types that have no definition.
pub fn register(ev: &mut Ev, fns: &[ast::ExternRustFn], tys: &[ast::ExternType]) -> R<()> {
    ITEMS.with(|m| m.borrow_mut().clear());
    for e in tys {
        if ev.by_name.contains_key(&e.name.name) {
            continue; // a definition: its values are looked at through it (lower.rs)
        }
        let tokens = path_tokens(&e.name, &e.path);
        let id = ev.cx.extern_tys.len();
        let t = Rc::new(ExternTy {
            id,
            name: e.name.name.clone(),
            path: tokens.to_string(),
            tokens,
        });
        ev.cx.extern_tys.push(t.clone());
        let d = Rc::new(Desc::Extern(t));
        ITEMS.with(|m| m.borrow_mut().insert(e.name.name.clone(), Item::Ty(d)));
    }
    let file = ev.file.clone();
    for e in fns {
        let sp = e.span;
        let mut inputs = Vec::new();
        let mut in_sets = Vec::new();
        for a in &e.inputs {
            let v = ev.eval(a, &file)?;
            inputs.push(ev.to_desc(&v));
            in_sets.push(v);
        }
        let out = ev.eval(&e.output, &file)?;
        let result = ev.to_desc(&out);
        let i = ev.cx.extern_fns.len();
        let tokens = path_tokens(&e.name, &e.path);
        ev.cx.extern_fns.push(ExternFn {
            name: e.name.name.clone(),
            path: tokens.to_string(),
            tokens,
            inputs,
            result,
            span: e.name.span,
        });
        // `{ of: [A, B], value: C }`, kept with the program's items
        let name = |n: &str| ast::Name {
            name: n.to_string(),
            span: sp,
        };
        let stmt = |n: &str, right: ast::Expr| {
            ast::Entry::Statement(ast::Statement {
                left: ast::Left::Pattern(ast::Pattern {
                    kind: ast::PatternKind::Name(name(n)),
                    span: sp,
                }),
                right,
                arrow: false,
                span: sp,
            })
        };
        let lit = ast::Expr {
            kind: ast::ExprKind::Struct {
                entries: vec![
                    stmt(
                        "of",
                        ast::Expr {
                            kind: ast::ExprKind::List {
                                items: e.inputs.clone(),
                                rest: None,
                            },
                            span: sp,
                        },
                    ),
                    stmt("value", e.output.clone()),
                ],
            },
            span: sp,
        };
        let lit = Rc::new(lit);
        ITEMS.with(|m| {
            m.borrow_mut()
                .insert(e.name.name.clone(), Item::Fn(i, lit, out, in_sets))
        });
    }
    Ok(())
}

impl Ev {
    /// A name the program names with `extern` and nothing else has.
    pub fn extern_name(&mut self, name: &str, span: Span) -> R<Option<V>> {
        let Some(item) = ITEMS.with(|m| m.borrow().get(name).cloned()) else {
            return Ok(None);
        };
        Ok(Some(match item {
            Item::Ty(d) => V::Ty(d),
            Item::Fn(i, lit, _, _) => {
                let ast::ExprKind::Struct { entries } = &lit.kind else {
                    unreachable!()
                };
                let file = self.file.clone();
                let V::Struct(sv) = self.make_struct(&lit, entries, &file, None)? else {
                    return unsupported(span, "this `extern` function");
                };
                let mut pieces = sv.pieces.clone();
                pieces.push(Piece::Provided {
                    name: "value".into(),
                    op: super::library::ProvidedOp::Extern(i),
                });
                V::Struct(StructV::new(pieces, None))
            }
        }))
    }

    /// The `value` of a Rust function's struct: the function applied to `of`, as the program
    /// runs.
    pub fn extern_value(&mut self, i: usize, sv: &Rc<StructV>, span: Span) -> R<V> {
        let name = self.cx.extern_fns[i].name.clone();
        let out = ITEMS.with(|m| match m.borrow().get(&name) {
            Some(Item::Fn(_, _, out, _)) => Some(out.clone()),
            _ => None,
        });
        let Some(out) = out else {
            return unsupported(span, "this `extern` function");
        };
        let of = self.field(sv, "of", span)?;
        let of = self.need(of, span)?;
        let items = match &of {
            V::List(l) if l.tail.is_none() => l.items.clone(),
            _ => {
                return unsupported(
                    span,
                    "`of` of a Rust function that is not a list written out",
                )
            }
        };
        let mut args = Vec::new();
        for x in items {
            let x = self.need(x, span)?;
            match self.term_of(&x) {
                Some(t) => args.push(t),
                None => {
                    return unsupported(
                        span,
                        "giving a Rust function a value that has no run-time term yet",
                    )
                }
            }
        }
        let d = self.cx.extern_fns[i].result.clone();
        let t = self.cx.term(Term::Extern(i, args), d);
        Ok(V::Res(t, Rc::new(out)))
    }
}

/// `compile_book` for a program that may name Rust items with `extern`: they are registered
/// here (values of their Rust types are carried, and a Rust function's `value` waits for Rust),
/// since the compiler has no Rust loaded (section 13, "Rust is the edge").
pub fn compile_book_with_externs(src: &str) -> Result<super::BookProgram, super::BookError> {
    compile_book_with_externs_in(src, super::include::Files::Read)
}

/// `compile_book_with_externs`, with `include` reading files or refused.
pub fn compile_book_with_externs_in(
    src: &str,
    files: super::include::Files,
) -> Result<super::BookProgram, super::BookError> {
    let program = ast::parse_program_str(src).map_err(|e| super::BookError {
        code: e.code.to_string(),
        message: e.msg,
        line: ast::line(e.span),
    })?;
    let (program, _) = split_exports(program)?;
    let (mut fns, mut tys, mut items) = (Vec::new(), Vec::new(), Vec::new());
    for it in program.items {
        match it {
            ast::Item::ExternRustFn(e) => fns.push(e),
            ast::Item::ExternType(e) => tys.push(e),
            other => items.push(other),
        }
    }
    let stripped = ast::Program { items };
    let mut bp = super::compile_parsed_in(&stripped, files, |ev| register(ev, &fns, &tys))?;
    bp.source = src.to_string();
    Ok(bp)
}

/// The program's `export` lines taken out (section 12): what they export, and, for
/// `export Name = rust::Path;`, the store of `Name` as an item of its own. An `extern` line
/// for a name the program defines is refused: that is `export Name = rust::Path;` now; an
/// `export` of a name the program does not define is refused too.
pub fn split_exports(
    program: ast::Program,
) -> Result<(ast::Program, Vec<ast::Export>), super::BookError> {
    let refuse = |span, message: String| super::BookError {
        code: "E-EXPORT".into(),
        message,
        line: ast::line(span),
    };
    // the names the program defines, at the top or in an included file's scope
    fn names(items: &[ast::Item], out: &mut std::collections::BTreeSet<String>) {
        for it in items {
            match it {
                ast::Item::Statement(st) => {
                    if let Some(n) = st.left.as_name() {
                        out.insert(n.name.clone());
                    }
                }
                ast::Item::Tag(t) => {
                    out.insert(t.name.name.clone());
                }
                ast::Item::Scope(sc) => names(&sc.items, out),
                _ => {}
            }
        }
    }
    let mut defined = std::collections::BTreeSet::new();
    names(&program.items, &mut defined);
    // the library's names: a program may choose the store of one (`export List =
    // graph_std::VecList<_>;`), not export it
    let mut library = std::collections::BTreeSet::new();
    if let Ok(lib) = ast::parse_program_str(super::library::LIBRARY_SOURCE) {
        names(&lib.items, &mut library);
    }
    // the `export` lines, wherever they are (an included file may export its names), taken
    // out; with a path, the name's store, at the top
    fn split(
        items: Vec<ast::Item>,
        defined: &std::collections::BTreeSet<String>,
        library: &std::collections::BTreeSet<String>,
        exports: &mut Vec<ast::Export>,
        stores: &mut Vec<ast::Item>,
    ) -> Result<Vec<ast::Item>, (proc_macro2::Span, String)> {
        let mut out = Vec::new();
        for it in items {
            match it {
                ast::Item::Export(e)
                    if e.path.is_some()
                        && !defined.contains(&e.name.name)
                        && library.contains(&e.name.name) =>
                {
                    stores.push(ast::Item::ExternType(ast::ExternType {
                        name: e.name.clone(),
                        path: e.path.clone(),
                        span: e.span,
                    }));
                }
                ast::Item::Export(e) => {
                    if !defined.contains(&e.name.name) {
                        return Err((
                            e.name.span,
                            format!("`export {0}`, but the program does not define `{0}` (a Rust type it only carries is `extern {0} = rust::Path;`)", e.name.name),
                        ));
                    }
                    if let Some(path) = &e.path {
                        stores.push(ast::Item::ExternType(ast::ExternType {
                            name: e.name.clone(),
                            path: Some(path.clone()),
                            span: e.span,
                        }));
                    }
                    exports.push(e);
                }
                ast::Item::ExternType(e) if defined.contains(&e.name.name) => {
                    let path = e
                        .path
                        .as_ref()
                        .map(|p| p.text.clone())
                        .unwrap_or_else(|| e.name.name.clone());
                    return Err((
                        e.span,
                        format!("`{0}` is defined by the program: choose its Rust type with `export {0} = {path};` (`extern` is for Rust items the program does not define)", e.name.name),
                    ));
                }
                ast::Item::Scope(mut sc) => {
                    sc.items = split(sc.items, defined, library, exports, stores)?;
                    out.push(ast::Item::Scope(sc));
                }
                other => out.push(other),
            }
        }
        Ok(out)
    }
    let mut exports: Vec<ast::Export> = Vec::new();
    let mut stores = Vec::new();
    let mut items = split(program.items, &defined, &library, &mut exports, &mut stores)
        .map_err(|(sp, m)| refuse(sp, m))?;
    items.extend(stores);
    Ok((ast::Program { items }, exports))
}

/// The sets a Rust function's inputs and result are said to be in (for the Rust boundary,
/// which gives lists and values-or-tags their stores).
pub fn fn_sets(name: &str) -> Option<(Vec<V>, V)> {
    ITEMS.with(|m| match m.borrow().get(name) {
        Some(Item::Fn(_, _, out, ins)) => Some((ins.clone(), out.clone())),
        _ => None,
    })
}

impl Ev {
    /// A Rust function the library's provided part uses as the program runs (`f64::floor`,
    /// `graph_std::text::parse_float`, …), registered once: what is computed is still the
    /// library field's meaning (section 10), Rust only does the work.
    pub fn library_rust_fn(
        &mut self,
        name: &str,
        path: &str,
        inputs: Vec<Rc<Desc>>,
        result: Rc<Desc>,
    ) -> usize {
        if let Some(i) = self.cx.extern_fns.iter().position(|f| f.name == name) {
            return i;
        }
        let tokens: TokenStream = path.parse().expect("a Rust path");
        self.cx.extern_fns.push(ExternFn {
            name: name.to_string(),
            path: path.to_string(),
            tokens,
            inputs,
            result,
            span: Span::call_site(),
        });
        self.cx.extern_fns.len() - 1
    }
}

/// Forgets the items of the program compiled last. Called when a compile for Rust ends
/// (`super::ProgramScope`): inside a procedural macro, what they hold (Rust tokens) must not
/// outlive the macro's invocation.
pub fn clear() {
    ITEMS.with(|m| m.borrow_mut().clear());
}
