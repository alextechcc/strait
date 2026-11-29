//! A program's tuning file (OPEN_QUESTIONS 113; book, "How it is made: a tuning file"):
//! statements read as more of the program, which set how its structs are made
//! (`App.build.memoize: …;`). The generator obeys them, and what the program means does not
//! change: the evaluator and the Rust of every build agree.

use graph_compiler::book::include::Files;

const APP: &str = "App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m, \
                   big: total > 10, label: f\"{n} items\", all: xs.sum };\nApp.build.visible: true;\n";

fn given(tuning: &'static str) -> Files {
    let v: Vec<(&'static str, &'static str)> = vec![("tuning.graph", tuning)];
    Files::Given(Box::leak(v.into_boxed_slice()))
}

/// The Rust `graph!` writes for `src`, read with `files`.
fn expand(src: &'static str, files: Files) -> String {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::expand(
                graph_compiler::Source::tokens(ts).relative_to(None).files(files),
                graph_codegen::Tooling::Without,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap()
}

/// The fields of `pub struct App { … }` in the expansion.
fn cells(code: &str) -> usize {
    let from = &code[code.find("pub struct App {").expect("App")..];
    from[..from.find('}').unwrap()].matches("OnceCell").count()
}

#[test]
fn the_tuning_file_changes_the_cells_the_generator_writes() {
    // left alone, the pass chooses: the text and the walk of the list kept
    assert_eq!(cells(&expand(APP, Files::Read)), 2);
    assert_eq!(cells(&expand(APP, given("App.build.memoize: Memoized;\n"))), 5);
    assert_eq!(cells(&expand(APP, given("App.build.memoize: Recomputed;\n"))), 1);
    // the braces form, as a profiler may write it
    assert_eq!(cells(&expand(APP, given("App: { build: { memoize: Memoized } };\n"))), 5);
}

#[test]
fn a_list_of_files_in_graph_tunes_an_included_program() {
    let src = "include [\"tests/programs/tuned_app.graph\", \"tests/programs/tuned_app_tuning.graph\"];\nApp.build.visible: true;\n";
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let code = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().unwrap();
            graph_codegen::expand(
                graph_compiler::Source::tokens(ts).relative_to(Some(dir)),
                graph_codegen::Tooling::Without,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(cells(&code), 1, "{code}");
}

mod left {
    graph::graph! {
        App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m,
               big: total > 10, label: f "{n} items", all: xs.sum };
        App.build.visible: true;
    }
}

mod tuned {
    graph::graph! {
        include ["tests/programs/tuned_app.graph", "tests/programs/tuned_app_tuning.graph"];
        App.build.visible: true;
    }
}

/// The evaluator's outputs of the tuned program for these inputs.
fn evaluated(n: i32, m: i32, xs: &[i32]) -> String {
    let xs = xs.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
    let src = format!(
        "include [\"tests/programs/tuned_app.graph\", \"tests/programs/tuned_app_tuning.graph\"];\n\
         a: App: {{ n: {n}, m: {m}, xs: [{xs}] }};\n"
    );
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let p = graph_compiler::Source::text(&src).relative_to(Some(dir)).evaluate().unwrap_or_else(|e| panic!("{e}"));
            let f = |e: &str| {
                let s = p.show(e).unwrap_or_else(|e| panic!("{e}"));
                s.trim_matches('"').to_string()
            };
            format!("{} {} {} {} {}", f("a.double"), f("a.total"), f("a.big"), f("a.label"), f("a.all"))
        })
        .unwrap()
        .join()
        .unwrap()
}

macro_rules! outputs {
    ($g:expr) => {{
        let g = &$g;
        format!("{} {} {} {} {}", g.double(), g.total(), g.big(), g.label(), g.all())
    }};
}

#[test]
fn tuned_and_untuned_rust_and_the_evaluator_agree() {
    let mut a = left::App::new(left::AppInputs { n: 1, m: 2, xs: vec![1, 2, 3].into() });
    let mut b = tuned::App::new(tuned::AppInputs { n: 1, m: 2, xs: vec![1, 2, 3].into() });
    assert_eq!(outputs!(a), "2 4 false 1 items 6");
    assert_eq!(outputs!(a), outputs!(b));
    assert_eq!(outputs!(b), evaluated(1, 2, &[1, 2, 3]));
    let steps: [(i32, i32, Vec<i32>); 3] = [(7, 2, vec![1]), (-3, 40, vec![5, 5]), (100, 0, vec![-1, 1, 9])];
    for (n, m, xs) in steps {
        a.update(|i| {
            i.n = n;
            i.m = m;
            i.xs = xs.clone().into();
        });
        b.update(|i| {
            i.n = n;
            i.m = m;
            i.xs = xs.clone().into();
        });
        assert_eq!(outputs!(a), outputs!(b), "{n} {m} {xs:?}");
        assert_eq!(outputs!(b), evaluated(n, m, &xs), "{n} {m} {xs:?}");
    }
}
