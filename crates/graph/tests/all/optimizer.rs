//! The postlude's first pass (`DESIGN_OPTIMIZER.md`, `graphlang.graph`): how the steps of a
//! struct Rust runs are kept, a struct's `build: { memoize: … }`. Its choices on small
//! programs, the Rust each choice makes, and the three builds of one program agreeing on
//! every output.

use graph_compiler::{Export, Keep, Keeping};

/// The program, with `extra` written into `App`'s braces.
fn program(extra: &str) -> String {
    format!(
        "App: {{ n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m, \
         big: total > 10, label: f\"{{n}} items\", all: xs.sum{extra} }};\nApp.build.visible: true;\n"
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
        Keeping { few: Keep::Recomputed, more: Keep::Memoized, lent: Keep::Memoized }
    );
}

#[test]
fn a_struct_that_says_memoize_is_kept_whole() {
    let all = Keeping { few: Keep::Memoized, more: Keep::Memoized, lent: Keep::Memoized };
    assert_eq!(keeping(&program(", build: { memoize: Memoized }")), all);
    // said in a statement of its own, as a profiler would add it
    assert_eq!(keeping(&format!("{}App: {{ build: {{ memoize: Memoized }} }};\n", program(""))), all);
}

#[test]
fn a_struct_that_says_recompute_keeps_only_what_rust_lends() {
    assert_eq!(
        keeping(&program(", build: { memoize: Recomputed }")),
        Keeping { few: Keep::Recomputed, more: Keep::Recomputed, lent: Keep::Memoized }
    );
}

#[test]
fn the_choice_is_the_rust_each_step_is_written_as() {
    // left alone: the text and the walk of the list in cells; the few operations at each read
    let code = expand(&program(""));
    let f = app_fields(&code);
    assert_eq!(f.matches("OnceCell").count(), 2, "{f}");
    assert!(f.contains("label") && f.contains("all"), "{f}");
    // `Memoized`: a cell for every step
    let code = expand(&program(", build: { memoize: Memoized }"));
    let f = app_fields(&code);
    assert_eq!(f.matches("OnceCell").count(), 5, "{f}");
    // `Recomputed`: only the text, which Rust lends
    let code = expand(&program(", build: { memoize: Recomputed }"));
    let f = app_fields(&code);
    assert_eq!(f.matches("OnceCell").count(), 1, "{f}");
    assert!(f.contains("label"), "{f}");
}

#[test]
fn optim_is_said_to_the_compiler_and_is_no_output() {
    let code = expand(&program(", build: { memoize: Memoized }"));
    assert!(!code.contains("BUILD") && !code.contains("fn build"), "{code}");
    let outputs = &code[code.find("pub struct AppOutputs {").unwrap()..];
    let outputs = &outputs[..outputs.find('}').unwrap()];
    assert!(!outputs.contains("build"), "{outputs}");
}

mod left {
    graph::graph! {
        App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m,
               big: total > 10, label: f "{n} items", all: xs.sum };
        App.build.visible: true;
    }
}

mod memo {
    graph::graph! {
        App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m,
               big: total > 10, label: f "{n} items", all: xs.sum, build: { memoize: Memoized } };
        App.build.visible: true;
    }
}

mod again {
    graph::graph! {
        App: { n: Int32, m: Int32, xs: [Int32; _], double: n * 2, total: double + m,
               big: total > 10, label: f "{n} items", all: xs.sum };
        App: { build: { memoize: Recomputed } };
        App.build.visible: true;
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

// ---------------------------------------------------------------- parallel (question 116)

/// The postlude's choice of how `App`'s walks run, as the generator is handed it.
fn running(src: &str) -> graph_compiler::Running {
    let src = src.to_string();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let c = graph_compiler::Source::text(&src).lower().expect("it compiles");
            c.exports
                .iter()
                .find_map(|e| match e {
                    Export::Graph(g) if g.name == "Scores" => Some(g.parallel),
                    _ => None,
                })
                .expect("Scores is a struct Rust runs")
        })
        .unwrap()
        .join()
        .unwrap()
}

const SCORES: &str = "Scores: { points: [Int32; _], labels: [f\"{p} points\" for p in points], doubled: [p * 2 for p in points] };\nScores.build.visible: true;\n";

#[test]
fn left_alone_the_parallel_pass_runs_nothing_at_once() {
    use graph_compiler::{Run, Running};
    let seq = Running { few: Run::Sequential, short: Run::Sequential, more: Run::Sequential, floats: Run::Sequential, at_least: 64 };
    assert_eq!(running(SCORES), seq);
    assert_eq!(running(&format!("{SCORES}Scores.build.parallel: Sequential;\n")), seq);
    // said: the walks that do more than a few operations a member run at once, and a sum of
    // floats too (said by the struct itself)
    assert_eq!(
        running(&format!("{SCORES}Scores.build.parallel: Parallel;\n")),
        Running { more: Run::Parallel, floats: Run::Parallel, ..seq }
    );
    // the code: rayon for the text made a member, one loop for the doubling, and the feature
    // named; nothing of rayon when nothing runs at once
    let code = expand(&format!("{SCORES}Scores.build.parallel: Parallel;\n").replace("f\"", "f \""));
    assert_eq!(code.matches("par_iter").count(), 1, "{code}");
    assert!(code.contains("graph_std :: ParallelFeature"), "{code}");
    let code = expand(&SCORES.replace("f\"", "f \""));
    assert!(!code.contains("rayon") && !code.contains("ParallelFeature"), "{code}");
}

