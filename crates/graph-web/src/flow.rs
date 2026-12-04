//! The Runner panel's view of a program (worker job `flow`): every input with its whole set
//! and the editor that set gives (`graph_codegen::runner::editor_with`), its current choices
//! when they depend on other inputs, and the refusal of the value given, at the exact place
//! in it (`comments[2].author`); and every struct Rust runs, with its inputs, its outputs and
//! which inputs each output reads.
//!
//! What an editor cannot show of a set is not dropped: a part of the set the widget does not
//! keep a value in (a condition, `% 2 == 0`, a struct's condition across its fields) is
//! marked `checked` with the set as written, and the value given is checked against it by
//! the evaluator here. A part whose set is said with another input (`author: in users`) is
//! marked `from` those inputs, and its choices are the ones those inputs give now. A part
//! another value decides (`user: author`) is marked `decided_by`, and is shown, not edited.

use super::*;
use graph_codegen::runner::{editor_with, field_path, member_path, widget_set, Marks};
use graph_compiler::book::view::InputShape as S;
use graph_syntax::book::{self as ast, BinOp, Entry, ExprKind};

/// The program of this text, compiled once in this worker (`worker::compile`).
fn compile(src: &str) -> Result<std::rc::Rc<graph_compiler::book::BookProgram>, graph_compiler::Error> {
    let t = std::time::Instant::now();
    let r = super::compile(src);
    trace(&format!("compile {} bytes: {:?}", src.len(), t.elapsed()));
    r
}

/// (`FLOW_TIMES` set: where a job spends its time, on stderr)
pub(crate) fn trace(what: &str) {
    if std::env::var_os("FLOW_TIMES").is_some() {
        eprintln!("flow: {what}");
    }
}

/// Every name `name`'s statements read, and those their statements read, and so on.
fn reads_of(roles: &Roles, name: &str) -> std::collections::HashSet<String> {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut todo = vec![name.to_string()];
    while let Some(n) = todo.pop() {
        for u in roles.uses.get(&n).into_iter().flatten() {
            if seen.insert(u.clone()) {
                todo.push(u.clone());
            }
        }
    }
    seen
}

/// The program with values given to its inputs: a statement each, in the order of the
/// names (statements about different names mean the same in any order, and the same text
/// is the same program to `compile`, which keeps it).
fn with(src: &str, values: &[(String, String)]) -> String {
    let mut out = src.to_string();
    let mut values: Vec<&(String, String)> = values.iter().collect();
    values.sort_by(|a, b| a.0.cmp(&b.0));
    for (n, v) in values {
        out.push_str(&format!("\n{n}: {v};"));
    }
    out
}

fn why_of(e: &graph_compiler::Error) -> String {
    format!("{}: {}", e.code, e.one_line())
}

/// The statement that says an input's set: its right side, from the last statement about
/// the name (the one the notebook's runtime would narrow).
fn statement_of(src: &str, name: &str) -> Option<ast::Expr> {
    let p = ast::parse_program_str(src).ok()?;
    p.items.iter().rev().find_map(|i| match i {
        ast::Item::Statement(s) if s.left.as_name().is_some_and(|n| n.name == name) => Some(s.right.clone()),
        _ => None,
    })
}

/// Whether a name is said as a set whose members another input decides
/// (`comments: [{ author: in users }; _]`): an input all the same, given a value written in
/// the language (`/api/tree` takes it so, its editor being made with the others given).
pub(crate) fn said_as_a_set(src: &str, name: &str) -> bool {
    statement_of(src, name).is_some_and(|e| set_form(&e))
}

/// Whether an expression says a set at its top (a list of members of a set, a struct of
/// sets, `in xs`, a bound, a regex, `a: b`, `a | b`), rather than working a value out of
/// others (a field read, arithmetic, a `match`).
fn set_form(e: &ast::Expr) -> bool {
    match &e.kind {
        ExprKind::Repeat { .. } | ExprKind::Struct { .. } | ExprKind::In(_) | ExprKind::Bound { .. } | ExprKind::Section(_) | ExprKind::Regex(_) | ExprKind::Any => true,
        ExprKind::List { items, rest: None } => items.iter().all(set_form),
        ExprKind::Binary { op: BinOp::Both | BinOp::Either, left, right, .. } => set_form(left) || set_form(right),
        ExprKind::Name(_) => true,
        _ => false,
    }
}

/// The text of a span of `src` (1-based lines, 0-based columns): an expression as written.
fn span_text(src: &str, sp: proc_macro2::Span) -> Option<String> {
    let (s, e) = (sp.start(), sp.end());
    if s.line == 0 {
        return None;
    }
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::new();
    for l in s.line..=e.line {
        let chars: Vec<char> = lines.get(l - 1)?.chars().collect();
        let a = if l == s.line { s.column } else { 0 };
        let b = if l == e.line { e.column.min(chars.len()) } else { chars.len() };
        if a <= b {
            out.extend(&chars[a..b]);
        }
        if l != e.line {
            out.push('\n');
        }
    }
    Some(out)
}

/// Whether a set written as a list of structs, a struct or a list says nothing beyond its
/// parts that its editor does not show: a list `[m; _]`, a struct of fields with no
/// conditions and no copies. Its parts' own sets are checked on their own.
fn plain_form(e: &ast::Expr) -> bool {
    match &e.kind {
        ExprKind::Repeat { group, count } => {
            // `_`, or at most so many (the editor's most)
            let count_shown = matches!(count.kind, ExprKind::Any | ExprKind::Bound { op: ast::Compare::Le, .. });
            count_shown && matches!(&group.kind, ExprKind::List { items, rest: None } if items.len() == 1 && (plain_form(&items[0]) || member_of_set(&items[0])))
        }
        ExprKind::Struct { entries } => entries.iter().all(|en| match en {
            Entry::Statement(s) => s.left.as_name().is_some() && (plain_form(&s.right) || !matches!(s.right.kind, ExprKind::Repeat { .. } | ExprKind::Struct { .. })),
            Entry::Copy { .. } | Entry::Rule(_) => false,
        }),
        _ => false,
    }
}

/// A list's members written as a set's name (`[Item; <= 4]`): what that set says of each
/// member is checked as the members' own set (the probe at `[]`).
fn member_of_set(e: &ast::Expr) -> bool {
    matches!(e.kind, ExprKind::Name(_))
}

/// The names an expression reads (`in users` reads `users`).
fn names_in(e: &ast::Expr) -> Vec<String> {
    let mut out = Vec::new();
    e.each(&mut |x: &ast::Expr| {
        if let ExprKind::Name(n) | ExprKind::Outer { name: n, .. } = &x.kind {
            if !out.iter().any(|q: &String| *q == n.name) {
                out.push(n.name.to_string());
            }
        }
    });
    out
}

