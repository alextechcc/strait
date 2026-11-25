//! Exact numbers that are not whole, in Rust (book: "What the compiler makes"): a known one
//! is a `const` `Ratio`, one worked out as the program runs is the narrowest `Ratio` whose
//! integers hold every step of the work, or a `BigRational` when nothing bounds it. Each
//! answer Rust gives is the evaluator's.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod support;

use graph_std::{BigInt, BigRational, Ratio};

/// The value the evaluator gives at `path` of `src`, as `Ratio`'s `Display` writes it
/// (`7/3`, `-2`). The evaluator writes a number with a decimal expansion that ends as
/// decimals (`0.75`), others as a fraction (`1 / 3`).
fn evaluated(src: &str, path: &str) -> String {
    let shown = support::value(src, path).replace(' ', "");
    if shown == "true" || shown == "false" {
        return shown;
    }
    let r: BigRational = match shown.split_once('/') {
        Some((n, d)) => BigRational::new(n.parse().unwrap(), d.parse().unwrap()),
        None => match shown.split_once('.') {
            Some((w, f)) => {
                let scale = BigInt::from(10).pow(f.len() as u32);
                let digits: BigInt = format!("{w}{f}").parse().unwrap();
                BigRational::new(digits, scale)
            }
            None => BigRational::from_integer(shown.parse().unwrap()),
        },
    };
    r.to_string()
}

// ---------------------------------------------------------------- known numbers

mod known {
    graph::graph! {
        third: 1 / 3;
        tenth_of_big: 10_000_000_000 / 3;
        widest: 170141183460469231731687303715884105727 / 2;
        export third; export tenth_of_big; export widest;
    }
}

#[test]
fn a_known_number_is_a_const_ratio_of_the_narrowest_integers() {
    const THIRD: Ratio<i32> = known::third;
    const BIG: Ratio<i64> = known::tenth_of_big;
    const WIDEST: Ratio<i128> = known::widest;
    assert_eq!(THIRD, Ratio::new(1, 3));
    assert_eq!(BIG, Ratio::new(10_000_000_000, 3));
    assert_eq!(WIDEST, Ratio::new(i128::MAX, 2));
    let src = "third: 1 / 3;\ntenth_of_big: 10_000_000_000 / 3;";
    assert_eq!(THIRD.to_string(), evaluated(src, "third"));
    assert_eq!(BIG.to_string(), evaluated(src, "tenth_of_big"));
}

// ---------------------------------------------------------------- bounded, as the program runs

mod bounded {
    graph::graph! {
        recipe: { servings: Int32: >= 1: <= 100, flour: servings * 3 / 4, sugar: flour / 3,
                  big: flour > 10, both: flour + sugar, less: flour - 1 / 3, opposite: -flour };
        split:  { cents: Int32: >= 0, people: Int32: >= 1: <= 12, each: cents / people,
                  over: each > 100, whole: each * people == cents };
        wide:   { a: Int64, b: Int64: >= 1: <= 1000, q: a / b, r: q + 1 / 7 };
        export recipe; export split; export wide;
    }
}

const RECIPE: &str = "recipe: { servings: Int32: >= 1: <= 100, flour: servings * 3 / 4, sugar: flour / 3,
                  big: flour > 10, both: flour + sugar, less: flour - 1 / 3, opposite: -flour };";
const SPLIT: &str = "split:  { cents: Int32: >= 0, people: Int32: >= 1: <= 12, each: cents / people,
                  over: each > 100, whole: each * people == cents };";
const WIDE: &str = "wide: { a: Int64, b: Int64: >= 1: <= 1000, q: a / b, r: q + 1 / 7 };";