mod at_once {
    graph::graph! {
        Scores: { points: [Int32; _], labels: [f "{p} points" for p in points], doubled: [p * 2 for p in points] };
        Scores.build.visible: true;
        Scores.build.parallel: Parallel;
    }
}

mod in_turn {
    graph::graph! {
        Scores: { points: [Int32; _], labels: [f "{p} points" for p in points], doubled: [p * 2 for p in points] };
        Scores.build.visible: true;
    }
}

#[test]
fn the_parallel_and_sequential_builds_agree_with_the_evaluator() {
    let lists: [Vec<i32>; 4] = [vec![], vec![3], (0..2000).map(|n| n * 3 - 999).collect(), vec![i32::MIN, i32::MAX, 0]];
    let mut a = at_once::Scores::new(at_once::ScoresInputs::default());
    let mut b = in_turn::Scores::new(in_turn::ScoresInputs::default());
    for xs in lists {
        a.set_points(graph::graph_std::VecList::from_vec(xs.clone()));
        b.set_points(graph::graph_std::VecList::from_vec(xs.clone()));
        assert_eq!(a.labels().as_slice(), b.labels().as_slice());
        assert_eq!(a.doubled().as_slice(), b.doubled().as_slice());
        // and the evaluator, on a few
        if xs.len() <= 3 {
            let given: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
            let src = format!("{SCORES}Scores.build.parallel: Parallel;\nx: (Scores: {{ points: [{}] }}).labels;\n", given.join(", "));
            let shown = graph_compiler::Source::text(&src).evaluate().unwrap().show("x").unwrap();
            let want: Vec<String> = a.labels().as_slice().iter().map(|l| format!("{l:?}")).collect();
            assert_eq!(shown, format!("[{}]", want.join(", ")), "{xs:?}");
        }
    }
}

#[test]
fn a_parallel_sum_of_floats_is_warned_about() {
    let src = "Readings: { xs: [F64; _], total: [x * 2.0f64 for x in xs].sum };\nReadings.build.visible: true;\n";
    let warned = |src: &str| -> Vec<String> {
        let src = src.to_string();
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || {
                let c = graph_compiler::Source::text(&src).lower().expect("it compiles");
                c.items.warnings.iter().map(|w| w.code.to_string()).collect()
            })
            .unwrap()
            .join()
            .unwrap()
    };
    assert!(!warned(src).iter().any(|c| c == "W-FLOAT-ORDER"));
    assert!(warned(&format!("{src}Readings.build.parallel: Parallel;\n")).iter().any(|c| c == "W-FLOAT-ORDER"));
    // silenced where it is meant
    let quiet = format!("{src}Readings.build.parallel: Parallel; // silence: W-FLOAT-ORDER\n");
    assert!(!warned(&quiet).iter().any(|c| c.starts_with("W-FLOAT") || c == "W-SILENCE-UNUSED"), "{:?}", warned(&quiet));
}

// ---------------------------------------------------------------- answers kept (question 114)

mod fib_lru {
    graph::graph! {
        fib: { n: UInt8, value: UInt64: match n {
            m: < 2 => m,
            m      => match (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value {
                s: UInt64 => s,
                _         => 0,
            },
        } };
        fib.build.visible: true;
        fib.build.memoize: LRU: { capacity: 3 };
    }
}

mod fib_all {
    graph::graph! {
        fib: { n: UInt8, value: UInt64: match n {
            m: < 2 => m,
            m      => match (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value {
                s: UInt64 => s,
                _         => 0,
            },
        } };
        fib.build.visible: true;
        fib.build.memoize: Memoized;
    }
}

mod fib_none {
    graph::graph! {
        fib: { n: UInt8, value: UInt64: match n {
            m: < 2 => m,
            m      => match (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value {
                s: UInt64 => s,
                _         => 0,
            },
        } };
        fib.build.visible: true;
        fib.build.memoize: Recomputed;
    }
}

/// The program the three are, for the evaluator.
const FIB: &str = "fib: { n: UInt8, value: UInt64: match n { m: < 2 => m, m => match (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value { s: UInt64 => s, _ => 0 } } };\n";

/// The Fibonacci numbers as the program says them: past `u64` a sum is 0, and later sums add
/// that 0.
fn fib_by_loop(n: u8) -> u64 {
    let mut v: Vec<u64> = vec![0, 1];
    for k in 2..=n as usize {
        v.push(v[k - 1].checked_add(v[k - 2]).unwrap_or(0));
    }
    v[n as usize]
}

#[test]
fn the_three_tables_of_answers_agree_with_the_evaluator() {
    let (mut lru, mut all, mut none) = (
        fib_lru::Fib::new(fib_lru::FibInputs { n: 0 }),
        fib_all::Fib::new(fib_all::FibInputs { n: 0 }),
        fib_none::Fib::new(fib_none::FibInputs { n: 0 }),
    );
    // (`Recomputed` asks again for every answer: only small `n`)
    for n in [0u8, 1, 2, 3, 10, 20, 24] {
        none.set_n(n);
        assert_eq!(none.value(), fib_by_loop(n), "{n}");
    }
    // a table of three answers forgets most and works them out again; one of every answer
    // keeps them: both give the same numbers
    for n in [0u8, 1, 2, 10, 50, 93, 94, 95, 200, 255, 7, 93] {
        lru.set_n(n);
        all.set_n(n);
        assert_eq!(lru.value(), fib_by_loop(n), "{n}");
        assert_eq!(all.value(), fib_by_loop(n), "{n}");
    }
    // and the evaluator, on a few
    for n in [0u8, 1, 10, 30, 94] {
        let src = format!("{FIB}x: (fib: {{ n: {n} }}).value;\n");
        let p = graph_compiler::Source::text(&src).evaluate().unwrap();
        assert_eq!(p.show("x").unwrap(), fib_by_loop(n).to_string(), "{n}");
    }
}

// ---------------------------------------------------------------- a rule that reads its own members (question 139)

/// `fib` written as a rule over `Nat` that says the set of its members, read at an `n` from
/// Rust: a `fn` that recurses (`targets/rule_answers.rs`).
const FIB_RULE: &str = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 } };\n";

mod fib_rule_all {
    graph::graph! {
        fib[n: Nat]: UInt64: match n {
            0 => 0,
            1 => 1,
            m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 },
        };
        fib.build.memoize: Memoized;
        nth: { n: UInt8, number: fib[n] };
        nth.build.visible: true;
    }
}

