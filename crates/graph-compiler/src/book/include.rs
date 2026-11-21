//! `include "file";` and `include "file" as name;` (book section 12).
//!
//! `include "file";` adds the file's statements to the program. `include "file" as geo;`
//! makes them one struct named `geo`, so `geo.area` is its `area`: each statement of the
//! file becomes a statement in its braces, and `tag Name;` (short for `Name: here;`) becomes
//! that statement. `extern` items of a file name Rust items, so they stay items of the
//! program, whichever form includes the file.
//!
//! Where a file is looked for: a file named by the program is relative to the crate being
//! built (`CARGO_MANIFEST_DIR`, as the earlier pipeline did), or to the directory the
//! compiler runs in when there is none; a file named by an included file is relative to that
//! file's directory. A file already included is not included again.

use super::BookError;
use graph_syntax::book as ast;
use proc_macro2::{Span, TokenStream};
use std::collections::BTreeSet;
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
    let mut seen = BTreeSet::new();
    let mut items = Vec::new();
    let mut hoisted = Vec::new();
    let mut active = Vec::new();
    load(
        program.items.clone(),
        &base,
        &mut seen,
        &mut active,
        &mut items,
        &mut hoisted,
    )?;
    hoisted.extend(items);
    Ok(ast::Program { items: hoisted })
}

/// Adds `items` to `out`, with each `include` replaced. `extern` items of files included
/// `as` a name go to `hoisted`.
///
/// A file included plainly a second time into the same scope adds nothing more (its
/// statements are already there). A file included `as` a name is a struct of its own: its
/// statements are added again, in that struct's own scope, whatever else includes the file.
/// `active` holds the files being read, so a file that includes itself is refused.
fn load(
    items: Vec<ast::Item>,
    dir: &Path,
    seen: &mut BTreeSet<PathBuf>,
    active: &mut Vec<PathBuf>,
    out: &mut Vec<ast::Item>,
    hoisted: &mut Vec<ast::Item>,
) -> Result<(), BookError> {
    for item in items {
        let ast::Item::Include(inc) = item else {
            out.push(item);
            continue;
        };
        let full = dir.join(&inc.file);
        let canon = full.canonicalize().unwrap_or_else(|_| full.clone());
        if active.contains(&canon) {
            return Err(error(
                inc.file_span,
                format!("`{}` includes itself", full.display()),
            ));
        }
        if inc.as_name.is_none() && !seen.insert(canon.clone()) {
            continue;
        }
        // a regular file of at most MAX_INCLUDE bytes; an error never quotes what it holds
        let text = read_capped(&full).map_err(|why| {
            error(
                inc.file_span,
                format!("cannot read `{}`: {why}", full.display()),
            )
        })?;
        let ts: TokenStream = text.parse().map_err(|_| {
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
        active.push(canon);
        let r = match &inc.as_name {
            None => load(sub.items, &sub_dir, seen, active, out, hoisted),
            Some(name) => {
                let mut inner = Vec::new();
                // a scope of its own
                let mut own_seen = BTreeSet::new();
                let r = load(
                    sub.items,
                    &sub_dir,
                    &mut own_seen,
                    active,
                    &mut inner,
                    hoisted,
                );
                if let Err(e) = r {
                    active.pop();
                    return Err(e);
                }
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
                        other => hoisted.push(other),
                    }
                }
                out.push(ast::Item::Statement(ast::Statement {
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
                Ok(())
            }
        };
        active.pop();
        r?;
    }
    Ok(())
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
