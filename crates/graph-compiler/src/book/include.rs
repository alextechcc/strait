//! `include "file";` and `include "file" as name;` (book section 12).
//!
//! A file is a scope of its own (section 3): its names are looked for in itself, in the files
//! it includes and in the library, never in the file that includes it. So an included file's
//! statements are kept as an `Item::Scope`, which the evaluator reads as such a scope.
//!
//! `include "file";` makes the file's names usable in the including file; a statement there
//! about one of them makes a new name, which hides the included one there only. A file
//! included again is the same scope. `include "file" as geo;` makes the file's statements one
//! struct named `geo`, so `geo.area` is its `area`: each statement of the file becomes a
//! statement in its braces, and `tag Name;` (short for `Name: here;`) becomes that statement;
//! the struct is written in a scope of its own, so it does not see the including file's
//! names either. `extern` and `export` items of a file name Rust items, so they stay items of
//! the program, whichever form includes the file.
//!
//! Where a file is looked for: a file named by the program is relative to the crate being
//! built (`CARGO_MANIFEST_DIR`, as the earlier pipeline did), or to the directory the
//! compiler runs in when there is none; a file named by an included file is relative to that
//! file's directory. A file already included is not included again.

use super::BookError;
use graph_syntax::book as ast;
use proc_macro2::{Span, TokenStream};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn error(span: Span, message: String) -> BookError {
    BookError {
        code: "E-INCLUDE".into(),
        message,
        line: ast::line(span),
    }
}

/// The directory a file named by the program is relative to.
fn default_base() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Whether `include` may read files. A program typed by someone else (the web REPL, the
/// terminal REPL with no files named) is compiled with `Refused`: nothing is read from disk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Files {
    #[default]
    Read,
    Refused,
}

/// The largest file `include` reads.
pub const MAX_INCLUDE: u64 = 4 << 20;

/// The program with every `include` replaced by what it includes. `base` is the directory
/// the program's own `include`s are relative to (the crate's directory, for `graph!`).
pub fn expand(program: &ast::Program, base: Option<&Path>) -> Result<ast::Program, BookError> {
    expand_in(program, base, Files::Read)
}

/// `expand`, refusing every `include` when `files` is `Refused`.
pub fn expand_in(
    program: &ast::Program,
    base: Option<&Path>,
    files: Files,
) -> Result<ast::Program, BookError> {
    let first = program.items.iter().find_map(|i| match i {
        ast::Item::Include(inc) => Some(inc.file_span),
        _ => None,
    });
    let Some(first) = first else {
        return Ok(program.clone());
    };
    if files == Files::Refused {
        return Err(error(first, "include is not allowed here".into()));
    }
    let base = base.map(Path::to_path_buf).unwrap_or_else(default_base);
    let mut items = Vec::new();
    let mut hoisted = Vec::new();
    let mut st = Loading {
        seen: BTreeMap::new(),
        active: Vec::new(),
        next: 1,
    };
    load(
        program.items.clone(),
        &base,
        true,
        &mut st,
        &mut items,
        &mut hoisted,
    )?;
    hoisted.extend(items);
    Ok(ast::Program { items: hoisted })
}

/// Where the files read so far are.
struct Loading {
    /// Each file included plainly, and its scope: included again, it is the same scope.
    seen: BTreeMap<PathBuf, usize>,
    /// The files being read, so a file that includes itself is refused.
    active: Vec<PathBuf>,
    /// The next scope's id.
    next: usize,
}

