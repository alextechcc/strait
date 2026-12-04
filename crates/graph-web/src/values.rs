//! The cells' previews and Runtime (`/api/tree`): every name of the program as a tree of values, its
//! inputs with where they start, the values given written back into the program, and the
//! JSON the page reads.

use super::*;

/// The tree of a node of a preview, as JSON: its path, what it is, how it is written,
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
        S::Tuple(items) => json!({ "kind": "tuple", "items": items.iter().map(shape_json).collect::<Vec<_>>() }),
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

/// The inputs of a program, each with the compiler's description of its set: the names
/// written as a set and nothing more that the program takes as a value (`roles`), as
/// `tree_job` finds them.
pub(crate) fn program_inputs(
    src: &str,
    names: &[String],
    questions: &Value,
) -> Vec<(String, graph_compiler::book::view::InputShape)> {
    let asked: Vec<String> = questions
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|q| q[1].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x[1].as_str().map(str::to_string))
        .collect();
    let roles = roles(src, &asked);
    let mut out = Vec::new();
    let Ok(p0) = compile(src) else { return out };
    for r in names {
        if !roles.taken.contains(r) || roles.computed.contains(r) {
            continue;
        }
        let Ok(t) = p0.tree(r, 1, 50) else { continue };
        if t.kind != "set" {
            continue;
        }
        if let Some(sh) = t.shape {
            out.push((r.clone(), sh));
        }
    }
    out
}

/// The path a question names, when it only names a value: a name, or fields of one
/// (`Page.html`).
pub(crate) fn value_path(question: &str) -> Option<String> {
    use graph_syntax::book::ExprKind;
    fn path(e: &graph_syntax::book::Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Name(n) => Some(n.name.to_string()),
            ExprKind::Field { base, name } => Some(format!("{}.{}", path(base)?, name.name)),
            _ => None,
        }
    }
    path(&graph_syntax::book::parse_expr_str(question).ok()?)
}

thread_local! {
    /// The trees of the names a program loads and does not define, and those of its own names
    /// with no value given, by the files `include` reads, the program's text and the name
    /// (`tree_job`).
    static LOADED: std::cell::RefCell<HashMap<(usize, String, String), Value>> = Default::default();
}

/// The trees kept (`LOADED`), let go of.
pub(crate) fn forget_loaded() {
    LOADED.with(|l| l.borrow_mut().clear());
}

