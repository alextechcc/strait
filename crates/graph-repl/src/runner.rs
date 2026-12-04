//! The Rust a notebook's runner is built on: the program's expansion with `Interface`
//! derived for what crosses the door, the names Rust sees, and the runner cell a notebook
//! starts with.
//!
//! A runner names the names of the program Rust sees. A program that makes no name visible
//! to Rust gets a `name.build.visible: true;` line for each of its names that is a struct
//! Rust runs (one with inputs to give): the names a notebook's inputs are given to. Those
//! lines are part of the answer (`exports`), so the notebook can show them.

use graph_compiler::book::include::Files;
pub use graph_codegen::runner::{Extra, Facts, Fit, Kind, Runs};
use graph_codegen::runner::{interfaces_of, runs_of};

#[derive(Clone, Debug)]
pub struct RunnerRust {
    /// The expansion, laid out: the module `notebook` of the runner's crate.
    pub rust: String,
    /// The `name.build.visible: true;` lines added because the program has none (the names).
    pub exports: Vec<String>,
    pub runs: Vec<Runs>,
    /// The names tried for a `build.visible` line that have no Rust form, each with the
    /// compiler's reason.
    pub skipped: Vec<(String, String)>,
    /// The types `Interface` was derived for.
    pub interfaces: Vec<String>,
    /// The plain runner cell: one parameter for each input, nothing kept.
    pub default_cell: String,
    /// The program with its `build.visible` lines, as the runner's Rust was made from it.
    pub program: String,
    /// What the expansion says (a program on events has an `App`), which decides the kinds
    /// that fit.
    pub facts: Facts,
    /// Each kind of runner, with whether it fits (`graph_codegen::runner::kinds`).
    pub kinds: Vec<(Kind, Fit)>,
}

impl RunnerRust {
    /// The runner cell of a kind (`None`: the plain one), with `extras` given too.
    pub fn cell(&self, kind: Option<Kind>, extras: &[Extra], decls: &str) -> Result<String, String> {
        graph_codegen::runner::cell(kind, &self.runs, &self.facts, extras, decls)
    }
}

pub(crate) fn expansion(program: &str, files: Files) -> Result<syn::File, String> {
    let out = crate::repl::expand_text(program, files).map_err(|e| format!("the program is not Rust tokens: {e}"))?;
    let text = out.to_string();
    // an error the expansion carries (`compile_error!`) is the answer
    if let Some(at) = text.find("compile_error") {
        return Err(text[at..]
            .split('"')
            .nth(1)
            .unwrap_or("it has no Rust form")
            .replace("\\\"", "\"")
            .replace("\\n", "\n"));
    }
    let (with, _) = graph_codegen::interface::with_interface(out);
    syn::parse2::<syn::File>(with).map_err(|e| format!("the expansion is not Rust: {e}"))
}

/// Whether a statement's value may be a struct: anything but a number, a text, a Bool, a
/// list, a range or bound, a test, or arithmetic (a narrowing or a choice of sets may be one
/// when a side may).
fn may_be_a_struct(e: &graph_syntax::book::Expr) -> bool {
    use graph_syntax::book::{BinOp, ExprKind};
    match &e.kind {
        ExprKind::Binary { op: BinOp::Both | BinOp::Either, left, right, .. } => may_be_a_struct(left) || may_be_a_struct(right),
        ExprKind::Number(_)
        | ExprKind::Text(_)
        | ExprKind::Regex(_)
        | ExprKind::Bool(_)
        | ExprKind::Binary { .. }
        | ExprKind::List { .. }
        | ExprKind::Repeat { .. }
        | ExprKind::Range { .. }
        | ExprKind::Neg(_)
        | ExprKind::Not(_)
        | ExprKind::Bound { .. }
        | ExprKind::In(_)
        | ExprKind::Section(_)
        | ExprKind::Is { .. }
        | ExprKind::Concat { .. }
        | ExprKind::ListFor(_) => false,
        _ => true,
    }
}

