//! Ranges through `graph!` (book section 4, "Ranges"): `a..=b`, and the set of a range,
//! `in a..=b`, as an input's set (tested at the door against its two ends), as an arm of a
//! `match`, and asked with `is` of a value that arrives while the program runs.

mod slot {
    graph::graph! {
        slot: { day: in 1..=31, twice: day * 2, late: day is in 21..=31 };
        export slot;
    }
}

#[test]
fn an_input_in_a_range_is_tested_against_its_two_ends() {
    let mut g = slot::Slot::new(slot::SlotInputs { day: 31 }).expect("31 is a day");
    let s = g.settle();
    assert_eq!(s.twice(), 62);
    assert!(s.late());
    assert!(slot::Slot::new(slot::SlotInputs { day: 1 }).is_ok());
    assert!(slot::Slot::new(slot::SlotInputs { day: 0 }).is_err());
    assert!(slot::Slot::new(slot::SlotInputs { day: 32 }).is_err());
    // a setter that would leave the range is refused and keeps the old value
    assert!(g.set_day(40).is_err());
    assert!(g.set_day(5).is_ok());
    let s = g.settle();
    assert_eq!(s.twice(), 10);
    assert!(!s.late());
}

mod grade {
    graph::graph! {
        grade: { score: in 0..=100, pass: match score {
            in 50..=100 => true,
            in 0..50    => false,
        } };
        export grade;
    }
}

#[test]
fn arms_that_are_ranges() {
    let pass = |score| {
        grade::Grade::new(grade::GradeInputs { score })
            .expect("a score")
            .settle()
            .pass()
    };
    assert!(pass(50));
    assert!(pass(100));
    assert!(!pass(49));
    assert!(!pass(0));
    assert!(grade::Grade::new(grade::GradeInputs { score: 101 }).is_err());
}

mod within {
    graph::graph! {
        within: { n: UInt8, i: Int32, ok: i is in 0..n, total: [k for k in 0..=n].sum };
        export within;
    }
}

#[test]
fn a_range_whose_end_arrives_while_the_program_runs() {
    let run = |n, i| {
        let mut g = within::Within::new(within::WithinInputs { n, i });
        let s = g.settle();
        (s.ok(), s.total())
    };
    assert_eq!(run(4, 0), (true, 10));
    assert_eq!(run(4, 3), (true, 10));
    assert_eq!(run(4, 4), (false, 10));
    assert_eq!(run(4, -1), (false, 10));
    assert_eq!(run(0, 0), (false, 0));
}

#[test]
fn an_input_in_a_range_whose_end_arrives_is_refused_not_let_through() {
    // given by Rust, `i` would have to be tested against `n` at the door. That is not built,
    // and it is said so: it used to be tested against the largest `n` could be, which let
    // 200 in under an `n` of 4
    let src = "w: { n: UInt8, i: in 0..n, twice: i * 2 }; export w;";
    let code = graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().unwrap()).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string();
    assert!(code.contains("E-UNSUPPORTED"), "{code}");
}

mod byte {
    graph::graph! {
        byte: { v: in 0..=255, high: v >= 128 };
        export byte;
    }
}

#[test]
fn a_range_a_rust_integer_holds_exactly_needs_no_test() {
    // `in 0..=255` is a `u8`: the type says the range, so `new` cannot fail
    let v: u8 = 200;
    let mut g = byte::Byte::new(byte::ByteInputs { v });
    assert!(g.settle().high());
}
