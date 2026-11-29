//! Ranges through `graph!` (book section 4, "Ranges"): `a..=b`, and the set of a range,
//! `in a..=b`, as an input's set (tested at the door against its two ends), as an arm of a
//! `match`, and asked with `is` of a value that arrives while the program runs.

mod slot {
    graph::graph! {
        slot: { day: in 1..=31, twice: day * 2, late: day is in 21..=31 };
        slot.build.visible: true;
    }
}

#[test]
fn an_input_in_a_range_is_tested_against_its_two_ends() {
    let day = |v| slot::Day::new(v);
    let mut g = slot::Slot::new(slot::SlotInputs { day: day(31).expect("31 is a day") });
    assert_eq!(g.twice(), 62);
    assert!(g.late());
    assert!(day(1).is_ok());
    assert!(day(0).is_err());
    assert!(day(32).is_err());
    // a value that would leave the range is refused by `Day`'s `new`, so no setter sees it
    assert!(day(40).is_err());
    g.set_day(day(5).unwrap());
    assert_eq!(g.twice(), 10);
    assert!(!g.late());
}

mod grade {
    graph::graph! {
        grade: { score: in 0..=100, pass: match score {
            in 50..=100 => true,
            in 0..50    => false,
        } };
        grade.build.visible: true;
    }
}

#[test]
fn arms_that_are_ranges() {
    let pass = |score| {
        grade::Grade::new(grade::GradeInputs { score: grade::Score::new(score).expect("a score") })
            .pass()
    };
    assert!(pass(50));
    assert!(pass(100));
    assert!(!pass(49));
    assert!(!pass(0));
    assert!(grade::Score::new(101).is_err());
}

mod within {
    graph::graph! {
        within: { n: UInt8, i: Int32, ok: i is in 0..n, total: [k for k in 0..=n].sum };
        within.build.visible: true;
    }
}

#[test]
fn a_range_whose_end_arrives_while_the_program_runs() {
    let run = |n, i| {
        let g = within::Within::new(within::WithinInputs { n, i });
        (g.ok(), g.total())
    };
    assert_eq!(run(4, 0), (true, 10));
    assert_eq!(run(4, 3), (true, 10));
    assert_eq!(run(4, 4), (false, 10));
    assert_eq!(run(4, -1), (false, 10));
    assert_eq!(run(0, 0), (false, 0));
}

mod window {
    graph::graph! {
        w: { n: UInt8, i: in 0..n, twice: i * 2 };
        w.build.visible: true;
    }
}

#[test]
fn an_input_in_a_range_whose_end_arrives_is_a_condition_not_let_through() {
    // given by Rust, `i` is tested against `n` as a condition of the struct (`0 <= i < n`,
    // OPEN_QUESTIONS 89): it once was tested against the largest `n` could be, which let 200
    // in under an `n` of 4
    use window::*;
    let i = |v| I::new(v).unwrap();
    assert!(W::new(WInputs { n: 4, i: i(3) }).is_ok());
    let refused = W::new(WInputs { n: 4, i: i(4) }).err().expect("4 is not below 4");
    assert_eq!((refused.inputs, refused.reason), ("i, n", "`i >= 0 && i < n: true` does not hold"));
    assert!(W::new(WInputs { n: 4, i: i(200) }).is_err());
    assert!(W::new(WInputs { n: 0, i: i(0) }).is_err());
    let mut g = W::new(WInputs { n: 4, i: i(2) }).unwrap();
    assert!(g.set_n(2).is_err());
    g.update(|x| { x.n = 9; x.i = i(8); }).unwrap();
    assert_eq!(g.twice(), 16);
}

mod byte {
    graph::graph! {
        byte: { v: in 0..=255, high: v >= 128 };
        byte.build.visible: true;
    }
}

#[test]
fn a_range_a_rust_integer_holds_exactly_needs_no_test() {
    // `in 0..=255` is a `u8`: the type says the range, so `new` cannot fail
    let v: u8 = 200;
    let g = byte::Byte::new(byte::ByteInputs { v });
    assert!(g.high());
}