mod fib_rule_none {
    graph::graph! {
        fib[n: Nat]: UInt64: match n {
            0 => 0,
            1 => 1,
            m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 },
        };
        fib.build.memoize: Recomputed;
        nth: { n: UInt8, number: fib[n] };
        nth.build.visible: true;
    }
}

// the same rule with its last arm `_`: there `n` is what the arms above left, at least 2
// (section 5), so `fib[n - 1]` and `fib[n - 2]` are members at keys of the rule, as `m`'s are
const FIB_RULE_UNDER: &str = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 } };\n";

mod fib_rule_under_all {
    graph::graph! {
        fib[n: Nat]: UInt64: match n {
            0 => 0,
            1 => 1,
            _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
        };
        fib.build.memoize: Memoized;
        nth: { n: UInt8, number: fib[n] };
        nth.build.visible: true;
    }
}

mod fib_rule_under_none {
    graph::graph! {
        fib[n: Nat]: UInt64: match n {
            0 => 0,
            1 => 1,
            _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
        };
        fib.build.memoize: Recomputed;
        nth: { n: UInt8, number: fib[n] };
        nth.build.visible: true;
    }
}

#[test]
fn a_rule_whose_last_arm_reads_the_name_matched_agrees_with_one_that_names_the_arm() {
    let mut named = fib_rule_all::Nth::new(fib_rule_all::NthInputs { n: 0 });
    let mut under = fib_rule_under_all::Nth::new(fib_rule_under_all::NthInputs { n: 0 });
    let mut under_none = fib_rule_under_none::Nth::new(fib_rule_under_none::NthInputs { n: 0 });
    for n in [0u8, 1, 2, 3, 10, 20, 24] {
        under_none.set_n(n);
        assert_eq!(under_none.number(), fib_by_loop(n), "{n}");
    }
    for n in [0u8, 1, 2, 10, 50, 93, 94, 95, 200, 255, 7, 93] {
        named.set_n(n);
        under.set_n(n);
        assert_eq!(under.number(), named.number(), "{n}");
        assert_eq!(under.number(), fib_by_loop(n), "{n}");
    }
    // the evaluator, both ways, at keys known when compiling and given to a narrowed struct
    for n in [0u8, 1, 10, 30, 93, 94, 120] {
        for rule in [FIB_RULE, FIB_RULE_UNDER] {
            let src = format!("{rule}x: fib[{n}];\nnth: {{ n: UInt8, number: fib[n] }};\ny: (nth: {{ n: {n} }}).number;\n");
            let p = graph_compiler::Source::text(&src).evaluate().unwrap();
            assert_eq!(p.show("x").unwrap(), fib_by_loop(n).to_string(), "{n}");
            assert_eq!(p.show("y").unwrap(), fib_by_loop(n).to_string(), "{n}");
        }
    }
}

#[test]
fn a_rule_that_reads_its_own_members_agrees_with_the_evaluator() {
    let mut all = fib_rule_all::Nth::new(fib_rule_all::NthInputs { n: 0 });
    let mut none = fib_rule_none::Nth::new(fib_rule_none::NthInputs { n: 0 });
    for n in [0u8, 1, 2, 3, 10, 20, 24] {
        none.set_n(n);
        assert_eq!(none.number(), fib_by_loop(n), "{n}");
    }
    for n in [0u8, 1, 2, 10, 50, 93, 94, 95, 200, 255, 7, 93] {
        all.set_n(n);
        assert_eq!(all.number(), fib_by_loop(n), "{n}");
    }
    // the evaluator, at keys known when compiling and at a key given to a narrowed struct
    for n in [0u8, 1, 10, 30, 93, 94, 120] {
        let src = format!("{FIB_RULE}x: fib[{n}];\nnth: {{ n: UInt8, number: fib[n] }};\ny: (nth: {{ n: {n} }}).number;\n");
        let p = graph_compiler::Source::text(&src).evaluate().unwrap();
        assert_eq!(p.show("x").unwrap(), fib_by_loop(n).to_string(), "{n}");
        assert_eq!(p.show("y").unwrap(), fib_by_loop(n).to_string(), "{n}");
    }
}

