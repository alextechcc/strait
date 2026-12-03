//! The Rust forms of sets of lists (book section 12, OPEN_QUESTIONS 48): each shape as a Rust
//! programmer would write it, run from Rust, with the tests made where Rust gives a value.

use graph_std::VecList;

// ---------------------------------------------------------------- a tuple, an array

mod tuple {
    graph::graph! {
        tagged: { p: [Str, Int32: > 0], label: p[0], after: p[1] + 1 };
        tagged.build.visible: true;
    }
}

#[test]
fn a_list_of_fixed_positions_is_a_tuple() {
    use tuple::*;
    let g = Tagged::new(TaggedInputs { p: P::new(("a".to_string(), 4)).unwrap() });
    assert_eq!(g.label(), "a");
    assert_eq!(g.after(), 5);
    // the member's set is tested where Rust gives it: by the type of `p`
    assert!(P::new(("b".to_string(), 0)).is_err());
    assert!(P::new(("a".to_string(), -1)).is_err());
}

mod array {
    graph::graph! {
        corners: { xs: [Int32: >= 0; 3], first: xs[0], total: xs[0] + xs[1] + xs[2] };
        corners.build.visible: true;
    }
}

#[test]
fn a_counted_list_is_an_array() {
    use array::*;
    let xs: [i32; 3] = [1, 2, 3];
    let mut g = Corners::new(CornersInputs { xs: Xs::new(xs).unwrap() });
    assert_eq!(g.first(), 1);
    assert_eq!(g.total(), 6);
    assert!(Xs::new([1, -2, 3]).is_err());
    g.set_xs(Xs::new([0, 0, 7]).unwrap());
    assert_eq!(g.total(), 7);
}

// ---------------------------------------------------------------- a repeating group

mod groups {
    graph::graph! {
        pairs: { xs: [Int32: > 0, Str; <= 3], n: xs.len };
        pairs.build.visible: true;
    }
}

#[test]
fn a_repeating_group_is_a_vec_of_tuples() {
    use groups::*;
    let xs: VecList<(i32, String)> = VecList::from_vec(vec![(1, "a".into()), (2, "b".into())]);
    let g = Pairs::new(PairsInputs { xs: Xs::new(xs).unwrap() });
    // the language sees the flat list: two groups of two are four members
    assert_eq!(g.n(), 4);
    // a member outside its set, and more groups than the count allows, are refused
    assert!(Xs::new(VecList::from_vec(vec![(0, "a".into())])).is_err());
    let four = (1..=4).map(|i| (i, "x".to_string())).collect::<Vec<_>>();
    assert!(Xs::new(VecList::from_vec(four)).is_err());
}

// ---------------------------------------------------------------- members around a repeat

mod frame {
    graph::graph! {
        frame: {
            xs: [Str, ..[Int32, Str; _], Int32],
            [head, ..body, sum]: xs,
            len: xs.len,
            check: body.len + sum,
            name: head,
        };
        frame.build.visible: true;
    }
}

#[test]
fn members_around_a_repeat_are_a_tuple_of_the_parts() {
    use frame::*;
    let body: VecList<(i32, String)> = VecList::from_vec(vec![(7, "x".into())]);
    let g = Frame::new(FrameInputs { xs: ("h".to_string(), body, 40) });
    assert_eq!(g.len(), 4);
    assert_eq!(g.check(), 42);
    assert_eq!(g.name(), "h");
}

// ---------------------------------------------------------------- the automaton as it runs

mod shapes {
    graph::graph! {
        shapes: {
            xs: [Int32; _],
            alternating: xs is [Int32: > 0, Int32: < 0; _],
            has_zero: xs is [.._, 0, .._],
        };
        shapes.build.visible: true;
        threes: { ys: [Int32; _]: [_, _, _; _], n: ys.len };
        threes.build.visible: true;
    }
}

#[test]
fn a_list_from_rust_is_checked_against_a_set_made_of_parts() {
    use shapes::*;
    let mut g = Shapes::new(ShapesInputs { xs: VecList::from_vec(vec![1, -1, 2, -5]) });
    assert!(g.alternating());
    assert!(!g.has_zero());
    g.set_xs(VecList::from_vec(vec![1, -1, 0]));
    assert!(!g.alternating());
    assert!(g.has_zero());
    g.set_xs(VecList::from_vec(vec![]));
    assert!(g.alternating());
    // the length that is a multiple of 3, tested where Rust gives the list
    let ys = Ys::new(VecList::from_vec(vec![1, 2, 3])).unwrap();
    assert_eq!(Threes::new(ThreesInputs { ys }).n(), 3);
    assert!(Ys::new(VecList::from_vec(vec![1, 2])).is_err());
}

