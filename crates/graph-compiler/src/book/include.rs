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

/// The program with every `include` replaced by what it includes. `base` is the directory
/// the program's own `include`s are relative to (the crate's directory, for `graph!`).
pub fn expand(program: &ast::Program, base: Option<&Path>) -> Result<ast::Program, BookError> {
    if !program
        .items
        .iter()
        .any(|i| matches!(i, ast::Item::Include(_)))
    {
        return Ok(program.clone());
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
        let text = std::fs::read_to_string(&full).map_err(|e| {
            error(
                inc.file_span,
                format!("cannot read `{}`: {e}", full.display()),
            )
        })?;
        let ts: TokenStream = text.parse().map_err(|e| {
            error(
                inc.file_span,
                format!("cannot read `{}` as tokens: {e}", full.display()),
            )
        })?;
        let sub = ast::parse_program(ts)
            .map_err(|e| error(inc.file_span, format!("in `{}`: {}", full.display(), e.msg)))?;
        let sub_dir = full.parent().map(Path::to_path_buf).unwrap_or_default();
        active.push(canon);
        let r = match &inc.as_name {
            None => load(sub.items, &sub_dir, seen, active, out, hoisted),
            Some(name) => {
                let mut inner = Vec::new();
                // a scope of its own
                let mut own_seen = BTreeSet::new();
                let r = load(sub.items, &sub_dir, &mut own_seen, active, &mut inner, hoisted);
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
