//! The Values view (`/api/tree`): every name of the program as a tree of values, its
//! inputs with where they start, the values given written back into the program, and the
//! JSON the page reads.

use super::*;
use std::collections::BTreeMap;

/// The tree of a node of the Values view, as JSON: its path, what it is, how it is written,
/// whether the view opens it, its page when it is `Html`, and its entries.
pub(crate) fn tree_json(
    n: &graph_compiler::book::view::TreeNode,
    at: &str,
    inputs: &HashMap<String, Value>,
) -> Value {
    let path = if n.path.is_empty() {
        at.to_string()
    } else {
        format!("{at}.{}", n.path.join("."))
    };
    let mut v = json!({
        "path": path,
        "kind": n.kind,
        "text": n.text,
        "open": n.open,
        "more": n.more,
        "children": n.children.iter().map(|(label, c)| {
            let mut c = tree_json(c, at, inputs);
            c["label"] = json!(label);
            c
        }).collect::<Vec<_>>(),
    });
    if let Some(h) = &n.html {
        v["html"] = json!(h);
    }
    // a list of the HTML library's nodes is shown as the page they make
    if let Some(nodes) = &n.nodes {
        v["html"] = json!(render_nodes(nodes));
        v["html_nodes"] = json!(true);
    }
    if let Some(sh) = &n.shape {
        v["shape"] = shape_json(sh);
    }
    if let Some(i) = inputs.get(&path) {
        v["input"] = i.clone();
    }
    if let Some((d, plain)) = &n.default {
        v["default"] = json!({ "text": d, "rust_default": plain });
    }
    v
}

/// A list of the HTML library's nodes as HTML, by graph-html's own renderer.
pub fn render_nodes(nodes: &[graph_compiler::book::view::HtmlNode]) -> String {
    use graph_compiler::book::view::HtmlNode as H;
    let ns: Vec<graph_html::Node> = nodes
        .iter()
        .map(|n| match n {
            H::Open { kind, attrs } => graph_html::Node::Open(graph_html::Open {
                kind: kind.clone(),
                attrs: attrs
                    .iter()
                    .map(|(name, value)| graph_html::Attr {
                        name: name.clone(),
                        value: value.clone(),
                    })
                    .collect::<Vec<_>>()
                    .into(),
            }),
            H::Text(t) => graph_html::Node::Text(graph_html::Text(t.clone())),
            H::Close => graph_html::Node::Close(graph_html::Close),
        })
        .collect();
    graph_html::render(&ns)
}

/// The editor of an input, as JSON for the page.
pub(crate) fn shape_json(s: &graph_compiler::book::view::InputShape) -> Value {
    use graph_compiler::book::view::InputShape as S;
    match s {
        S::Text { set, start } => json!({ "kind": "text", "set": set, "start": start }),
        S::Bool => json!({ "kind": "bool" }),
        S::Str { set, start } => json!({ "kind": "str", "set": set, "start": start }),
        S::Number {
            set,
            start,
            whole,
            min,
            max,
            float,
        } => json!({
            "kind": "number", "set": set, "start": start, "whole": whole,
            "min": min, "max": max, "float": float,
        }),
        S::Values(v) => json!({ "kind": "values", "values": v }),
        S::Either(alts) => json!({
            "kind": "either",
            "alts": alts.iter().map(|(label, x)| json!({ "label": label, "shape": shape_json(x) })).collect::<Vec<_>>(),
        }),
        S::Optional(x) => json!({ "kind": "optional", "inner": shape_json(x) }),
        S::List { member, max } => {
            json!({ "kind": "list", "member": shape_json(member), "max": max })
        }
        S::Struct { name, fields } => json!({
            "kind": "struct", "name": name,
            "fields": fields.iter().map(|(f, x)| json!([f, shape_json(x)])).collect::<Vec<_>>(),
        }),
        S::Choice { alts, tell } => json!({
            "kind": "choice",
            "alts": alts.iter().map(shape_json).collect::<Vec<_>>(),
            "tell": tell.as_ref().map(|(f, vals)| json!({ "field": f, "values": vals })),
        }),
        S::Map { key, value } => {
            json!({ "kind": "map", "key": shape_json(key), "value": shape_json(value) })
        }
        S::SetData { member } => json!({ "kind": "set", "member": shape_json(member) }),
    }
}