// ---------------------------------------------------------------- an answer that needs itself

mod hops {
    graph::graph! {
        hops: { at: UInt8, value: UInt8: match at {
            0 => 0,
            a => match (hops: { at: a * 2 % 7 }).value + 1 {
                s: UInt8 => s,
                _        => 0,
            },
        } };
        hops.build.visible: true;
    }
}

mod hops_kept {
    graph::graph! {
        hops: { at: UInt8, value: UInt8: match at {
            0 => 0,
            a => match (hops: { at: a * 2 % 7 }).value + 1 {
                s: UInt8 => s,
                _        => 0,
            },
        } };
        hops.build.visible: true;
        hops.build.memoize: LRU: { capacity: 2 };
    }
}

/// The program `hops` is, for the evaluator.
const HOPS: &str = "hops: { at: UInt8, value: UInt8: match at { 0 => 0, a => match (hops: { at: a * 2 % 7 }).value + 1 { s: UInt8 => s, _ => 0 } } };\n";

#[test]
fn an_answer_that_needs_itself_has_none_in_rust_as_in_the_evaluator() {
    // (the answers as the program says them: 0 from 0, 1 from a multiple of 7, none else)
    let want = |at: u8| match at {
        0 => Some(0),
        a if a % 7 == 0 => Some(1),
        _ => None,
    };
    let (mut none, mut kept) = (hops::Hops::new(hops::HopsInputs { at: 0 }), hops_kept::Hops::new(hops_kept::HopsInputs { at: 0 }));
    for at in 0..=255u8 {
        none.set_at(at);
        kept.set_at(at);
        assert_eq!(none.value().ok(), want(at), "{at}");
        // (a table of two answers, which may forget a mark's answer but never a mark)
        assert_eq!(kept.value().ok(), want(at), "{at}");
    }
    // and the evaluator, on a few (one that goes round costs it its whole budget of steps:
    // it does not see the ask come back, TODO.md)
    for at in [0u8, 7, 1] {
        let src = format!("{HOPS}x: (hops: {{ at: {at} }}).value;\n");
        let shown = graph_compiler::Source::text(&src).evaluate().and_then(|p| p.show("x")).ok();
        assert_eq!(shown, want(at).map(|v| v.to_string()), "{at}");
    }
}

#[test]
fn left_alone_a_chain_keeps_nothing_and_more_keeps_a_table() {
    // `fib` asks twice: a table; `tri` asks once: none
    let code = expand(&format!("{FIB}fib.build.visible: true;\n"));
    assert!(code.contains("graph_std :: Lru"), "{code}");
    assert!(code.contains("65536"), "{code}");
    let tri = "tri: { n: UInt8, value: UInt16: match n { 0 => 0, m: > 0 => match m + (tri: { n: m - 1 }).value { s: UInt16 => s, _ => 0 } } };\ntri.build.visible: true;\n";
    let code = expand(tri);
    assert!(!code.contains("Lru") && !code.contains("HashMap") && !code.contains("TemplateMemo"), "{code}");
    // (each chain of asks ends: `fib`'s and `tri`'s `n` is less at every ask, so neither
    // marks the givens it works on)
    assert!(!code.contains("asking"), "{code}");
}

// ---------------------------------------------------------------- the keep policy, the mode, the switches

/// `postlude.kept`'s choices and warnings for `readers` (facts written as the generator gives
/// them), in the program `src`.
fn kept(src: &str, readers: &[&str]) -> (String, Vec<(String, Vec<String>)>) {
    let src = src.to_string();
    let given = format!("{{ readers: [{}] }}", readers.join(", "));
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let program = graph_syntax::book::parse_program_str(&src).unwrap();
            let p = graph_compiler::book::passes::Postlude::new(&program).expect("the postlude");
            let (v, ws) = p.ask("kept", &given).expect("its choices");
            (v.to_string(), ws.into_iter().map(|w| (w.code.to_string(), w.at)).collect())
        })
        .unwrap()
        .join()
        .unwrap()
}

/// A reader's facts, as the generator writes them.
fn reader(at: &str, reads: &str, facts: &[&str]) -> String {
    let b = |f: &str| facts.contains(&f);
    format!(
        "{{ at: [{at}], reads: {reads}, summed: {}, parity: {}, started: {}, row_flag: {}, derived: {} }}",
        b("summed"),
        b("parity"),
        b("started"),
        b("row_flag"),
        b("derived")
    )
}