/// The input of the program a struct's given field is, when it is one: the field written as
/// the program's name (`{ celsius }`, `name: ^name`, `{ temp: celsius }`), or a field the
/// struct reads without writing it (a name of the file read as a value is its field of that
/// name: `Out: { total: n + m }` takes `n`), followed through a struct of the program it
/// reads (`Greeting: { html: page.html }` with `page: { name, … }` takes `page.name`,
/// which is `name`). A field the struct says a set for (`was: Count`) is its own: `None`.
pub(crate) fn input_at(prog: &ast::Program, start: &str, path: &[String], inputs: &[String]) -> Option<String> {
    fn top<'a>(prog: &'a ast::Program, name: &str) -> Option<&'a ast::Expr> {
        prog.items.iter().rev().find_map(|i| match i {
            ast::Item::Statement(s) if s.left.as_name().is_some_and(|n| n.name == name) => Some(&s.right),
            _ => None,
        })
    }
    fn go(prog: &ast::Program, start: &str, path: &[String], inputs: &[String], depth: usize) -> Option<String> {
        if path.is_empty() {
            return inputs.iter().any(|i| i == start).then(|| start.to_string());
        }
        if depth > 16 {
            return None;
        }
        let stmt = top(prog, start)?;
        // the structs gone into, the outermost first
        let mut chain: Vec<&ast::Expr> = vec![stmt];
        for (k, seg) in path.iter().enumerate() {
            let here = chain.last().copied()?;
            let Some(right) = expr_at(here, seg) else {
                // not written: the struct reads the file's name of it (only its own fields)
                return if k == 0 { go(prog, seg, &path[1..], inputs, depth + 1) } else { None };
            };
            let rest = &path[k + 1..];
            match &right.kind {
                // `^name`: the name `up` structs out; past the outermost, the file's
                ExprKind::Outer { name, up } if *up as usize >= chain.len() => return go(prog, &name.name, rest, inputs, depth + 1),
                // a name no struct around has as a field is the file's
                ExprKind::Name(n) if !chain.iter().any(|c| expr_at(c, &n.name).is_some()) => return go(prog, &n.name, rest, inputs, depth + 1),
                ExprKind::Struct { .. } | ExprKind::Binary { op: BinOp::Both, .. } => chain.push(right),
                _ => return None,
            }
        }
        None
    }
    go(prog, start, path, inputs, 0)
}

/// The name a path of reads starts at (`comments[0].user` starts at `comments`).
fn root_name(e: &ast::Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Name(n) | ExprKind::Outer { name: n, .. } => Some(&n.name),
        ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => root_name(base),
        _ => None,
    }
}

/// What the statement of an input says of each part of it, by path: the inputs a part's set
/// is said with (`from`), and a part another value decides (`decided`).
fn syntax_marks(e: &ast::Expr, at: &str, inputs: &[String], me: &str, fields: &[String], marks: &mut Marks) {
    match &e.kind {
        ExprKind::Binary { op: BinOp::Both, left, right, .. } => {
            syntax_marks(left, at, inputs, me, fields, marks);
            syntax_marks(right, at, inputs, me, fields, marks);
        }
        ExprKind::Repeat { group, .. } => {
            if let ExprKind::List { items, rest: None } = &group.kind {
                if let [m] = items.as_slice() {
                    syntax_marks(m, &member_path(at), inputs, me, fields, marks);
                }
            }
        }
        ExprKind::Struct { entries } => {
            let own: Vec<String> = entries
                .iter()
                .filter_map(|en| match en {
                    Entry::Statement(s) => s.left.as_name().map(|n| n.name.to_string()),
                    _ => None,
                })
                .collect();
            for en in entries {
                if let Entry::Statement(s) = en {
                    if let Some(n) = s.left.as_name() {
                        syntax_marks(&s.right, &field_path(at, &n.name), inputs, me, &own, marks);
                    }
                }
            }
        }
        _ => {
            // a field written as another value (`user: author`, `user: comments[0].user`):
            // decided by it, when that is an input (or this one) and not a field beside it
            if !at.is_empty() {
                if let Some(r) = root_name(e) {
                    let plain = matches!(e.kind, ExprKind::Name(_) | ExprKind::Outer { .. } | ExprKind::Field { .. } | ExprKind::Index { .. });
                    let outer = matches!(e.kind, ExprKind::Outer { .. }) || !fields.iter().any(|f| f == r);
                    if plain && outer && (inputs.iter().any(|i| i == r) || r == me) {
                        marks.decided.insert(at.to_string(), e.to_string());
                        return;
                    }
                }
            }
            let from: Vec<String> = names_in(e).into_iter().filter(|n| n != me && inputs.contains(n) && !fields.contains(n)).collect();
            if !from.is_empty() {
                marks.from.insert(at.to_string(), from);
            }
        }
    }
}

/// The expression a statement writes for a part of its value (`[].author` of
/// `[{ author: in users }; _]` is `in users`).
fn expr_at<'a>(e: &'a ast::Expr, path: &str) -> Option<&'a ast::Expr> {
    if path.is_empty() {
        return Some(e);
    }
    match &e.kind {
        ExprKind::Binary { op: BinOp::Both, left, right, .. } => expr_at(left, path).or_else(|| expr_at(right, path)),
        ExprKind::Repeat { group, .. } => match (&group.kind, path.strip_prefix("[]")) {
            (ExprKind::List { items, rest: None }, Some(rest)) if items.len() == 1 => expr_at(&items[0], rest.trim_start_matches('.')),
            _ => None,
        },
        ExprKind::Struct { entries } => {
            let cut = path.find(['.', '[']).unwrap_or(path.len());
            let (head, rest) = (&path[..cut], path[cut..].trim_start_matches('.'));
            entries.iter().find_map(|en| match en {
                Entry::Statement(st) if st.left.as_name().is_some_and(|n| n.name == head) => expr_at(&st.right, rest),
                _ => None,
            })
        }
        _ => None,
    }
}

/// Each part of a shape that has a set of its own as the language writes it (a number, a
/// text, a value typed in the language), by path.
fn leaf_sets(s: &S, at: &str, out: &mut Vec<(String, S)>) {
    match s {
        S::Text { .. } | S::Str { .. } | S::Number { .. } => out.push((at.to_string(), s.clone())),
        S::Optional(x) => leaf_sets(x, at, out),
        S::List { member, .. } | S::SetData { member } => leaf_sets(member, &member_path(at), out),
        S::Tuple(items) => {
            for (k, x) in items.iter().enumerate() {
                leaf_sets(x, &format!("{at}[{k}]"), out);
            }
        }
        S::Struct { fields, .. } => {
            for (f, x) in fields {
                leaf_sets(x, &field_path(at, f), out);
            }
        }
        _ => {}
    }
}

