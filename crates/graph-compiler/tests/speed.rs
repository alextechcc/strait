//! Programs whose compile time once grew much faster than their size.

use std::time::{Duration, Instant};

#[test]
fn a_long_sum_of_one_name() {
    // `lin` of each prefix of `a + a + … + a` is worked out once (it was recomputed at every
    // level of every question asked: 7.8 s for 300 terms in a release build)
    let src = format!("s: {{ a: Int32, out: {} }};", vec!["a"; 300].join(" + "));
    let t = Instant::now();
    graph_compiler::Source::text(&src)
        .lower()
        .unwrap_or_else(|d| panic!("{}", d.message));
    assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
}
