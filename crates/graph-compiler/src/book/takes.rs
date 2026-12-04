//! Which events a value takes (OPEN_QUESTIONS 134, option 3; book, "A value that handles
//! events"): the kinds its patterns name. Nothing lists them a second time: a value that
//! matches its `event` (`match event { Init => 0, Click => state.count + 1 }`) takes the kinds
//! the arms name, one that narrows its `event` (`event: Init | Click`) takes that set without
//! `Init`, and one that steps over a list (`events: alarms`) takes that list's members.
//!
//! This file finds the patterns in the text; the evaluator (`inputs.rs`, `hearing`) works out
//! the sets they name, and the generator (`graph-codegen`, `events.rs`) the kinds of its `In`.

use graph_syntax::book as ast;

/// The name of the field a value's patterns are matched on: the event of this step.
const EVENT: &str = "event";
/// The field that holds every event taken; a value that writes it says what it takes there.
const EVENTS: &str = "events";

/// The patterns of the arms of every `match event` (and of every `event is …`) written in
/// `entries`, the statements of a value's braces, at any depth in what they write, but not
/// inside braces that take events of their own: braces that write `event` or `events`
/// themselves, or a narrowing `A: B: { … }` that `own` says takes events (a handler made
/// inside the value, `EventHandler: { … }`, whose `event` is its own). A name the pattern of
/// an arm or a `for` makes, `event`, hides the value's below it.
pub fn event_arms<'a>(stmts: impl IntoIterator<Item = &'a ast::Statement>, own: &mut dyn FnMut(&'a ast::Expr) -> bool) -> Vec<&'a ast::Pattern> {
    let mut out = Vec::new();
    for st in stmts {
        if let ast::Left::Pattern(_) = &st.left {
            walk(&st.right, own, &mut out);
        }
    }
    out
}

/// The sets braces are narrowed by, in a narrowing `A: B: { … }` (`A` and `B`): what makes the
/// value besides its braces.
pub fn narrowed_by<'a>(chain: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
    let mut parts = Vec::new();
    both_parts(chain, &mut parts);
    out.extend(parts.into_iter().filter(|p| !matches!(p.kind, ast::ExprKind::Struct { .. })));
}

/// Whether braces write a field named `f` (`event: …`).
fn writes(entries: &[ast::Entry], f: &str) -> bool {
    entries.iter().any(|en| matches!(en, ast::Entry::Statement(st) if st.left.as_name().is_some_and(|n| n.name == f)))
}

/// Whether the statements of braces say the value's `events` themselves (`events: alarms`, a
/// list it steps over): what the value takes is then that list's members.
pub fn writes_events(entries: &[ast::Entry]) -> bool {
    writes(entries, EVENTS)
}

/// The member set of a set of lists written `[K; _]`: `K`.
pub fn list_set(e: &ast::Expr) -> Option<&ast::Expr> {
    match &e.kind {
        ast::ExprKind::Repeat { group, count } if matches!(count.kind, ast::ExprKind::Any) => match &group.kind {
            ast::ExprKind::List { items, rest: None } if items.len() == 1 => Some(&items[0]),
            _ => None,
        },
        _ => None,
    }
}

/// The parts of a choice `A | B | …`, left to right.
pub fn either_parts<'a>(e: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Either, left, right, .. } => {
            either_parts(left, out);
            either_parts(right, out);
        }
        _ => out.push(e),
    }
}

/// Whether `e` is the value's own `event`.
fn is_event(e: &ast::Expr) -> bool {
    matches!(&e.kind, ast::ExprKind::Name(n) if n.name == EVENT)
}

/// The parts of a narrowing `A: B: { … }`, left to right.
fn both_parts<'a>(e: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
            both_parts(left, out);
            both_parts(right, out);
        }
        _ => out.push(e),
    }
}