// ---------------------------------------------------------------- lists the program works out

mod worked {
    graph::graph! {
        triple: { k: Int32, same: [k; 3], mixed: [k, "x"] };
        triple.build.visible: true;
        primes: [2, 3, 5, 7];
        primes.build.visible: true;
    }
}

#[test]
fn a_list_of_known_length_worked_out_is_an_array_or_a_tuple() {
    use worked::*;
    let g = Triple::new(TripleInputs { k: 4 });
    let same: [i32; 3] = g.same();
    assert_eq!(same, [4, 4, 4]);
    assert_eq!(g.mixed(), &(4, "x".to_string()));
    const P: [i32; 4] = primes;
    assert_eq!(P[3], 7);
}

// ---------------------------------------------------------------- `..` before the end, in one Vec

mod ends {
    graph::graph! {
        ends: { xs: [Int32; _], both: match xs { [a, ..m, b] => a + b + m.len, _ => 0 } };
        ends.build.visible: true;
    }
}

#[test]
fn a_list_from_rust_is_taken_apart_from_both_ends() {
    use ends::*;
    let mut g = Ends::new(EndsInputs { xs: VecList::from_vec(vec![10, 1, 1, 20]) });
    assert_eq!(g.both(), 32);
    g.set_xs(VecList::from_vec(vec![5]));
    assert_eq!(g.both(), 0);
}

// ---------------------------------------------------------------- several parts of any length

mod two {
    graph::graph! {
        two: { xs: [..[Int32: > 0; _], Str, ..[Str, Bool; <= 2]], [..a, s, ..b]: xs,
               n: xs.len, name: s };
        two.build.visible: true;
    }
}

#[test]
fn several_parts_of_any_length_are_a_tuple_of_the_parts() {
    use two::*;
    let xs = (
        VecList::from_vec(vec![1, 2]),
        "mid".to_string(),
        VecList::from_vec(vec![("a".to_string(), true)]),
    );
    let g = Two::new(TwoInputs { xs: Xs::new(xs).unwrap() });
    assert_eq!(g.n(), 5);
    assert_eq!(g.name(), "mid");
    let bad = (VecList::from_vec(vec![0]), "m".to_string(), VecList::from_vec(vec![]));
    assert!(Xs::new(bad).is_err());
}

// ---------------------------------------------------------------- a choice of several values

mod one_of {
    graph::graph! {
        one: { x: Int32 | Str, n: match x { i: Int32 => i + 1, s: Str => s.len } };
        one.build.visible: true;
        maybe: { x: Int32 | Str | None, n: match x { i: Int32 => i, s: Str => s.len, None => -1 } };
        maybe.build.visible: true;
    }
}

mod says {
    graph::graph! {
        says: { n: Int32, out: match n { 0 => "zero", _ => n } };
        says.build.visible: true;
    }
}

#[test]
fn a_choice_of_several_values_is_an_enum_of_them() {
    use one_of::*;
    let mut g = One::new(OneInputs { x: OneX::Int32(4) });
    assert_eq!(g.n(), 5);
    g.set_x(OneX::Str("abc".into()));
    assert_eq!(g.n(), 3);
    let mut m = Maybe::new(MaybeInputs { x: MaybeX::None });
    assert_eq!(m.n(), -1);
    m.set_x(MaybeX::Str("ab".into()));
    assert_eq!(m.n(), 2);
    m.set_x(MaybeX::Int32(7));
    assert_eq!(m.n(), 7);
    // an output of such a set reaches Rust as the enum
    use says::*;
    let mut s = Says::new(SaysInputs { n: 0 });
    assert_eq!(s.out(), &SaysOut::Str("zero".into()));
    s.set_n(3);
    assert_eq!(s.out(), &SaysOut::Int32(3));
}

// ---------------------------------------------------------------- `[A | B; _]`: a Vec of an enum