/// Of `names`, those that are a struct Rust runs with inputs (`found`), and those with no
/// Rust form, with why (`skipped`): an expansion with a `build.visible` line for each; when it has
/// no Rust form, the name the compiler names is put aside and the others tried again (each
/// half, when it names none).
fn try_visible(src: &str, files: Files, names: &[String], found: &mut Vec<String>, skipped: &mut Vec<(String, String)>) {
    try_visible_keeping(src, files, names, found, skipped, &|n, file| {
        runs_of(file).iter().any(|r| r.name == n && !r.inputs.is_empty())
    }, false);
}

/// The names of `names` whose `build.visible` lines lower (into `found`, those `keep` takes of the
/// expansion), tried together and halved where a group has none; `skipped`, each name that
/// has no Rust form with the compiler's reason (every reason when `all_reasons`, else only
/// a construct not built yet).
pub(crate) fn try_visible_keeping(
    src: &str,
    files: Files,
    names: &[String],
    found: &mut Vec<String>,
    skipped: &mut Vec<(String, String)>,
    keep: &dyn Fn(&str, &syn::File) -> bool,
    all_reasons: bool,
) {
    if names.is_empty() {
        return;
    }
    let lines: String = names.iter().map(|n| format!("{n}.build.visible: true;\n")).collect();
    let try_visible = |src: &str, files: Files, names: &[String], found: &mut Vec<String>, skipped: &mut Vec<(String, String)>| {
        try_visible_keeping(src, files, names, found, skipped, keep, all_reasons)
    };
    match expansion(&format!("{src}\n{lines}"), files) {
        Ok(file) => {
            found.extend(names.iter().filter(|n| keep(n, &file)).cloned());
        }
        Err(why) if names.len() == 1 => {
            // (a set of many values, a tag: nothing that would run)
            if all_reasons || why.contains("not built yet") || why.contains("no Rust form yet") {
                skipped.push((names[0].clone(), why));
            }
        }
        Err(why) => {
            // the name the compiler says has no Rust form (`` `x` is visible to Rust (…), but … ``) is
            // that name's answer alone; the others are tried again without it
            let named = why.split('`').nth(1).filter(|n| why.contains(&format!("`{n}` is visible to Rust")));
            match named.and_then(|n| names.iter().position(|m| m == n)) {
                Some(k) => {
                    if all_reasons || why.contains("not built yet") || why.contains("no Rust form yet") {
                        skipped.push((names[k].clone(), why.clone()));
                    }
                    let rest: Vec<String> = names.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, n)| n.clone()).collect();
                    try_visible(src, files, &rest, found, skipped);
                }
                None => {
                    let (a, b) = names.split_at(names.len() / 2);
                    try_visible(src, files, a, found, skipped);
                    try_visible(src, files, b, found, skipped);
                }
            }
        }
    }
}

/// The most names tried for a `build.visible` line of their own.
const MAX_TRIED: usize = 40;

/// The Rust a runner of this program is built on.
pub fn runner_rust(src: &str, files: Files) -> Result<RunnerRust, String> {
    runner_rust_with(src, files, &[], "")
}