fn set_of(s: &S) -> Option<&str> {
    match s {
        S::Text { set, .. } | S::Str { set, .. } | S::Number { set, .. } => Some(set),
        _ => None,
    }
}

/// Of each probe `(widget) is (set)`, whether the program says `true`: every value the
/// widget lets through is in the set. Each is asked of the program `base` as it is (the
/// program it is compiled once for, `compile`), as a statement of it would be worked out:
/// read where the program's names are. One the program gives no value is not true.
fn probes_true(base: &str, probes: &[String]) -> Vec<bool> {
    if probes.is_empty() {
        return Vec::new();
    }
    let t = std::time::Instant::now();
    let Ok(p) = compile(base) else {
        return vec![false; probes.len()];
    };
    let out = probes
        .iter()
        .map(|probe| {
            p.eval_expr(probe, &[])
                .and_then(|h| p.look(&h))
                .is_ok_and(|l| matches!(l, graph_compiler::book::data::Look::Bool(true)))
        })
        .collect();
    trace(&format!("probes ({}): {:?}", probes.len(), t.elapsed()));
    out
}

/// Where in a value given to an input it is refused: the deepest part whose own set refuses
/// it (`comments[2].author`), with the compiler's reason; `None` when no part does (the whole
/// is refused: its length, a condition across its fields).
fn refused_part(base: &str, name: &str, s: &S, v: &Value) -> Option<(String, String)> {
    // each part with a set of its own, with what was given there
    fn parts(s: &S, v: &Value, at: &str, out: &mut Vec<(String, String, String)>) {
        match (s, v) {
            (S::Values(vals), _) => {
                // a value not one of them is written as its kind writes it, to be refused
                let quoted = vals.iter().any(|x| x.starts_with('"'));
                let t = crate::ui::shape_text(s, v).ok().or_else(|| match v {
                    Value::String(t) if quoted => Some(format!("{t:?}")),
                    Value::String(t) => Some(t.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                });
                if let Some(t) = t {
                    out.push((at.to_string(), vals.join(" | "), t));
                }
            }
            (S::Text { set, .. } | S::Str { set, .. } | S::Number { set, .. }, _) => {
                if let Ok(t) = crate::ui::shape_text(s, v) {
                    out.push((at.to_string(), set.clone(), t));
                }
            }
            (S::Optional(x), Value::Object(o)) if o.contains_key("some") => parts(x, &o["some"], at, out),
            (S::List { member, .. } | S::SetData { member }, Value::Array(xs)) => {
                for (k, x) in xs.iter().enumerate() {
                    parts(member, x, &format!("{at}[{k}]"), out);
                }
            }
            (S::Tuple(items), Value::Array(xs)) => {
                for (k, (i, x)) in items.iter().zip(xs).enumerate() {
                    parts(i, x, &format!("{at}[{k}]"), out);
                }
            }
            (S::Struct { fields, .. }, Value::Object(o)) => {
                for (f, x) in fields {
                    if let Some(y) = o.get(f) {
                        parts(x, y, &format!("{at}.{f}"), out);
                    }
                }
            }
            _ => {}
        }
    }
    let mut ps = Vec::new();
    parts(s, v, name, &mut ps);
    if ps.is_empty() {
        return None;
    }
    let mut text = base.to_string();
    for (k, (_, set, given)) in ps.iter().enumerate() {
        text.push_str(&format!("\n__flow_part_{k}: ({set}): ({given});"));
    }
    let e = super::compile(&text).err()?;
    let msg = e.one_line();
    let k: usize = msg.split("`__flow_part_").nth(1)?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    let (path, _, _) = &ps[k];
    let why = msg.replace(&format!("`__flow_part_{k}` has no value: "), "").replace(&format!("`__flow_part_{k}`"), "it");
    Some((path.clone(), plain_lines(&format!("{}: {why}", e.code), base.lines().count())))
}

/// A shape with each part another value decides (`user: author`) left out: the page does
/// not write it, the program gives it.
fn without_decided(s: &S, decided: &HashMap<String, String>) -> S {
    fn drop(s: &mut S, path: &str) {
        let (head, rest) = match path.strip_prefix("[]") {
            Some(r) => ("[]", r.trim_start_matches('.')),
            None => {
                let cut = path.find(['.', '[']).unwrap_or(path.len());
                (&path[..cut], path[cut..].trim_start_matches('.'))
            }
        };
        match s {
            S::Optional(x) => drop(x, path),
            S::List { member, .. } | S::SetData { member } if head == "[]" => drop(member, rest),
            S::Struct { fields, .. } if rest.is_empty() => fields.retain(|(f, _)| f != head),
            S::Struct { fields, .. } => {
                if let Some((_, x)) = fields.iter_mut().find(|(f, _)| f == head) {
                    drop(x, rest);
                }
            }
            _ => {}
        }
    }
    let mut s = s.clone();
    for path in decided.keys() {
        drop(&mut s, path);
    }
    s
}

/// The set of a struct's own field that Rust's `run` takes (`was` of `step: { was: Count,
/// … }`), as written, with its shape, where it starts, and the probe of its widget (`(w) is
/// (set)`; none when no widget keeps a value of it). `None` when the field is no set the
/// program can say on its own (its set is said with the struct's other fields).
fn field_set(p: &graph_compiler::book::BookProgram, src: &str, name: &str, path: &[String]) -> Option<(String, S, Option<(String, bool)>, Option<String>)> {
    let full = format!("{name}.{}", path.join("."));
    let t = p.tree(&full, 1, 50).ok()?;
    let shape = t.shape.filter(|_| t.kind == "set")?;
    let written = statement_of(src, name).and_then(|e| expr_at(&e, &path.join(".")).and_then(|x| span_text(src, x.span)));
    let set = written.unwrap_or_else(|| t.text.clone());
    let probe = widget_set(&editor_with(&shape, &Marks::default())).map(|w| format!("({w}) is ({set})"));
    Some((set, shape, t.default, probe))
}

/// The editor of such a field: a part of its set the widget does not keep (`shown` false) is
/// marked `checked`.
fn field_editor(set: &str, shape: &S, default: Option<(String, bool)>, shown: bool) -> (String, graph_ui::Ui, Option<Value>) {
    let mut marks = Marks::default();
    if !shown {
        marks.checked.insert(String::new(), set.to_string());
    }
    let ui = editor_with(shape, &marks);
    let start = default
        .map(|(t, _)| t)
        .or_else(|| shape.start())
        .and_then(|t| crate::ui::shape_value(shape, &t))
        .or_else(|| serde_json::from_str(&graph_codegen::runner::start_of(&ui).to_string()).ok());
    (set.to_string(), ui, start)
}

/// A struct Rust runs, as lowering says it (`graph_compiler`'s `RunnerInfo`): what it is
/// given (path, kind) and what it gives.
struct Runner {
    name: String,
    rust_name: String,
    inputs: Vec<(Vec<String>, String)>,
    outputs: Vec<Vec<String>>,
}

impl Runner {
    fn json(&self) -> Value {
        json!({ "name": self.name, "rust_name": self.rust_name, "inputs": self.inputs, "outputs": self.outputs })
    }
    fn of_json(v: &Value) -> Option<Runner> {
        Some(Runner {
            name: v["name"].as_str()?.to_string(),
            rust_name: v["rust_name"].as_str()?.to_string(),
            inputs: serde_json::from_value(v["inputs"].clone()).ok()?,
            outputs: serde_json::from_value(v["outputs"].clone()).ok()?,
        })
    }
}

/// A text's hash, to name it short.
fn text_hash(t: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    t.hash(&mut h);
    h.finish()
}

/// The `flow` job. `src` is the program; `exported` the program with the `build.visible` lines
/// its runner adds (the structs Rust runs); `given` the values given so far
/// (`[[path, value, kind]]`, `kind` `"ui"` for a value in its editor's JSON form, else a
/// value written in the language); `cells` the notebook's cells, to say which declares each
/// input.
pub(crate) fn flow_job(src: &str, exported: &str, names: &[String], questions: &Value, given: &Value, cells: &[notebook::Cell], known: &Value) -> Result<Value, String> {
    let asked: Vec<String> = questions
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|q| q[1].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x[1].as_str().map(str::to_string))
        .collect();
    let roles = roles(src, &asked);
    // the runners: which struct takes which input, and which it keeps (lowered first, so
    // that what lowering takes is given back before the program is compiled)
    let t = std::time::Instant::now();
    let runners: Vec<Runner> = match known["runners"].as_array() {
        Some(rs) => rs.iter().filter_map(Runner::of_json).collect(),
        None if exported.trim().is_empty() => Vec::new(),
        None => lowered(exported)
            .map(|c| c.items.runners.into_iter().map(|r| Runner { name: r.name, rust_name: r.rust_name, inputs: r.inputs, outputs: r.outputs }).collect())
            .unwrap_or_default(),
    };
    trace(&format!("lowered: {:?}", t.elapsed()));
    let p0 = compile(src).map_err(|e| why_of(&e))?;
    // the inputs: names written as a set and nothing more, that the program takes as values.
    // One whose set is said with another input (`in users`) may have no editor until that
    // one is given: it is looked at again with the others given.
    let mut inputs: Vec<(String, S, String, Option<(String, bool)>)> = Vec::new();
    let mut later: Vec<String> = Vec::new();
    // (a name whose set is said with another input's value, `[{ author: in users }; _]`, is
    // one `roles` counts as computed from it; it is still a set to give a value of)
    let candidates: Vec<&String> = names
        .iter()
        .filter(|r| roles.taken.contains(*r) && (!roles.computed.contains(*r) || statement_of(src, r).is_some_and(|e| set_form(&e))))
        .collect();
    let cand_names: Vec<String> = candidates.iter().map(|n| n.to_string()).collect();
    for r in &candidates {
        // a set said with another input is looked at with that one given
        let mut m = Marks::default();
        if let Some(e) = statement_of(src, r) {
            syntax_marks(&e, "", &cand_names, r, &[], &mut m);
        }
        if !m.from.is_empty() {
            later.push((*r).clone());
            continue;
        }
        match p0.tree(r, 1, 50) {
            Ok(t) if t.kind == "set" => match t.shape {
                Some(sh) => inputs.push(((*r).clone(), sh, t.text.clone(), t.default.clone())),
                None => later.push((*r).clone()),
            },
            Ok(_) => {}
            Err(_) => later.push((*r).clone()),
        }
    }
    let mut values: Vec<(String, String, Value)> = Vec::new();
    let mut refusals: HashMap<String, (String, String)> = HashMap::new();
    // what the page sent for each input, written or not
    let mut sent: HashMap<String, Value> = HashMap::new();
    let mut taken: Vec<(String, String, Value)> = Vec::new();
    let pairs = |vs: &[(String, String, Value)]| -> Vec<(String, String)> { vs.iter().map(|(p, t, _)| (p.clone(), t.clone())).collect() };
    for round in 0..2 {
        if round == 1 {
            if later.is_empty() {
                break;
            }
            let Ok(q) = compile(&with(src, &pairs(&taken))) else { break };
            for r in &later {
                if let Ok(t) = q.tree(r, 1, 50) {
                    if let (true, Some(sh)) = (t.kind == "set", t.shape) {
                        inputs.push((r.clone(), sh, t.text.clone(), t.default.clone()));
                    }
                }
            }
        }
        // the values given to the inputs found in this round: each written in the language,
        // the last of each path
        let fresh: Vec<String> = inputs.iter().map(|(n, ..)| n.clone()).filter(|n| (round == 0) != later.contains(n)).collect();
        let mut these: Vec<(String, String, Value)> = Vec::new();
        for g in given.as_array().into_iter().flatten() {
            let path = g[0].as_str().unwrap_or("").to_string();
            if !fresh.contains(&path) {
                continue;
            }
            let Some((_, sh, ..)) = inputs.iter().find(|(n, ..)| *n == path) else { continue };
            let text = match g[2].as_str().unwrap_or("value") {
                "ui" => {
                    // a part another value decides (`user: author`) is the program's to give:
                    // what the page sent for it is not written, and `:` gives it to each
                    // member (book: data/lists.md, "`:` works position by position")
                    let mut m = Marks::default();
                    if let Some(e) = statement_of(src, &path) {
                        syntax_marks(&e, "", &cand_names, &path, &[], &mut m);
                    }
                    crate::ui::shape_text(&without_decided(sh, &m.decided), &g[1])
                }
                kind => Ok(literal(kind, g[1].as_str().unwrap_or(""))),
            };
            these.retain(|(p, ..)| *p != path);
            refusals.remove(&path);
            sent.insert(path.clone(), g[1].clone());
            match text {
                Ok(t) => these.push((path, t, g[1].clone())),
                Err(why) => {
                    refusals.insert(path.clone(), (path, why));
                }
            }
        }
        // each value taken on top of those taken before it; one the program refuses is not
        let mut all = taken.clone();
        all.extend(these.iter().cloned());
        if compile(&with(src, &pairs(&all))).is_ok() {
            taken = all;
        } else {
            for v in &these {
                let mut trial = taken.clone();
                trial.push(v.clone());
                match compile(&with(src, &pairs(&trial))) {
                    Ok(_) => taken = trial,
                    Err(e) => { 
                        refusals.insert(v.0.clone(), (v.0.clone(), plain_lines(&why_of(&e), src.lines().count())));
                    }
                }
            }
        }
        values.extend(these);
    }
    let input_names: Vec<String> = inputs.iter().map(|(n, ..)| n.clone()).collect();
    // the structs Rust sees, in the program's order, each with the fields it lists (the Application
    // tab is these, whether or not Rust can run them yet)
    let mut exports: Vec<Value> = Vec::new();
    if let Ok(prog) = ast::parse_program_str(src) {
        for n in &graph_compiler::book::settings::visible_in_text(&prog) {
            if exports.iter().any(|x| x["name"] == json!(n)) {
                continue;
            }
            let fields: Vec<String> = p0.tree(n, 1, 200).map(|t| t.children.into_iter().map(|(l, _)| l).collect()).unwrap_or_default();
            // its inputs: the inputs of the program it reads, through the names it reads, in
            // the program's order (a field it lists, `{ n }`, or a name one of its fields
            // reads, `a: foo.a` with `foo: { a: n * 2 }`)
            let mut read: Vec<String> = statement_of(src, n).map(|e| names_in(&e)).unwrap_or_default();
            let mut k = 0;
            while k < read.len() && read.len() < 400 {
                if !input_names.contains(&read[k]) {
                    for m in statement_of(src, &read[k]).map(|e| names_in(&e)).unwrap_or_default() {
                        if !read.contains(&m) {
                            read.push(m);
                        }
                    }
                }
                k += 1;
            }
            let inputs: Vec<&String> = input_names.iter().filter(|x| read.contains(x) || fields.contains(x)).collect();
            exports.push(json!({ "name": n, "fields": fields, "inputs": inputs }));
        }
    }
    let p = compile(&with(src, &pairs(&taken))).map_err(|e| why_of(&e))?;

    // the probes answered before, of this program (`known`), by their base and text
    let mut answers: HashMap<(String, String), bool> = HashMap::new();
    let mut known_probes: HashMap<String, bool> = known["probes"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_bool()?))).collect()).unwrap_or_default();
    let probe_key = |base: &str, text: &str| format!("{:x}|{text}", text_hash(base));
    // the fields of their own the structs take (a Messages runner's `was`), each with its
    // set, its shape and the probe of its widget
    let mut own_fields: HashMap<(String, String), (String, S, Option<(String, bool)>, Option<String>)> = HashMap::new();
    let parsed = ast::parse_program_str(src).ok();
    let input_of = |r: &str, path: &[String]| -> Option<String> { input_at(parsed.as_ref()?, r, path, &input_names) };
    for r in &runners {
        for (path, ..) in &r.inputs {
            if input_of(&r.name, path).is_some() {
                continue;
            }
            if let Some(f) = field_set(&p0, src, &r.name, path) {
                own_fields.insert((r.name.to_string(), path.join(".")), f);
            }
        }
    }
    // each input, up to the probes of its widgets
    struct Prep {
        name: String,
        s0: S,
        default: Option<(String, bool)>,
        stmt: Option<ast::Expr>,
        marks: Marks,
        base: String,
        shape: S,
        whole: String,
        probes: Vec<(String, String, String)>,
        /// the program the probes are asked of: the program alone, for a set said with no
        /// other input; else with the other inputs given
        probe_base: String,
    }
    trace(&format!("own fields: {:?}", t.elapsed()));
    let mut preps: Vec<Prep> = Vec::new();
    for (name, s0, set, default) in &inputs {
        // the other inputs given, those the input's statements read (through the names they
        // read): a name's value is what its statements make of the names they read, so the
        // others are no part of its set, and the program given only these is the same for
        // every value of the others (and so compiled once for them)
        let reads = reads_of(&roles, name);
        let others: Vec<(String, String, Value)> = taken.iter().filter(|(p, ..)| p != name && reads.contains(p)).cloned().collect();
        let stmt = statement_of(src, name);
        // what the statement says of the parts: their sets said with other inputs, and
        // parts other values decide
        let mut marks = Marks::default();
        if let Some(e) = &stmt {
            syntax_marks(e, "", &input_names, name, &[], &mut marks);
        }
        let depends = !marks.from.is_empty() || !marks.decided.is_empty() || roles.uses.get(name).is_some_and(|u| u.iter().any(|x| x != name && input_names.contains(x)));
        // the shape as it is now, with the other inputs given: a choice said with them is
        // the choices they give
        let base = with(src, &pairs(&others));
        let shape = if depends && !others.is_empty() {
            compile(&base).ok().and_then(|q| q.tree(name, 1, 50).ok()).and_then(|t| t.shape).unwrap_or_else(|| s0.clone())
        } else {
            s0.clone()
        };
        // what a widget cannot show: each part with a set of its own whose widget lets
        // through more than it, and the whole
        let mut leaves = Vec::new();
        leaf_sets(&shape, "", &mut leaves);
        let mut probes: Vec<(String, String, String)> = Vec::new();
        for (at, leaf) in &leaves {
            if marks.decided.contains_key(at) {
                continue;
            }
            let Some(lset) = set_of(leaf) else { continue };
            let w = widget_set(&editor_with(leaf, &Marks::default()));
            match w {
                Some(w) => probes.push((at.clone(), lset.to_string(), format!("({w}) is ({lset})"))),
                None => {
                    marks.checked.insert(at.clone(), lset.to_string());
                }
            }
        }
        let whole = stmt.as_ref().and_then(|e| span_text(src, e.span)).unwrap_or_else(|| set.clone());
        // a list of a set's members (`[Item; <= 4]`): each member's editor against that set
        if let Some(ExprKind::Repeat { group, .. }) = stmt.as_ref().map(|e| &e.kind) {
            if let ExprKind::List { items, rest: None } = &group.kind {
                if let ([m], S::List { member, .. }) = (items.as_slice(), &shape) {
                    if member_of_set(m) && !leaves.iter().any(|(at, _)| at == "[]") {
                        let mset = m.to_string();
                        match widget_set(&editor_with(member, &Marks::default())) {
                            Some(w) => probes.push(("[]".into(), mset.clone(), format!("({w}) is ({mset})"))),
                            None => {
                                marks.checked.insert("[]".into(), mset);
                            }
                        }
                    }
                }
            }
        }
        if !leaves.iter().any(|(at, _)| at.is_empty()) && !stmt.as_ref().is_some_and(plain_form) {
            match widget_set(&editor_with(&shape, &marks)) {
                Some(w) => probes.push((String::new(), whole.clone(), format!("({w}) is ({whole})"))),
                None => {
                    marks.checked.insert(String::new(), whole.clone());
                }
            }
        }
        let probe_base = if depends { base.clone() } else { src.to_string() };
        preps.push(Prep { name: name.clone(), s0: s0.clone(), default: default.clone(), stmt, marks, base, shape, whole, probes, probe_base });
    }
    // every probe, asked in one program for each base (the program alone, for most)
    let mut asked: Vec<(String, Vec<String>)> = Vec::new();
    let mut ask = |base: &str, text: &str| match asked.iter_mut().find(|(b, _)| b == base) {
        Some((_, ts)) => {
            if !ts.iter().any(|t| t == text) {
                ts.push(text.to_string());
            }
        }
        None => asked.push((base.to_string(), vec![text.to_string()])),
    };
    for pr in &preps {
        for (_, _, t) in &pr.probes {
            ask(&pr.probe_base, t);
        }
    }
    for (.., w) in own_fields.values() {
        if let Some(w) = w {
            ask(src, w);
        }
    }
    for (base, texts) in &asked {
        // (one answered before, or a widget's set written as the set itself, is known)
        let mut new: Vec<String> = Vec::new();
        for t in texts {
            if let Some(ok) = known_probes.get(&probe_key(base, t)) {
                answers.insert((base.clone(), t.clone()), *ok);
            } else if t.strip_prefix('(').and_then(|x| x.split_once(") is (")).is_some_and(|(w, set)| set.strip_suffix(')') == Some(w)) {
                answers.insert((base.clone(), t.clone()), true);
            } else {
                new.push(t.clone());
            }
        }
        for (t, ok) in new.iter().zip(probes_true(base, &new)) {
            answers.insert((base.clone(), t.clone()), ok);
            known_probes.insert(probe_key(base, t), ok);
        }
    }
    let answer = |base: &str, text: &str| answers.get(&(base.to_string(), text.to_string())).copied().unwrap_or(false);
    let mut out_inputs = Vec::new();
    for Prep { name, s0, default, stmt, mut marks, base, shape, whole, probes, probe_base } in preps {
        let (name, s0, default) = (&name, &s0, &default);
        for (at, lset, t) in &probes {
            if !answer(&probe_base, t) {
                marks.checked.insert(at.clone(), lset.clone());
            }
        }
        let mut ui = editor_with(&shape, &marks);
        // a part another value decides that is one value now (`user: author`, `author`
        // given) is not in the shape (nothing to give it): it is shown all the same, with the
        // editor it had before, marked as decided; what the page sends for it is not used
        // a part whose set is said with inputs not given yet has no editor of its own: it
        // is typed in the language, and checked live, until they are given
        for (at, from) in &marks.from {
            if at_path(&shape, at).is_none() {
                let said = stmt.as_ref().and_then(|e| expr_at(e, at)).and_then(|x| span_text(src, x.span)).unwrap_or_default();
                let typed = graph_ui::Ui::Checked { of: Box::new(graph_ui::Ui::Expr { set: said.clone() }), set: said };
                add_field(&mut ui, at, graph_ui::Ui::From { of: Box::new(typed), from: from.clone() });
            }
        }
        for (at, by) in &marks.decided {
            if at_path(&shape, at).is_none() {
                let before = at_path(s0, at).map(|x| editor_with(x, &Marks::default())).unwrap_or(graph_ui::Ui::Expr { set: by.clone() });
                add_field(&mut ui, at, graph_ui::Ui::Decided { of: Box::new(before), by: by.clone() });
            }
        }
        // the choices of the parts said with other inputs, as they are now
        let mut options = serde_json::Map::new();
        fn choices(ui: &graph_ui::Ui) -> Option<Value> {
            use graph_ui::Ui;
            match ui {
                Ui::OneOf { values, .. } => Some(Value::Array(values.iter().map(|v| serde_json::from_str(&v.to_string()).unwrap_or(Value::Null)).collect())),
                Ui::Enum { variants, .. } if variants.iter().all(|(_, u)| *u == Ui::Unit) => Some(json!(variants.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>())),
                Ui::Int { min: Some(a), max: Some(b), .. } => {
                    let (a, b) = (a.parse::<i128>().ok()?, b.parse::<i128>().ok()?);
                    (b >= a && b - a < 64).then(|| json!((a..=b).map(|x| x as i64).collect::<Vec<_>>()))
                }
                Ui::Checked { of, .. } | Ui::From { of, .. } | Ui::Decided { of, .. } | Ui::Option(of) => choices(of),
                _ => None,
            }
        }
        fn add_field(ui: &mut graph_ui::Ui, path: &str, field: graph_ui::Ui) {
            use graph_ui::Ui;
            let (parent, name) = match path.rfind('.') {
                Some(k) => (&path[..k], &path[k + 1..]),
                None if path.starts_with("[]") => return,
                None => ("", path),
            };
            fn find<'a>(ui: &'a mut Ui, path: &str) -> Option<&'a mut Ui> {
                if path.is_empty() {
                    return match ui {
                        Ui::Checked { of, .. } | Ui::From { of, .. } | Ui::Option(of) => find(of, path),
                        other => Some(other),
                    };
                }
                match ui {
                    Ui::Checked { of, .. } | Ui::From { of, .. } | Ui::Option(of) => find(of, path),
                    Ui::List { item, .. } | Ui::Set { item } => find(item, path.strip_prefix("[]")?.trim_start_matches('.')),
                    Ui::Struct { fields, .. } => {
                        let cut = path.find(['.', '[']).unwrap_or(path.len());
                        let (head, rest) = (&path[..cut], path[cut..].trim_start_matches('.'));
                        find(&mut fields.iter_mut().find(|(f, _)| f == head)?.1, rest)
                    }
                    _ => None,
                }
            }
            if let Some(Ui::Struct { fields, .. }) = find(ui, parent) {
                if !fields.iter().any(|(f, _)| f == name) {
                    fields.push((name.to_string(), field));
                }
            }
        }
        fn at_path<'a>(s: &'a S, path: &str) -> Option<&'a S> {
            if path.is_empty() {
                return Some(s);
            }
            let (head, rest) = match path.strip_prefix("[]") {
                Some(r) => ("[]", r.strip_prefix('.').unwrap_or(r)),
                None => {
                    let cut = path.find(['.', '[']).unwrap_or(path.len());
                    (&path[..cut], path[cut..].strip_prefix('.').unwrap_or(&path[cut..]))
                }
            };
            match (s, head) {
                (S::List { member, .. } | S::SetData { member }, "[]") => at_path(member, rest),
                (S::Optional(x), _) => at_path(x, path),
                (S::Struct { fields, .. }, f) => at_path(&fields.iter().find(|(g, _)| g == f)?.1, rest),
                _ => None,
            }
        }
        for at in marks.from.keys() {
            let c = at_path(&shape, at).map(|x| editor_with(x, &Marks::default())).and_then(|u| choices(&u));
            options.insert(at.clone(), c.unwrap_or(Value::Null));
        }
        // the value given: taken, or refused (where, and why); the last one taken stays
        let given_value = taken.iter().find(|(p, ..)| p == name).map(|(_, _, v)| v.clone());
        let refusal = refusals.get(name).map(|(_, why)| {
            let at = sent.get(name).and_then(|v| refused_part(&base, name, &shape, v));
            match at {
                Some((path, w)) => json!({ "path": path, "why": w, "whole": why }),
                None => json!({ "path": name, "why": why }),
            }
        });
        let start = default
            .as_ref()
            .map(|(t, _)| t.clone())
            .or_else(|| shape.start())
            .and_then(|t| crate::ui::shape_value(&shape, &t))
            .or_else(|| serde_json::from_str(&graph_codegen::runner::start_of(&ui).to_string()).ok())
            .map(|v| json!([v]));
        let cell = cells.iter().rev().find(|c| defined_names(&c.code).contains(name)).map(|c| c.id.clone());
        out_inputs.push(json!({
            "path": name,
            "set": whole,
            "ui": crate::ui::json_of(&ui),
            "start": start,
            "value": given_value.map(|v| json!([v])),
            // (the value taken, as the language writes it)
            "text": taken.iter().find(|(p, ..)| p == name).map(|(_, t, _)| t.clone()),
            "cell": cell,
            "from": marks.from.values().flatten().fold(Vec::<String>::new(), |mut a, n| { if !a.contains(n) { a.push(n.clone()); } a }),
            "options": options,
            "refusal": refusal,
        }));
    }

    // the structs Rust runs: what each takes and gives, and which inputs each output reads
    let mut structs = Vec::new();
    let mut taken_by_some: Vec<String> = Vec::new();
    for r in &runners {
        let ins: Vec<Value> = r
            .inputs
            .iter()
            .map(|(path, kind)| {
                let input = input_of(&r.name, path);
                if let Some(top) = &input {
                    if !taken_by_some.contains(top) {
                        taken_by_some.push(top.clone());
                    }
                }
                let mut x = json!({ "path": path.join("."), "kind": kind, "input": input });
                // a field of its own that `run` takes (a Messages runner's `was`): its set
                // as the program says it, and the editor that set gives
                if input.is_none() {
                    let f = own_fields.get(&(r.name.to_string(), path.join(".")));
                    if let Some((set, ui, start)) = f.map(|(set, shape, default, w)| field_editor(set, shape, default.clone(), w.as_ref().is_some_and(|w| answer(src, w)))) {
                        x["set"] = json!(set);
                        x["ui"] = crate::ui::json_of(&ui);
                        x["start"] = json!(start.map(|v| json!([v])));
                    }
                }
                x
            })
            .collect();
        let outs: Vec<Value> = r
            .outputs
            .iter()
            .map(|path| {
                let full = format!("{}.{}", r.name, path.join("."));
                json!({ "path": path.join("."), "set": p.type_of(&full).ok(), "value": p.show(&full).ok() })
            })
            .collect();
        // each output: the inputs its steps reach
        let mut reads = serde_json::Map::new();
        if let Some(r) = known["reads"][&r.name].as_object() {
            reads = r.clone();
        } else if let Ok(steps) = p0.steps(&r.name) {
            let prefix = format!("{}.", r.name);
            let ins_of = |k: usize| -> Vec<String> {
                let mut seen = vec![k];
                let mut found = Vec::new();
                let mut i = 0;
                while i < seen.len() {
                    let st = &steps[seen[i]];
                    if st.op == "input" {
                        let at = if st.path.is_empty() { st.text.clone() } else { st.path.clone() };
                        let at = at.strip_prefix(&prefix).unwrap_or(&at).to_string();
                        if !found.contains(&at) {
                            found.push(at);
                        }
                    }
                    for &x in &st.reads {
                        if x < steps.len() && !seen.contains(&x) {
                            seen.push(x);
                        }
                    }
                    i += 1;
                }
                found
            };
            for path in &r.outputs {
                let want = format!("{prefix}{}", path.join("."));
                if let Some(k) = steps.iter().rposition(|st| st.path == want) {
                    reads.insert(path.join("."), json!(ins_of(k)));
                }
            }
        }
        structs.push(json!({ "name": r.name, "rust": r.rust_name, "inputs": ins, "outputs": outs, "reads": reads }));
    }
    trace(&format!("structs: {:?}", t.elapsed()));
    let extras: Vec<&String> = input_names.iter().filter(|n| !taken_by_some.contains(n)).collect();
    // what does not change while the program does not (the structs Rust runs, what each
    // output reads, the probes answered of the program alone), for the server to give the
    // next job of this program; a probe asked with values given is kept for those values
    let reads: serde_json::Map<String, Value> = structs.iter().map(|x| (x["name"].as_str().unwrap_or("").to_string(), x["reads"].clone())).collect();
    // what the program can be handed: its kinds of event, each field's editor, and where
    // an event can be sent (the Events pane, on the evaluator's runtime)
    let events = if known["events"].is_object() { known["events"].clone() } else { hearing(&p0, src) };
    Ok(json!({
        "inputs": out_inputs,
        "structs": structs,
        "exports": exports,
        "events": events,
        "extras": extras,
        "refusals": refusals.values().map(|(p, w)| json!([p, w])).collect::<Vec<_>>(),
        "known": {
            "runners": runners.iter().map(Runner::json).collect::<Vec<_>>(),
            "reads": reads,
            "probes": known_probes,
            "events": events,
        },
    }))
}