/// Adds `items` to `out`, with each `include` replaced by the file's scope. The `extern` and
/// `export` items of included files go to `hoisted` (`top` is the program's own file).
///
/// A file included `as` a name is a struct of its own: its statements are added again, in
/// a scope of their own, whatever else includes the file.
fn load(
    items: Vec<ast::Item>,
    dir: &Path,
    top: bool,
    st: &mut Loading,
    out: &mut Vec<ast::Item>,
    hoisted: &mut Vec<ast::Item>,
) -> Result<(), BookError> {
    for item in items {
        let inc = match item {
            ast::Item::Include(inc) => inc,
            ast::Item::ExternType(_) | ast::Item::ExternRustFn(_) | ast::Item::Export(_)
                if !top =>
            {
                hoisted.push(item);
                continue;
            }
            other => {
                out.push(other);
                continue;
            }
        };
        let full = dir.join(&inc.file);
        let canon = full.canonicalize().unwrap_or_else(|_| full.clone());
        if st.active.contains(&canon) {
            return Err(error(
                inc.file_span,
                format!("`{}` includes itself", full.display()),
            ));
        }
        if inc.as_name.is_none() {
            if let Some(id) = st.seen.get(&canon) {
                // the same file again: the same scope
                out.push(ast::Item::Scope(ast::Scope {
                    id: *id,
                    items: vec![],
                    span: inc.span,
                    module: module_name(&canon),
                }));
                continue;
            }
        }
        // a regular file of at most MAX_INCLUDE bytes; an error never quotes what it holds
        let text = read_capped(&full).map_err(|why| {
            error(
                inc.file_span,
                format!("cannot read `{}`: {why}", full.display()),
            )
        })?;
        let ts: TokenStream = graph_syntax::tokens(&text).map_err(|_| {
            error(
                inc.file_span,
                format!("`{}` is not made of Rust tokens", full.display()),
            )
        })?;
        let sub = ast::parse_program(ts).map_err(|e| {
            error(
                inc.file_span,
                format!(
                    "`{}` is not a program in the book's notation ({} at its line {})",
                    full.display(),
                    e.code,
                    ast::line(e.span)
                ),
            )
        })?;
        let sub_dir = full.parent().map(Path::to_path_buf).unwrap_or_default();
        st.active.push(canon.clone());
        let id = st.next;
        st.next += 1;
        let r = match &inc.as_name {
            None => {
                st.seen.insert(canon.clone(), id);
                let mut inner = Vec::new();
                let r = load(sub.items, &sub_dir, false, st, &mut inner, hoisted);
                out.push(ast::Item::Scope(ast::Scope {
                    id,
                    items: inner,
                    span: inc.span,
                    module: module_name(&canon),
                }));
                r
            }
            Some(name) => {
                let mut inner = Vec::new();
                let r = load(sub.items, &sub_dir, false, st, &mut inner, hoisted);
                if let Err(e) = r {
                    st.active.pop();
                    return Err(e);
                }
                // the files it includes stay scopes its braces can see
                let mut scope_items = Vec::new();
                let mut entries = Vec::new();
                for it in inner {
                    match it {
                        ast::Item::Statement(st) => entries.push(ast::Entry::Statement(st)),
                        // `tag Name;` is short for `Name: here;`
                        ast::Item::Tag(t) => entries.push(ast::Entry::Statement(ast::Statement {
                            left: ast::Left::Pattern(ast::Pattern {
                                kind: ast::PatternKind::Name(t.name.clone()),
                                span: t.name.span,
                            }),
                            right: ast::Expr {
                                kind: ast::ExprKind::Here,
                                span: t.name.span,
                            },
                            arrow: false,
                            span: t.span,
                        })),
                        sc @ ast::Item::Scope(_) => scope_items.push(sc),
                        other => hoisted.push(other),
                    }
                }
                scope_items.push(ast::Item::Statement(ast::Statement {
                    left: ast::Left::Pattern(ast::Pattern {
                        kind: ast::PatternKind::Name(name.clone()),
                        span: name.span,
                    }),
                    right: ast::Expr {
                        kind: ast::ExprKind::Struct { entries },
                        span: inc.span,
                    },
                    arrow: false,
                    span: inc.span,
                }));
                out.push(ast::Item::Scope(ast::Scope {
                    id,
                    items: scope_items,
                    span: inc.span,
                    module: None,
                }));
                Ok(())
            }
        };
        st.active.pop();
        r?;
    }
    Ok(())
}

/// The Rust module of an included file: its name without the extension, as a Rust name
/// (`units.graph` is `units`, `my-lib.graph` is `my_lib`).
fn module_name(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    let mut m: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if m.is_empty() || m.starts_with(|c: char| c.is_ascii_digit()) {
        m.insert(0, '_');
    }
    if syn_keyword(&m) {
        m.push('_');
    }
    Some(m)
}

fn syn_keyword(s: &str) -> bool {
    matches!(
        s,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "std"
            | "core"
    )
}

/// The text of a regular file of at most `MAX_INCLUDE` bytes.
fn read_capped(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let meta = std::fs::metadata(path).map_err(|e| e.kind().to_string())?;
    if !meta.is_file() {
        return Err("it is not a file".into());
    }
    if meta.len() > MAX_INCLUDE {
        return Err(format!("it is over {MAX_INCLUDE} bytes"));
    }
    let f = std::fs::File::open(path).map_err(|e| e.kind().to_string())?;
    let mut bytes = Vec::new();
    f.take(MAX_INCLUDE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.kind().to_string())?;
    if bytes.len() as u64 > MAX_INCLUDE {
        return Err(format!("it is over {MAX_INCLUDE} bytes"));
    }
    String::from_utf8(bytes).map_err(|_| "it is not text".into())
}
