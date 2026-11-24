//! The worker: the child process each compile runs in (`graph-web --worker`). It reads one
//! job as JSON, does it with no file read, and writes the answer.

use super::*;

/// The child's side: reads one job (JSON) from standard input, does it, writes
/// `{"ok": answer}` or `{"error": text}` to standard output. Run by `graph-web --worker`.
/// `include` is refused in every compile here.
pub fn worker_main() -> i32 {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return 2;
    }
    let job: Value = match serde_json::from_str(&input) {
        Ok(v) => v,
        Err(_) => return 2,
    };
    // the notebook's tabs are files `include` reads by name, for this job (a process of its own)
    let tabs: Vec<(String, String)> = job["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| Some((t[0].as_str()?.to_string(), t[1].as_str()?.to_string())))
        .collect();
    crate::set_tabs(&tabs);
    // a large stack: the compiler goes deep on big programs
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || work(&job))
        .ok()
        .and_then(|h| h.join().ok());
    let answer = match out {
        Some(Ok(v)) => json!({ "ok": v }),
        Some(Err(e)) => json!({ "error": e }),
        None => json!({ "error": "the compiler stopped on this program" }),
    };
    let _ = std::io::stdout().write_all(answer.to_string().as_bytes());
    0
}

/// A session's REPL in the worker: the units library, when loaded, named as its file.
pub(crate) fn session_repl(base: &str, typed: Vec<String>) -> Repl {
    let mut repl = crate::repl_of(base, typed);
    if base == units() {
        repl.name_loaded("units.graph");
    }
    repl
}

/// A program typed here worked out: its `extern` lines read, no file read.
pub(crate) fn compile(
    src: &str,
) -> Result<graph_compiler::book::BookProgram, graph_compiler::Error> {
    graph_compiler::Source::text(src)
        .files(crate::files())
        .evaluate()
}

/// A program typed here lowered for Rust: no file read.
pub(crate) fn lowered(src: &str) -> Result<graph_compiler::Compiled, graph_compiler::Error> {
    graph_compiler::Source::text(src)
        .files(crate::files())
        .lower()
}

