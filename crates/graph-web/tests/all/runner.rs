//! The runner cell, end to end on the server: the cell generated from a program's inputs,
//! built in the sandbox and run; a cell of one's own with state; the compiler's errors on
//! the cell; what is refused; a run that does not end; what a run prints.
//!
//! These build Rust (in bubblewrap, offline, from the crates this machine's cargo registry
//! holds): the first one of a fresh target folder builds the libraries, which takes a while.
//! Without `bwrap` they only check that the server says so.

use graph_web::{App, Limits, Request, RunnerLimits};
use serde_json::{json, Value};
use std::time::Duration;

fn app() -> App {
    App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web")).with_runner_dir(
        concat!(env!("CARGO_TARGET_TMPDIR"), "/runner"),
        RunnerLimits { run: Duration::from_secs(2), ..Default::default() },
    )
}

fn has_bwrap() -> bool {
    std::env::var("PATH").unwrap_or_default().split(':').any(|d| std::path::Path::new(d).join("bwrap").is_file())
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn req(app: &App, sid: &mut Option<String>, method: &str, path: &str, body: &str) -> Value {
    let r = app.handle(&Request { method: method.into(), path: path.into(), query: String::new(), body: body.into(), session: sid.clone(), client: None });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    assert_eq!(r.status, 200, "{}", r.body);
    serde_json::from_str(&r.body).expect("json")
}

fn notebook(app: &App, program: &str) -> Option<String> {
    let mut sid = None;
    let cells = json!([{ "id": "a", "code": program }]).to_string();
    let r = req(app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
    assert_eq!(r["results"][0]["error"], false, "{r}");
    sid
}

fn runner(app: &App, sid: &mut Option<String>, fields: &[(&str, &str)]) -> Value {
    let body: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
    req(app, sid, "POST", "/api/runner", &body.join("&"))
}

const PROGRAM: &str = "Red: id; Green: id;\nn: Int32: > 0;\nname: Str;\ncolor: Red | Green;\ntags: [Str; <= 3];\np: { n, name, color, tags, twice: n * 2, greeting: f\"hi {name}\", count: tags.len, warm: color is Red };";

#[test]
fn without_bubblewrap_nothing_is_run() {
    if has_bwrap() {
        return;
    }
    let app = app();
    let mut sid = notebook(&app, PROGRAM);
    let r = runner(&app, &mut sid, &[]);
    assert!(r["unavailable"].as_str().unwrap().contains("bubblewrap"), "{r}");
    assert!(r["build"].is_null() && r["describe"].is_null());
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_generated_cell_takes_the_programs_inputs_and_runs() {
        if !has_bwrap() {
            return;
        }
        let app = app();
        let mut sid = notebook(&app, PROGRAM);
        let r = runner(&app, &mut sid, &[]);
        assert_eq!(r["unavailable"], Value::Null, "{r}");
        assert_eq!(r["default"], true);
        assert_eq!(r["exports"], json!(["p"]), "the struct the inputs are given to is exported for the runner");
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        // run's parameters: the program's inputs, each with its editor and where it starts
        let d = &r["describe"];
        let names: Vec<&str> = d["inputs"].as_array().unwrap().iter().map(|i| i[0].as_str().unwrap()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(sorted, ["color", "n", "name", "tags"]);
        let ui = |n: &str| d["inputs"].as_array().unwrap().iter().find(|i| i[0] == n).unwrap()[1].clone();
        assert_eq!(ui("n")["kind"], "int");
        assert_eq!(ui("name"), json!({ "kind": "str", "pattern": null }));
        assert_eq!(ui("color")["kind"], "enum");
        assert_eq!(ui("color")["variants"][0][0], "Red");
        assert_eq!(ui("tags")["item"]["kind"], "str");
        let at = names.iter().position(|n| *n == "n").unwrap();
        // `n: Int32: > 0` is a type of its own, and 0 is not in it: no `Default` to start at
        assert_eq!(d["starts"][at], Value::Null, "an input with no Default starts at nothing");
        assert_eq!(d["output"]["kind"], "enum", "run gives a Result");

        let run = |sid: &mut Option<String>, inputs: Value| runner(&app, sid, &[("run", &inputs.to_string())])["run"].clone();
        let out = run(&mut sid, json!({ "n": 21, "name": "Ada", "color": "Red", "tags": ["a", "b"] }));
        assert_eq!(out["ok"], true, "{out}");
        let p = &out["output"]["Ok"]["p"];
        assert_eq!(p["twice"], 42);
        assert_eq!(p["greeting"], "hi Ada");
        assert_eq!(p["count"], 2);
        assert_eq!(p["warm"], true);
        // the plain cell keeps the struct, and gives it each run's inputs at once: the outputs
        // are those of the new inputs alone
        let out = run(&mut sid, json!({ "n": 1, "name": "", "color": "Green", "tags": [] }));
        assert_eq!(out["output"]["Ok"]["p"]["warm"], false);
        // `n` is `Int32: > 0`, a type of its own (`N`): a number not in it is refused where the
        // notebook's value is read, by `N::new`, naming the set; run is not entered
        for n in [json!(0), json!(-2147483648i64)] {
            let out = run(&mut sid, json!({ "n": n, "name": "", "color": "Green", "tags": [] }));
            assert_eq!(out["ok"], false, "{out}");
            assert_eq!(out["error"]["path"], "n", "{out}");
            assert!(out["error"]["why"].as_str().is_some_and(|w| w.contains("not in `n`")), "{out}");
        }
        // the door of the type: not an i32, not a variant; run is not entered
        let out = run(&mut sid, json!({ "n": "many", "name": "", "color": "Green", "tags": [] }));
        assert_eq!(out["ok"], false);
        assert_eq!(out["error"]["path"], "n");
        let out = run(&mut sid, json!({ "n": 1, "name": "", "color": "Blue", "tags": [] }));
        assert_eq!(out["error"]["path"], "color");
        // reset: the state is its Default again
        let r = runner(&app, &mut sid, &[("reset", "1")]);
        assert_eq!(r["run"]["ok"], true, "{r}");
        let out = run(&mut sid, json!({ "n": 1, "name": "", "color": "Green", "tags": [] }));
        assert_eq!(out["ok"], true, "{out}");
        // the program changes: the cell follows it (it is still the generated one)
        let cells = json!([{ "id": "a", "code": format!("{PROGRAM}\nlimit: Int32;\nq: {{ n, limit, over: n > limit }};") }]).to_string();
        req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
        let r = runner(&app, &mut sid, &[]);
        assert_eq!(r["exports"], json!(["p", "q"]));
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        assert!(r["describe"]["inputs"].as_array().unwrap().iter().any(|i| i[0] == "limit"), "{}", r["describe"]);
    }

    /// The plain cell keeps each struct from one run to the next and gives it the run's inputs in
    /// one `update`: the same inputs again work nothing out, a changed input works out again only
    /// the cells that read it (each run's answer says which, `ran`), and a refused batch leaves the
    /// struct and its outputs as they were.
    #[test]
    #[ignore = "slow: the full tier"]
    fn a_run_works_out_only_what_changed_and_a_refused_one_changes_nothing() {
        if !has_bwrap() {
            return;
        }
        let app = app();
        let program = "n: Int32;\nm: Int32;\np: { n, m, n <= m: true, a: f\"n is {n}\", b: f\"m is {m}\" };";
        let mut sid = notebook(&app, program);
        let r = runner(&app, &mut sid, &[]);
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        assert!(r["cell"].as_str().unwrap().contains("g.update(|i| {"), "{}", r["cell"]);
        let run = |sid: &mut Option<String>, n: i32, m: i32| runner(&app, sid, &[("run", &json!({ "n": n, "m": m }).to_string())])["run"].clone();
        let ran = |out: &Value| -> Vec<String> {
            let mut v: Vec<String> = out["ran"]["p"].as_array().unwrap_or_else(|| panic!("{out}")).iter().map(|c| c.as_str().unwrap().to_string()).collect();
            v.sort();
            v
        };
        let out = run(&mut sid, 1, 2);
        assert_eq!(out["output"]["Ok"]["p"], json!({ "a": "n is 1", "b": "m is 2" }), "{out}");
        assert_eq!(ran(&out), ["a", "b"]);
        // the same inputs: nothing is worked out again
        let out = run(&mut sid, 1, 2);
        assert_eq!(out["output"]["Ok"]["p"], json!({ "a": "n is 1", "b": "m is 2" }), "{out}");
        assert!(ran(&out).is_empty(), "{out}");
        // `m` alone changed: only what reads it
        let out = run(&mut sid, 1, 5);
        assert_eq!(out["output"]["Ok"]["p"]["b"], "m is 5", "{out}");
        assert_eq!(ran(&out), ["b"]);
        // refused as a whole (9 > 5): nothing changes
        let out = run(&mut sid, 9, 5);
        assert!(out["output"]["Err"].as_str().is_some_and(|e| e.contains("n <= m")), "{out}");
        assert!(out["refusal"].is_object(), "the refusal is said: {out}");
        // the struct is as it was: the inputs it had work nothing out
        let out = run(&mut sid, 1, 5);
        assert_eq!(out["output"]["Ok"]["p"], json!({ "a": "n is 1", "b": "m is 5" }), "{out}");
        assert!(ran(&out).is_empty(), "{out}");

        // a program on events: the Events cell keeps its `App` and hands it one event a run
        // (`acc` hears `Add`, so `In::Acc(Add)` hands one into it; it sends its total each time)
        let program = "Add: { id, n: Int32 };\nTotal: { id, total: Int64 };\nscreen: Entity: { id };\nacc: EventHandler: {\n    id,\n    receive: None | Add,\n    total: match receive { None => 0, a: Add => match history[1].total + a.n { t: Int64 => t, _ => 0 } },\n    send: match receive { None => None, _ => Total: { to: screen, total } },\n};";
        let mut sid = notebook(&app, program);
        let r = runner(&app, &mut sid, &[]);
        assert_eq!(r["kind"], "Events", "{r}");
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        assert!(r["cell"].as_str().unwrap().contains("program.handle(event, "), "{}", r["cell"]);
        let add = |sid: &mut Option<String>, n: i32| runner(&app, sid, &[("run", &json!({ "event": { "Acc": { "n": n } } }).to_string())])["run"].clone();
        let totals = |out: &Value| -> Vec<Value> { out["output"]["Ok"].as_array().unwrap_or_else(|| panic!("{out}")).iter().map(|o| o["Total"]["total"].clone()).collect() };
        // nothing is sent before any event (`send` is `None` there): each run gives the total
        assert_eq!(totals(&add(&mut sid, 2)), [json!(2)]);
        assert_eq!(totals(&add(&mut sid, 3)), [json!(5)]);
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_cell_of_ones_own_keeps_state_and_its_prints_are_only_its_log() {
        if !has_bwrap() {
            return;
        }
        let app = app();
        let mut sid = notebook(&app, &format!("{PROGRAM}\np.build.visible: true;"));
        // (the enum of `color` is named by the generator: found in the generated cell)
        let first = runner(&app, &mut sid, &[]);
        assert_eq!(first["exports"], json!([]), "the program exports for itself");
        let color = first["runs"][0]["inputs"].as_array().unwrap().iter().find(|i| i[0] == "color").unwrap()[1].as_str().unwrap().to_string();
        let own = OWN.replace("Color::Red", &format!("{color}::Red"));
        let r = runner(&app, &mut sid, &[("cell", &own)]);
        assert_eq!(r["default"], false);
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        // a type that holds itself has an editor that ends
        let tree = r["describe"]["inputs"].as_array().unwrap().iter().find(|i| i[0] == "tree").unwrap()[1].clone();
        assert_eq!(tree["variants"][1], json!(["Node", { "kind": "list", "item": { "kind": "ref", "name": "Tree" }, "min": null, "max": null }]));
        assert_eq!(r["describe"]["state"]["kind"], "struct", "#[runner(state)] shows the struct");
        let run = |sid: &mut Option<String>, inputs: Value| runner(&app, sid, &[("run", &inputs.to_string())])["run"].clone();
        let out = run(&mut sid, json!({ "name": "Ada", "n": 2, "tree": { "Node": ["Leaf", { "Node": ["Leaf"] }] }, "spin": false }));
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["output"], json!({ "greeting": "hi Ada", "seen": 1, "depth": 2 }));
        assert_eq!(out["state"], json!({ "seen": ["Ada"] }));
        // what run prints is its log, never its answer
        let log = out["log"].as_str().unwrap();
        assert!(log.contains("not an answer") && log.contains("run for Ada"), "{log}");
        // a panic is an answer; the state stays
        let out = run(&mut sid, json!({ "name": "Bo", "n": -1, "tree": "Leaf", "spin": false }));
        assert_eq!(out["ok"], false);
        assert_eq!(out["panic"], "n is negative");
        assert_eq!(out["state"], json!({ "seen": ["Ada"] }));
        // a run that does not end is stopped, and the next starts again from Default
        let out = run(&mut sid, json!({ "name": "Cy", "n": 1, "tree": "Leaf", "spin": true }));
        assert_eq!(out["ok"], false);
        assert!(out["error"]["why"].as_str().unwrap().contains("longer than 2 s"), "{out}");
        let out = run(&mut sid, json!({ "name": "Di", "n": 1, "tree": "Leaf", "spin": false }));
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["state"], json!({ "seen": ["Di"] }));
        // the generated cell again
        let r = runner(&app, &mut sid, &[("default", "1")]);
        assert_eq!(r["default"], true);
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_compilers_errors_are_shown_on_the_cell_and_some_cells_are_refused() {
        if !has_bwrap() {
            return;
        }
        let app = app();
        let mut sid = notebook(&app, PROGRAM);
        let cell = "use graph_ui::runner;\n\n#[derive(Default)]\npub struct App;\n\n#[runner]\nimpl App {\n    pub fn run(&mut self, n: i32) -> i32 {\n        n + nope\n    }\n}\n";
        let r = runner(&app, &mut sid, &[("cell", cell)]);
        assert_eq!(r["build"]["ok"], false);
        let errors = r["build"]["errors"].as_str().unwrap();
        assert!(errors.contains("cannot find value `nope`") && errors.contains("runner cell:9:13"), "{errors}");
        assert_eq!(r["build"]["marks"][0]["line"], 9);
        assert_eq!(r["build"]["marks"][0]["column"], 13);
        assert!(r["describe"].is_null());
        // put right, it builds and runs
        let r = runner(&app, &mut sid, &[("cell", &cell.replace("nope", "1")), ("run", "{\"n\":41}")]);
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        assert_eq!(r["run"]["output"], 42);
        // refused before the compiler: unsafe, reading files, linking
        for (bad, why) in [
            ("fn f() { unsafe { std::hint::unreachable_unchecked() } }", "`unsafe`"),
            ("const S: &str = include_str!(\"/etc/passwd\");", "cannot read files"),
            ("extern \"C\" { fn getpid() -> i32; }", "cannot link"),
            ("mod other;", "cannot read other files"),
            ("#[path = \"/etc/passwd\"] mod x {}", "cannot name files"),
        ] {
            let r = runner(&app, &mut sid, &[("cell", &format!("{cell}\n{bad}\n"))]);
            assert_eq!(r["build"]["ok"], false, "{bad}");
            assert_eq!(r["build"]["refused"], true, "{bad}: {}", r["build"]);
            assert!(r["build"]["errors"].as_str().unwrap().contains(why), "{bad}: {}", r["build"]["errors"]);
        }
        // the sandbox: no network, nothing to write to, nothing of the server to read
        let probe = "use graph_ui::runner;\n\n#[derive(Default)]\npub struct App;\n\n#[runner]\nimpl App {\n    pub fn run(&mut self) -> Vec<String> {\n        let mut out = Vec::new();\n        out.push(format!(\"net: {}\", std::net::TcpStream::connect(\"1.1.1.1:80\").is_ok()));\n        out.push(format!(\"write: {}\", std::fs::write(\"/tmp/x\", \"x\").is_ok() || std::fs::write(\"/x\", \"x\").is_ok()));\n        out.push(format!(\"home: {}\", std::fs::read_dir(\"/home\").is_ok()));\n        out.push(format!(\"etc: {}\", std::fs::read(\"/etc/passwd\").is_ok()));\n        out.push(format!(\"env: {:?}\", std::env::vars().map(|(k, _)| k).filter(|k| k != \"GRAPH_UI_FD\").collect::<Vec<_>>()));\n        out\n    }\n}\n";
        let r = runner(&app, &mut sid, &[("cell", probe), ("run", "{}")]);
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        assert_eq!(r["run"]["output"], json!(["net: false", "write: false", "home: false", "etc: false", "env: [\"PWD\"]"]), "{}", r["run"]);
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_program_with_nothing_to_run_still_has_a_cell() {
        if !has_bwrap() {
            return;
        }
        let app = app();
        let mut sid = notebook(&app, "a: 1;\nb: a + 1;");
        let r = runner(&app, &mut sid, &[("run", "{}")]);
        assert_eq!(r["exports"], json!([]));
        assert_eq!(r["build"]["ok"], true, "{}", r["build"]["errors"]);
        assert_eq!(r["describe"]["inputs"], json!([]));
        assert_eq!(r["run"]["ok"], true, "{r}");
    }

    /// A runner lives from request to request although each request is a thread of its own
    /// (a sandbox ends with the thread that started it: runners are started from one that
    /// stays).
    #[test]
    #[ignore = "slow: the full tier"]
    fn a_runner_outlives_the_thread_of_the_request_that_started_it() {
        if !has_bwrap() {
            return;
        }
        let app = std::sync::Arc::new(app());
        let mut sid = notebook(&app, "a: 1;");
        // a cell of one's own that counts its runs
        let counting = "use graph_ui::runner;\n\n#[derive(Default)]\npub struct App {\n    runs: u32,\n}\n\n#[runner]\nimpl App {\n    pub fn run(&mut self) -> u32 {\n        self.runs += 1;\n        self.runs\n    }\n}\n";
        runner(&app, &mut sid, &[("cell", counting)]);
        let mut runs = Vec::new();
        for _ in 0..3 {
            let (app, s) = (app.clone(), sid.clone());
            let (r, s) = std::thread::spawn(move || {
                let mut s = s;
                let r = runner(&app, &mut s, &[("run", "{}")]);
                (r, s)
            })
            .join()
            .unwrap();
            sid = s;
            assert_eq!(r["run"]["restarted"], Value::Null, "{}", r["run"]);
            runs.push(r["run"]["output"].as_u64().unwrap_or_else(|| panic!("{r}")));
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(runs, [1, 2, 3]);
    }
}

const OWN: &str = r#"use graph_runtime::Graph;
use graph_ui::{runner, Interface};
use notebook::*;

#[derive(Interface, Default)]
pub struct App {
    seen: Vec<String>,
}

#[derive(Interface, Default)]
pub enum Tree {
    #[default]
    Leaf,
    Node(Vec<Tree>),
}

#[derive(Interface)]
pub struct Out {
    greeting: String,
    seen: usize,
    depth: u32,
}

fn depth(t: &Tree) -> u32 {
    match t {
        Tree::Leaf => 0,
        Tree::Node(kids) => 1 + kids.iter().map(depth).max().unwrap_or(0),
    }
}

#[runner(state)]
impl App {
    pub fn run(&mut self, name: &str, n: i32, tree: Tree, spin: bool) -> Out {
        println!("{{\"ok\":true,\"output\":\"not an answer\"}}");
        eprintln!("run for {name}");
        if spin {
            loop {
                std::hint::spin_loop();
            }
        }
        assert!(n >= 0, "n is negative");
        self.seen.push(name.to_string());
        // (a set narrower than its Rust type is a type of its own, made with `new`)
        let (tags, n) = (Tags::new(Vec::new().into()).unwrap(), N::new(n.max(1)).unwrap());
        let p = P::eval(PInputs { tags, name: name.to_string(), n, color: Color::Red }).unwrap();
        Out { greeting: p.greeting, seen: self.seen.len(), depth: depth(&tree) }
    }
}
"#;