/// What a program on events can be handed, as the Events pane offers it: the program's
/// inputs as the runtime finds them (`App::input_kinds`: a thing's input by the thing's id
/// path, a topic by its statement), and each kind of event they take with the editor of each
/// of its fields (the field's set, as an input's is), where each starts (its `to`, the first
/// input that takes it), and whether it is only sent inside the program (`inside`: written
/// only as what a piece sends, its `send`, as the page's watches send theirs) or
/// can come from outside. An empty list of kinds when the program takes no event.
fn hearing(p: &graph_compiler::book::BookProgram, src: &str) -> Value {
    let none = json!({ "kinds": [] });
    let Ok(prog) = ast::parse_program_str(src) else { return none };
    // the files it includes, and those they include, each once
    let mut included = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    // (a program that writes no list of any length and no `EventHandler`, nor any file it
    // includes, takes no event: it is not started to find out)
    let mut may_take = src.contains("; _]") || src.contains("EventHandler");
    let mut todo: Vec<String> = prog.items.iter().filter_map(|i| if let ast::Item::Include(x) = i { Some(x.file.clone()) } else { None }).collect();
    while let Some(f) = todo.pop() {
        if seen.contains(&f) {
            continue;
        }
        seen.push(f.clone());
        let Some(t) = crate::file_text(&f) else { continue };
        may_take |= t.contains("; _]") || t.contains("EventHandler");
        let Ok(p) = ast::parse_program_str(t) else { continue };
        for i in p.items {
            match i {
                ast::Item::Include(x) => todo.push(x.file.clone()),
                other => included.push(other),
            }
        }
    }
    if !may_take {
        return none;
    }
    let Ok((mut app, _)) = graph_compiler::book::events::App::with_files(src, None, crate::files()) else { return none };
    let Ok(inputs) = app.input_kinds() else { return none };
    if inputs.is_empty() {
        return none;
    }
    let own: Vec<&ast::Item> = prog.items.iter().collect();
    let all: Vec<&ast::Item> = own.iter().copied().chain(included.iter()).collect();
    let defs = event_kinds(&all);
    let (sent_inside, elsewhere) = where_written(&all);
    // each kind an input takes, in the order met: the program's own kinds for an input that
    // takes any event
    let mut kinds: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    for (input, takes) in &inputs {
        let names: Vec<String> = match takes {
            Some(ks) => ks.clone(),
            None => event_kinds(&own).into_iter().map(|(k, _)| k).collect(),
        };
        for k in names {
            let Some((_, fields)) = defs.iter().find(|(n, _)| *n == k) else { continue };
            match kinds.iter_mut().find(|(n, _, _)| *n == k) {
                Some((_, _, ins)) => ins.push(input.clone()),
                None => kinds.push((k.clone(), fields.clone(), vec![input.clone()])),
            }
        }
    }
    let kinds: Vec<Value> = kinds
        .iter()
        .map(|(kind, fields, ins)| {
            let mut uis = Vec::new();
            let mut start = serde_json::Map::new();
            start.insert("to".into(), json!(ins[0]));
            for f in fields {
                let (ui, at) = match p.tree(&format!("{kind}.{f}"), 1, 50) {
                    Ok(t) if t.kind == "set" && t.shape.is_some() => {
                        let shape = t.shape.unwrap();
                        let (_, ui, at) = field_editor(&t.text, &shape, t.default.clone(), true);
                        (crate::ui::json_of(&ui), at)
                    }
                    Ok(t) => (json!({ "kind": "expr", "set": t.text }), None),
                    Err(_) => (json!({ "kind": "expr", "set": "" }), None),
                };
                if let Some(v) = at {
                    start.insert(f.clone(), v);
                }
                uis.push(json!([f, ui]));
            }
            let inside = sent_inside.contains(kind) && !elsewhere.contains(kind);
            json!({ "name": kind, "fields": uis, "start": start, "inputs": ins, "inside": inside })
        })
        .collect();
    let to: Vec<Value> = inputs.iter().map(|(n, _)| json!([n, { "kind": "unit" }])).collect();
    json!({ "kinds": kinds, "to": { "kind": "enum", "name": "Input", "variants": to } })
}