pub(crate) fn work(job: &Value) -> Result<Value, String> {
    let text = |k: &str| job[k].as_str().unwrap_or("").to_string();
    let src = text("src");
    match job["job"].as_str().unwrap_or("") {
        "line" => {
            let mut repl = session_repl(&text("base"), strs(&job["typed"]));
            let output = repl.line(&text("line"));
            Ok(json!({ "output": output, "typed": repl.typed() }))
        }
        "complete" => {
            // positions are counted in characters, as the page counts them
            let repl = session_repl(&text("base"), strs(&job["typed"]));
            let line = text("line");
            let pos_chars = job["pos"].as_u64().unwrap_or(0) as usize;
            let pos = line
                .char_indices()
                .nth(pos_chars)
                .map_or(line.len(), |(i, _)| i);
            let (start, candidates) = repl.complete(&line, pos);
            let start_chars = line[..start].chars().count();
            Ok(json!({ "start": start_chars, "candidates": candidates }))
        }
        "defs" => {
            let repl = session_repl(&text("base"), strs(&job["typed"]));
            Ok(Value::Array(
                repl.defs(&text("of"))
                    .into_iter()
                    .map(|d| json!({ "group": d.group, "name": d.name, "answer": d.answer, "runs": d.runs }))
                    .collect(),
            ))
        }
        "units" => {
            let mut repl = crate::repl_of("", strs(&job["typed"]));
            repl.set_base(&text("base"))?;
            Ok(json!(true))
        }
        "runners" => {
            let c = lowered(&src).map_err(|d| format!("{}: {}", d.code, d.one_line()))?;
            let rs = c.items.runners;
            Ok(Value::Array(
                rs.iter()
                    .map(|r| {
                        json!({
                            "name": r.name,
                            "rust": r.rust_name,
                            "inputs": r.inputs.iter().map(|(p, k, kept)| json!({ "path": p.join("."), "kind": k, "kept": kept })).collect::<Vec<_>>(),
                            "outputs": r.outputs.iter().map(|p| p.join(".")).collect::<Vec<_>>(),
                        })
                    })
                    .collect(),
            ))
        }
        "run" => {
            let p = compile(&src).map_err(|e| format!("{}: {}", e.code, e.one_line()))?;
            let read = |path: &str| match p.show(&format!("__run.{path}")) {
                Ok(v) => v,
                Err(e) if e.code == "E-NOT-KNOWN" => "(waiting for its inputs)".to_string(),
                Err(e) => format!("({}: {})", e.code, e.one_line()),
            };
            let o: Vec<(String, String)> = strs(&job["outs"])
                .into_iter()
                .map(|x| {
                    let v = read(&x);
                    (x, v)
                })
                .collect();
            let n: Vec<(String, String)> = strs(&job["kept"])
                .into_iter()
                .map(|k| {
                    let v = read(&format!("next.{k}"));
                    (k, v)
                })
                .collect();
            Ok(json!({ "o": o, "n": n }))
        }
        "steps" => {
            let name = text("name");
            let p = compile(&src).map_err(|e| format!("{}: {}", e.code, e.one_line()))?;
            let steps = p
                .steps(&name)
                .map_err(|e| format!("{}: {}", e.code, e.one_line()))?;
            let left = p.what_is_left(&name).unwrap_or_default();
            let list: Vec<Value> = steps
                .iter()
                .map(|st| json!({ "op": st.op, "text": st.text, "reads": st.reads, "line": st.line, "statement": st.statement, "path": st.path }))
                .collect();
            Ok(json!({ "steps": list, "left": left }))
        }
        "rust" => {
            let (whole, types, impls) = graph_repl::repl::rust_split(&src, crate::files());
            Ok(json!({ "rust": whole, "types": types, "impls": impls }))
        }
        "runner_rust" => {
            Ok(match graph_repl::runner::runner_rust(&src, crate::files()) {
                Ok(r) => {
                    // the program's inputs that no struct Rust runs takes are parameters of the
                    // generated cells all the same, each with a Rust type its editor's values fit
                    let mut decls = Vec::new();
                    let extras: Vec<graph_repl::runner::Extra> = program_inputs(&src, &strs(&job["names"]), &job["questions"])
                        .iter()
                        .filter(|(n, _)| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && n.starts_with(|c: char| c.is_ascii_lowercase() || c == '_'))
                        .filter(|(n, _)| !r.runs.iter().any(|x| x.inputs.iter().any(|(f, _)| f == n)))
                        .map(|(n, sh)| graph_repl::runner::Extra { name: n.clone(), ty: crate::ui::rust_type(sh, n, &mut decls).0 })
                        .collect();
                    let decls: String = decls.iter().map(|(_, t)| format!("{t}\n")).collect();
                    let plain = r.cell(None, &extras, &decls).unwrap_or_else(|e| format!("// {e}\n"));
                    // each kind that fits, its cell
                    let mut cells = serde_json::Map::new();
                    for (k, fit) in &r.kinds {
                        if *fit == graph_repl::runner::Fit::Fits {
                            if let Ok(c) = r.cell(Some(*k), &extras, &decls) {
                                cells.insert(k.name().to_string(), json!(c));
                            }
                        }
                    }
                    json!({
                        "rust": r.rust, "exports": r.exports, "interfaces": r.interfaces, "default_cell": plain,
                        "program": r.program, "cells": cells, "kinds": kinds_json(&r.kinds),
                        "auto": graph_codegen::runner::auto(&r.kinds).map(|k| k.name()),
                        "skipped": r.skipped.iter().map(|(n, w)| json!([n, w])).collect::<Vec<_>>(),
                        "runs": r.runs.iter().map(|x| json!({ "name": x.name, "type": x.ty, "inputs_type": x.inputs_ty, "outputs_type": x.outputs_ty, "inputs": x.inputs, "outputs": x.outputs })).collect::<Vec<_>>(),
                    })
                }
                Err(e) => json!({ "error": e, "kinds": kinds_json(&graph_codegen::runner::kinds(&[], &Default::default())) }),
            })
        }
        "flow" => crate::flow::flow_job(&src, &text("exported"), &strs(&job["names"]), &job["questions"], &job["given"], &cells_of(&job["cells"]), &job["known"]),
        "rust_for" => {
            let name = text("name");
            Ok(match graph_repl::repl::rust_for(&src, crate::files(), &name) {
                Ok(r) => json!({ "name": name, "focused": r.focused, "types": r.types, "impls": r.impls, "whole": r.whole, "whole_types": r.whole_types, "whole_impls": r.whole_impls, "items": r.items, "uses": r.uses, "used_by": r.used_by }),
                Err(e) => json!({ "name": name, "error": e }),
            })
        }
        "notebook" => {
            let cells = cells_of(&job["cells"]);
            // the pages that keep state, each with what it kept (by cell id)
            let kept: notebook::Kept = serde_json::from_value(job["pages"].clone()).unwrap_or_default();
            let run = notebook::run_keeping(&text("base"), cells, &kept);
            Ok(json!({
                "cells": run.cells.iter().map(|c| json!({ "id": c.id, "code": c.code })).collect::<Vec<_>>(),
                "results": run.results.iter().map(cell_result_json).collect::<Vec<_>>(),
                "typed": run.typed,
            }))
        }
        "definition" => {
            let cells = cells_of(&job["cells"]);
            let n = |k: &str| job[k].as_u64().unwrap_or(0) as usize;
            Ok(definition::definition(
                &text("base"),
                &cells,
                n("cell"),
                n("offset"),
                &strs(&job["bad"]),
            ))
        }
        "tree" => tree_job(
            &src,
            &strs(&job["names"]),
            &loaded_names(&text("base"), &text("typed")),
            &job["given"],
            &job["questions"],
        ),
        _ => Err("no such job".into()),
    }
}

