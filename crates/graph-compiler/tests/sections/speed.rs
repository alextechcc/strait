//! Programs whose compile time once grew much faster than their size.

use std::time::{Duration, Instant};

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_long_sum_of_one_name() {
        let _alone = crate::support::alone();
        // `lin` of each prefix of `a + a + … + a` is worked out once (it was recomputed at every
        // level of every question asked: 7.8 s for 300 terms in a release build)
        let src = format!("s: {{ a: Int32, out: {} }};", vec!["a"; 300].join(" + "));
        let t = Instant::now();
        graph_compiler::Source::text(&src)
            .lower()
            .unwrap_or_else(|d| panic!("{}", d.message));
        assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn work_without_end_stops_with_e_too_big() {
        let _alone = crate::support::alone();
        // twice the work for each step down: the budget (`eval::Budget`) stops it, with an error
        // that says where, instead of running and growing until the machine has no memory left.
        // (Each step makes a list twice as long as the one before: a struct given the same
        // values is worked out once, `twins.rs`, but the list it makes is 2^60 long.)
        let src = "f: { n: Int32, value: match n { 0 => [1], \
               m: > 0 => [..(f: { n: m - 1 }).value, ..(f: { n: m - 1 }).value], _ => never } };\n\
               x: (f: { n: 60 }).value.len;\n"
            .to_string();
        let r = code_within(src, 300);
        assert!(r.starts_with("E-TOO-BIG: "), "{r}");
        assert!(r.contains("too big for the compiler"), "{r}");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn reading_every_member_of_a_long_list_by_position() {
        let _alone = crate::support::alone();
        // `xs[i]` and `xs[a..b]` of a list kept as members read it where it is (they walked
        // `rest` one step at a time, so reading every member was as many steps as the list is
        // long, squared)
        let items: Vec<String> = (0..3000).map(|i| i.to_string()).collect();
        let src = format!(
            "xs: [{}];\nys: [xs[2999 - i] for i in 0..3000];\nzs: [xs[i..i + 2] for i in 0..2999];\n\
         a: ys[0];\nb: zs[2998];\n",
            items.join(", ")
        );
        let t = Instant::now();
        let p = graph_compiler::Source::text(&src).evaluate().unwrap();
        assert_eq!(p.show("a").unwrap(), "2999");
        assert_eq!(p.show("b").unwrap(), "[2998, 2999]");
        assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
    }
}

/// Compiles `src` on a thread of its own, and gives its error code (`"ok"` when it builds), or
/// fails the test when it takes longer than `secs`.
fn code_within(src: String, secs: u64) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let r = graph_compiler::Source::text(&src).lower();
            let _ = tx.send(match r {
                Ok(_) => "ok".to_string(),
                Err(e) => format!("{}: {}", e.code, e.message),
            });
        })
        .unwrap();
    rx.recv_timeout(Duration::from_secs(secs))
        .unwrap_or_else(|_| panic!("still compiling after {secs} s"))
}

const UNITS: &str = include_str!("../../../graph/examples/units/units.graph");

#[test]
fn a_quantity_divided_by_another_is_checked_once() {
    // The operator fields of a quantity hold structs with open `left` and `right`; whether
    // each has a value is asked once per definition. Asked again for every quantity its arms
    // make (`a * n` inside `mul` makes one, whose `mul` makes another, …), this took more
    // than 20 GB before it was stopped.
    let src = format!(
        "{UNITS}\ntrip: Kilometres: {{ amount: 12.5 }};\ntime: Hours: {{ amount: 1 / 4 }};\n\
         sp: trip / time;\nr1: (sp + sp).amount;\n"
    );
    let t = Instant::now();
    assert_eq!(code_within(src, 120), "ok");
    assert!(t.elapsed() < Duration::from_secs(60), "{:?}", t.elapsed());
}

#[test]
fn a_struct_given_the_same_values_is_worked_out_once() {
    // the same definition given the same values is the same value (book section 1): each
    // `f: { n: k }` is worked out once, so this takes 60 steps, not 2^60 (it stopped with
    // E-TOO-BIG for `n: 30`)
    let src = "f: { n: Int32, value: Int64: match n { 0 => 1, 1 => 1, \
               m: > 1 => (f: { n: m - 1 }).value + (f: { n: m - 2 }).value, _ => never } };\n\
               x: (f: { n: 60 }).value;\n"
        .to_string();
    let t = Instant::now();
    assert_eq!(code_within(src.clone(), 120), "ok");
    assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
    let p = graph_compiler::Source::text(&src).evaluate().unwrap();
    assert_eq!(p.show("x").unwrap(), "2504730781961");
}
