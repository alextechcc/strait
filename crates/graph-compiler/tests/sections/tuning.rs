//! A program's tuning file (OPEN_QUESTIONS 113; book, "How it is made: a tuning file"): the
//! root reads the program as two files, `include ["main.graph", "tuning.graph"] as main;`, so
//! the statements of `tuning.graph` are more statements of the program's own file and its
//! `App.build.memoize: Memoized;` is a setting of the program's `App`. `include [a, b]` reads any files
//! so; a host says where the program's `tuning.graph` is (here: a file given by that name).

use graph_compiler::book::include::Files;
use graph_compiler::book::{BookProgram, Error};
use graph_compiler::Source;

const APP: &str = "App: { n: Int32, m: Int32, total: n + m };\nfive: (App: { n: 2, m: 3 }).total;\n";

fn leak(files: Vec<(&str, &str)>) -> Files {
    let v: Vec<(&'static str, &'static str)> = files
        .into_iter()
        .map(|(a, b)| (&*Box::leak(a.to_string().into_boxed_str()), &*Box::leak(b.to_string().into_boxed_str())))
        .collect();
    Files::Given(Box::leak(v.into_boxed_slice()))
}

/// The program `src` with `tuning` as its tuning file.
fn tuned(src: &str, tuning: &str) -> Result<BookProgram, Error> {
    Source::text(src).files(leak(vec![("tuning.graph", tuning)])).evaluate()
}

fn show(p: &BookProgram, e: &str) -> String {
    p.show(e).unwrap_or_else(|e| panic!("{e}"))
}

fn codes(p: &BookProgram) -> Vec<String> {
    p.warnings().iter().map(|w| format!("{}: {}", w.code, w.message)).collect()
}

#[test]
fn the_tuning_file_says_the_programs_own_settings() {
    // a path through `build` is a setting of the name: it narrows nothing
    let p = tuned(APP, "App.build.memoize: Memoized;\n").unwrap();
    assert_eq!(p.settings("App").unwrap(), "{ memoize: Memoized }");
    assert!(p.show("App.build").is_err());
    // the braces form is a piece of `App` itself, and a setting too
    let p = tuned(APP, "App: { build: { memoize: Recomputed } };\n").unwrap();
    assert_eq!(show(&p, "App.build.memoize"), "Recomputed");
    assert_eq!(p.settings("App").unwrap(), "{ memoize: Recomputed }");
    // what it means is unchanged
    assert_eq!(show(&p, "five"), "5");
    // the postlude sees it, through `main`
    assert_eq!(show(&p, "main.App.build.memoize"), "Recomputed");
    assert!(codes(&p).is_empty(), "{:?}", codes(&p));
}

#[test]
fn with_no_tuning_file_nothing_is_read() {
    // a host told of none (files on disk, or none at all) reads none: `App` writes no `build`
    for files in [Files::Read, Files::Refused, leak(vec![("other.graph", "App.build.memoize: Memoized;")])] {
        let p = Source::text(APP).files(files).evaluate().unwrap();
        assert_eq!(p.settings("App").unwrap(), "{}");
    }
}

#[test]
fn a_tuning_file_that_contradicts_the_program_names_both_files() {
    let src = "App: { n: Int32, build: { memoize: Memoized } };\n";
    let e = match tuned(src, "// a profiler's\nApp.build.memoize: Recomputed;\n") {
        Ok(_) => panic!("builds"),
        Err(e) => e,
    };
    assert_eq!(e.code, "E-NEVER", "{e}");
    assert!(e.message.contains("App.build.memoize: Recomputed"), "{e}");
    // told at the program's `App` (line 1 of the program), and where the tuning file says it
    assert_eq!(e.line(), 1, "{e}");
    let because = e.because.join("\n");
    assert!(because.contains("line 2 of `tuning.graph`"), "{because}");
}

#[test]
fn an_error_in_the_tuning_file_names_it() {
    let e = match tuned(APP, "Ap.build.memoize: Memoized;\n") {
        Ok(_) => panic!("builds"),
        Err(e) => e,
    };
    assert!(e.because.join("\n").contains("line 1 of `tuning.graph`"), "{e}");
}

#[test]
fn a_tuning_file_that_narrows_more_than_build_is_warned_about() {
    // a setting: nothing to warn about
    let p = tuned(APP, "App.build.memoize: Memoized;\n").unwrap();
    assert!(codes(&p).is_empty(), "{:?}", codes(&p));
    // a field of what the program means: allowed (it is more of the program), but warned
    let p = tuned(APP, "App.m: 3;\n").unwrap();
    let ws = codes(&p);
    assert!(ws.iter().any(|w| w.starts_with("W-TUNING-MEANING") && w.contains("`App.m`")), "{ws:?}");
    let p2 = tuned(&format!("{APP}two: (App: {{ n: 2 }}).total;\n"), "App.m: 3;\n").unwrap();
    assert_eq!(show(&p2, "two"), "5");
    let w = p.warnings().into_iter().find(|w| w.code == "W-TUNING-MEANING").unwrap();
    assert!(w.because.join("\n").contains("line 1 of `tuning.graph`"), "{w}");
    // braces with more than settings, and a name of its own
    let p = tuned(APP, "App: { build: { memoize: Memoized }, m: Int32 };\nlimit: 3;\n").unwrap();
    let ws = codes(&p);
    assert_eq!(ws.iter().filter(|w| w.starts_with("W-TUNING-MEANING")).count(), 2, "{ws:?}");
    // silenced on its line, in the tuning file
    let p = tuned(APP, "App.m: 3; // silence: W-TUNING-MEANING\n").unwrap();
    assert!(codes(&p).is_empty(), "{:?}", codes(&p));
}

