//! The worker: the child process each compile runs in (`graph-web --worker`). It reads one
//! job as JSON, does it with no file read, and writes the answer.

use super::*;
use graph_compiler::book::cancel::Cancel;

/// The child's side: reads one job (JSON) from standard input, does it, writes
/// `{"ok": answer}` or `{"error": text}` to standard output. Run by `graph-web --worker`.
/// `include` is refused in every compile here. `graph-web --worker --warm` does one job a
/// line instead, kept warm between them (`warm_main`).
pub fn worker_main() -> i32 {
    if std::env::args().nth(2).as_deref() == Some("--warm") {
        return warm_main();
    }
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return 2;
    }
    let job: Value = match serde_json::from_str(&input) {
        Ok(v) => v,
        Err(_) => return 2,
    };
    // a large stack: the compiler goes deep on big programs
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || work_with_tabs(&job))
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

/// A job with the notebook's tabs as files `include` reads by name, for this job.
fn work_with_tabs(job: &Value) -> Result<Value, String> {
    let tabs: Vec<(String, String)> = job["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| Some((t[0].as_str()?.to_string(), t[1].as_str()?.to_string())))
        .collect();
    crate::set_tabs(&tabs);
    work(job)
}

/// The processor time a warm worker takes in all before it ends after a job (the server
/// starts another for the next job).
pub(crate) const WARM_CPU_SECONDS: u64 = 120;

/// A warm worker (`graph-web --worker --warm <memory>`): one job a line on standard input,
/// one answer a line on standard output, as `worker_main` answers. What it compiled stays
/// (`compile`), so a job about a program compiled before does not compile it again. It ends
/// after a job when its memory passes `memory` bytes or its processor time
/// `WARM_CPU_SECONDS`, and after a job that panicked; the server starts another.
///
/// A line `{"cancel": n}` cancels the job numbered `n` (its `id`) while it runs (DESIGN_TYPES
/// §8, decided F): the compiler stops at its next step, what it kept is what it had finished
/// (`graph_compiler::book::cancel`), and the answer is `{"cancelled": true}`.
fn warm_main() -> i32 {
    let memory: u64 = std::env::args().nth(3).and_then(|m| m.parse().ok()).unwrap_or(u64::MAX);
    // the job running (its number and its flag), read while it runs by a thread of its own
    let current: Arc<Mutex<(u64, Cancel)>> = Arc::new(Mutex::new((0, Cancel::new())));
    let (jobs, next) = std::sync::mpsc::channel::<(Value, Cancel)>();
    {
        let current = current.clone();
        std::thread::spawn(move || {
            for line in std::io::BufRead::lines(std::io::stdin().lock()) {
                let Ok(line) = line else { break };
                let Ok(job) = serde_json::from_str::<Value>(&line) else { break };
                if let Some(n) = job.get("cancel").and_then(Value::as_u64) {
                    let c = crate::session::lock(&current);
                    if c.0 == n {
                        c.1.cancel();
                    }
                    continue;
                }
                let flag = Cancel::new();
                *crate::session::lock(&current) = (job["id"].as_u64().unwrap_or(0), flag.clone());
                if jobs.send((job, flag)).is_err() {
                    break;
                }
            }
        });
    }
    let serve = move || {
        let mut stdout = std::io::stdout();
        for (job, flag) in next {
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| flag.within(|| work_with_tabs(&job))));
            let answer = match &out {
                // (whatever the work gave: it stopped part way, or ended after its answer was
                // no longer wanted; what it may have kept of its own is let go)
                _ if flag.is_cancelled() => {
                    forget_after_cancel();
                    json!({ "cancelled": true })
                }
                Ok(Ok(v)) => json!({ "ok": v }),
                Ok(Err(e)) => json!({ "error": e }),
                Err(_) => json!({ "error": "the compiler stopped on this program" }),
            };
            if std::env::var_os("FLOW_TIMES").is_some() {
                eprintln!("warm: resident {} MB, processor {} s", crate::live::resident() >> 20, cpu_seconds());
            }
            // past its memory, what it keeps is let go first (all but the program compiled
            // last) and the memory freed given back: a worker that is then under it stays
            // warm, with the library read and checked
            if crate::live::resident() > memory {
                shrink(memory);
                if std::env::var_os("FLOW_TIMES").is_some() {
                    eprintln!("warm: let go, resident {} MB", crate::live::resident() >> 20);
                }
            }
            if writeln!(stdout, "{answer}").and_then(|_| stdout.flush()).is_err()
                || out.is_err()
                || crate::live::resident() > memory
                || cpu_seconds() > WARM_CPU_SECONDS
            {
                break;
            }
        }
    };
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(serve)
        .ok()
        .and_then(|h| h.join().ok())
        .map_or(2, |_| 0)
}

