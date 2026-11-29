//! A condition on a path narrows the name it starts at (book, "Conditions"), at the top of a
//! file and in braces, in the Rust `graph!` writes as in the evaluator: a field narrowed to
//! one value is no longer an input, and what reads it is worked out with that value.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod support;

const TOP: &str = "Fib: { n: Int32, optim: { memoize: Bool }, \
                   out: match optim.memoize { true => n * 2, false => n } };\n\
                   Fib.optim.memoize: true;\n";

mod top {
    graph::graph! {
        Fib: { n: Int32, optim: { memoize: Bool },
               out: match optim.memoize { true => n * 2, false => n } };
        Fib.optim.memoize: true;
        Fib.build.visible: true;
    }
}

const BRACES: &str = "Fib: { n: Int32, optim: { memoize: Bool }, optim.memoize: false, \
                      out: match optim.memoize { true => n * 2, false => n } };\n";

mod braces {
    graph::graph! {
        Fib: { n: Int32, optim: { memoize: Bool }, optim.memoize: false,
               out: match optim.memoize { true => n * 2, false => n } };
        Fib.build.visible: true;
    }
}

#[test]
fn a_condition_at_the_top_narrows_in_rust_as_in_the_evaluator() {
    for n in [0, 5, -7, 1000] {
        // `memoize` is `true`: `FibInputs` has only `n`
        let g = top::Fib::new(top::FibInputs { n });
        let src = format!("{TOP}x: (Fib: {{ n: {n} }}).out;");
        assert_eq!(g.out().to_string(), support::value(&src, "x"), "{n}");
        assert_eq!(i64::from(g.out()), i64::from(n) * 2);
    }
}

#[test]
fn a_condition_in_braces_narrows_in_rust_as_in_the_evaluator() {
    for n in [0, 5, -7, 1000] {
        let g = braces::Fib::new(braces::FibInputs { n });
        let src = format!("{BRACES}x: (Fib: {{ n: {n} }}).out;");
        assert_eq!(g.out().to_string(), support::value(&src, "x"), "{n}");
        assert_eq!(i64::from(g.out()), i64::from(n));
    }
}

mod settings {
    graph::graph! {
        App: { n: Int32, total: n * 2 + 1 };
        App.build.memoize: Recomputed;
        App.build.visible: true;
    }
}

#[test]
fn build_settings_narrowed_later_build_in_rust() {
    let src = "App: { n: Int32, total: n * 2 + 1 };\nApp.build.memoize: Recomputed;\n";
    for n in [0, 4, -3] {
        let g = settings::App::new(settings::AppInputs { n });
        let x = format!("{src}x: (App: {{ n: {n} }}).total;");
        assert_eq!(g.total().to_string(), support::value(&x, "x"), "{n}");
    }
    let p = graph_compiler::Source::text(src).evaluate().unwrap();
    assert_eq!(p.settings("App").unwrap(), "{ memoize: Recomputed }");
}