#[test]
fn a_list_of_files_is_read_as_one_file() {
    let files = leak(vec![
        ("shapes.graph", "Square: { side: Int32, area: side * side };\n"),
        ("shapes_more.graph", "Square: { perimeter: 4 * side };\n"),
    ]);
    // statements about one name in the two files are pieces of one definition
    let src = "include [\"shapes.graph\", \"shapes_more.graph\"];\nx: (Square: { side: 3 }).perimeter;\ny: (Square: { side: 3 }).area;\n";
    let p = Source::text(src).files(files).evaluate().unwrap();
    assert_eq!(show(&p, "x"), "12");
    assert_eq!(show(&p, "y"), "9");
    // as one struct
    let src = "include [\"shapes.graph\", \"shapes_more.graph\"] as geo;\nx: (geo.Square: { side: 2 }).perimeter;\n";
    let p = Source::text(src).files(files).evaluate().unwrap();
    assert_eq!(show(&p, "x"), "8");
    // one file of the list alone is another file: there, `Square` has no `perimeter`
    let src = "include \"shapes.graph\";\nx: (Square: { side: 3 }).perimeter;\n";
    assert!(Source::text(src).files(files).evaluate().is_err());
    // a setting in a file of the list is a setting of the name, as anywhere
    let files = leak(vec![
        ("shapes.graph", "Square: { side: Int32, area: side * side };\n"),
        ("shapes_tuning.graph", "Square.build.memoize: Recomputed;\n"),
    ]);
    let src = "include [\"shapes.graph\", \"shapes_tuning.graph\"];\ny: (Square: { side: 3 }).area;\n";
    let p = Source::text(src).files(files).evaluate().unwrap();
    assert_eq!(p.settings("Square").unwrap(), "{ memoize: Recomputed }");
}

// ---------------------------------------------------------------- what a `build` may say
// (OPEN_QUESTIONS 115)

#[test]
fn a_build_is_not_data() {
    // a `build` in braces is a field (walks meet it), but not the struct's data: `==` by
    // fields and `{:?}` leave it out, as a walk that leaves out notation and `build` does
    let src = "P: { x: Int32, build: { memoize: Recomputed } };\n\
               a: P: { x: 1 };\nb: { x: 1, build: { memoize: Memoized } };\n\
               d: [[k, v] for [k, v] in a.fields for keep in match k is notation or k is in postlude.properties { true => [], false => [k] }];\n\
               names: [k for [k, _] in a.fields];\nshown: f\"{a:?}\";\n\
               same: equal_by_fields[{ left: a, right: b }];\n";
    let p = Source::text(src).evaluate().unwrap();
    assert_eq!(show(&p, "d"), "[[\"x\", 1]]");
    assert_eq!(show(&p, "names"), "[\"build\", \"x\"]");
    assert!(!show(&p, "shown").contains("build"), "{}", show(&p, "shown"));
    assert_eq!(show(&p, "same"), "true");
}

#[test]
fn a_build_that_is_not_settings_does_not_build() {
    let refused = |src: &str| -> String {
        match Source::text(src).evaluate().and_then(|p| p.settings("App")) {
            Ok(s) => panic!("{src}: built, {s}"),
            Err(e) => format!("{}: {}", e.code, e.message),
        }
    };
    let e = refused("App: { n: Int32 };\nApp.build.visible: 3;\n");
    assert!(e.starts_with("E-SETTING") && e.contains("`App.build.visible` is `3`") && e.contains("`true | false`"), "{e}");
    let e = refused("App: { n: Int32 };\nApp.build.visble: true;\n");
    assert!(e.starts_with("E-SETTING") && e.contains("not a setting") && e.contains("did you mean `visible`"), "{e}");
    let e = refused("App: { n: Int32, build: 5 };\n");
    assert!(e.starts_with("E-SETTING") && e.contains("a definition's `build` is a struct of its settings"), "{e}");
    let e = refused("App: { n: Int32, build: { memoize: Often } };\nOften: id;\n");
    assert!(e.starts_with("E-SETTING") && e.contains("`App.build.memoize` is `Often`") && e.contains("Recomputed"), "{e}");
    // the settings the postlude names, each in its set, build
    let p = Source::text("App: { n: Int32, build: { memoize: LRU: { capacity: 10 }, parallel: Parallel } };\nApp.build.visible: true;\nApp.build.rust: \"crate::App\";\n").evaluate().unwrap();
    assert!(p.settings("App").is_ok());
}

/// The names Rust sees, as the compiler finds them (`postlude.visible` of each definition's
/// settings), and as the tools that ask before compiling read them from the text.
fn visible_both(src: &str) -> (Vec<String>, Vec<String>) {
    let c = Source::text(src).lower().unwrap_or_else(|e| panic!("{}", e.message));
    let mut compiled: Vec<String> = c.items.exported.iter().map(|v| v.name.name.to_string()).collect();
    let mut text = graph_compiler::book::settings::visible_in_text(&graph_syntax::book::parse_program_str(src).unwrap());
    compiled.sort();
    text.sort();
    (compiled, text)
}

#[test]
fn the_tools_read_what_rust_sees_as_the_compiler_does() {
    for src in [
        // said in braces: a field of the value, so a name narrowing it has it, or copying it
        "A: { n: Int32, build: { visible: true } };\nB: A: { n: 3 };\nC: { ..B, m: Int32 };\nD: { k: Int32 };\n",
        // said by a path: about the name only
        "A: { n: Int32 };\nA.build.visible: true;\nB: A: { n: 3 };\n",
    ] {
        let (compiled, text) = visible_both(src);
        assert_eq!(compiled, text, "{src}");
    }
    let (compiled, _) = visible_both("A: { n: Int32, build: { visible: true } };\nB: A: { n: 3 };\n");
    assert_eq!(compiled, ["A", "B"]);
}