/// What a job that was cancelled may have kept of its own that the compiler does not keep
/// (`graph_compiler::book::cancel`): the trees of what is loaded and the program of the
/// last card, worked out (or not) while it was being stopped. They are only kept to save
/// work; a compile cancelled is never kept (`compile`).
fn forget_after_cancel() {
    crate::values::forget_loaded();
    crate::inspect::forget_live();
}

/// What a warm worker keeps let go of, the programs compiled first first, until it holds
/// `memory` bytes or less, the memory freed given back to the system each time.
fn shrink(memory: u64) {
    let give_back = || {
        // SAFETY: malloc_trim only gives free memory back to the system
        #[cfg(target_os = "linux")]
        unsafe {
            libc::malloc_trim(0);
        }
    };
    crate::values::forget_loaded();
    give_back();
    while crate::live::resident() > memory {
        let gone = PROGRAMS.with(|p| {
            let mut p = p.borrow_mut();
            let old = p.order.pop_front();
            if let Some(old) = &old {
                p.by_text.remove(old);
            }
            old.is_some()
        });
        if !gone {
            break;
        }
        give_back();
    }
    // (the tools' program last: it is made again in about a second)
    if crate::live::resident() > memory {
        crate::tools::forget();
        give_back();
    }
}

/// The processor time this process has taken, in seconds.
fn cpu_seconds() -> u64 {
    // SAFETY: getrusage fills the struct given; nothing else is touched
    unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut u) != 0 {
            return 0;
        }
        (u.ru_utime.tv_sec + u.ru_stime.tv_sec) as u64
    }
}

/// A session's REPL in the worker: the units library, when loaded, named as its file.
pub(crate) fn session_repl(base: &str, typed: Vec<String>) -> Repl {
    let mut repl = crate::repl_of(base, typed);
    if base == units() {
        repl.name_loaded("units.graph");
    }
    repl
}

type Compiled = Result<std::rc::Rc<graph_compiler::book::BookProgram>, graph_compiler::Error>;

/// The programs compiled last in this worker, by the files `include` reads and the text:
/// the same text with the same files is the same program, compiled once (a job asks for the
/// program alone and with values given, several times; a warm worker's next job asks for
/// them again).
#[derive(Default)]
struct Programs {
    by_text: HashMap<(usize, String), Compiled>,
    /// the keys, the one used last at the end
    order: std::collections::VecDeque<(usize, String)>,
}

/// How many programs a worker keeps compiled (a program of a page with a few components
/// holds about 25 MB): those of the values given last, and of the ones before them.
const PROGRAMS_KEPT: usize = 8;

thread_local! {
    static PROGRAMS: std::cell::RefCell<Programs> = Default::default();
}