mod mixed {
    graph::graph! {
        Cell: (Int32: > 0) | Str;
        mixed: { xs: [Cell; _], n: xs.len, first: match xs { [x, .._] => x, _ => "none" } };
        mixed.build.visible: true;
    }
}

#[test]
fn a_list_whose_members_vary_is_a_vec_of_an_enum() {
    use mixed::*;
    let xs = VecList::from_vec(vec![Cell::Int32(1), Cell::Str("a".into()), Cell::Int32(2)]);
    let mut g = Mixed::new(MixedInputs { xs: Xs::new(xs).unwrap() });
    assert_eq!(g.n(), 3);
    assert_eq!(g.first(), &Cell::Int32(1));
    g.set_xs(Xs::new(VecList::from_vec(vec![])).unwrap());
    assert_eq!(g.first(), &Cell::Str("none".into()));
    // each member is tested where Rust gives it
    assert!(Xs::new(VecList::from_vec(vec![Cell::Int32(0)])).is_err());
}

// ---------------------------------------------------------------- `[A; _] | [B; _]`: an enum of Vecs

mod one_kind {
    graph::graph! {
        one_kind: {
            xs: [Int32: > 0; <= 3] | [Str; _],
            n: xs.len,
            first: match xs { [x, .._] => x, _ => 0 },
            total: match xs { [a: Int32, b: Int32, c: Int32] => a + b + c, _ => 0 },
        };
        one_kind.build.visible: true;
    }
}

#[test]
fn one_kind_for_the_whole_list_is_an_enum_of_vecs() {
    use one_kind::*;
    let xs = OneKindXs::Int32(VecList::from_vec(vec![1, 2, 3]));
    let mut g = OneKind::new(OneKindInputs { xs: Xs::new(xs).unwrap() });
    assert_eq!(g.n(), 3);
    assert_eq!(g.first(), &OneKindFirst::Int32(1));
    assert_eq!(g.total(), 6);
    g.set_xs(Xs::new(OneKindXs::Str(VecList::from_vec(vec!["a".into(), "b".into()]))).unwrap());
    assert_eq!(g.n(), 2);
    assert_eq!(g.first(), &OneKindFirst::Str("a".into()));
    // the empty list is in both sets: either variant gives it
    g.set_xs(Xs::new(OneKindXs::Str(VecList::from_vec(vec![]))).unwrap());
    assert_eq!(g.n(), 0);
    g.set_xs(Xs::new(OneKindXs::Int32(VecList::from_vec(vec![]))).unwrap());
    assert_eq!(g.first(), &OneKindFirst::Int32(0));
    // each variant's list is tested against its own set where Rust gives it
    assert!(Xs::new(OneKindXs::Int32(VecList::from_vec(vec![1, 0]))).is_err());
    assert!(Xs::new(OneKindXs::Int32(VecList::from_vec(vec![1, 2, 3, 4]))).is_err());
}

mod flags {
    graph::graph! {
        Flag: Int32 | Bool;
        flags: {
            xs: [Flag; _],
            first: match xs { [x, .._] => x, _ => false },
            on: [match x { true => 1, i: Int32 => i, _ => 0 } for x in xs],
        };
        flags.build.visible: true;
    }
}

#[test]
fn a_member_that_is_a_number_or_a_bool_is_matched_by_variant() {
    use flags::*;
    let xs = VecList::from_vec(vec![Flag::Int32(5), Flag::Bool(true), Flag::Bool(false)]);
    let g = Flags::new(FlagsInputs { xs });
    // a `Copy` enum is read by value
    assert_eq!(g.first(), Flag::Int32(5));
    assert_eq!(g.on().as_slice(), &[5, 1, 0]);
}

// ---------------------------------------------------------------- a list chosen as it runs

mod chosen {
    graph::graph! {
        chosen: { n: Int32, x: Int32, y: Int32, on: Bool,
            // a list chosen by a `match` on a value that arrives, spread among other members
            spread: [..match n { 0 => [], _ => [x] }, y],
            // walked, and a later `in` part that walks one
            walked: [m * 2 for m in match on { true => [x], false => [x, y] }],
            later: [[a, b] for a in [1, 2] for b in match on { true => [], false => [a + x] }],
        };
        chosen.build.visible: true;
    }
}

