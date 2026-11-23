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
                if t.kind == "set" && values_of_program.contains(r) {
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
            refused = Some(format!("{}: {}", e.code, e.message));
            raw.pop();
            values = last_of_each(&raw);
            match compile(&with(&values)) {
                Ok(p) => p,
                Err(_) => {
                    values.clear();
                    compile(src).map_err(|e| format!("{}: {}", e.code, e.message))?
                }
            }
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
    let names_v: Vec<Value> = names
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
