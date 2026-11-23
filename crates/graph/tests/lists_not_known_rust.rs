//! Lists that arrive from Rust, put together and taken apart as the State chapter writes them:
//! `[..xs, new]` and `match xs { [] => …, [.._, last] => … }`, run from Rust.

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