/// The notebook's Values view: every name of the program as a tree of values, with the values given
/// so far (`given`: `[[path, text, kind]]`). A field nothing decides (what a struct Rust
/// runs takes as an input) is an input: it starts at the `Default` of its store (or the
/// least member of its set that can be named) and can be edited; the program is compiled
/// again with every input given (section 13: running is giving more).
pub(crate) fn tree_job(
    src: &str,
    names: &[String],
    base_names: &[String],
    given: &Value,
    questions: &Value,
) -> Result<Value, String> {
    // the inputs: the given fields of each struct Rust would run. Only the program's own
    // names have inputs here: a statement about a name of an included file would make a
    // new name, which hides the included one (book section 12), so its fields cannot be
    // given by a statement of the program
    let mut inputs: Vec<(String, String, bool)> = Vec::new();
    let mut runners = Vec::new();
    // only the names the program is for have inputs, not its definitions (`definitions`)
    let asked: Vec<String> = questions
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|q| q[1].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x[1].as_str().map(str::to_string))
        .collect();
    let (defs, computed) = definitions(src, &asked);
    let names_with_inputs: Vec<String> = names.iter().filter(|n| !defs.contains(*n)).cloned().collect();
    let every_name = names;
    let names = &names_with_inputs[..];
    // a struct the program gives fields to with `&` (`Room & { w: 3 }`) is offered folded:
    // its inputs start given by nothing, and its tree is closed with where it is used
    let used = given_where_used(src);
    if let Ok(c) = lowered(src) {
        for r in c.items.runners {
            if !names.contains(&r.name) {
                continue;
            }
            for (p, k, kept) in &r.inputs {
                inputs.push((format!("{}.{}", r.name, p.join(".")), k.clone(), *kept));
            }
            runners.push(r.name.clone());
        }
    }
    // every field of such a struct that nothing decides is an input too (one no output
    // reads yet), with where it starts
    let mut starts: HashMap<String, (String, bool)> = HashMap::new();
    let mut set_text: HashMap<String, String> = HashMap::new();
    let mut shapes: HashMap<String, Value> = HashMap::new();
    if let Ok(p0) = compile(src) {
        type Found = Vec<(String, Option<(String, bool)>, String, Option<Value>)>;
        fn sets(n: &graph_compiler::book::view::TreeNode, at: &str, out: &mut Found) {
            // a field of a member of a list is part of that list's value, given with it
            if n.kind == "set"
                && n.given
                && !n.path.is_empty()
                && !n.path.iter().any(|x| x.chars().all(|c| c.is_ascii_digit()))
            {
                out.push((
                    format!("{at}.{}", n.path.join(".")),
                    n.default.clone(),
                    n.text.clone(),
                    n.shape.as_ref().map(shape_json),
                ));
            }
            for (_, c) in &n.children {
                sets(c, at, out);
            }
        }
        // and the values of the program (names not written as sets, `form`, not `Item`)
        // that Rust cannot run yet (a field of a kind with no store, such as a map): what
        // they wait for is given here all the same
        let mut values_of_program = Vec::new();
        for n in names {
            if !runners.contains(n) {
                runners.push(n.clone());
                values_of_program.push(n.clone());
            }
        }
        for r in &runners {
            if let Ok(t) = p0.tree(r, 6, 50) {
                let mut found = Vec::new();
                // a value of the program that is still a set (`age: Int32 & >= 18;`) is
                // an input itself, given with a statement of its own (`age: 40;`)
                if t.kind == "set" && values_of_program.contains(r) && !computed.contains(r) {
                    found.push((
                        r.clone(),
                        t.default.clone(),
                        t.text.clone(),
                        t.shape.as_ref().map(shape_json),
                    ));
                }
                sets(&t, r, &mut found);
                for (path, d, text, shape) in found {
                    set_text.insert(path.clone(), text);
                    if let Some(sh) = shape {
                        shapes.insert(path.clone(), sh);
                    }
                    if !inputs.iter().any(|(p, _, _)| *p == path) {
                        inputs.push((path.clone(), "value".into(), false));
                    }
                    if let Some(d) = d {
                        starts.insert(path, d);
                    }
                }
            }
        }
    }
    let mut raw: Vec<(String, String)> = given
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    let path = x[0].as_str().unwrap_or("").to_string();
                    let kind = x[2].as_str().unwrap_or("value");
                    (path, literal(kind, x[1].as_str().unwrap_or("")))
                })
                .filter(|(p, v)| !p.is_empty() && !v.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();
    let with = |values: &[(String, String)]| -> String {
        let mut out = src.to_string();
        if values.is_empty() {
            return out;
        }
        let split: Vec<(Vec<String>, String)> = values
            .iter()
            .map(|(p, v)| (p.split('.').map(|x| x.to_string()).collect(), v.clone()))
            .collect();
        // one statement for each name: `name: { field: value, … };`
        let mut tops: Vec<String> = Vec::new();
        for (p, _) in &split {
            if !tops.contains(&p[0]) {
                tops.push(p[0].clone());
            }
        }
        for t in tops {
            let sub: Vec<(Vec<String>, String)> = split
                .iter()
                .filter(|(p, _)| p[0] == t && p.len() > 1)
                .map(|(p, v)| (p[1..].to_vec(), v.clone()))
                .collect();
            if !sub.is_empty() {
                out.push_str(&format!("\n{t}: {};", nested(&sub)));
            }
            // a name given whole
            if let Some((_, v)) = split.iter().rev().find(|(p, _)| p[0] == t && p.len() == 1) {
                out.push_str(&format!("\n{t}: {v};"));
            }
        }
        out
    };
    // a path given more than once takes its last value; when that one is refused, the one
    // before it stands (a value refused is not taken: the last one taken stays)
    let last_of_each = |raw: &[(String, String)]| -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for (p, v) in raw {
            out.retain(|(q, _)| q != p);
            out.push((p.clone(), v.clone()));
        }
        out
    };
    let mut values = last_of_each(&raw);
    // the inputs not given start at their defaults
    let first = compile(&with(&values));
    let mut refused = None;
    let p = match first {
        Ok(p) => p,
        Err(e) => {
            // a value given that the program refuses is not taken: the last one given (the
            // one just edited) is taken back, or, if that is not enough, all of them
            let mut why = format!("{}: {}", e.code, e.message);
            let not_taken = raw.pop();
            values = last_of_each(&raw);
            let p = match compile(&with(&values)) {
                Ok(p) => p,
                Err(_) => {
                    values.clear();
                    compile(src).map_err(|e| format!("{}: {}", e.code, e.message))?
                }
            };
            // a list refused for one of its members names that member
            if let Some((path, text)) = &not_taken {
                if let Some(w) = member_refused(&with(&values), path, text, shapes.get(path)) {
                    why = w;
                }
            }
            refused = Some(plain_lines(&why, src.lines().count()));
            p
        }
    };
    let mut candidates: Vec<(String, String, bool)> = Vec::new();
    let folded = |path: &str| used.contains_key(path.split('.').next().unwrap_or(path));
    for (path, _, _) in &inputs {
        if values.iter().any(|(p, _)| p == path) || folded(path) {
            continue;
        }
        if let Some((d, plain)) = starts.get(path) {
            candidates.push((path.clone(), d.clone(), *plain));
        }
    }
    // every input started at once; when the program refuses that, half of them at a time,
    // in order, each half split again until the one input it refuses is found (one compile
    // per input refused and its halves, not one per input: the sensor's 140 inputs, 24 of
    // them refused, were 140 compiles on every edit)
    let mut started: Vec<(String, String, bool)> = Vec::new();
    let mut p = p;
    let mut groups = vec![candidates];
    while let Some(group) = groups.pop() {
        if group.is_empty() {
            continue;
        }
        let mut all = values.clone();
        all.extend(
            started
                .iter()
                .chain(&group)
                .map(|(a, b, _)| (a.clone(), b.clone())),
        );
        match compile(&with(&all)) {
            Ok(q) => {
                p = q;
                started.extend(group);
            }
            Err(_) if group.len() > 1 => {
                let mut first = group;
                let second = first.split_off(first.len() / 2);
                // the first half is tried first (the stack's top)
                groups.push(second);
                groups.push(first);
            }
            Err(_) => {}
        }
    }
    let mut all = values.clone();
    all.extend(started.iter().map(|(a, b, _)| (a.clone(), b.clone())));
    let input_info: HashMap<String, Value> = inputs
        .iter()
        .map(|(path, kind, kept)| {
            let given = values.iter().find(|(p, _)| p == path).map(|(_, v)| v.clone());
            let st = started.iter().find(|(p, _, _)| p == path);
            let start = st.map(|(_, v, _)| v.clone());
            let rust_default = st.is_some_and(|(_, _, d)| *d);
            let next = if *kept {
                let (head, rest) = path.split_once('.').unwrap_or((path, ""));
                p.view(&format!("{head}.next.{rest}")).ok()
            } else {
                None
            };
            (
                path.clone(),
                json!({ "kind": kind, "kept": kept, "given": given, "start": start, "rust_default": rust_default, "set": set_text.get(path), "shape": shapes.get(path),
                        "pick": given.is_none() && start.is_none(), "next": next }),
            )
        })
        .collect();
    let tree = |n: &str| -> Value {
        match p.tree(n, 6, 50) {
            Ok(t) => tree_json(&t, n, &input_info),
            Err(e) => {
                json!({ "path": n, "kind": "error", "text": format!("{}: {}", e.code, e.message), "children": [] })
            }
        }
    };
    let names_v: Vec<Value> = every_name
        .iter()
        .map(|n| {
            let mut t = tree(n);
            t["label"] = json!(n);
            if let Some(lines) = used.get(n) {
                let at: Vec<String> = lines.iter().map(|l| format!("line {l}")).collect();
                t["open"] = json!(false);
                t["folded"] = json!(format!(
                    "given its fields where it is used ({})",
                    at.join(", ")
                ));
            }
            t
        })
        .collect();
    let base_v: Vec<Value> = base_names
        .iter()
        .map(|n| {
            let mut t = tree(n);
            t["label"] = json!(n);
            t["open"] = json!(false);
            t
        })
        .collect();
    // Questions are evaluated after discovering and applying the program's inputs. A bad
    // question must not stop the Values tree or another cell's preview from updating.
    let questions: Vec<&Value> = questions.as_array().into_iter().flatten().collect();
    let query_source = |qs: &[&Value]| {
        let mut text = with(&all);
        for q in qs {
            for expression in q[1].as_array().into_iter().flatten() {
                if let (Some(name), Some(expr)) = (expression[0].as_str(), expression[1].as_str()) {
                    text.push_str(&format!("\n{name}: {expr};"));
                }
            }
        }
        text
    };
    let query_program = if questions.is_empty() {
        None
    } else {
        compile(&query_source(&questions)).ok()
    };
    let results: Vec<Value> = questions
        .iter()
        .map(|q| {
            let id = q[0].as_str().unwrap_or("");
            let names: Vec<String> = q[1]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x[0].as_str().map(str::to_string))
                .collect();
            if let Some(program) = &query_program {
                return cell_result_json(&notebook::answer_questions(program, id, &names));
            }
            match compile(&query_source(&[q])) {
                Ok(program) => cell_result_json(&notebook::answer_questions(&program, id, &names)),
                Err(e) => cell_result_json(&notebook::CellResult {
                    id: id.into(),
                    output: format!("error {}: {}", e.code, e.message),
                    error: true,
                    html: None,
                    template: None,
                }),
            }
        })
        .collect();
    Ok(json!({
        "names": names_v,
        "loaded": base_v,
        "inputs": input_info,
        // the values given and taken (not those started at their defaults), written in the
        // language: what the page gives again after a refusal
        "given": values.iter().map(|(p, v)| json!([p, v])).collect::<Vec<_>>(),
        "refused": refused,
        "results": results,
    }))
}