/// The same, with the generated cell also taking `extras` (the program's inputs that no
/// struct Rust sees takes), whose types `decls` declares.
pub fn runner_rust_with(src: &str, files: Files, extras: &[Extra], decls: &str) -> Result<RunnerRust, String> {
    if src.trim().is_empty() {
        return Ok(RunnerRust {
            rust: String::new(),
            exports: Vec::new(),
            runs: Vec::new(),
            skipped: Vec::new(),
            interfaces: Vec::new(),
            default_cell: default_cell_with(&[], extras, decls),
            program: String::new(),
            facts: Facts::default(),
            kinds: graph_codegen::runner::kinds(&[], &Facts::default()),
        });
    }
    let parsed = graph_syntax::book::parse_program_str(src).map_err(|e| format!("{}: {}", e.code, e.one_line()))?;
    let visible = !graph_compiler::book::settings::visible_in_text(&parsed).is_empty();
    let mut exports = Vec::new();
    let mut skipped = Vec::new();
    let mut program = src.to_string();
    // a program on events is its `App` (book: State, "In Rust"): it is run as it is
    let on_events = if visible {
        None
    } else {
        match expansion(src, files) {
            Ok(f) => Some(f).filter(|f| graph_codegen::runner::facts(f).app.is_some()),
            // (what the event generator does not write yet is the answer)
            Err(e) if e.contains("program on events") => return Err(e),
            Err(_) => None,
        }
    };
    if !visible && on_events.is_none() {
        // each name that is a struct Rust runs, with something to give it
        let mut names: Vec<String> = Vec::new();
        for i in &parsed.items {
            if let graph_syntax::book::Item::Statement(s) = i {
                if let Some(n) = s.left.as_name() {
                    // (only a name whose value may be a struct: one written as a struct, a
                    // narrowing, or another name; not a number, a text, a list or a value
                    // worked out of others)
                    if !names.iter().any(|q| *q == n.name) && may_be_a_struct(&s.right) {
                        names.push(n.name.to_string());
                    }
                }
            }
        }
        // the names tried together, and a group that has no Rust form halved, down to the
        // names that have none: one expansion when every name has one (each visible name is
        // lowered on its own, so a name's answer is the same in a group as alone)
        let names: Vec<String> = names.into_iter().take(MAX_TRIED).collect();
        let mut found: Vec<String> = Vec::new();
        try_visible(src, files, &names, &mut found, &mut skipped);
        // (in the program's order)
        exports.extend(names.iter().filter(|n| found.contains(n)).cloned());
        skipped.sort_by_key(|(n, _)| names.iter().position(|m| m == n));
        for name in &exports {
            program.push_str(&format!("\n{name}.build.visible: true;"));
        }
        program.push('\n');
    }
    let (file, runs) = if let Some(file) = on_events {
        let runs = runs_of(&file);
        (file, runs)
    } else if visible || !exports.is_empty() {
        let file = expansion(&program, files)?;
        let runs = runs_of(&file);
        (file, runs)
    } else {
        (syn::File { shebang: None, attrs: Vec::new(), items: Vec::new() }, Vec::new())
    };
    let facts = graph_codegen::runner::facts(&file);
    Ok(RunnerRust {
        rust: prettyplease::unparse(&file),
        default_cell: default_cell_with(&runs, extras, decls),
        interfaces: interfaces_of(&file),
        kinds: graph_codegen::runner::kinds(&runs, &facts),
        facts,
        program,
        exports,
        skipped,
        runs,
    })
}

/// The runner cell a notebook starts with: `run` takes one parameter for each input of
/// the structs Rust runs (an input two of them share by name and type is one parameter),
/// works each struct out for them, and gives their outputs.
pub fn default_cell(runs: &[Runs]) -> String {
    default_cell_with(runs, &[], "")
}