/// A program typed here worked out: its `extern` lines read, no file read. Kept
/// (`Programs`): asked again, it is the program worked out before.
pub(crate) fn compile(src: &str) -> Compiled {
    let key = (crate::all_files().as_ptr() as usize, src.to_string());
    let kept = PROGRAMS.with(|p| {
        let mut p = p.borrow_mut();
        let r = p.by_text.get(&key).cloned()?;
        p.order.retain(|k| *k != key);
        p.order.push_back(key.clone());
        Some(r)
    });
    if let Some(r) = kept {
        return r;
    }
    let r = graph_compiler::Source::text(src)
        .files(crate::files())
        .evaluate()
        .map(std::rc::Rc::new);
    // (a compile cancelled is not the program: `graph_compiler::book::cancel`)
    if graph_compiler::book::cancel::cancelled_now() {
        return r;
    }
    PROGRAMS.with(|p| {
        let mut p = p.borrow_mut();
        while p.order.len() >= PROGRAMS_KEPT {
            if let Some(old) = p.order.pop_front() {
                p.by_text.remove(&old);
            }
        }
        p.order.push_back(key.clone());
        p.by_text.insert(key, r.clone());
    });
    r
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
                            "inputs": r.inputs.iter().map(|(p, k)| json!({ "path": p.join("."), "kind": k })).collect::<Vec<_>>(),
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
                Err(e) if e.code == "E-MANY-VALUES" => "(waiting for its inputs)".to_string(),
                Err(e) => format!("({}: {})", e.code, e.one_line()),
            };
            let o: Vec<(String, String)> = strs(&job["outs"])
                .into_iter()
                .map(|x| {
                    let v = read(&x);
                    (x, v)
                })
                .collect();
            Ok(json!({ "o": o }))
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
            // the Rust panes' expansion too, made of the same lowering (`expand_text` keeps
            // it): one job lowers the program once
            let (whole, types, impls) = graph_repl::repl::rust_split(&src, crate::files());
            let panes = json!({ "rust": whole, "types": types, "impls": impls });
            let mut v = match graph_repl::runner::runner_rust(&src, crate::files()) {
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
            };
            v["panes"] = panes;
            Ok(v)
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
            // the pages on events, each with the events handed in to it (by cell id)
            let kept: notebook::Kept = job["pages"]
                .as_object()
                .map(|m| m.iter().map(|(id, h)| (id.clone(), crate::live::Handed::list(h))).collect())
                .unwrap_or_default();
            let run = notebook::run_answering(&text("base"), cells, &kept, &strs(&job["only"]));
            Ok(json!({
                "cells": run.cells.iter().map(|c| json!({ "id": c.id, "code": c.code })).collect::<Vec<_>>(),
                "results": run.results.iter().map(cell_result_json).collect::<Vec<_>>(),
                "typed": run.typed,
            }))
        }
        "definition" => {
            let cells = cells_of(&job["cells"]);
            let n = |k: &str| job[k].as_u64().unwrap_or(0) as usize;
            crate::tools::definition_or_rust(job, &text("base"), &cells, n("cell"), n("offset"), &strs(&job["bad"]))
        }
        // the language's tools alone (`tools.rs`)
        "diagnostics" => crate::tools::answer(crate::tools::diagnostics(job, &text("base"), &cells_of(&job["cells"]))),
        "symbols" => crate::tools::answer(crate::tools::symbols(job, &text("base"), &cells_of(&job["cells"]))),
        "complete_at" => {
            let n = |k: &str| job[k].as_u64().unwrap_or(0) as usize;
            crate::tools::answer(crate::tools::complete(job, &text("base"), &cells_of(&job["cells"]), n("cell"), n("offset")))
        }
        "tool_outline" => crate::tools::outline_job(job),
        "inspect" => crate::inspect::job(job),
        "tree" => tree_job(
            &src,
            &strs(&job["names"]),
            &loaded_names(&text("base"), &text("typed")),
            &defined_names(&text("base")),
            &job["given"],
            &job["questions"],
            job["loaded_key"].as_str().unwrap_or(""),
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
        // (the server keeps `src` and the events handed in, and sends the page only `live: true`)
        v["live"] = json!({
            "root": l.root, "src": l.src, "log": l.log, "left_out": l.left_out,
            "handed": l.handed.iter().map(crate::live::Handed::json).collect::<Vec<_>>(),
        });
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