/// The kinds of event the statements `items` write: a statement whose value is written in
/// braces with an `id` of its own (`Increment: { id }`), with its other fields (but `to` and
/// `place`, which the runtime reads and gives).
fn event_kinds(items: &[&ast::Item]) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for i in items {
        let ast::Item::Statement(s) = i else { continue };
        let Some(n) = s.left.as_name() else { continue };
        let ExprKind::Struct { entries } = &s.right.kind else { continue };
        let names: Vec<String> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::Statement(f) => f.left.as_name().map(|n| n.name.to_string()),
                _ => None,
            })
            .collect();
        if !names.iter().any(|f| f == "id") || out.iter().any(|(k, _)| *k == n.name) {
            continue;
        }
        out.push((n.name.to_string(), names.into_iter().filter(|f| !matches!(f.as_str(), "id" | "to" | "place")).collect()));
    }
    out
}

/// The names written as what a piece sends (in a field `send`), and those
/// written anywhere else but a set of lists (`[Tick; _]`).
fn where_written(items: &[&ast::Item]) -> (std::collections::HashSet<String>, std::collections::HashSet<String>) {
    use std::collections::{HashMap, HashSet};
    fn names(e: &ast::Expr, into: &mut HashMap<String, i64>, by: i64) {
        e.each(&mut |x| {
            if let ExprKind::Name(n) = &x.kind {
                *into.entry(n.name.to_string()).or_default() += by;
            }
        });
    }
    // every name written, less those in what pieces send and in sets of lists
    let mut counts: HashMap<String, i64> = HashMap::new();
    let mut sent: HashMap<String, i64> = HashMap::new();
    for i in items {
        let ast::Item::Statement(s) = i else { continue };
        names(&s.right, &mut counts, 1);
        s.right.each(&mut |x| match &x.kind {
            ExprKind::Struct { entries } => {
                for en in entries {
                    if let Entry::Statement(f) = en {
                        if f.left.as_name().is_some_and(|n| n.name == "send") {
                            names(&f.right, &mut sent, 1);
                        }
                    }
                }
            }
            ExprKind::Repeat { group, .. } => {
                let mut taken = HashMap::new();
                names(group, &mut taken, 1);
                for (k, n) in taken {
                    *counts.entry(k).or_default() -= n;
                }
            }
            _ => {}
        });
    }
    let inside: HashSet<String> = sent.iter().filter(|(_, n)| **n > 0).map(|(k, _)| k.clone()).collect();
    let elsewhere = counts.iter().filter(|(k, n)| **n - sent.get(*k).copied().unwrap_or(0) > 0).map(|(k, _)| k.clone()).collect();
    (inside, elsewhere)
}