/// The same; `run` also takes `extras`, inputs of the program that no struct Rust runs
/// takes: they are given to the program's names by the notebook, and `run` has them to use.
/// The cell is `graph_codegen::runner::cell` with no kind.
pub fn default_cell_with(runs: &[Runs], extras: &[Extra], decls: &str) -> String {
    graph_codegen::runner::cell(None, runs, &Facts::default(), extras, decls).unwrap_or_else(|e| format!("// {e}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = "Red: id; Green: id;\nn: Int32: > 0;\nname: Str;\ncolor: Red | Green;\ntags: [Str; <= 3];\np: { n, name, color, tags, twice: n * 2, greeting: f\"hi {name}\", count: tags.len, red: color is Red };\nq: { n, shade: color, warm: shade is Red, big: n > 10 };\nItem: { name: Str };\n";

    #[test]
    fn a_program_with_nothing_visible_makes_the_structs_rust_runs_visible() {
        let r = runner_rust(PROGRAM, Files::Refused).unwrap();
        assert_eq!(r.exports, ["p", "q"]);
        let p = &r.runs[0];
        assert_eq!((p.name.as_str(), p.ty.as_str(), p.inputs_ty.as_str(), p.outputs_ty.as_str()), ("p", "P", "PInputs", "POutputs"));
        // a set narrower than its Rust type is a type of its own (question 80)
        assert!(p.inputs.contains(&("n".to_string(), "N".to_string())), "{:?}", p.inputs);
        assert!(p.inputs.contains(&("tags".to_string(), "Tags".to_string())), "{:?}", p.inputs);
        assert!(r.interfaces.contains(&"PInputs".to_string()) && r.interfaces.contains(&"POutputs".to_string()));
        assert!(r.rust.contains("#[derive(::graph_ui::Interface)]"), "{}", r.rust);
        // one parameter for `n`, which both structs take
        let cell = &r.default_cell;
        assert_eq!(cell.matches("n: N").count(), 1, "{cell}");
        // each struct kept and given each run's inputs in one `update`; its outputs are read
        // through its getters, saying which of its cells the run filled
        assert!(cell.contains("p: Option<P>,") && cell.contains("q: Option<Q>,"), "{cell}");
        assert!(cell.contains("let p = match &mut self.p {"), "{cell}");
        assert!(cell.contains("i.n = n.clone();") || cell.contains("i.n = n;"), "{cell}");
        assert!(cell.contains("let (p, p_ran) = graph_runtime::worked_out(p, |g| g.to_outputs());"), "{cell}");
        // (`q` has no cell: each of its outputs is a few operations, so a run of it works
        // nothing out that it keeps)
        assert!(cell.contains("self.ran = vec![(\"p\", p_ran)];"), "{cell}");
        assert!(!cell.contains("eval("), "{cell}");
        assert!(cell.contains("pub q: QOutputs,"), "{cell}");
        syn::parse_file(cell).expect("the default cell is Rust");
    }

    #[test]
    fn a_program_that_makes_names_visible_is_taken_as_written() {
        let r = runner_rust(&format!("{PROGRAM}q.build.visible: true;\n"), Files::Refused).unwrap();
        assert!(r.exports.is_empty());
        assert_eq!(r.runs.len(), 1);
        assert_eq!(r.runs[0].name, "q");
        // a visible name that has no Rust form is the compiler's error
        let e = runner_rust("x: Int;\ny: { x, z: x + 1 };\ny.build.visible: true;\n", Files::Refused).unwrap_err();
        assert!(e.contains("no Rust form") || e.contains("`x`"), "{e}");
    }

    #[test]
    fn nothing_to_run_is_a_cell_that_says_so() {
        let r = runner_rust("a: 1;\nb: a + 1;\n", Files::Refused).unwrap();
        assert!(r.runs.is_empty() && r.exports.is_empty());
        assert!(r.default_cell.contains("pub fn run(&mut self) -> Result<Out, String>"), "{}", r.default_cell);
        syn::parse_file(&r.default_cell).unwrap();
    }
}

#[cfg(test)]
mod extras {
    use super::*;

    #[test]
    fn inputs_no_struct_takes_are_parameters_too() {
        let extras = [Extra { name: "size".into(), ty: "Size".into() }, Extra { name: "n".into(), ty: "i64".into() }];
        let decls = "#[derive(Interface, Clone, Debug, Default)]\npub enum Size {\n    #[default]\n    Small,\n    Large,\n}\n";
        let cell = default_cell_with(&[], &extras, decls);
        assert!(cell.contains("pub fn run(&mut self, size: Size, n: i64) -> Result<Out, String>"), "{cell}");
        assert!(cell.contains("let _ = (&size, &n);"), "{cell}");
        assert!(cell.contains("pub enum Size"), "{cell}");
        assert!(!cell.contains("use notebook"), "{cell}");
        syn::parse_file(&cell).unwrap();
        // one a struct takes already is not taken twice
        let runs = [Runs { name: "p".into(), ty: "P".into(), inputs_ty: "PInputs".into(), outputs_ty: "POutputs".into(), inputs: vec![("n".into(), "i32".into())], ..Default::default() }];
        let cell = default_cell_with(&runs, &extras, decls);
        assert!(cell.contains("pub fn run(&mut self, n: i32, size: Size)"), "{cell}");
    }
}

/// Which programs of the notebook's examples have a Rust form, and the kinds of runner they
/// fit (the Runner panel's build plan, step 1).
#[cfg(test)]
mod forms {
    use super::*;

    /// A program with each `include` naming its file by its name, and those files.
    fn by_name(src: &str) -> String {
        src.lines()
            .map(|l| match l.trim_start().strip_prefix("include \"").and_then(|r| r.split_once('"')) {
                Some((path, after)) => format!("include \"{}\"{after}", path.rsplit('/').next().unwrap_or(path)),
                None => l.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    const FILES: &[(&str, &str)] = &[
        ("units.graph", include_str!("../../graph/examples/units/units.graph")),
        ("html.graph", include_str!("../../graph-html/html.graph")),
    ];

    fn fit(r: &RunnerRust, k: Kind) -> bool {
        r.kinds.iter().any(|(x, f)| *x == k && *f == Fit::Fits)
    }

    /// The sensor of the book's case study is a program on events: its expansion has an
    /// `App`, so it fits Events, and the Events cell is Rust.
    #[test]
    #[ignore = "waits for the examples (the sensor on the new design) and the generator's lowering of it"]
    fn the_sensor_is_on_events_and_fits_events() {
        let src = by_name(include_str!("../../graph/examples/sensor/sensor.graph"));
        let r = runner_rust(&src, Files::Given(FILES)).unwrap();
        assert!(fit(&r, Kind::Events), "{:?}", r.kinds);
        assert!(r.exports.is_empty(), "{:?}", r.exports);
        let cell = r.cell(Some(Kind::Events), &[], "").unwrap();
        assert!(cell.contains("program: Option<notebook::App>,"), "{cell}");
        assert!(cell.contains("pub fn run(&mut self, event: In) -> Result<Vec<Out>, String>"), "{cell}");
        assert!(r.rust.contains("pub enum In"), "{}", r.rust);
        syn::parse_file(&cell).unwrap();
    }

    /// A program on events that says no name is visible is run as it is: no name is tried for one.
    #[test]
    fn a_program_on_events_gets_no_visible_lines() {
        let src = "Add: { id, n: Int32 };\nTotal: EventHandler: { event: Init | Add, count: events.len };\ntotal: Total: { id };\n";
        let r = runner_rust(src, Files::Refused).unwrap();
        assert!(r.exports.is_empty() && r.runs.is_empty(), "{:?}", r.exports);
        assert_eq!(graph_codegen::runner::auto(&r.kinds), Some(Kind::Events));
    }

    /// A struct with no input or topic fits no kind: the plain cell runs it.
    #[test]
    fn the_counter_update_is_a_plain_struct() {
        let src = "Count: 0..=999;\nInc: id;\nReset: id;\nstep: { was: Count, message: Inc | Reset,\n    now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };\nstep.build.visible: true;\n";
        let r = runner_rust(src, Files::Refused).unwrap();
        assert_eq!(graph_codegen::runner::auto(&r.kinds), None, "{:?}", r.kinds);
        assert!(r.default_cell.contains("step: Option<Step>,"), "{}", r.default_cell);
    }

    /// TodoMVC is a program on events whose `App` is not built yet (its rows are things made
    /// while it runs, on a page): the answer says what is not built. When it is, it fits
    /// Events.
    #[test]
    #[ignore = "waits for the examples (TodoMVC on the new design) and the generator's lowering of it"]
    fn todomvc_has_no_app_yet() {
        let src = by_name(include_str!("../../graph-web/examples/todomvc.graph"));
        match runner_rust(&src, Files::Given(FILES)) {
            Err(e) => assert!(e.contains("not built yet"), "{e}"),
            Ok(r) if r.exports.is_empty() => assert!(fit(&r, Kind::Events), "{:?}", r.kinds),
            Ok(r) => panic!("TodoMVC was given `build.visible` lines {:?}", r.exports),
        }
    }
}
