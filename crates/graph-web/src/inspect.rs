//! The hover card's value (`POST /api/inspect`): the name at a place of a cell, or a path
//! from it, laid out by the compiler (`graph_compiler::book::inspect`) at a level (given, +
//! computed, + library, all) and a depth, with where each field is written, now or while
//! compiling.
//!
//! "Now" is the session's program as it runs: the values given to its inputs (the last
//! `/api/tree`); or, for a page on events, the events handed in to it (or sent from the
//! Events pane), handed in again to the program the cells make, as the page runs it (with no
//! values given), so that the card says what the page says. Who wrote each field is the compiler's: the statement that gives it; a
//! statement of the cells is told as its cell and the definition it is in.

use super::*;
use graph_compiler::book::inspect::{self as ins, Ask, Node, Place};
use graph_compiler::book::BookProgram;

/// How long handing the events in again may take for a card.
const REPLAY: Duration = Duration::from_secs(8);

thread_local! {
    /// The program run last for a card, by its text and the events handed in: a card asked
    /// again (another level, another depth) reads the same one.
    static LIVE: std::cell::RefCell<Option<(String, crate::live::PageRun)>> = const { std::cell::RefCell::new(None) };
}

/// Lets go of the program kept for the last card (`LIVE`): a job cancelled may have left it
/// part way (`worker.rs`, `forget_after_cancel`).
pub(crate) fn forget_live() {
    LIVE.with(|l| *l.borrow_mut() = None);
}

/// What time the card is asked about.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Time {
    Now,
    Compile,
    Step(usize),
}

fn time_of(v: &Value) -> Time {
    match v {
        Value::String(s) if s == "compile" => Time::Compile,
        Value::Object(o) => o.get("step").and_then(Value::as_u64).map_or(Time::Now, |k| Time::Step(k as usize)),
        _ => Time::Now,
    }
}

/// A place as the page names it: a cell and a line in it, and the definition there; or a
/// file of the library and its line.
fn place_json(p: &Place, b: &definition::Built, cells: &[notebook::Cell]) -> Value {
    if p.file.is_empty() {
        if let Some((ci, l)) = b.cell_line(p.line) {
            let owner = definition::statement_lines(&cells[ci].code)
                .into_iter()
                .find(|(_, a, z)| *a <= l && l <= *z)
                .map(|(n, _, _)| n);
            return json!({ "cell": cells[ci].id, "index": ci, "line": l, "struct": owner });
        }
        return Value::Null;
    }
    json!({ "file": p.file, "line": p.line, "struct": p.owner })
}