#[test]
fn a_bounded_number_is_a_ratio_and_agrees_with_the_evaluator() {
    use bounded::*;
    for servings in [1, 2, 3, 13, 14, 99, 100] {
        let mut g = Recipe::new(RecipeInputs { servings: Servings::new(servings).unwrap() });
        let s = g.settle();
        let flour: Ratio<i32> = s.flour();
        let src = format!("{RECIPE}\nr: recipe: {{ servings: {servings} }};");
        assert_eq!(flour.to_string(), evaluated(&src, "r.flour"), "{servings}");
        assert_eq!(s.sugar().to_string(), evaluated(&src, "r.sugar"));
        assert_eq!(s.both().to_string(), evaluated(&src, "r.both"));
        assert_eq!(s.less().to_string(), evaluated(&src, "r.less"));
        assert_eq!(s.opposite().to_string(), evaluated(&src, "r.opposite"));
        assert_eq!(s.big().to_string(), evaluated(&src, "r.big"));
    }
    assert!(Servings::new(0).is_err());
    for (cents, people) in [(0, 1), (100, 3), (1000, 7), (i32::MAX, 12), (i32::MAX, 1), (3600, 12)] {
        let mut g = Split::new(SplitInputs {
            cents: Cents::new(cents).unwrap(),
            people: People::new(people).unwrap(),
        });
        let s = g.settle();
        let src = format!("{SPLIT}\nr: split: {{ cents: {cents}, people: {people} }};");
        let each: Ratio<i32> = s.each();
        assert_eq!(each.to_string(), evaluated(&src, "r.each"), "{cents} {people}");
        assert_eq!(s.over().to_string(), evaluated(&src, "r.over"));
        assert!(s.whole());
    }
    for (a, b) in [(i64::MAX, 1000), (i64::MIN, 999), (-7, 3), (0, 5)] {
        let mut g = Wide::new(WideInputs { a, b: B::new(b).unwrap() });
        let s = g.settle();
        let src = format!("{WIDE}\nr: wide: {{ a: {a}, b: {b} }};");
        assert_eq!(s.q().to_string(), evaluated(&src, "r.q"), "{a} {b}");
        assert_eq!(s.r().to_string(), evaluated(&src, "r.r"), "{a} {b}");
    }
}

// ---------------------------------------------------------------- nothing bounds it

mod unbounded {
    graph::graph! {
        scaled: { amount: Rational: >= 0, by: Int32: >= 1: <= 8, out: amount * by / 3,
                  two: out == 2, more: out > amount };
        export scaled;
    }
}

const SCALED: &str = "scaled: { amount: Rational: >= 0, by: Int32: >= 1: <= 8, out: amount * by / 3,
                  two: out == 2, more: out > amount };";

#[test]
fn an_unbounded_number_is_a_big_rational_tested_at_the_door() {
    use unbounded::*;
    let big = |n: i64, d: i64| BigRational::new(BigInt::from(n), BigInt::from(d));
    for ((n, d), by) in [((3, 2), 4), ((1, 3), 1), ((0, 1), 8), ((i64::MAX, 7), 8)] {
        let mut g = Scaled::new(ScaledInputs {
            amount: Amount::new(big(n, d)).unwrap(),
            by: By::new(by).unwrap(),
        });
        let s = g.settle();
        let src = format!("{SCALED}\nr: scaled: {{ amount: {n} / {d}, by: {by} }};");
        assert_eq!(s.out().to_string(), evaluated(&src, "r.out"), "{n}/{d} {by}");
        assert_eq!(s.two().to_string(), evaluated(&src, "r.two"));
        assert_eq!(s.more().to_string(), evaluated(&src, "r.more"));
    }
    // the set's type tests the set: a number below 0 is refused before any struct sees it
    assert!(Amount::new(big(-1, 3)).is_err());
    assert!(Amount::new(big(-1, 2)).is_err());
    assert!(By::new(9).is_err());
    let mut g = Scaled::new(ScaledInputs {
        amount: Amount::new(big(3, 1)).unwrap(),
        by: By::new(2).unwrap(),
    });
    assert_eq!(g.settle().out(), &big(2, 1));
}

// ---------------------------------------------------------------- refused where it does not fit

mod refused {
    graph::graph! {
        half: { n: Int64, h: Int32: n / 2 };
        export half;
    }
}

#[test]
fn a_number_narrowed_to_a_whole_set_is_refused_when_it_is_not_in_it() {
    use refused::*;
    let mut g = Half::new(HalfInputs { n: 10 }).unwrap();
    assert_eq!(g.settle().h(), 5);
    // not whole, and too large for an `Int32`: refused, never cut or wrapped
    assert!(g.set_n(7).is_err());
    assert!(g.set_n(i64::from(i32::MAX) * 4).is_err());
    assert!(Half::new(HalfInputs { n: 3 }).is_err());
    assert_eq!(g.settle().h(), 5);
}