#[test]
fn a_list_chosen_as_the_program_runs_is_a_list_that_arrives() {
    use chosen::*;
    let mut g = Chosen::new(ChosenInputs { n: 0, x: 5, y: 7, on: true });
    assert_eq!(g.spread().as_slice(), &[7]);
    assert_eq!(g.walked().as_slice(), &[10]);
    assert_eq!(g.later().len(), 0);
    g.set_n(3);
    g.set_on(false);
    assert_eq!(g.spread().as_slice(), &[5, 7]);
    assert_eq!(g.walked().as_slice(), &[10, 14]);
    assert_eq!(g.later().iter().cloned().collect::<Vec<_>>(), [(1, 6), (2, 7)]);
}

// ---------------------------------------------------------------- a bare `..`: any rest

mod bare_rest {
    graph::graph! {
        bare: {
            xs: [Int32; _],
            newest: match xs { [e, ..] => e, [] => 0 },
            step: match xs { [b, a, ..] => b - a, _ => 0 },
            has_zero: xs is [.., 0, ..],
            ends: match xs { [a, .., b] => a + b, _ => 0 },
        };
        bare.build.visible: true;
        written: {
            xs: [Int32; _],
            newest: match xs { [e, .._] => e, [] => 0 },
            step: match xs { [b, a, .._] => b - a, _ => 0 },
            has_zero: xs is [.._, 0, .._],
            ends: match xs { [a, .._, b] => a + b, _ => 0 },
        };
        written.build.visible: true;
    }
}

#[test]
fn a_bare_rest_is_any_rest_in_rust_too() {
    use bare_rest::*;
    for xs in [vec![], vec![4], vec![7, 3], vec![5, 0, 9, 2]] {
        let mut b = Bare::new(BareInputs { xs: VecList::from_vec(xs.clone()) });
        let mut w = Written::new(WrittenInputs { xs: VecList::from_vec(xs.clone()) });
        assert_eq!(b.newest(), w.newest(), "{xs:?}");
        assert_eq!(b.step(), w.step(), "{xs:?}");
        assert_eq!(b.has_zero(), w.has_zero(), "{xs:?}");
        assert_eq!(b.ends(), w.ends(), "{xs:?}");
    }
    let mut b = Bare::new(BareInputs { xs: VecList::from_vec(vec![7, 3, 0]) });
    assert_eq!((b.newest(), b.step(), b.has_zero(), b.ends()), (7, 4, true, 7));
}

// ---------------------------------------------------------------- parts at positions chosen while running

mod parts {
    graph::graph! {
        Part:   { xs: [Int32; _], a: UInt8, b: UInt8, p: xs[a..b] };
        Groups: { xs: [Int32; _], whole: (xs.len - xs.len % 3) / 3 };
        Window: { xs: [Int32; _], w: xs[1..3], n: w.len };
        Part.build.visible: true;
        Groups.build.visible: true;
        Window.build.visible: true;
    }
}

/// A part of a list given by Rust at positions chosen while running is lent as a slice, each
/// end cut at the list's end; a whole quotient is integer division (`targets/slices.rs`).
#[test]
fn a_part_at_positions_chosen_while_running_is_a_slice() {
    use parts::*;
    let mut g = Part::new(PartInputs { xs: vec![5, 6, 7, 8].into(), a: 1, b: 3 });
    let lent: &[i32] = g.p();
    assert_eq!(lent, [6, 7]);
    for (a, b, p) in [(0, 4, &[5, 6, 7, 8][..]), (3, 9, &[8]), (3, 1, &[]), (9, 12, &[])] {
        g.update(|i| {
            i.a = a;
            i.b = b;
        });
        assert_eq!(g.p(), p, "xs[{a}..{b}]");
    }
    assert_eq!(g.to_outputs().p, VecList::from_vec(vec![]));
    let mut q = Groups::new(GroupsInputs::default());
    for (n, whole) in [(0, 0), (2, 0), (3, 1), (5, 1), (9, 3)] {
        q.set_xs(vec![0; n]);
        assert_eq!(q.whole(), whole, "{n}");
    }
    // a part whose length is read: the length is worked out on its own, the part lent
    let w = Window::new(WindowInputs { xs: vec![1, 2, 3, 4].into() });
    assert_eq!((w.w(), w.n()), (&[2, 3][..], 2));
}
