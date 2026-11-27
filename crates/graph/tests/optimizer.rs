//! The postlude's first pass (`DESIGN_OPTIMIZER.md`, `graphlang.graph`): how the steps of a
//! struct Rust runs are kept, a struct's `optim: { memoize: … }`. Its choices on small
//! programs, the Rust each choice makes, and the three builds of one program agreeing on
//! every output.

use graph_compiler::{Export, Keep, Keeping};

/// The program, with `extra` written into `App`'s braces.
fn program(extra: &str) -> String {
    format!(
        "App: {{ n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m, \
         big: total > 10, label: f\"{{n}} items\", all: xs.sum{extra} }};\nexport App;\n"
    )
}

/// The postlude's choice for `App`, as the generator is handed it.
fn keeping(src: &str) -> Keeping {
    let src = src.to_string();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let c = graph_compiler::Source::text(&src).lower().expect("it compiles");
            c.exports
                .iter()
                .find_map(|e| match e {
                    Export::Graph(g) if g.name == "App" => Some(g.keeping),
                    _ => None,
                })
                .expect("App is a struct Rust runs")
        })
        .unwrap()
        .join()
        .unwrap()
}

fn expand(src: &str) -> String {
    let src = src.to_string();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::expand(
                graph_compiler::Source::tokens(ts).relative_to(None),
                graph_codegen::Tooling::Without,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap()
}

/// The fields of `pub struct App { … }` in the expansion.
fn app_fields(code: &str) -> &str {
    let from = &code[code.find("pub struct App {").expect("App")..];
    &from[..from.find('}').unwrap()]
}

#[test]
fn left_alone_the_pass_chooses_a_cell_for_work_and_none_for_a_few_operations() {
    assert_eq!(
        keeping(&program("")),
        Keeping { few: Keep::Recompute, more: Keep::Memoize, lent: Keep::Memoize }
    );
}

#[test]
fn a_struct_that_says_memoize_is_kept_whole() {
    let all = Keeping { few: Keep::Memoize, more: Keep::Memoize, lent: Keep::Memoize };
    assert_eq!(keeping(&program(", optim: { memoize: Memoize }")), all);
    // said in a statement of its own, as a profiler would add it
    assert_eq!(keeping(&format!("{}App: {{ optim: {{ memoize: Memoize }} }};\n", program(""))), all);
}

#[test]
fn a_struct_that_says_recompute_keeps_only_what_rust_lends() {
    assert_eq!(
        keeping(&program(", optim: { memoize: Recompute }")),
        Keeping { few: Keep::Recompute, more: Keep::Recompute, lent: Keep::Memoize }
    );
}

#[test]
fn the_choice_is_the_rust_each_step_is_written_as() {
    // left alone: the text and the walk of the list in cells; the few operations at each read
    let code = expand(&program(""));
    let f = app_fields(&code);
    assert_eq!(f.matches("OnceCell").count(), 2, "{f}");
    assert!(f.contains("label") && f.contains("all"), "{f}");
    // `Memoize`: a cell for every step
    let code = expand(&program(", optim: { memoize: Memoize }"));
    let f = app_fields(&code);
    assert_eq!(f.matches("OnceCell").count(), 5, "{f}");
    // `Recompute`: only the text, which Rust lends
    let code = expand(&program(", optim: { memoize: Recompute }"));
    let f = app_fields(&code);
    assert_eq!(f.matches("OnceCell").count(), 1, "{f}");
    assert!(f.contains("label"), "{f}");
}

#[test]
fn optim_is_said_to_the_compiler_and_is_no_output() {
    let code = expand(&program(", optim: { memoize: Memoize }"));
    assert!(!code.contains("OPTIM") && !code.contains("fn optim"), "{code}");
    let outputs = &code[code.find("pub struct AppOutputs {").unwrap()..];
    let outputs = &outputs[..outputs.find('}').unwrap()];
    assert!(!outputs.contains("optim"), "{outputs}");
}

mod left {
    graph::graph! {
        App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m,
               big: total > 10, label: f "{n} items", all: xs.sum };
        export App;
    }
}

mod memo {
    graph::graph! {
        App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m,
               big: total > 10, label: f "{n} items", all: xs.sum, optim: { memoize: Memoize } };
        export App;
    }
}

mod again {
    graph::graph! {
        App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m,
               big: total > 10, label: f "{n} items", all: xs.sum };
        App: { optim: { memoize: Recompute } };
        export App;
    }
}

/// Every output, as text, so the three builds' different types compare.
macro_rules! outputs {
    ($g:expr) => {{
        let g = &$g;
        format!("{} {} {} {} {}", g.double(), g.total(), g.big(), g.label(), g.all())
    }};
}

#[test]
fn the_three_builds_give_the_same_outputs_as_their_inputs_change() {
    let mut a = left::App::new(left::AppInputs { n: 1, m: 2, xs: vec![1, 2, 3].into() });
    let mut b = memo::App::new(memo::AppInputs { n: 1, m: 2, xs: vec![1, 2, 3].into() });
    let mut c = again::App::new(again::AppInputs { n: 1, m: 2, xs: vec![1, 2, 3].into() });
    assert_eq!(outputs!(a), "2 4 false 1 items 6");
    assert_eq!(outputs!(a), outputs!(b));
    assert_eq!(outputs!(a), outputs!(c));
    let steps: [(i32, i32, Vec<i32>); 4] =
        [(7, 2, vec![1]), (7, -20, vec![]), (-3, 40, vec![5, 5]), (100, 0, vec![-1, 1, 9])];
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
        c.update(|i| {
            i.n = n;
            i.m = m;
            i.xs = xs.clone().into();
        });
        assert_eq!(outputs!(a), outputs!(b), "{n} {m} {xs:?}");
        assert_eq!(outputs!(a), outputs!(c), "{n} {m} {xs:?}");
        // read twice: a kept value and one worked out again agree with themselves too
        assert_eq!(outputs!(b), outputs!(b));
        assert_eq!(outputs!(c), outputs!(c));
    }
}