fn walk<'a>(e: &'a ast::Expr, own: &mut dyn FnMut(&'a ast::Expr) -> bool, out: &mut Vec<&'a ast::Pattern>) {
    use ast::ExprKind as K;
    match &e.kind {
        K::Number(_)
        | K::Text(_)
        | K::Regex(_)
        | K::Bool(_)
        | K::Name(_)
        | K::Outer { .. }
        | K::Any
        | K::Never
        | K::Id { .. }
        | K::Subject
        | K::FieldName(_) => {}
        K::Section(x) | K::Neg(x) | K::Not(x) | K::In(x) => walk(x, own, out),
        K::Field { base, .. } => walk(base, own, out),
        K::Index { base, index } => {
            walk(base, own, out);
            walk(index, own, out);
        }
        K::Slice { base, from, to } => {
            walk(base, own, out);
            for x in [from, to].into_iter().flatten() {
                walk(x, own, out);
            }
        }
        K::Range { from, to } => {
            walk(from, own, out);
            if let Some(t) = to {
                walk(t, own, out);
            }
        }
        K::Bound { value, .. } => walk(value, own, out),
        K::Is { value, pattern } => {
            if is_event(value) {
                out.push(pattern);
            }
            walk(value, own, out);
        }
        K::Binary { op: ast::BinOp::Both, .. } => {
            let mut parts = Vec::new();
            both_parts(e, &mut parts);
            // braces narrowed by a value that takes events: its own `event`
            if parts.iter().any(|p| matches!(p.kind, K::Struct { .. })) && own(e) {
                return;
            }
            for p in parts {
                walk(p, own, out);
            }
        }
        K::Binary { left, right, .. } => {
            walk(left, own, out);
            walk(right, own, out);
        }
        K::List { items, rest } => {
            for x in items {
                walk(x, own, out);
            }
            if let Some(r) = rest {
                walk(r, own, out);
            }
        }
        K::Concat { parts, .. } => {
            for p in parts {
                walk(p.inner(), own, out);
            }
        }
        K::Repeat { group, count } => {
            walk(group, own, out);
            walk(count, own, out);
        }
        K::Struct { entries } => {
            if writes(entries, EVENT) || writes(entries, EVENTS) {
                return;
            }
            for en in entries {
                match en {
                    ast::Entry::Statement(st) => {
                        if let ast::Left::Pattern(_) = &st.left {
                            walk(&st.right, own, out);
                        }
                    }
                    ast::Entry::Copy { from, .. } => walk(from, own, out),
                    ast::Entry::Rule(r) => {
                        if !r.key.makes(EVENT) {
                            walk(&r.value, own, out);
                        }
                    }
                }
            }
        }
        K::ListFor(f) | K::StructFor(f) => {
            for c in &f.clauses {
                walk(&c.list, own, out);
            }
            if !f.clauses.iter().any(|c| c.pattern.makes(EVENT)) {
                walk(&f.body, own, out);
            }
        }
        K::Match { subject, arms } => {
            let mine = is_event(subject);
            walk(subject, own, out);
            for a in arms {
                if mine {
                    out.push(&a.pattern);
                }
                if !a.pattern.makes(EVENT) {
                    walk(&a.result, own, out);
                }
            }
        }
    }
}

/// The value a watch in a pattern watches, and the other fields it narrows but `old` and
/// `new` (which say which changes the arm takes, not which value): `watched: too_hot` of
/// `c: Changed: { watched: too_hot }`. `None` for a pattern that narrows no `watched`.
pub fn watch_of(p: &ast::Pattern) -> Option<(&ast::Expr, Vec<String>)> {
    match &p.kind {
        ast::PatternKind::Within { pattern, set } => {
            let mut parts = Vec::new();
            both_parts(set, &mut parts);
            for part in parts {
                let ast::ExprKind::Struct { entries } = &part.kind else { continue };
                let of = entries.iter().find_map(|en| match en {
                    ast::Entry::Statement(st) if st.left.as_name().is_some_and(|n| n.name == "watched") => Some(&st.right),
                    _ => None,
                });
                if let Some(of) = of {
                    let others = entries
                        .iter()
                        .filter_map(|en| match en {
                            ast::Entry::Statement(st) => match st.left.as_name() {
                                Some(n) if !["watched", "old", "new"].contains(&n.name.as_str()) => Some(format!("{}: {}", n.name, st.right)),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect();
                    return Some((of, others));
                }
            }
            watch_of(pattern)
        }
        _ => None,
    }
}
