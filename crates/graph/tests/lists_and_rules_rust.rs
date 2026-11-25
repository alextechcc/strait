//! Lists and rules as Rust runs them: lists that arrive from Rust put together and taken apart
//! as the State chapter writes them (`[..xs, new]`, `[.._, last]`), parts of a list with no
//! end (`squares[..k]`, `squares[k]`), and a rule over names that arrive (a `HashMap`).

use graph_std::VecList;

mod appended {
    graph::graph! {
        app: { xs: [Int32; _], new: Int32, all: [0, ..xs, new], n: all.len };
        export app;
    }
}

#[test]
fn members_added_at_the_end_of_a_list_from_rust() {
    use appended::*;
    let mut g = App::new(AppInputs { xs: VecList::from_vec(vec![4, 5]), new: 9 });
    let s = g.settle();
    assert_eq!(s.all().as_slice(), &[0, 4, 5, 9]);
    assert_eq!(s.n(), 4);
    g.set_xs(VecList::from_vec(vec![]));
    assert_eq!(g.settle().all().as_slice(), &[0, 9]);
}

mod last {
    graph::graph! {
        last: { xs: [Int32; _], out: match xs { [] => 0, [.._, l] => l + 1 } };
        export last;
    }
}

#[test]
fn the_last_member_of_a_list_from_rust() {
    use last::*;
    let mut g = Last::new(LastInputs { xs: VecList::from_vec(vec![]) });
    assert_eq!(g.settle().out(), 0);
    g.set_xs(VecList::from_vec(vec![3, 8]));
    assert_eq!(g.settle().out(), 9);
}

mod endless {
    graph::graph! {
        squares: [n * n for n in 0..];
        first5: squares[..5];
        export first5;
        pick: { k: Int32: >= 0: < 1000, one: squares[k], some: squares[..k], total: squares[..k].sum };
        export pick;
    }
}

#[test]
fn parts_of_a_list_with_no_end() {
    use endless::*;
    // worked out when compiling: a constant
    assert_eq!(first5, [0, 1, 4, 9, 16]);
    // a position and a length that arrive: worked out from the description, as the
    // compiler would
    for k in [0, 1, 7, 30] {
        let mut g = Pick::new(PickInputs { k: K::new(k).unwrap() });
        let s = g.settle();
        assert_eq!(i64::from(s.one()), i64::from(k) * i64::from(k));
        let want: Vec<i32> = (0..k).map(|n| n * n).collect();
        assert_eq!(s.some().as_slice(), want.as_slice());
        assert_eq!(s.total() as i64, want.iter().map(|x| i64::from(*x)).sum::<i64>());
    }
}

mod rules {
    graph::graph! {
        Prices: { k: Int32 for k in Str };
        inv: { prices: Prices, at: Str, found: match (get: { from: prices, at }).value { Missing => -1, v => v } };
        export inv;
        Deep: { k: (Int: > 5) | Deep for k in Str };
        bigger: Deep: { a: 6, b: 7 };
        export bigger;
    }
}

#[test]
fn a_rule_over_names_that_arrive_is_a_hashmap() {
    use rules::*;
    let mut prices = graph_runtime::Map::new();
    prices = prices.insert("pear".to_string(), 3);
    let mut g = Inv::new(InvInputs { prices, at: "pear".into() });
    assert_eq!(g.settle().found(), 3);
    g.set_at("kiwi");
    assert_eq!(g.settle().found(), -1);
}

#[test]
fn a_rule_over_names_known_when_compiling_costs_nothing() {
    use rules::*;
    // checked by the compiler; Rust sees the fields
    assert_eq!(bigger.a, 6);
    assert_eq!(bigger.b, 7);
}