/// The kinds of runner, each with whether it fits: `[{ "kind", "fits", "why" }]`.
pub(crate) fn kinds_json(kinds: &[(graph_repl::runner::Kind, graph_repl::runner::Fit)]) -> Value {
    Value::Array(
        kinds
            .iter()
            .map(|(k, f)| match f {
                graph_repl::runner::Fit::Fits => json!({ "kind": k.name(), "fits": true, "why": null }),
                graph_repl::runner::Fit::No(why) => json!({ "kind": k.name(), "fits": false, "why": why }),
            })
            .collect(),
    )
}

/// The cells of a job (`[{ id, code }]`).
pub(crate) fn cells_of(v: &Value) -> Vec<notebook::Cell> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|c| notebook::Cell {
                    id: c["id"].as_str().unwrap_or("").to_string(),
                    code: c["code"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn cell_result_json(r: &notebook::CellResult) -> Value {
    let mut v = json!({ "id": r.id, "output": r.output, "error": r.error, "html": r.html, "template": r.template, "bundle": bundle(r) });
    if let Some(l) = &r.live {
        // (the server keeps `src` and `states`, and sends the page only `live: true`)
        v["live"] = json!({ "root": l.root, "src": l.src, "states": l.states });
    }
    if !r.views.is_empty() {
        v["views"] = json!(r.views.iter().map(|(l, t)| json!([l, t])).collect::<Vec<_>>());
    }
    v
}

/// A cell's answer as a Jupyter output's MIME bundle: `text/plain` always (the value as the
/// language writes it), and `text/html` for a page (an `Html`), or `text/plain` the text a
/// plain template makes. The page shows the richest it can.
pub(crate) fn bundle(r: &notebook::CellResult) -> Value {
    let mut b = serde_json::Map::new();
    b.insert("text/plain".into(), json!(r.template.as_ref().unwrap_or(&r.output)));
    if let Some(h) = &r.html {
        b.insert("text/html".into(), json!(h));
    }
    Value::Object(b)
}

/// What is loaded: the names of the files loaded first, and of what the program includes.
pub(crate) fn loaded_names(base: &str, typed: &str) -> Vec<String> {
    let mut out = defined_names(base);
    for n in included_names(base).into_iter().chain(included_names(typed)) {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}