/// The names of the program's own statements that are given fields with `&` somewhere in it
/// (`Room & { w: 3 }`, `(esc & { of: name }).html`): an `&` with a name on one side and a
/// struct written out on the other. Each with the lines it is given fields on.
pub(crate) fn given_where_used(src: &str) -> BTreeMap<String, Vec<usize>> {
    use graph_syntax::book::{self as ast, BinOp, ExprKind};
    let mut out: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let Ok(p) = ast::parse_program_str(src) else {
        return out;
    };
    let mut note = |e: &ast::Expr| {
        if let ExprKind::Binary {
            op: BinOp::Both,
            left,
            right,
            ..
        } = &e.kind
        {
            let name = match (&left.kind, &right.kind) {
                (ExprKind::Name(n), ExprKind::Struct { .. })
                | (ExprKind::Struct { .. }, ExprKind::Name(n)) => n,
                _ => return,
            };
            let lines = out.entry(name.name.clone()).or_default();
            let l = ast::line(e.span);
            if !lines.contains(&l) {
                lines.push(l);
            }
        }
    };
    for it in &p.items {
        if let ast::Item::Statement(st) = it {
            st.each_expr(&mut note);
        }
    }
    out
}

/// Why a list given to `path` is refused, when one of its members is not in the list's
/// member set: that member (counted from 1, and as the language indexes it) and the
/// compiler's reason. `None` when every member is (the list is refused for its length, say),
/// or the member set cannot be written.
fn member_refused(program: &str, path: &str, text: &str, shape: Option<&Value>) -> Option<String> {
    use graph_syntax::book::{self as ast, ExprKind};
    let shape = shape?;
    if shape["kind"] != "list" {
        return None;
    }
    let m = &shape["member"];
    let set = match m["kind"].as_str()? {
        "str" | "number" | "text" => m["set"].as_str()?.to_string(),
        "values" => m["values"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" | "),
        "bool" => "Bool".to_string(),
        "struct" => m["name"].as_str()?.to_string(),
        _ => return None,
    };
    let p = ast::parse_program_str(&format!("__given: {text};")).ok()?;
    let ast::Item::Statement(st) = p.items.first()? else {
        return None;
    };
    let ExprKind::List { items, rest: None } = &st.right.kind else {
        return None;
    };
    for (k, item) in items.iter().enumerate() {
        let probe = format!("{program}\n__member: ({set}) & ({item});");
        if let Err(e) = compile(&probe) {
            let msg = e
                .message
                .replace("`__member` has no value: ", "")
                .replace("in `__member`, ", "")
                .replace("`__member`", "it");
            return Some(format!(
                "{}: member {} of `{path}` (`{path}[{k}]`): {msg}",
                e.code,
                k + 1
            ));
        }
    }
    None
}