/// The notebook in runtime: every name of the program as a tree of values, with the values
/// given so far (`given`: `[[path, text, kind]]`). An input is a name of the program written
/// as a set and nothing more, that the program takes as a value (`roles`): `name: Str;`
/// read by `greeting: f"hi {name}"`, or that nothing uses yet (`input: Str;` alone). It starts at the `Default` of its store (or the least
/// member of its set that can be named) and can be edited; the program is compiled again
/// with every input given (section 13: running is giving more). A field of a struct is not
/// an input: one nothing decides is not known, as in `:left`.
pub(crate) fn tree_job(
    src: &str,
    names: &[String],
    base_names: &[String],
    base_defined: &[String],
    given: &Value,
    questions: &Value,
    loaded_key: &str,
) -> Result<Value, String> {
    // Only the program's own names are inputs here: a statement about a name of an
    // included file would make a new name, which hides the included one (book section 12)
    let mut inputs: Vec<(String, String, bool)> = Vec::new();
    let asked: Vec<String> = questions
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|q| q[1].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x[1].as_str().map(str::to_string))
        .collect();
    let t0 = std::time::Instant::now();
    let tr = |what: &str| crate::flow::trace(&format!("tree {what}: {:?}", t0.elapsed()));
    let roles = roles(src, &asked);
    tr("roles");
    let mut starts: HashMap<String, (String, bool)> = HashMap::new();
    let mut set_text: HashMap<String, String> = HashMap::new();
    let mut shapes: HashMap<String, Value> = HashMap::new();
    // the compiler's description of each input's set: its editor (`ui`) is made from it, and
    // what the editor sends is written in the language by it
    let mut shape_of: HashMap<String, graph_compiler::book::view::InputShape> = HashMap::new();
    if let Ok(p0) = compile(src) {
        for r in names {
            if !roles.taken.contains(r) {
                continue;
            }
            // a set said with another input (`[{ author: in users }; _]`) is an input too: it
            // is given a value written in the language (`/api/flow` makes its editor)
            // (one the program works out to a value, a struct of values, is no input)
            if roles.computed.contains(r) {
                let a_set = p0.tree(r, 1, 50).map_or(true, |t| t.kind == "set");
                if a_set && crate::flow::said_as_a_set(src, r) {
                    inputs.push((r.clone(), "value".into(), false));
                }
                continue;
            }
            let Ok(t) = p0.tree(r, 1, 50) else { continue };
            if t.kind != "set" {
                continue;
            }
            set_text.insert(r.clone(), t.text.clone());
            if let Some(sh) = &t.shape {
                shapes.insert(r.clone(), shape_json(sh));
                shape_of.insert(r.clone(), sh.clone());
            }
            if let Some(d) = t.default.clone() {
                starts.insert(r.clone(), d);
            }
            inputs.push((r.clone(), "value".into(), false));
        }
    }
    let every_name = names;
    // A value from an input's editor (`kind` "ui") is in the JSON form of the editor's
    // schema; it is written in the language by the input's shape, and kept beside what it
    // was written as, so the page gets back what its editor holds. One that cannot be
    // written (a number box holding `inf`) is not taken: the last one says why.
    let mut ui_given: HashMap<(String, String), Value> = HashMap::new();
    let mut unwritten: Option<String> = None;
    // every input whose value is not taken, each with why (the last reason for each): a
    // value that cannot be written, one that cannot be read, one the program refuses
    let mut refusals: Vec<(String, String)> = Vec::new();
    fn refuse(refusals: &mut Vec<(String, String)>, path: &str, why: String) {
        refusals.retain(|(p, _)| p != path);
        refusals.push((path.to_string(), why));
    }
    let count = given.as_array().map_or(0, Vec::len);
    let mut raw: Vec<(String, String)> = given
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .filter_map(|(k, x)| {
                    let path = x[0].as_str().unwrap_or("").to_string();
                    let kind = x[2].as_str().unwrap_or("value");
                    if kind != "ui" {
                        return Some((path, literal(kind, x[1].as_str().unwrap_or(""))));
                    }
                    match crate::ui::shape_text(shape_of.get(&path)?, &x[1]) {
                        Ok(text) => {
                            ui_given.insert((path.clone(), text.clone()), x[1].clone());
                            Some((path, text))
                        }
                        Err(why) => {
                            refuse(&mut refusals, &path, why.clone());
                            if k + 1 == count {
                                unwritten = Some(why);
                            }
                            None
                        }
                    }
                })
                .filter(|(p, v)| !p.is_empty() && !v.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();
    // A value given is one value written in the language. Anything else (`5; other: 1`, which
    // would be a statement more in the program; `5 // five`, whose comment would take the
    // statement's end) is not taken: the one just edited (the last) says why.
    let mut unread: Option<String> = None;
    if let (Some((_, v)), None) = (raw.last(), &unwritten) {
        if let Err(e) = graph_syntax::book::parse_expr_str(v) {
            unread = Some(format!("{}: {} (give one value)", e.code, e.one_line()));
        }
    }
    raw.retain(|(p, v)| match graph_syntax::book::parse_expr_str(v) {
        Ok(_) => true,
        Err(e) => {
            refuse(&mut refusals, p, format!("{}: {} (give one value)", e.code, e.one_line()));
            false
        }
    });
    // Only an input is given a value. A value for any other name (one given before the
    // program changed and the name went, or is an input no more) would be a statement more
    // in the program: a name nobody wrote, kept for as long as the page gives it again.
    raw.retain(|(p, _)| {
        let top = p.split('.').next().unwrap_or("");
        inputs.iter().any(|(i, _, _)| i == top)
    });
    let with = |values: &[(String, String)]| -> String {
        let mut out = src.to_string();
        if values.is_empty() {
            return out;
        }
        // (in the order of the paths: statements about different names mean the same in any
        // order, and the same text is the same program to `compile`, which keeps it; a path
        // given twice keeps its order)
        let mut values: Vec<&(String, String)> = values.iter().collect();
        values.sort_by(|a, b| a.0.cmp(&b.0));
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
    tr("first");
    let mut refused = None;
    // the input whose value was refused, when it is known
    let mut refused_path: Option<String> = None;
    let p = match first {
        Ok(p) => p,
        Err(e) => {
            // a value given that the program refuses is not taken, and the others are: each
            // is tried on top of those taken so far, in the order given (a later value of a
            // path in place of its earlier one, which stands when the later is refused)
            let mut why = format!("{}: {}", e.code, e.one_line());
            let mut kept: Vec<(String, String)> = Vec::new();
            let mut not_taken: Option<(String, String)> = None;
            let mut each_refused: Vec<(String, String, String)> = Vec::new();
            for (path, v) in &raw {
                let mut trial = kept.clone();
                trial.retain(|(q, _)| q != path);
                trial.push((path.clone(), v.clone()));
                match compile(&with(&trial)) {
                    Ok(_) => {
                        kept = trial;
                        each_refused.retain(|(q, _, _)| q != path);
                    }
                    Err(e) => {
                        // (the one given last is the one said to be refused)
                        why = format!("{}: {}", e.code, e.one_line());
                        not_taken = Some((path.clone(), v.clone()));
                        each_refused.retain(|(q, _, _)| q != path);
                        each_refused.push((path.clone(), v.clone(), why.clone()));
                    }
                }
            }
            values = kept;
            let p = match compile(&with(&values)) {
                Ok(p) => p,
                Err(_) => {
                    values.clear();
                    compile(src).map_err(|e| format!("{}: {}", e.code, e.one_line()))?
                }
            };
            refused_path = not_taken.as_ref().map(|(p, _)| p.clone());
            // a list refused for one of its members names that member
            let taken = with(&values);
            let said = |path: &str, text: &str, why: &str| -> String {
                let why = member_refused(&taken, path, text, shapes.get(path))
                    .or_else(|| input_refused(src, &taken, path, text, why))
                    .unwrap_or_else(|| why.to_string());
                plain_lines(&why, src.lines().count())
            };
            // (a value refused that has a value taken before it stands at that one: its
            // refusal is said all the same)
            for (path, text, w) in &each_refused {
                let w = said(path, text, w);
                refuse(&mut refusals, path, w);
            }
            if let Some((path, text)) = &not_taken {
                why = said(path, text, &why);
            }
            refused = Some(plain_lines(&why, src.lines().count()));
            p
        }
    };
    let refused = unwritten.or(unread).or(refused);
    // an input not given is not started: it stays its set, and so does what follows from
    // it; its editor offers where it would start (the `Default` of its store, else the least
    // member that can be named)
    let all = values.clone();
    let input_info: HashMap<String, Value> = inputs
        .iter()
        .map(|(path, kind, kept)| {
            let given = values.iter().find(|(p, _)| p == path).map(|(_, v)| v.clone());
            let st = starts.get(path);
            let start = st.map(|(v, _)| v.clone());
            let rust_default = st.is_some_and(|(_, d)| *d);
            let next = if *kept {
                let (head, rest) = path.split_once('.').unwrap_or((path, ""));
                p.view(&format!("{head}.next.{rest}")).ok()
            } else {
                None
            };
            // `ui`: the editor's schema (graph-ui), which the page renders; `value`: what the
            // editor holds for the value given, in the schema's JSON form, in a list of
            // one (`null` is a value: `None`), when it is known
            let value = given.as_ref().and_then(|g| {
                ui_given
                    .get(&(path.clone(), g.clone()))
                    .cloned()
                    .or_else(|| crate::ui::shape_value(shape_of.get(path)?, g))
                    .map(|v| json!([v]))
            });
            let start_value = start
                .as_ref()
                .and_then(|t| crate::ui::shape_value(shape_of.get(path)?, t))
                .map(|v| json!([v]));
            (
                path.clone(),
                json!({ "kind": kind, "kept": kept, "given": given, "start": start, "rust_default": rust_default, "set": set_text.get(path), "shape": shapes.get(path),
                        "ui": shape_of.get(path).map(crate::ui::ui_json), "value": value, "start_value": start_value,
                        "pick": given.is_none(), "next": next }),
            )
        })
        .collect();
    let tree = |n: &str| -> Value {
        match p.tree(n, 6, 50) {
            Ok(t) => tree_json(&t, n, &input_info),
            Err(e) => {
                json!({ "path": n, "kind": "error", "text": format!("{}: {}", e.code, e.one_line()), "children": [] })
            }
        }
    };
    // a name whose value is exactly what its one statement writes (`x: 3;`) is not shown
    // again under its cell: the preview lists what was worked out, not a copy of the code
    let written = written_once(src);
    // with values given, each node also says what it was before them (`base`): what the
    // program decides alone. A node whose value differs from its `base` is runtime state,
    // narrowed by the values given; one that does not is decided by what is written.
    let before = if values.is_empty() { None } else { compile(src).ok() };
    tr("before");
    fn put_base(t: &mut Value, b: &Value) {
        t["base"] = b["text"].clone();
        if let (Some(ts), Some(bs)) = (t["children"].as_array_mut(), b["children"].as_array()) {
            for c in ts.iter_mut() {
                if let Some(bc) = bs.iter().find(|x| x["label"] == c["label"]) {
                    put_base(c, bc);
                }
            }
        }
    }
    let names_v: Vec<Value> = every_name
        .iter()
        .map(|n| {
            let mut t = tree(n);
            t["label"] = json!(n);
            // (what the program decides alone is the same for every value given: kept)
            if let Some(b) = &before {
                let key = (crate::all_files().as_ptr() as usize, src.to_string(), format!("\0before {n}"));
                let kept = LOADED.with(|l| l.borrow().get(&key).cloned());
                let b = kept.or_else(|| {
                    let b = b.tree(n, 6, 50).ok().map(|b| tree_json(&b, n, &HashMap::new()))?;
                    LOADED.with(|l| l.borrow_mut().insert(key, b.clone()));
                    Some(b)
                });
                if let Some(b) = b {
                    put_base(&mut t, &b);
                }
            }
            if let (Some(w), Some(text)) = (written.get(n), t["text"].as_str()) {
                if t["kind"] != "error" && squeeze(w) == squeeze(text) {
                    t["as_written"] = json!(true);
                }
            }
            t
        })
        .collect();
    tr("names");
    // a name of a file included that the program does not define is the same in
    // every program with this text, whatever values are given (book: names, "A file's scope
    // … never in the file that includes it"): its tree is kept (`LOADED`)
    let key_of = |n: &str| (crate::all_files().as_ptr() as usize, src.to_string(), n.to_string());
    let base_v: Vec<Value> = base_names
        .iter()
        .map(|n| {
            // (a name the files loaded first define is the program's own: its text is the
            // program's, and may read what the program gives)
            let own = every_name.contains(n) || base_defined.contains(n);
            if let Some(t) = (!own).then(|| LOADED.with(|l| l.borrow().get(&key_of(n)).cloned())).flatten() {
                return t;
            }
            let mut t = tree(n);
            t["label"] = json!(n);
            t["open"] = json!(false);
            if !own {
                LOADED.with(|l| {
                    let mut l = l.borrow_mut();
                    if l.len() > 4096 {
                        l.clear();
                    }
                    l.insert(key_of(n), t.clone());
                });
            }
            t
        })
        .collect();
    // Questions are evaluated after discovering and applying the program's inputs. A bad
    // question must not stop the Values tree or another cell's preview from updating.
    tr("loaded");
    let questions: Vec<&Value> = questions.as_array().into_iter().flatten().collect();
    // the inputs, and every name that uses one or uses a name that follows from one
    let mut from_inputs: std::collections::HashSet<String> =
        inputs.iter().map(|(p, _, _)| p.clone()).collect();
    loop {
        let more: Vec<String> = roles
            .uses
            .iter()
            .filter(|(n, used)| !from_inputs.contains(*n) && used.iter().any(|u| from_inputs.contains(u)))
            .map(|(n, _)| n.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        from_inputs.extend(more);
    }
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
    // The questions asked as statements of the program (`__q…: question;`), compiled when a
    // question is not answered from `p` alone (`direct`).
    let query_program: std::cell::OnceCell<Option<std::rc::Rc<graph_compiler::book::BookProgram>>> = Default::default();
    let query_program = || query_program.get_or_init(|| compile(&query_source(&questions)).ok()).clone();
    // A question that only names a value (a name, or a field of one: `shown`, `Page.html`) is
    // that value of `p`, which is the program with the values given (`with(&all)`), every
    // name of it checked: asked as a statement, it is the same value. One that is not a value
    // there is asked as a statement, so that it says why as a statement says it.
    let direct = |q: &Value| -> Option<notebook::CellResult> {
        let id = q[0].as_str().unwrap_or("");
        let paths: Vec<String> = q[1].as_array()?.iter().map(|x| value_path(x[1].as_str()?)).collect::<Option<_>>()?;
        let r = notebook::answer_questions(&p, id, &paths);
        (!r.error).then_some(r)
    };
    // What a cell that has no value yet waits for: the inputs it follows from (through the
    // names it uses) that are not one value now, each with why: `null` (nothing was given
    // it), the reason what was given was not taken, or `"set"` (what was given leaves it a
    // set of many values).
    let uses_of = |name: &str| -> Vec<String> {
        let mut seen: Vec<String> = vec![name.to_string()];
        let mut k = 0;
        while k < seen.len() {
            for u in roles.uses.get(&seen[k]).into_iter().flatten() {
                if !seen.contains(u) {
                    seen.push(u.clone());
                }
            }
            k += 1;
        }
        seen
    };
    let waits_for = |q: &Value| -> Vec<Value> {
        let mut reached: Vec<String> = Vec::new();
        for x in q[1].as_array().into_iter().flatten() {
            let asked = x[1].as_str().unwrap_or("");
            let mut names: Vec<String> = Vec::new();
            if let Ok(e) = graph_syntax::book::parse_expr_str(asked) {
                e.each(&mut |x: &graph_syntax::book::Expr| {
                    if let graph_syntax::book::ExprKind::Name(n) | graph_syntax::book::ExprKind::Outer { name: n, .. } = &x.kind {
                        names.push(n.name.to_string());
                    }
                });
            }
            for n in names {
                for u in uses_of(&n) {
                    if !reached.contains(&u) {
                        reached.push(u);
                    }
                }
            }
        }
        inputs
            .iter()
            .filter(|(i, _, _)| reached.contains(i))
            .filter_map(|(i, _, _)| {
                let given = values.iter().any(|(p, _)| p == i || p.starts_with(&format!("{i}.")));
                let why = match refusals.iter().find(|(p, _)| p == i || p.starts_with(&format!("{i}."))) {
                    Some((_, why)) if !given => json!(why),
                    _ if !given => Value::Null,
                    _ if p.tree(i, 1, 50).is_ok_and(|t| t.kind == "set") => json!("set"),
                    _ => return None,
                };
                Some(json!([i, why]))
            })
            .collect()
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
            // Whether what the cell shows follows from the inputs: a question does, and so
            // does a name whose statements use an input, or a name that follows from one
            // (`total: qty * price`, `label: order.label`). An input itself shows its set,
            // and a set that uses no input (`Item: { name: Str }`, `n: Int32: >= 0`) shows
            // what is written: neither waits for a value.
            let follows = q[1].as_array().into_iter().flatten().any(|x| {
                let asked = x[1].as_str().unwrap_or("");
                if !every_name.iter().any(|n| n == asked) {
                    // a question: it follows from the inputs when it uses one, or a name
                    // that follows from one (`n + 1`, `order.label`); `Room.area` of a
                    // definition waits for no input, and shows what the notebook showed
                    let mut uses_one = false;
                    match graph_syntax::book::parse_expr_str(asked) {
                        Ok(e) => e.each(&mut |x: &graph_syntax::book::Expr| {
                            if let graph_syntax::book::ExprKind::Name(n) | graph_syntax::book::ExprKind::Outer { name: n, .. } = &x.kind {
                                uses_one |= from_inputs.contains(n.name.as_str());
                            }
                        }),
                        Err(_) => uses_one = true,
                    }
                    return uses_one;
                }
                from_inputs.contains(asked) && !inputs.iter().any(|(p, _, _)| p == asked)
            });
            let marked = |r: notebook::CellResult| {
                let waits = r.error && r.output.starts_with("error E-MANY-VALUES");
                let mut v = cell_result_json(&r);
                v["follows"] = json!(follows);
                if waits && follows {
                    v["waits_for"] = json!(waits_for(q));
                }
                v
            };
            if let Some(r) = direct(q) {
                return marked(r);
            }
            if let Some(program) = &query_program() {
                return marked(notebook::answer_questions(program, id, &names));
            }
            match compile(&query_source(&[q])) {
                Ok(program) => marked(notebook::answer_questions(&program, id, &names)),
                Err(e) => marked(notebook::CellResult {
                    id: id.into(),
                    // (the names the questions are asked by are the page's own)
                    output: format!(
                        "error {}: {}",
                        e.code,
                        names.iter().fold(e.text(), |m, n| m.replace(&format!("`{n}`"), "this"))
                    ),
                    error: true,
                    html: None,
                    template: None,
                    live: None,
                    views: Vec::new(),
                }),
            }
        })
        .collect();
    tr("questions");
    // the trees of what is loaded are the same while the program's text is: the page sends
    // the key of those it has (`loaded_key`), and when they are the same they are not sent
    // again (`loaded_same`)
    let base_v = Value::Array(base_v);
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        base_v.to_string().hash(&mut h);
        format!("{:x}", h.finish())
    };
    let same = !loaded_key.is_empty() && loaded_key == key;
    // the statements the values given add to the program (what the hover card reads "now")
    let given_src = with(&values).get(src.len()..).unwrap_or("").to_string();
    Ok(json!({
        "names": names_v,
        "given_src": given_src,
        "loaded": if same { Value::Null } else { base_v },
        "loaded_key": key,
        "loaded_same": same,
        "inputs": input_info,
        // the values given and taken (not those started at their defaults), written in the
        // language: what the page gives again after a refusal
        // (with, for a value from an editor, what the editor sent: the page gives that again)
        "given": values.iter().map(|(p, v)| match ui_given.get(&(p.clone(), v.clone())) {
            Some(j) => json!([p, v, { "ui": j }]),
            None => json!([p, v]),
        }).collect::<Vec<_>>(),
        "refused": refused,
        "refused_path": refused_path,
        // every input whose value was not taken, with why (`refused` is the last of them)
        "refusals": refusals.iter().map(|(p, w)| json!([p, w])).collect::<Vec<_>>(),
        // the names worked out from others: one still a set waits for its inputs
        "computed": roles.computed.iter().collect::<Vec<_>>(),
        "results": results,
    }))
}