/// A value of the card as the page draws it: a tree (a struct's fields, a list's members),
/// each field with where it is written and which steps of the flow say something of it.
fn node_json(n: &Node, ev: &dyn Fn(&str) -> Option<String>, place: &dyn Fn(&Place) -> Value) -> Value {
    match n {
        Node::Struct(fs) => json!({ "struct": fs.iter().map(|f| json!({
            "name": f.name, "role": f.role.name(), "formula": f.formula,
            "at": f.written.as_ref().map(place), "said": f.said,
            "value": node_json(&f.value, ev, place),
            "sets": f.sets.iter().map(|(n, d)| json!({ "name": n, "definition": d })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>() }),
        Node::List { items, len, more } => json!({
            "list": items.iter().map(|x| node_json(x, ev, place)).collect::<Vec<_>>(),
            "len": len, "more": if len.is_none() { json!("no end") } else { json!(more) },
            "plain": items.iter().all(|x| matches!(x, Node::Scalar { .. } | Node::Text(_))),
        }),
        Node::Scalar { text, suffix } => json!({ "scalar": text, "suffix": suffix }),
        Node::Text(t) => json!({ "text": t }),
        Node::Set { text, name, waits, note, .. } => json!({ "set": name.clone().unwrap_or_else(|| text.clone()), "definition": name.as_ref().and_then(|n| ev(n)).unwrap_or_else(|| text.clone()), "waits_for": waits, "note": note }),
        Node::Never(why) => json!({ "never": why }),
        Node::Fold { fields, members, endless, list } => json!({ "fold": { "fields": fields, "members": members, "endless": endless, "list": list } }),
        Node::SameAs(p) => json!({ "same_as": p }),
        Node::SelfRef(of) => json!({ "self": of }),
        Node::Named(n) => json!({ "named": n }),
    }
}

/// The compiler's flow of the value (`inspect.rs`: its pieces, the most general first), each
/// step with what it says of each field it writes, the names it narrows as written (`from`)
/// and the steps it narrows (`narrows`: the merged tree the Flow view draws).
fn flow_json(compiler: &[ins::FlowStep], place: &dyn Fn(&Place) -> Value) -> Vec<Value> {
    compiler
        .iter()
        .map(|st| json!({
            "name": st.place.owner.clone().unwrap_or_default(),
            "place": place(&st.place),
            "said": st.said.iter().map(|(n, t, _)| json!({ "name": n, "said": t })).collect::<Vec<_>>(),
            "from": st.from,
            "narrows": st.narrows,
            "by": crate::tools::BY_COMPILER,
        }))
        .collect()
}

/// The steps of the card's flow, the most general first: the language's (`tool_hover`'s
/// `steps`, each field's statement as written, each with the names it narrows as written and
/// the steps it narrows), with what the compiler's flow says where the
/// language has no text (a name of the library, read from its outline) and the compiler's
/// steps the language has none for (a piece the text does not show), after the step they
/// follow.
fn merge_flow(theirs: &[Value], mine: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for st in mine {
        let name = st["name"].as_str().unwrap_or("");
        let other = theirs.iter().find(|t| t["name"] == name);
        let said: Vec<Value> = st["said"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| {
                let text = x["said"].as_str().map(str::to_string).or_else(|| {
                    other.and_then(|o| o["said"].as_array()?.iter().find(|y| y["name"] == x["name"])?["said"].as_str().map(str::to_string))
                });
                json!({ "name": x["name"], "said": text })
            })
            .collect();
        let place = if st["place"].is_null() { other.map_or(Value::Null, |o| o["place"].clone()) } else { st["place"].clone() };
        out.push(json!({ "name": name, "place": place, "said": said, "from": st["from"], "narrows": st["narrows"], "by": crate::tools::BY_TOOLS }));
    }
    for (k, t) in theirs.iter().enumerate() {
        if out.iter().any(|o| o["name"] == t["name"]) {
            continue;
        }
        let after = theirs[..k].iter().rev().find_map(|p| out.iter().position(|o| o["name"] == p["name"]));
        out.insert(after.map_or(0, |i| i + 1), t.clone());
    }
    out
}

/// A value of the card (`node_json`) on one line, when it can be.
fn node_line(v: &Value) -> Option<String> {
    if let Some(t) = v["scalar"].as_str() {
        return Some(format!("{t}{}", v["suffix"].as_str().unwrap_or("")));
    }
    if let Some(t) = v["text"].as_str().or(v["set"].as_str()).or(v["named"].as_str()) {
        return Some(t.to_string());
    }
    if v.get("self").is_some() {
        return Some("Self".into());
    }
    if let Some(fs) = v["struct"].as_array() {
        let parts: Option<Vec<String>> = fs.iter().map(|f| Some(format!("{}: {}", f["name"].as_str()?, node_line(&f["value"])?))).collect();
        return Some(if fs.is_empty() { "{}".into() } else { format!("{{ {} }}", parts?.join(", ")) });
    }
    if let Some(xs) = v["list"].as_array() {
        if v["more"] != 0 {
            return None;
        }
        let parts: Option<Vec<String>> = xs.iter().map(node_line).collect();
        return Some(format!("[{}]", parts?.join(", ")));
    }
    None
}

/// The path of the value a word names: `kitchen.area` for `area` read after `kitchen.`, a
/// field's path in the definition that writes it (`Room.area`), or the name itself.
fn subject_path(def: &Value, cells: &[notebook::Cell], cell: usize) -> Option<String> {
    let name = def["name"].as_str()?.to_string();
    let kind = def["kind"].as_str().unwrap_or("");
    let code = &cells.get(cell)?.code;
    let from = def["at"]["from"].as_u64()? as usize;
    let cs: Vec<char> = code.chars().collect();
    match kind {
        "name" | "set" => Some(name),
        "field" => {
            // read after a dot: the path written before it
            let mut a = from;
            while a > 0 && (cs[a - 1].is_alphanumeric() || cs[a - 1] == '_' || cs[a - 1] == '.') {
                a -= 1;
            }
            let written: String = cs[a..from].iter().collect();
            let head = written.trim_end_matches('.');
            if !head.is_empty() && head.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') {
                return Some(format!("{head}.{name}"));
            }
            // a field being written: its path in the definition around it
            let line = code.chars().take(from).filter(|c| *c == '\n').count();
            let col = code.chars().take(from).collect::<String>().rsplit('\n').next().map_or(0, |l| l.chars().count());
            definition::name_places(code)
                .into_iter()
                .flat_map(|np| np.fields)
                .filter(|(p, end, _)| p.rsplit('.').next() == Some(&name) && *end >= (line, col))
                .min_by_key(|(_, end, _)| *end)
                .map(|(p, _, _)| p)
        }
        _ => None,
    }
}

/// The program after the events handed in again (kept: `LIVE`).
fn with_live<T>(src: &str, handed: &[crate::live::Handed], f: impl FnOnce(&BookProgram) -> T) -> Result<T, String> {
    let key = format!("{src}\0{:?}", handed);
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        if l.as_ref().is_none_or(|(k, _)| *k != key) {
            *l = None;
            let (p, _) = crate::live::PageRun::replay(src, handed, REPLAY)?;
            *l = Some((key, p));
        }
        let (_, p) = l.as_mut().unwrap();
        Ok(f(p.program()?))
    })
}

/// The `inspect` job: the card's answer.
pub(crate) fn job(job: &Value) -> Result<Value, String> {
    let base = job["base"].as_str().unwrap_or("");
    let cells = crate::worker::cells_of(&job["cells"]);
    let cell = job["cell"].as_u64().unwrap_or(0) as usize;
    let offset = job["offset"].as_u64().unwrap_or(0) as usize;
    let bad: Vec<String> = job["bad"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
    // what the word is: the language's tools, else the compiler (`tools.rs`)
    let def = crate::tools::definition_or_rust(job, base, &cells, cell, offset, &bad)?;
    if def["found"] != true && def["kind"].is_null() {
        return Ok(json!({ "found": false, "why": def["why"], "def": def }));
    }
    let name = def["name"].as_str().unwrap_or("").to_string();
    let asked_path = job["path"].as_str().filter(|p| !p.is_empty()).map(str::to_string);
    let Some(root) = subject_path(&def, &cells, cell) else {
        // a word of the language, a name of a `match`: what the definition says
        return Ok(json!({ "found": true, "def": def, "name": name, "value": null }));
    };
    let path = asked_path.clone().unwrap_or_else(|| root.clone());
    let level = job["level"].as_u64().unwrap_or(3).clamp(1, 4) as u8;
    let depth = job["depth"].as_u64().map(|d| d.clamp(1, 12) as usize);
    let budget = &job["budget"];
    let ask = Ask {
        level,
        depth,
        open: job["open"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        lines: budget["lines"].as_u64().unwrap_or(40).clamp(4, 400) as usize,
        width: budget["width"].as_u64().unwrap_or(60).clamp(20, 200) as usize,
        members: budget["members"].as_u64().unwrap_or(1000).clamp(10, 20000) as usize,
    };
    let b = definition::statements_program(base, &cells, &bad);
    let given = job["given"].as_str().unwrap_or("");
    let handed: Vec<crate::live::Handed> = crate::live::Handed::list(&job["handed"]);
    let events: Vec<crate::live::Handed> = job["events"].as_array().into_iter().flatten().filter_map(|e| e.as_str()).map(|e| crate::live::Handed { event: e.to_string(), reply_to: None, into: None }).collect();
    let handed = if handed.is_empty() { events } else { handed };
    let src_now = format!("{}{given}", b.src);
    let live = !handed.is_empty();
    let ran = live || !given.trim().is_empty();
    let time = match time_of(&job["time"]) {
        Time::Now if !ran => Time::Compile,
        t => t,
    };
    let place = |p: &Place| place_json(p, &b, &cells);
    let want_history = job["history"] == true;
    let copy = job["copy"] == true;
    // the card's answer from a program
    let answer = |p: &BookProgram, path: &str| -> Value {
        let defs = |n: &str| p.type_of(n).ok();
        let at = match p.inspect(path, &ask) {
            Ok(i) => i,
            Err(e) => {
                let never = e.code == "E-NEVER";
                return json!({ "error": format!("{}: {}", e.code, e.one_line()), "state": { "kind": if never { "never" } else { "error" }, "why": e.one_line() } });
            }
        };
        let flow: Vec<Value> = flow_json(&at.flow, &place);
        let v = json!({
            "value": node_json(&at.value, &defs, &place),
            "flow": flow,
            "flow_compiler": flow,
            "depth": { "shown": at.depth, "max": at.max_depth, "deeper_lines": at.deeper_lines },
            "known": at.known,
            "waits_for": at.waits_for,
            "sets": at.sets,
            "definition": at.definition,
            "narrows": at.narrows,
        });
        let mut v = v;
        if want_history {
            if let Ok(Some(h)) = p.history(path) {
                let n = h.steps.len();
                v["history"] = json!(h.steps.iter().enumerate().map(|(k, s)| json!({
                    "step": if k == 0 { json!("now") } else if k + 1 == n { json!("start") } else { json!(k) },
                    "event": s.event,
                    "changed": s.changed.iter().map(|(f, t, w)| json!({ "name": f, "value": t, "was": w })).collect::<Vec<_>>(),
                })).collect::<Vec<_>>());
                v["unchanged"] = json!(h.unchanged);
                v["always"] = json!(h.always);
            }
        }
        if copy {
            v["copy"] = json!(p.copy_text(path, 80, ask.members).unwrap_or_else(|e| format!("// {}", e.one_line())));
        }
        v
    };
    let compiled = crate::worker::compile(&b.src).map_err(|e| format!("{}: {}", e.code, e.one_line()));
    let mut out = match time {
        Time::Compile => {
            let p = compiled.clone()?;
            let mut v = answer(&p, &path);
            // the values things start at: the program with no event handed in, or the
            // values its inputs' editors start at
            if live {
                let starts = with_live(&b.src, &[], |p| p.inspect(&path, &Ask { depth: Some(1), level: 3, ..ask.clone() }).ok()).ok().flatten();
                if let (Some(st), Some(fields)) = (starts, v["value"]["struct"].as_array_mut()) {
                    if let Node::Struct(fs) = &st.value {
                        for f in fields.iter_mut() {
                            let Some(s) = fs.iter().find(|s| f["name"] == s.name.as_str()) else { continue };
                            let Some(t) = s.value.line() else { continue };
                            if Some(t.as_str()) != node_line(&f["value"]).as_deref() {
                                f["start"] = json!(t);
                            }
                        }
                    }
                }
            }
            v
        }
        Time::Now | Time::Step(_) => {
            let read = |p: &BookProgram| -> Value {
                let at_path = match time {
                    Time::Step(k) if k > 0 => match p.step_path(&path, k) {
                        Ok(Some(sp)) => sp,
                        _ => return json!({ "error": format!("{path} keeps no history {k} steps back") }),
                    },
                    _ => path.clone(),
                };
                let mut v = answer(p, &at_path);
                // what the newest event changed, and what it was
                if let Ok(Some(h)) = p.history(&at_path) {
                    v["steps"] = json!(h.steps.len().saturating_sub(1));
                    if let (Some(first), Some(fields)) = (h.steps.first(), v["value"]["struct"].as_array_mut()) {
                        if h.steps.len() > 1 {
                            for f in fields.iter_mut() {
                                if let Some((_, _, was)) = first.changed.iter().find(|(n, _, _)| f["name"] == n.as_str()) {
                                    f["changed"] = json!(true);
                                    f["was"] = json!(was);
                                }
                            }
                        }
                    }
                }
                v
            };
            // a page on events runs on the program as typed (`notebook.rs`, `start_live`: the
            // values the Inputs pane gives are not its), so its events are handed in again to
            // that program: with them, a topic given a value (`alarms: []`) would be a list,
            // no address (`E-EVENTS: … has a to that is no address`)
            if live {
                with_live(&b.src, &handed, |p| read(p))?
            } else {
                let p = crate::worker::compile(&src_now).ok().map_or_else(|| compiled.clone(), Ok)?;
                read(&p)
            }
        }
    };
    // where it stands: a set is one written as a set (`Int32`, a named set) or a definition
    // other values of the program narrow (`Room`, which `kitchen` narrows)
    let top = path.split(['.', '[']).next().unwrap_or(&path).to_string();
    let narrowed_by = match (&compiled, path == top) {
        (Ok(p), true) => p.narrowed_by(&top),
        _ => vec![],
    };
    let a_set = def["kind"] == "set" || (out["value"].get("set").is_some() && out["value"]["waits_for"].is_null()) || (!narrowed_by.is_empty() && out["known"] != true);
    let state = if out.get("state").is_some() {
        out["state"].clone()
    } else if a_set && path == top {
        json!({ "kind": "set" })
    } else if let Time::Step(k) = time {
        json!({ "kind": "now", "step": k, "after_events": handed.len() })
    } else if time == Time::Now && ran {
        json!({ "kind": "now", "after_events": handed.len(), "given": !live && !given.trim().is_empty() })
    } else if a_set {
        json!({ "kind": "set" })
    } else if out["known"] == true {
        json!({ "kind": "known" })
    } else {
        json!({ "kind": "waits", "waits_for": out["waits_for"] })
    };
    out["state"] = state;
    // (a definition: the values of the program that narrow it, by name)
    if !narrowed_by.is_empty() {
        out["narrowed_by"] = json!(narrowed_by.iter().map(|n| n.name.clone()).collect::<Vec<_>>());
    }
    let crumbs: Vec<String> = {
        let mut c = vec![root.clone()];
        if let Some(rest) = path.strip_prefix(&root) {
            let mut cur = String::new();
            for ch in rest.chars() {
                if (ch == '.' || ch == '[') && !cur.is_empty() {
                    c.push(std::mem::take(&mut cur));
                }
                if ch != '.' && ch != ']' && ch != '[' {
                    cur.push(ch);
                }
            }
            if !cur.is_empty() {
                c.push(cur);
            }
        }
        c
    };
    out["found"] = json!(true);
    out["name"] = json!(name);
    out["path"] = json!(path);
    out["root"] = json!(root);
    out["crumbs"] = json!(crumbs);
    out["doc"] = def["doc"].clone();
    // a value with no doc of its own: the doc of the set it narrows (`kitchen`, a `Room`)
    if out["doc"].is_null() {
        if let Some(set) = out["sets"].as_array().and_then(|a| a.first()).and_then(Value::as_str).map(str::to_string) {
            for c in &cells {
                if let Some((_, first, _)) = definition::statement_lines(&c.code).into_iter().find(|(n, _, _)| *n == set) {
                    if let Some(d) = crate::docs::doc_at(&c.code, first, 0) {
                        out["doc"] = json!(d);
                        out["doc_of"] = json!(set);
                        break;
                    }
                }
            }
        }
    }
    // the card's name, its definition as written and the sets it narrows: the tools' card
    // (`tool_hover`) when they answered, the compiler's otherwise (and for a path into it)
    if def["answered_by"] == crate::tools::BY_TOOLS && path == root && root == name {
        let card = &def["card"];
        if card["definition"].is_string() {
            out["definition"] = card["definition"].clone();
        }
        if let Some(sets) = card["sets"].as_array() {
            out["narrows"] = json!(sets);
        }
        // the flow: the language's steps, the compiler's where it has none
        if let Some(steps) = card["steps"].as_array().filter(|s| !s.is_empty()) {
            let theirs: Vec<Value> = out["flow_compiler"].as_array().cloned().unwrap_or_default();
            out["flow"] = json!(merge_flow(&theirs, steps));
        }
    }
    // which steps say something of each of the value's fields
    let flow = out["flow"].as_array().cloned().unwrap_or_default();
    if let Some(fields) = out["value"]["struct"].as_array_mut() {
        for f in fields.iter_mut() {
            let said: Vec<usize> = flow.iter().enumerate().filter(|(_, st)| st["said"].as_array().is_some_and(|xs| xs.iter().any(|x| x["name"] == f["name"]))).map(|(k, _)| k).collect();
            f["said"] = json!(said);
        }
    }
    if let Some(o) = out.as_object_mut() {
        o.remove("flow_compiler");
    }
    out["answered_by"] = def["answered_by"].clone();
    out["kind"] = def["kind"].clone();
    out["uses"] = json!(def["uses"].as_array().map_or(0, Vec::len));
    out["def"] = def;
    out["time"] = json!({
        "asked": match time { Time::Now => json!("now"), Time::Compile => json!("compile"), Time::Step(k) => json!({ "step": k }) },
        "ran": ran, "events": handed.len(),
    });
    Ok(out)
}