fn readers() -> Vec<String> {
    vec![
        reader("\"panel\", \"level\"", "CountRead", &["summed"]),
        reader("\"row\", \"done\"", "CountRead", &["parity"]),
        reader("\"room\", \"busy\"", "CountRead", &["started"]),
        reader("\"row\", \"gone\"", "CountRead", &["started", "row_flag"]),
        reader("\"row\", \"deleted\"", "SearchRead", &["row_flag"]),
        reader("\"door\", \"rang\"", "SearchRead", &[]),
        reader("\"counter\", \"count\"", "CountRead", &[]),
        reader("\"log\", \"lines\"", "WindowRead: { newest: 100 }", &[]),
        reader("\"screen\", \"shown\"", "NewestRead", &["derived"]),
        reader("\"door\", \"state\"", "NewestRead", &[]),
        reader("\"log\", \"all\"", "WholeRead", &[]),
    ]
}

const TAKEN: &str = "[KeptSum, KeptParity, KeptFlag, KeptDropped, KeptDropped, KeptFlag, KeptCount, { count: 100 }, KeptNothing, KeptValue, KeptWhole]";
const AS_WRITTEN: &str = "[KeptCount, KeptCount, KeptCount, KeptCount, KeptFlag, KeptFlag, KeptCount, { count: 100 }, KeptValue, KeptValue, KeptWhole]";

#[test]
fn the_keep_policy_keeps_for_each_reader_only_what_can_still_matter() {
    let rs = readers();
    let rs: Vec<&str> = rs.iter().map(String::as_str).collect();
    let program = "a: 1;\n";
    let (choices, warnings) = kept(program, &rs);
    assert_eq!(choices, TAKEN);
    // a walk of the whole list keeps every member, and says so where it is read
    assert_eq!(warnings, vec![("W-KEEPS-ALL".to_string(), vec!["log".to_string(), "all".to_string()])]);
    // `Release` is what left alone takes
    assert_eq!(kept(&format!("{program}mode: Release;\n"), &rs).0, TAKEN);
}

#[test]
fn in_debug_or_switched_off_each_reader_keeps_what_it_reads_as_written() {
    let rs = readers();
    let rs: Vec<&str> = rs.iter().map(String::as_str).collect();
    assert_eq!(kept("a: 1;\nmode: Debug;\n", &rs).0, AS_WRITTEN);
    assert_eq!(kept("a: 1;\npasses: { kept: false };\n", &rs).0, AS_WRITTEN);
    // a pass the program switches on is on in `Debug` too
    assert_eq!(kept("a: 1;\nmode: Debug;\npasses: { kept: true };\n", &rs).0, TAKEN);
    // a program's own `mode` that is no `CompilerMode` is the program's, not the compiler's
    assert_eq!(kept("Mode: Heat | Cool;\nHeat: id;\nCool: id;\nmode: Mode;\n", &rs).0, TAKEN);
    // the warning is given whatever the mode: every member is still kept
    assert_eq!(kept("a: 1;\nmode: Debug;\n", &rs).1.len(), 1);
}

#[test]
fn a_program_may_give_the_parallel_pass_its_threshold_or_switch_it_off() {
    use graph_compiler::{Run, Running};
    let seq = Running { few: Run::Sequential, short: Run::Sequential, more: Run::Sequential, floats: Run::Sequential, at_least: 64 };
    assert_eq!(
        running(&format!("{SCORES}Scores.build.parallel: Parallel;\npasses: {{ parallel: {{ at_least: 10000 }} }};\n")),
        Running { more: Run::Parallel, floats: Run::Parallel, at_least: 10000, ..seq }
    );
    // off: nothing at once, whatever a struct says (a target with no threads)
    assert_eq!(running(&format!("{SCORES}Scores.build.parallel: Parallel;\npasses: {{ parallel: false }};\n")), seq);
    // `Debug` changes nothing a struct says itself
    assert_eq!(
        running(&format!("{SCORES}Scores.build.parallel: Parallel;\nmode: Debug;\n")),
        Running { more: Run::Parallel, floats: Run::Parallel, ..seq }
    );
}

#[test]
fn a_passes_name_that_is_no_pass_does_not_build() {
    let src = format!("{SCORES}passes: {{ keep: false }};\n");
    let e = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let e = graph_compiler::Source::text(&src).lower().err().expect("it does not build");
            (e.code, e.message.clone(), e.line())
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(e.0, "E-SETTING", "{e:?}");
    assert!(e.1.contains("`passes.keep`"), "{}", e.1);
    assert_eq!(e.2, 3, "at the name: {e:?}");
}

// ---------------------------------------------------------------- the inlining pass: every step named in `Debug`

const STEPS: &str = "Steps: { n: Int32, m: Int32, xs: [Int32; _], total: (n * 2) + m, tripled: [x * 3 + n for x in xs], big: (n * 3) > m };\nSteps.build.visible: true;\n";