/// A refusal's words with its line numbers made plain: a line of the values given (written
/// after the program's `lines`) is "the value given"; a line of the program is left out,
/// since the program's lines are not the cells' lines.
pub(crate) fn plain_lines(msg: &str, lines: usize) -> String {
    let mut out = String::new();
    let mut rest = msg;
    while let Some(at) = rest.find("(line ") {
        let after = &rest[at + 6..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let tail = &after[digits.len()..];
        let close = tail.find(')');
        let (Ok(n), Some(close)) = (digits.parse::<usize>(), close) else {
            out.push_str(&rest[..at + 6]);
            rest = after;
            continue;
        };
        // what follows the number up to `)`: nothing, or `, column C`
        let column = &tail[..close];
        if !(column.is_empty() || column.starts_with(", column")) {
            out.push_str(&rest[..at + 6]);
            rest = after;
            continue;
        }
        let before = &rest[..at];
        if n > lines {
            out.push_str(before);
            out.push_str(if column.is_empty() { "(the value given)" } else { "(in the value given)" });
        } else {
            out.push_str(before.strip_suffix(' ').unwrap_or(before));
        }
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The program's definitions: the names it uses, and uses only as sets. A name is used as a
/// set where a set stands: on the right of a statement or a field (`mode: Mode`), on either
/// side of `&` or `|` (`Room & { w: 3 }`, `Circle | Square`), as the members of a list of
/// sets (`[Item; <= 4]`), copied with `..`, or in a pattern (`x is Teen`). It is read as a
/// value everywhere else: by a computation (`age + 1`), a field read (`kitchen.area`), a
/// comparison, a text with holes, a `match`, or a walk, in a statement or in a question of
/// the notebook (a question that is only a name shows it, as written: `Teen`).
///
/// Each use of a definition is a value of its own (`kitchen` is `Room` given its fields), so
/// nothing needs the definition's own fields, and it has no inputs (book section 12: inputs
/// are the fields nothing decides that something needs). A name nothing uses is what the
/// program is for: its fields that nothing decides are inputs.
///
/// Also the names a statement computes, reading another name's value (`size:
/// kitchen.area`): what they are follows from others, so they are not inputs either, even
/// while still sets.
pub(crate) fn definitions(
    src: &str,
    questions: &[String],
) -> (
    std::collections::HashSet<String>,
    std::collections::HashSet<String>,
) {
    use graph_syntax::book::{self as ast, BinOp, Entry, ExprKind, Left, PatternKind};
    use std::collections::HashSet;
    // the expressions that stand where a set stands (by address; found before their parts,
    // as `Expr::each` visits an expression before what is inside it)
    fn mark_pattern(p: &ast::Pattern, set: &mut HashSet<*const ast::Expr>) {
        match &p.kind {
            PatternKind::Name(_) | PatternKind::Any => {}
            PatternKind::Within { pattern, set: s } => {
                mark_pattern(pattern, set);
                set.insert(&**s as *const _);
            }
            PatternKind::List { items, rest } => {
                for q in items {
                    mark_pattern(q, set);
                }
                if let Some(r) = rest {
                    mark_pattern(r, set);
                }
            }
            PatternKind::Struct { fields } => {
                for f in fields {
                    mark_pattern(&f.pattern, set);
                }
            }
            PatternKind::Seq { parts } => {
                for q in parts {
                    mark_pattern(q.inner(), set);
                }
            }
            PatternKind::Test(e) => {
                set.insert(e as *const _);
            }
        }
    }
    fn mark_statement(st: &ast::Statement, set: &mut HashSet<*const ast::Expr>) {
        set.insert(&st.right as *const _);
        if let Left::Pattern(p) = &st.left {
            mark_pattern(p, set);
        }
    }
    // each name with whether it was read as a value somewhere
    type Uses = std::collections::HashMap<String, bool>;
    // a name a pattern tests against (`x is Teen`) is used as a set
    fn pattern_names(p: &ast::Pattern, uses: &mut Uses) {
        match &p.kind {
            PatternKind::Name(n) => {
                uses.entry(n.name.clone()).or_default();
            }
            PatternKind::Within { pattern, .. } => pattern_names(pattern, uses),
            PatternKind::List { items, rest } => {
                for q in items {
                    pattern_names(q, uses);
                }
                if let Some(r) = rest {
                    pattern_names(r, uses);
                }
            }
            PatternKind::Struct { fields } => {
                for f in fields {
                    pattern_names(&f.pattern, uses);
                }
            }
            PatternKind::Seq { parts } => {
                for q in parts {
                    pattern_names(q.inner(), uses);
                }
            }
            PatternKind::Any | PatternKind::Test(_) => {}
        }
    }
    fn walk(root: &ast::Expr, set: &mut HashSet<*const ast::Expr>, uses: &mut Uses) -> bool {
        let mut reads = false;
        root.each(&mut |e: &ast::Expr| {
            let here = set.contains(&(e as *const _));
            match &e.kind {
                ExprKind::Name(n) => {
                    *uses.entry(n.name.clone()).or_default() |= !here;
                    reads |= !here;
                }
                ExprKind::Binary {
                    op: BinOp::Both | BinOp::Either,
                    left,
                    right,
                    ..
                } => {
                    set.insert(&**left as *const _);
                    set.insert(&**right as *const _);
                }
                ExprKind::List { items, rest } if here => {
                    for x in items {
                        set.insert(x as *const _);
                    }
                    if let Some(r) = rest {
                        set.insert(&**r as *const _);
                    }
                }
                ExprKind::Concat { parts, .. } if here => {
                    for x in parts {
                        set.insert(x.inner() as *const _);
                    }
                }
                ExprKind::Repeat { group, .. } if here => {
                    set.insert(&**group as *const _);
                }
                ExprKind::Struct { entries } => {
                    for en in entries {
                        match en {
                            Entry::Statement(st) => mark_statement(st, set),
                            Entry::Copy { from, .. } => {
                                set.insert(from as *const _);
                            }
                        }
                    }
                }
                ExprKind::Is { pattern, .. } => {
                    mark_pattern(pattern, set);
                    pattern_names(pattern, uses);
                }
                ExprKind::Match { arms, .. } => {
                    for a in arms {
                        mark_pattern(&a.pattern, set);
                        pattern_names(&a.pattern, uses);
                    }
                }
                _ => {}
            }
        });
        reads
    }
    let mut uses = Uses::new();
    let mut computed = HashSet::new();
    let mut defined = Vec::new();
    if let Ok(p) = ast::parse_program_str(src) {
        for it in &p.items {
            if let ast::Item::Statement(st) = it {
                if let Some(n) = st.left.as_name() {
                    defined.push(n.name.clone());
                }
                let mut set = HashSet::new();
                mark_statement(st, &mut set);
                if let Left::Pattern(pat) = &st.left {
                    pat.each_expr(&mut |e| {
                        if let ExprKind::Name(n) = &e.kind {
                            *uses.entry(n.name.clone()).or_default() |= !set.contains(&(e as *const _));
                        }
                    });
                }
                if walk(&st.right, &mut set, &mut uses) {
                    if let Some(n) = st.left.as_name() {
                        computed.insert(n.name.clone());
                    }
                }
            }
        }
    }
    // a question of the notebook shows what it asks for (`Teen` shows the set), and reads
    // the values it computes with (`age + 1`)
    for q in questions {
        if let Ok(p) = ast::parse_program_str(&format!("__question: {q};")) {
            if let Some(ast::Item::Statement(st)) = p.items.first() {
                let mut set = HashSet::new();
                set.insert(&st.right as *const _);
                walk(&st.right, &mut set, &mut uses);
            }
        }
    }
    let defs = defined
        .into_iter()
        .filter(|n| uses.get(n) == Some(&false))
        .collect();
    (defs, computed)
}

/// The names the files a program includes define (from `crate::FILES`), in order, each
/// once: the Values view's loaded files.
pub fn included_names(src: &str) -> Vec<String> {
    use graph_syntax::book as ast;
    fn walk(items: &[ast::Item], inside: bool, out: &mut Vec<String>) {
        for it in items {
            match it {
                ast::Item::Statement(s) if inside => {
                    if let Some(n) = s.left.as_name() {
                        if !out.contains(&n.name) {
                            out.push(n.name.clone());
                        }
                    }
                }
                ast::Item::Scope(sc) => walk(&sc.items, true, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(p) = ast::parse_program_str(src) {
        if let Ok(p) = graph_compiler::book::include::expand_in(&p, None, crate::files()) {
            walk(&p.items, false, &mut out);
        }
    }
    out
}

/// The names the statements of a program define, in order, each once.
pub fn defined_names(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, st) in examples::statements(src) {
        if let Ok(p) = graph_syntax::book::parse_program_str(&st) {
            for i in p.items {
                if let graph_syntax::book::Item::Statement(s) = i {
                    if let Some(n) = s.left.as_name() {
                        if !out.contains(&n.name) {
                            out.push(n.name.clone());
                        }
                    }
                }
            }
        }
    }
    out
}

/// How a value typed into an input of this kind is written in the language: `Str`, the
/// text typed (raw, quoted here); `Float64`/`Float32`, a number typed; anything else
/// (`value`), already written in the language.
pub(crate) fn literal(kind: &str, text: &str) -> String {
    let t = text.trim();
    match kind {
        "Float64" | "Float32" => {
            let suffix = if kind == "Float64" {
                "float"
            } else {
                "float32"
            };
            if t.ends_with(&format!(".{suffix}")) {
                t.to_string()
            } else if t.parse::<f64>().is_ok() {
                format!("({t}).{suffix}")
            } else {
                t.to_string()
            }
        }
        // a text is typed as itself: every character is part of it, quotes too, and it is
        // written as the language writes a text (its escapes are Rust's)
        "Str" => format!("{text:?}"),
        _ => t.to_string(),
    }
}

/// `{ a: { b: v } }` for the given paths.
pub(crate) fn nested(values: &[(Vec<String>, String)]) -> String {
    let mut groups: Vec<(String, Vec<(Vec<String>, String)>)> = Vec::new();
    for (p, v) in values {
        let Some((head, tail)) = p.split_first() else {
            continue;
        };
        match groups.iter_mut().find(|g| &g.0 == head) {
            Some(g) => g.1.push((tail.to_vec(), v.clone())),
            None => groups.push((head.clone(), vec![(tail.to_vec(), v.clone())])),
        }
    }
    let parts: Vec<String> = groups
        .into_iter()
        .map(|(k, sub)| {
            if sub.len() == 1 && sub[0].0.is_empty() {
                format!("{k}: {}", sub[0].1)
            } else {
                format!("{k}: {}", nested(&sub))
            }
        })
        .collect();
    format!("{{ {} }}", parts.join(", "))
}