/// Why a value given to the input `path` is refused, when it is not in the input's set as
/// written and the compiler's reason (`why`) is about something else: a struct that takes
/// the input (`this struct has no value: its field `code` is empty`) says nothing of the
/// value typed. Then the reason is the compiler's for the set and the value side by side.
fn input_refused(src: &str, program: &str, path: &str, text: &str, why: &str) -> Option<String> {
    if path.contains('.') || why.contains(&format!("`{path}` has no value: ")) {
        return None;
    }
    let written = written_once(src).remove(path)?;
    let e = compile(&format!("{program}\n__given: ({written}): ({text});")).err()?;
    let msg = e.one_line();
    let msg = msg.strip_prefix("`__given` has no value: ")?;
    Some(format!("{}: `{path}` has no value: {msg}", e.code))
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
        let probe = format!("{program}\n__member: ({set}): ({item});");
        if let Err(e) = compile(&probe) {
            let msg = e
                .one_line()
                .replace("`__member` has no value: ", "")
                .replace("`__member.", "`")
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

/// What the names of a program are to the notebook in runtime (`roles`).
pub(crate) struct Roles {
    /// The names the program takes as values: read by a computation (`age + 1`, a field
    /// read, a comparison, a text's hole, a `match`, a walk) or given whole to a field of a
    /// value of the program (`{ qty }`, `{ qty: amount }`), in a statement or in a question
    /// of the notebook.
    pub taken: std::collections::HashSet<String>,
    /// The names a statement computes from another name's value (`size: kitchen.area`).
    pub computed: std::collections::HashSet<String>,
    /// Each name the program defines, with every name its statements use (as a set or as
    /// a value).
    pub uses: std::collections::HashMap<String, std::collections::HashSet<String>>,
}

/// The roles of the names of a program. A name is used as a set where a set stands: on the
/// right of a statement (`age: Adult`), on either side of `:` or `|` (`Room: { w: 3 }`,
/// `Circle | Square`), as the members of a list of sets (`[Item; <= 4]`), copied with `..`,
/// or in a pattern (`x is Teen`). A question that only names something (`Teen`, `order`)
/// shows it as written and is no use of it.
///
/// A name given whole to a field is taken, unless the struct is itself a definition (a name
/// the program uses only as a set, such as `Order: { mode: Mode }`): its fields are the sets
/// its uses narrow. Written `{ name }` (`name: ^name`), the field and the name are one value
/// (book section 3), so the struct's value is the name's. Written `{ field: name }`, the
/// field is narrowed by the name. In a struct a computation is given (`{ id: who }` of
/// `(Card: { id: who }).view`) the name is so taken; in a struct the statement's value is
/// made of, it is taken only when the program reads that value (`comments: [{ user: author
/// }; _]`, read by `comments.len`: every comment's user is the author given) and uses the
/// name as no set elsewhere. So in
/// the counter's `step: { was: Count, now: Count: … }`, `Count` is a set: it narrows `now`,
/// and nothing reads `step`'s value (Rust gives it its fields); `was` is any `Count`.
/// Everything else reads its value.
pub(crate) fn roles(src: &str, questions: &[String]) -> Roles {
    use graph_syntax::book::{self as ast, BinOp, Entry, ExprKind, Left, PatternKind};
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;
    #[derive(Clone, Copy, PartialEq)]
    enum Use {
        Set,
        /// `{ name }` (`name: ^name`): the field and the name around are one value
        Field,
        /// `{ field: name }`: the field narrowed by the name, given whole
        Given,
        Value,
    }
    type Marks = HashMap<*const ast::Expr, Use>;
    fn mark_pattern(p: &ast::Pattern, m: &mut Marks, uses: &mut Vec<(String, Use)>) {
        match &p.kind {
            // a name a pattern tests against (`x is Teen`) is used as a set
            PatternKind::Name(n) => uses.push((n.name.to_string(), Use::Set)),
            PatternKind::Any => {}
            PatternKind::Within { pattern, set } => {
                mark_pattern(pattern, m, uses);
                m.insert(&**set as *const _, Use::Set);
            }
            PatternKind::List { items, rest } => {
                for q in items {
                    mark_pattern(q, m, uses);
                }
                if let Some(r) = rest {
                    mark_pattern(r, m, uses);
                }
            }
            PatternKind::Struct { fields } => {
                for f in fields {
                    mark_pattern(&f.pattern, m, uses);
                }
            }
            PatternKind::Seq { parts } => {
                for q in parts {
                    mark_pattern(q.inner(), m, uses);
                }
            }
            PatternKind::Test(e) => {
                m.insert(e as *const _, Use::Set);
            }
        }
    }
    // the names an expression uses, each with how (`Expr::each` visits an expression before
    // what is inside it, so a part is marked before it is visited)
    // The structs a statement's value is made of, as written (`step: { … }`, `Card:
    // Component: { … }`, `[{ … }; _]`, a struct's fields' own structs): not a struct a
    // computation is given (`(Card: { id: who }).view`).
    fn own_structs(e: &ast::Expr, out: &mut HashSet<*const ast::Expr>) {
        match &e.kind {
            ExprKind::Struct { entries } => {
                out.insert(e as *const _);
                for en in entries {
                    if let Entry::Statement(st) = en {
                        own_structs(&st.right, out);
                    }
                }
            }
            // an `f"…"` (`Template: { template, values }`) is a text: its holes are read, as
            // the values a computation is given are (OPEN_QUESTIONS 137)
            ExprKind::Binary { op: BinOp::Both, left, right, .. }
                if matches!(&left.kind, ExprKind::Name(n) if n.name == "Template")
                    && matches!(right.kind, ExprKind::Struct { .. }) => {}
            ExprKind::Binary { op: BinOp::Both | BinOp::Either, left, right, .. } => {
                own_structs(left, out);
                own_structs(right, out);
            }
            ExprKind::Repeat { group, .. } => own_structs(group, out),
            ExprKind::List { items, rest } => {
                for x in items {
                    own_structs(x, out);
                }
                if let Some(r) = rest {
                    own_structs(r, out);
                }
            }
            _ => {}
        }
    }
    fn walk(root: &ast::Expr, m: &mut Marks, uses: &mut Vec<(String, Use)>, own: &HashSet<*const ast::Expr>) {
        // The structs each expression is written in, the outermost first, each as the
        // names of its fields: a name a struct around it has as a field is that field
        // (`view: Span: { body: shown }` in a struct with a field `shown`), not the name
        // of the program spelt the same; `^name` starts looking one struct further out
        // for each `^`.
        let mut around: HashMap<*const ast::Expr, Vec<Rc<HashSet<String>>>> = HashMap::new();
        root.each(&mut |e: &ast::Expr| {
            let ExprKind::Struct { entries } = &e.kind else { return };
            let fields: Rc<HashSet<String>> = Rc::new(
                entries
                    .iter()
                    .filter_map(|en| match en {
                        Entry::Statement(st) => Some(st),
                        _ => None,
                    })
                    .flat_map(|st| match &st.left {
                        Left::Pattern(p) => p.names().into_iter().map(|n| n.name.to_string()).collect(),
                        Left::Condition(_) => Vec::new(),
                    })
                    .collect(),
            );
            for en in entries {
                let inside: &ast::Expr = match en {
                    Entry::Statement(st) => &st.right,
                    Entry::Copy { from, .. } => from,
                    Entry::Rule(r) => &r.value,
                };
                inside.each(&mut |x: &ast::Expr| {
                    if matches!(x.kind, ExprKind::Name(_) | ExprKind::Outer { .. }) {
                        around.entry(x as *const _).or_default().push(fields.clone());
                    }
                });
            }
        });
        let a_field = |e: &ast::Expr, name: &str, up: usize| {
            around
                .get(&(e as *const _))
                .is_some_and(|structs| structs.iter().rev().skip(up).any(|fields| fields.contains(name)))
        };
        root.each(&mut |e: &ast::Expr| {
            let here = m.get(&(e as *const _)).copied().unwrap_or(Use::Value);
            match &e.kind {
                ExprKind::Name(n) if a_field(e, &n.name, 0) => {}
                ExprKind::Outer { name: n, up } if a_field(e, &n.name, *up as usize) => {}
                ExprKind::Name(n) | ExprKind::Outer { name: n, .. } => {
                    uses.push((n.name.to_string(), here))
                }
                ExprKind::Binary {
                    op: BinOp::Both | BinOp::Either,
                    left,
                    right,
                    ..
                } => {
                    m.insert(&**left as *const _, Use::Set);
                    m.insert(&**right as *const _, Use::Set);
                }
                ExprKind::List { items, rest } if here == Use::Set => {
                    for x in items {
                        m.insert(x as *const _, Use::Set);
                    }
                    if let Some(r) = rest {
                        m.insert(&**r as *const _, Use::Set);
                    }
                }
                ExprKind::Concat { parts, .. } if here == Use::Set => {
                    for x in parts {
                        m.insert(x.inner() as *const _, Use::Set);
                    }
                }
                ExprKind::Repeat { group, .. } if here == Use::Set => {
                    m.insert(&**group as *const _, Use::Set);
                }
                // a pattern's sets (`at: Id => …`, `x is Teen`) are used as sets, not read
                ExprKind::Is { pattern, .. } => mark_pattern(pattern, m, &mut Vec::new()),
                ExprKind::Match { arms, .. } => {
                    for a in arms {
                        mark_pattern(&a.pattern, m, &mut Vec::new());
                    }
                }
                ExprKind::ListFor(fo) | ExprKind::StructFor(fo) => {
                    for c in &fo.clauses {
                        mark_pattern(&c.pattern, m, &mut Vec::new());
                        // a walk over a set of lists (`for [id, name] in [[UserId, Str]; _]`,
                        // a count that is a pattern): what its members are made of are sets
                        if let ExprKind::Repeat { count, .. } = &c.list.kind {
                            if !matches!(count.kind, ExprKind::Number(_)) {
                                m.insert(&c.list as *const _, Use::Set);
                            }
                        }
                    }
                }
                ExprKind::Struct { entries } => {
                    for en in entries {
                        match en {
                            Entry::Statement(st) => {
                                // a field given a name whole: one value with it
                                // (`{ name }`, `^name`), or narrowed by it (`{ f: name }`);
                                // any other field statement narrows the field
                                // (in a struct a computation is given, `{ id: who }` of
                                // `(Card: { id: who }).view`, the value is given: taken)
                                let u = match st.right.kind {
                                    ExprKind::Outer { .. } => Use::Field,
                                    ExprKind::Name(_) if own.contains(&(e as *const _)) => Use::Given,
                                    ExprKind::Name(_) => Use::Field,
                                    // a field of a struct a computation is given is a value
                                    // given it (the holes of `f"…"`, `values: [code, …]` of
                                    // `Template: { template, values }`, are read)
                                    _ if !own.contains(&(e as *const _)) => Use::Value,
                                    _ => Use::Set,
                                };
                                m.insert(&st.right as *const _, u);
                                if let Left::Pattern(p) = &st.left {
                                    mark_pattern(p, m, &mut Vec::new());
                                }
                            }
                            Entry::Copy { from, .. } => {
                                m.insert(from as *const _, Use::Set);
                            }
                            Entry::Rule(r) => {
                                m.insert(&r.value as *const _, Use::Set);
                                mark_pattern(&r.key, m, &mut Vec::new());
                            }
                        }
                    }
                }
                _ => {}
            }
        });
        // patterns (in `is` and `match`) name sets; `each` does not visit pattern names
        root.each(&mut |e: &ast::Expr| match &e.kind {
            ExprKind::Is { pattern, .. } => mark_pattern(pattern, &mut Marks::new(), uses),
            ExprKind::Match { arms, .. } => {
                for a in arms {
                    mark_pattern(&a.pattern, &mut Marks::new(), uses);
                }
            }
            _ => {}
        });
    }
    // each use: the name used, how, and the statement it is in (`None`: a question)
    let mut all: Vec<(String, Use, Option<String>)> = Vec::new();
    let mut defined = Vec::new();
    let mut computed = HashSet::new();
    if let Ok(p) = ast::parse_program_str(src) {
        for it in &p.items {
            let ast::Item::Statement(st) = it else { continue };
            let owner = st.left.as_name().map(|n| n.name.to_string());
            if let Some(n) = &owner {
                defined.push(n.clone());
            }
            let mut m = Marks::new();
            m.insert(&st.right as *const _, Use::Set);
            let mut uses = Vec::new();
            // the names the left side makes are not uses
            if let Left::Pattern(pat) = &st.left {
                mark_pattern(pat, &mut m, &mut Vec::new());
            }
            let mut own = HashSet::new();
            own_structs(&st.right, &mut own);
            walk(&st.right, &mut m, &mut uses, &own);
            if uses.iter().any(|(_, u)| *u != Use::Set) {
                if let Some(n) = &owner {
                    computed.insert(n.clone());
                }
            }
            all.extend(uses.into_iter().map(|(n, u)| (n, u, owner.clone())));
        }
    }
    for q in questions {
        if let Ok(p) = ast::parse_program_str(&format!("__question: {q};")) {
            if let Some(ast::Item::Statement(st)) = p.items.first() {
                // a question that only names something shows it, and uses it neither as a
                // set nor as a value: `order` shown (or `order: { qty }` written without
                // its `;`) is the same `order`, and what it takes are inputs still
                if matches!(st.right.kind, ExprKind::Name(_)) {
                    continue;
                }
                let mut m = Marks::new();
                m.insert(&st.right as *const _, Use::Set);
                let mut uses = Vec::new();
                walk(&st.right, &mut m, &mut uses, &HashSet::new());
                all.extend(uses.into_iter().map(|(n, u)| (n, u, None)));
            }
        }
    }
    // the definitions (names used, only as sets), and what is taken; a field of a
    // definition does not take what it is given, which may make more definitions
    let mut defs: HashSet<String> = HashSet::new();
    // the names the program narrows something with: sets, whatever else gives them to a field
    let as_set: HashSet<&str> = all
        .iter()
        .filter(|(_, u, _)| *u == Use::Set)
        .map(|(n, _, _)| n.as_str())
        .collect();
    // the names whose values the program reads
    let read: HashSet<&str> = all
        .iter()
        .filter(|(_, u, _)| *u == Use::Value)
        .map(|(n, _, _)| n.as_str())
        .collect();
    loop {
        let taken: HashSet<String> = all
            .iter()
            .filter(|(n, u, owner)| {
                let in_value = !owner.as_ref().is_some_and(|o| defs.contains(o));
                *u == Use::Value
                    || (*u == Use::Field && in_value)
                    || (*u == Use::Given
                        && in_value
                        && !as_set.contains(n.as_str())
                        && owner.as_ref().is_none_or(|o| read.contains(o.as_str())))
            })
            .map(|(n, _, _)| n.clone())
            .collect();
        let next: HashSet<String> = defined
            .iter()
            .filter(|n| all.iter().any(|(m, _, _)| m == *n) && !taken.contains(n.as_str()))
            .cloned()
            .collect();
        if next == defs {
            // a name the program defines and nothing uses, as a value or as a set, is taken
            // too: in a notebook an unbound name is an input, given before what reads it is
            // written (`input: Str;` alone gets an editor)
            let mut taken = taken;
            taken.extend(defined.iter().filter(|n| !all.iter().any(|(m, _, _)| m == *n)).cloned());
            let mut uses: HashMap<String, HashSet<String>> = HashMap::new();
            for (n, _, owner) in &all {
                if let Some(o) = owner {
                    uses.entry(o.clone()).or_default().insert(n.clone());
                }
            }
            return Roles { taken, computed, uses };
        }
        defs = next;
    }
}

/// The right side, as the parser writes it again, of each name that one statement of the
/// program (not of a file it includes) gives.
pub(crate) fn written_once(src: &str) -> HashMap<String, String> {
    let mut seen: HashMap<String, Option<String>> = HashMap::new();
    if let Ok(p) = graph_syntax::book::parse_program_str(src) {
        for s in p.statements() {
            if let Some(n) = s.left.as_name() {
                let again = seen.contains_key(n.name.as_str());
                seen.insert(n.name.to_string(), (!again).then(|| s.right.to_string()));
            }
        }
    }
    seen.into_iter().filter_map(|(k, v)| v.map(|v| (k, v))).collect()
}

/// A text without its spaces, to compare two ways of writing one value.
fn squeeze(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The names the files a program includes define (from `crate::FILES`), in order, each
/// once: the files loaded.
pub fn included_names(src: &str) -> Vec<String> {
    use graph_syntax::book as ast;
    fn walk(items: &[ast::Item], inside: bool, out: &mut Vec<String>) {
        for it in items {
            match it {
                ast::Item::Statement(s) if inside => {
                    if let Some(n) = s.left.as_name() {
                        if !out.iter().any(|q| *q == n.name) {
                            out.push(n.name.to_string());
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
        // (a cell's last statement may be written without its `;`, to be shown: it is a
        // statement all the same)
        let p = graph_syntax::book::parse_program_str(&st).or_else(|_| graph_syntax::book::parse_program_str(&format!("{};", st.trim_end())));
        if let Ok(p) = p {
            for i in p.items {
                if let graph_syntax::book::Item::Statement(s) = i {
                    if let Some(n) = s.left.as_name() {
                        if !out.iter().any(|q| *q == n.name) {
                            out.push(n.name.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

/// How a value typed into an input of this kind is written in the language: `Str`, the
/// text typed (raw, quoted here); `F64`/`F32`, a number typed; anything else
/// (`value`), already written in the language.
pub(crate) fn literal(kind: &str, text: &str) -> String {
    let t = text.trim();
    match kind {
        "F64" | "F32" => {
            let suffix = if kind == "F64" { "f64" } else { "f32" };
            if t.ends_with(suffix) {
                t.to_string()
            } else if let Some(n) = plain_number(t) {
                format!("{n}{suffix}")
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

/// A number typed, written as the language writes numbers: digits, with a decimal point if
/// needed. A number box also takes `1e5`, `.5` and `5.`, which are written out (`100000`,
/// `0.5`, `5`); what is no finite number (`NaN`, `inf`) is not one.
pub(crate) fn plain_number(t: &str) -> Option<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let body = t.strip_prefix('-').unwrap_or(t);
    let as_written = match body.split_once('.') {
        Some((a, b)) => digits(a) && digits(b),
        None => digits(body),
    };
    if as_written {
        return Some(t.to_string());
    }
    // (Rust writes an `f64` without an exponent, with the fewest digits that read back as it)
    let x: f64 = t.parse().ok()?;
    x.is_finite().then(|| format!("{x}"))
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