#[test]
fn in_debug_every_step_is_named() {
    let release = expand(STEPS);
    let debug = expand(&format!("{STEPS}mode: Debug;\n"));
    let off = expand(&format!("{STEPS}passes: {{ inlining: false }};\n"));
    // (the same Rust, but for the numbers in the steps' names, which count the program's terms)
    let unnumbered = |code: &str| {
        let mut out = String::new();
        let mut cs = code.chars().peekable();
        while let Some(c) = cs.next() {
            out.push(c);
            if c == 's' && cs.peek().is_some_and(char::is_ascii_digit) {
                while cs.peek().is_some_and(char::is_ascii_digit) {
                    cs.next();
                }
            }
        }
        out
    };
    assert_eq!(unnumbered(&debug), unnumbered(&off));
    // `n * 2` a step of its own, which `total` reads
    assert!(debug.contains("fn total (& self) -> i64 { self . s"), "{debug}");
    assert_ne!(release, debug, "{release}");
    // more steps of their own: a getter for `n * 2`, read by `total`
    assert!(debug.matches("fn ").count() > release.matches("fn ").count(), "{release}\n----\n{debug}");
}

mod steps_release {
    graph::graph! {
        Steps: { n: Int32, m: Int32, xs: [Int32; _], total: (n * 2) + m, tripled: [x * 3 + n for x in xs], big: (n * 3) > m };
        Steps.build.visible: true;
    }
}

mod steps_debug {
    graph::graph! {
        Steps: { n: Int32, m: Int32, xs: [Int32; _], total: (n * 2) + m, tripled: [x * 3 + n for x in xs], big: (n * 3) > m };
        Steps.build.visible: true;
        mode: Debug;
    }
}

#[test]
fn the_debug_and_release_builds_agree_with_the_evaluator() {
    let cases: [(i32, i32, Vec<i32>); 4] = [(1, 2, vec![1, 2, 3]), (7, 30, vec![4]), (-3, -1, vec![5, -5]), (100, 0, vec![-1, 1, 9])];
    for (n, m, xs) in cases {
        let a = steps_release::Steps::new(steps_release::StepsInputs { n, m, xs: xs.clone().into() });
        let b = steps_debug::Steps::new(steps_debug::StepsInputs { n, m, xs: xs.clone().into() });
        assert_eq!((a.total(), a.big(), a.tripled().as_slice()), (b.total(), b.big(), b.tripled().as_slice()), "{n} {m} {xs:?}");
        let given: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
        let src = format!("{STEPS}given: (Steps: {{ n: {n}, m: {m}, xs: [{}] }});\ny: [given.total, given.big, given.tripled];\n", given.join(", "));
        let shown = graph_compiler::Source::text(&src).evaluate().unwrap().show("y").unwrap();
        let tripled: Vec<String> = b.tripled().as_slice().iter().map(|t| t.to_string()).collect();
        assert_eq!(shown, format!("[{}, {}, [{}]]", b.total(), b.big(), tripled.join(", ")), "{n} {m} {xs:?}");
    }
}

// ---------------------------------------------------------------- folds: a recurrence in a loop (DESIGN_OPTIMIZER §7)

/// `fib` and a recurrence of window 3 with a step of its own, as rules read at a key from Rust
/// (`targets/rule_folds.rs`).
const FOLDS: &str = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 } };\n\
steps[n: Nat]: UInt64: match n { 0 => 1, 1 => 1, 2 => 2, _ => match 2 * steps[n - 1] + steps[n - 3] { s: UInt64 => s, _ => 0 } };\n";

mod folded {
    graph::graph! {
        fib[n: Nat]: UInt64: match n {
            0 => 0,
            1 => 1,
            _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
        };
        steps[n: Nat]: UInt64: match n {
            0 => 1,
            1 => 1,
            2 => 2,
            _ => match 2 * steps[n - 1] + steps[n - 3] { s: UInt64 => s, _ => 0 },
        };
        nth: { n: UInt16, number: fib[n], stepped: steps[n] };
        nth.build.visible: true;
    }
}

mod folded_kept {
    graph::graph! {
        fib[n: Nat]: UInt64: match n {
            0 => 0,
            1 => 1,
            _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
        };
        steps[n: Nat]: UInt64: match n {
            0 => 1,
            1 => 1,
            2 => 2,
            _ => match 2 * steps[n - 1] + steps[n - 3] { s: UInt64 => s, _ => 0 },
        };
        fib.build.memoize: Memoized;
        steps.build.memoize: LRU: { capacity: 64 };
        nth: { n: UInt16, number: fib[n], stepped: steps[n] };
        nth.build.visible: true;
    }
}

mod folded_off {
    graph::graph! {
        fib[n: Nat]: UInt64: match n {
            0 => 0,
            1 => 1,
            _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
        };
        steps[n: Nat]: UInt64: match n {
            0 => 1,
            1 => 1,
            2 => 2,
            _ => match 2 * steps[n - 1] + steps[n - 3] { s: UInt64 => s, _ => 0 },
        };
        nth: { n: UInt16, number: fib[n], stepped: steps[n] };
        nth.build.visible: true;
        passes: { folds: false };
    }
}

/// `fib` and `steps` as the program says them, every member to `u16::MAX`: past `u64` a sum
/// is 0, and later sums add that 0.
fn folds_by_table() -> (Vec<u64>, Vec<u64>) {
    let (mut f, mut s) = (vec![0u64, 1], vec![1u64, 1, 2]);
    for k in 2..=u16::MAX as usize {
        f.push(f[k - 1].checked_add(f[k - 2]).unwrap_or(0));
    }
    for k in 3..=u16::MAX as usize {
        s.push(2u64.checked_mul(s[k - 1]).and_then(|d| d.checked_add(s[k - 3])).unwrap_or(0));
    }
    (f, s)
}

