//! Section 12, "Files and Rust items": a program's `extern` items are its own.

use graph_compiler::Source;

// Two programs kept on one thread (a notebook, the REPL tests) each read their own `extern`
// lines, whatever else was compiled on the thread in between.
#[test]
fn two_programs_on_one_thread_keep_their_own_extern_items() {
    let src_a =
        "extern f: fn (Int32) => Int32 = crate::f;\ns: { n: Int32, out: (f: { inputs: [n] }).value };";
    let src_b = "extern f: fn (Str, Str) => Str = crate::g;\nt: { a: Str, out: (f: { inputs: [a, a] }).value };";
    let a = Source::text(src_a)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    let b = Source::text(src_b)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    let c = Source::text("z: 1;")
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(c.show("z").unwrap(), "1");
    let left = |p: &graph_compiler::book::BookProgram, name: &str| {
        p.what_is_left(name)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    assert!(
        left(&a, "s").contains("(f: { inputs: [n] }).value"),
        "{}",
        left(&a, "s")
    );
    assert!(
        left(&b, "t").contains("(f: { inputs: [a, a] }).value"),
        "{}",
        left(&b, "t")
    );
    assert_eq!(a.type_of("s.out").unwrap(), "Int32");
    assert_eq!(b.type_of("t.out").unwrap(), "Str");
}