#[test]
fn left_alone_a_recurrence_is_a_loop_over_its_window() {
    let code = expand(&format!("{FOLDS}nth: {{ n: UInt16, number: fib[n], stepped: steps[n] }};\nnth.build.visible: true;\n"));
    // no table, no recursion: a loop from the least key up, the window in locals
    assert!(code.contains("fn fib (at : u16) -> u64"), "{code}");
    assert!(code.contains("for n in 0 ..= at"), "{code}");
    assert!(code.contains("(back1 , back2) = (v , back1)"), "{code}");
    assert!(code.contains("(back1 , back2 , back3) = (v , back1 , back2)"), "{code}");
    assert!(!code.contains("HashMap") && !code.contains("Lru") && !code.contains("RefCell"), "{code}");
    // switched off, or in `Debug`, the `fn` recurses with the table `answers` chooses
    for off in ["passes: { folds: false };\n", "mode: Debug;\n"] {
        let code = expand(&format!("{FOLDS}nth: {{ n: UInt16, number: fib[n] }};\nnth.build.visible: true;\n{off}"));
        assert!(code.contains("graph_std :: Lru") && !code.contains("back1"), "{off}: {code}");
    }
    // a program that says how the answers are kept is made as it says
    let code = expand(&format!("{FOLDS}fib.build.memoize: Memoized;\nnth: {{ n: UInt16, number: fib[n] }};\nnth.build.visible: true;\n"));
    assert!(code.contains("HashMap") && !code.contains("back1"), "{code}");
}

#[test]
fn a_recurrence_in_a_loop_agrees_with_its_table_and_the_evaluator() {
    let (fibs, steps) = folds_by_table();
    let mut folded = folded::Nth::new(folded::NthInputs { n: 0 });
    let mut kept = folded_kept::Nth::new(folded_kept::NthInputs { n: 0 });
    let mut off = folded_off::Nth::new(folded_off::NthInputs { n: 0 });
    // (the loop to the last key a `u16` holds; the `fn`s that recurse to where a test
    // thread's stack still holds them)
    for n in [0u16, 1, 2, 3, 4, 10, 50, 93, 94, 95, 96, 200, 1000, 65535, 7, 93] {
        folded.set_n(n);
        assert_eq!(folded.number(), fibs[n as usize], "{n}");
        assert_eq!(folded.stepped(), steps[n as usize], "{n}");
        if n <= 1000 {
            kept.set_n(n);
            off.set_n(n);
            assert_eq!(kept.to_outputs(), folded.to_outputs().into_kept(), "{n}");
            assert_eq!(off.number(), fibs[n as usize], "{n}");
            assert_eq!(off.stepped(), steps[n as usize], "{n}");
        }
    }
    // the evaluator, at keys known when compiling and at a key given to a narrowed struct
    for n in [0u16, 1, 2, 3, 10, 93, 94, 95, 1000, 20000] {
        let src = format!("{FOLDS}x: fib[{n}];\nz: steps[{n}];\nnth: {{ n: UInt16, number: fib[n], stepped: steps[n] }};\ny: (nth: {{ n: {n} }}).stepped;\n");
        let p = graph_compiler::Source::text(&src).evaluate().unwrap();
        assert_eq!(p.show("x").unwrap(), fibs[n as usize].to_string(), "{n}");
        assert_eq!(p.show("z").unwrap(), steps[n as usize].to_string(), "{n}");
        assert_eq!(p.show("y").unwrap(), steps[n as usize].to_string(), "{n}");
    }
}

impl folded::NthOutputs {
    /// The same outputs, as the build that keeps a table writes them.
    fn into_kept(self) -> folded_kept::NthOutputs {
        folded_kept::NthOutputs { number: self.number, stepped: self.stepped }
    }
}

/// `postlude.<part>`'s choice for the facts `given`, in the program `src`.
fn pass_choice(src: &str, part: &'static str, given: &str) -> String {
    let (src, given) = (src.to_string(), given.to_string());
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let program = graph_syntax::book::parse_program_str(&src).unwrap();
            let p = graph_compiler::book::passes::Postlude::new(&program).expect("the postlude");
            p.ask(part, &given).expect("its choice").0.to_string()
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn the_folds_pass_finds_the_window_from_how_a_rule_reads_itself() {
    let folds = |build: &str, back: &str, other: bool, from: &str| {
        pass_choice("a: 1;\n", "folds", &format!("{{ build: {build}, reads: {{ back: {back}, other: {other}, from: {from} }} }}"))
    };
    assert_eq!(folds("{}", "[1, 2]", false, "0"), "{ from: 0, window: 2 }");
    assert_eq!(folds("{}", "[1, 3]", false, "0"), "{ from: 0, window: 3 }");
    assert_eq!(folds("{}", "[2]", false, "5"), "{ from: 5, window: 2 }");
    // a read another way (`fib[n / 2]`), keys with no least or with gaps, or a setting said:
    // not a fold
    assert_eq!(folds("{}", "[1, 2]", true, "0"), "None");
    assert_eq!(folds("{}", "[1, 2]", false, "None"), "None");
    assert_eq!(folds("{}", "[]", false, "0"), "None");
    for said in ["Memoized", "Recomputed", "LRU: { capacity: 8 }"] {
        assert_eq!(folds(&format!("{{ memoize: {said} }}"), "[1, 2]", false, "0"), "None", "{said}");
    }
    // the generator's choice: the fold when the members are kept by value and the pass is
    // on; else `answers`' choice
    let members = |src: &str, by_value: bool| {
        pass_choice(src, "members", &format!("{{ build: {{}}, calls: 2, reads: {{ back: [1, 2], other: false, from: 0 }}, by_value: {by_value} }}"))
    };
    assert_eq!(members("a: 1;\n", true), "{ from: 0, window: 2 }");
    assert_eq!(members("a: 1;\n", false), "{ capacity: 65536 }");
    assert_eq!(members("a: 1;\nmode: Debug;\n", true), "{ capacity: 65536 }");
    assert_eq!(members("a: 1;\npasses: { folds: false };\n", true), "{ capacity: 65536 }");
    assert_eq!(members("a: 1;\nmode: Debug;\npasses: { folds: true };\n", true), "{ from: 0, window: 2 }");
}

// ---------------------------------------------------------------- folds over lists (OPEN_QUESTIONS 144)

#[path = "../../../graph-codegen/tests/targets/rule_list_window.rs"]
mod list_window_target;

/// A rule over lists that reads its own members at `rest` and at `xs[2..]`, two keys back
/// (`targets/rule_list_window.rs`).
mod list_window {
    graph::graph! { include "tests/programs/rule_list_window.graph"; }
}

#[test]
fn a_fold_over_lists_with_a_window_of_two_agrees_with_its_target_and_the_evaluator() {
    use list_window_target as target;
    assert_eq!(target::PROGRAM, include_str!("../programs/rule_list_window.graph"));
    let lists: Vec<Vec<f64>> = vec![vec![], vec![3.0], vec![3.0, 4.0], vec![30.0, 30.0, -1.5, 0.25], (0..3000).map(|k| f64::from(k % 11) - 4.5).collect()];
    for xs in lists {
        let g = list_window::Summary::new(list_window::SummaryInputs { xs: xs.clone().into() });
        let t = target::Summary::new(target::SummaryInputs { xs: xs.clone().into() });
        assert_eq!(g.out().to_bits(), t.out().to_bits(), "{xs:?}");
        let shown: Vec<String> = xs.iter().map(|x| format!("{x:?}f64")).collect();
        let src = format!("{}given: [{}];\ny: filtered[given];\n", target::PROGRAM, shown.join(", "));
        let evaluated = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}")).show("y").unwrap();
        let n: f64 = evaluated.trim_end_matches("f64").parse().unwrap_or_else(|_| panic!("{evaluated}"));
        assert_eq!(n.to_bits(), g.out().to_bits(), "{xs:?}: {evaluated}");
    }
    // the tails of the key are never made, and nothing is kept but the two members
    let code: String = expand(target::PROGRAM).chars().filter(|c| !c.is_whitespace()).collect();
    assert!(code.contains("let(mutback1,mutback2)") && !code.contains("to_vec") && !code.contains("HashMap"), "{code}");
}

#[path = "../../../graph-codegen/tests/targets/rule_list_struct.rs"]
mod list_struct_target;

/// A rule over lists whose members are structs (`Trend`), reading its member at `rest` as its
/// field `before` (`targets/rule_list_struct.rs`).
mod list_struct {
    graph::graph! { include "tests/programs/rule_list_struct.graph"; }
}

#[test]
fn a_fold_over_lists_of_structs_agrees_with_its_target_and_the_evaluator() {
    use list_struct_target as target;
    assert_eq!(target::PROGRAM, include_str!("../programs/rule_list_struct.graph"));
    let lists: Vec<Vec<f64>> = vec![vec![], vec![3.0], vec![3.0, 4.0], vec![30.0, 30.0, -1.5, 0.25], (0..20_000).map(|k| f64::from(k % 13) - 6.5).collect()];
    for xs in lists {
        let mut g = list_struct::Summary::new(list_struct::SummaryInputs { xs: vec![1.0].into() });
        let _ = g.rate();
        // (the member kept is forgotten when the list changes)
        g.set_xs(xs.clone());
        let t = target::Summary::new(target::SummaryInputs { xs: xs.clone().into() });
        assert_eq!((g.smooth().to_bits(), g.rate().to_bits()), (t.smooth().to_bits(), t.rate().to_bits()), "{xs:?}");
        let shown: Vec<String> = xs.iter().map(|x| format!("{x:?}f64")).collect();
        let src = format!("{}given: [{}];\ny: [trend[given].smooth, trend[given].rate];\n", target::PROGRAM, shown.join(", "));
        let evaluated = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}")).show("y").unwrap();
        let numbers: Vec<u64> = evaluated
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|n| n.trim_end_matches("f64").parse::<f64>().unwrap_or_else(|_| panic!("{evaluated}")).to_bits())
            .collect();
        assert_eq!(numbers, vec![g.smooth().to_bits(), g.rate().to_bits()], "{xs:?}: {evaluated}");
    }
}
