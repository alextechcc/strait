//! What the Rust a program writes does what the book says: orders of texts and Bools,
//! conditions and list lengths tested at the door, lists of structs filtered as the program
//! runs (each test names the finding of the second review it comes from).

// #5: `<` and `<=` on texts and on Bools are orders, not sameness
mod order {
    graph::graph! {
        t: { a: Str, b: Str, lt: a < b, le: a <= b };
        b: { x: Bool, y: Bool, lt: x < y, le: x <= y, lt_true: x < true };
        m: { s: Str, early: Bool: match s { < "m" => true, _ => false } };
        export b;
        export m;
        export t;
    }
}

#[test]
fn texts_and_bools_are_ordered() {
    for (a, b) in [
        ("apple", "pear"),
        ("pear", "apple"),
        ("same", "same"),
        ("Z", "a"),
    ] {
        let mut g = order::T::new(order::TInputs {
            a: a.into(),
            b: b.into(),
        });
        let s = g.settle();
        assert_eq!((s.lt(), s.le()), (a < b, a <= b), "{a} {b}");
    }
    for x in [false, true] {
        for y in [false, true] {
            let mut g = order::B::new(order::BInputs { x, y });
            let s = g.settle();
            assert_eq!(
                (s.lt(), s.le(), s.lt_true()),
                (x < y, x <= y, !x),
                "{x} {y}"
            );
        }
    }
    for (s, early) in [("apple", true), ("zoo", false), ("m", false)] {
        let mut g = order::M::new(order::MInputs { s: s.into() });
        assert_eq!(g.settle().early(), early, "{s}");
    }
}

// #6: a struct's conditions are tested when Rust gives its inputs
mod cond {
    graph::graph! {
        s: { n: Int32, n * 2 < 100: true, out: n * 2 };
        two: { n: Int32, m: Int32, n < m: true, out: n + m };
        export s;
        export two;
    }
}

#[test]
fn conditions_are_tested_at_the_door() {
    assert!(cond::S::new(cond::SInputs { n: 60 }).is_err());
    let mut g = cond::S::new(cond::SInputs { n: 10 }).expect("10 * 2 < 100");
    assert_eq!(g.settle().out(), 20);
    assert!(g.set_n(60).is_err());
    assert_eq!(g.settle().out(), 20, "a refused value is not taken");
    g.set_n(49).unwrap();
    assert_eq!(g.settle().out(), 98);

    assert!(cond::Two::new(cond::TwoInputs { n: 5, m: 1 }).is_err());
    let mut g = cond::Two::new(cond::TwoInputs { n: 1, m: 5 }).unwrap();
    assert!(g.set_n(5).is_err());
    assert!(g.set_m(0).is_err());
    g.set_m(9).unwrap();
    g.set_n(8).unwrap();
    assert_eq!(g.settle().out(), 17);
}

// #7: what a list input's set says of its length is tested at the door
mod lens {
    graph::graph! {
        s: { xs: [Int32; <= 2], out: UInt8: xs.len };
        m: { xs: [Int32: > 0; >= 1], n: xs.len };
        export m;
        export s;
    }
}

#[test]
fn a_lists_length_is_tested_at_the_door() {
    use graph::graph_std::VecList;
    // each struct's `xs` is of the type `SInputs::xs` and `MInputs::xs` name, whose `new`
    // tests the length (and the members) its set says
    let s_xs = |v: Vec<i32>| lens::Xs::new(VecList::from(v));
    let m_xs = |v: Vec<i32>| lens::MXs::new(VecList::from(v));
    assert!(s_xs(vec![7; 300]).is_err());
    let mut g = lens::S::new(lens::SInputs { xs: s_xs(vec![7, 8]).unwrap() });
    assert_eq!(g.settle().out(), 2);
    assert!(s_xs(vec![1, 2, 3]).is_err());
    assert!(m_xs(vec![]).is_err(), "`m`'s `xs` has at least one member");
    assert!(m_xs(vec![1, -1]).is_err(), "`m`'s members are above 0");
    assert!(m_xs(vec![1, 2, 3, 4]).is_ok(), "`m`'s `xs` has no upper length");
    let mut g = lens::M::new(lens::MInputs { xs: m_xs(vec![1, 2]).unwrap() });
    assert_eq!(g.settle().n(), 2);
}

// #13: a list of structs filtered as the program runs
mod filt {
    graph::graph! {
        Item: { x: Int32, w: Int32 };
        a: { items: [Item; _], big: [i.x for i: .x > 2 in items] };
        b: { items: [Item; _], heavy: [i.x for i: { w: > 2 } in items] };
        export a;
        export b;
        export Item;
    }
}

#[test]
fn a_list_of_structs_is_filtered() {
    use graph::graph_std::VecList;
    let items = || {
        VecList::from(vec![
            filt::Item { x: 1, w: 5 },
            filt::Item { x: 3, w: 1 },
            filt::Item { x: 4, w: 3 },
        ])
    };
    let mut g = filt::A::new(filt::AInputs { items: items() });
    let big: Vec<i32> = g.settle().big().iter().copied().collect();
    assert_eq!(big, vec![3, 4]);
    let mut g = filt::B::new(filt::BInputs { items: items() });
    let heavy: Vec<i32> = g.settle().heavy().iter().copied().collect();
    assert_eq!(heavy, vec![1, 4]);
}

// a store given for a set keeps only that set's values: no test of what it already says
mod pooled {
    graph::graph! {
        Window: [UInt16; <= 8];
        export Window = graph::graph_std::PoolVec<u16, 8>;
        w: { xs: Window, n: xs.len };
        export w;
    }
}

#[test]
fn a_pool_needs_no_length_test() {
    use graph::graph_std::{ListStore, PoolVec};
    let pool = |n: u16| PoolVec::<u16, 8>::from_members(0..n);
    // `new` cannot fail: its inputs' sets say nothing a `Window` store does not
    let mut g: pooled::W = pooled::W::new(pooled::WInputs { xs: pool(5) });
    assert_eq!(g.settle().n(), 5);
}

// a value that may be outside the set it is needed in does not build: no narrowing `as`
// that could truncate (book sections 3 and 6)
#[test]
fn a_kept_field_that_may_leave_its_set_does_not_build() {
    let code = graph_codegen::expand(graph_compiler::Source::tokens("counter: { count: Int64, step: Int64, total: count + step, next: { count: total } };\nexport counter;"
            .parse()
            .unwrap()).relative_to(None), graph_codegen::Tooling::With)
    .to_string();
    assert!(
        code.contains("E-NEVER") && code.contains("`next.count` may be outside"),
        "{code}"
    );
    assert!(!code.contains("pub struct Counter "), "{code}");
    // proven to fit: it builds
    let code = graph_codegen::expand(graph_compiler::Source::tokens("counter: { count: Int32, step: Int8: >= 0, total: Int64: match count + step { n: Int32 => n, _ => 0 }, next: { count: total } };\nexport counter;"
            .parse()
            .unwrap()).relative_to(None), graph_codegen::Tooling::With)
    .to_string();
    assert!(!code.contains("compile_error"), "{code}");
}

mod counter {
    graph::graph! {
        counter: { count: Int32, step: Int8: >= 0,
                   total: match count + step { n: Int32 => n, _ => 0 },
                   next: { count: total } };
        export counter;
    }
}

#[test]
fn a_kept_field_proven_to_fit_runs() {
    let mut g = counter::Counter::new(counter::CounterInputs {
        count: i32::MAX - 1,
        step: counter::Step::new(1).unwrap(),
    });
    assert_eq!(g.settle().total(), i32::MAX);
    assert_eq!(g.settle().total(), 0, "past `Int32`, the match gives 0");
}

// `starts_with`, `ends_with` and `contains` of a text that arrives while the program runs
// give what Rust's `str` methods give (the written definitions in `prelude.graph` say the
// same for known texts: `s10_library::text_tests_agree_with_rust`)
mod text_tests {
    graph::graph! {
        file: { name: Str,
            hidden: (starts_with: { text: name, this: "." }).value,
            rust:   (ends_with: { text: name, this: ".rs" }).value,
            test:   (contains: { text: name, this: "_test" }).value,
            plus:   (contains: { text: name, this: "a+b" }).value,
            kind:   match (ends_with: { text: name, this: ".graph" }).value {
                true  => "program",
                false => "other",
            },
        };
        export file;
    }
}

#[test]
fn text_tests_at_run_time_are_rusts() {
    for name in [
        "", ".", ".rs", "main.rs", ".hidden_test.rs", "a_test", "xa+bx", "aab", "page.graph",
        "line\nbreak.rs", "_tes",
    ] {
        let mut g = text_tests::File::new(text_tests::FileInputs { name: name.into() });
        let s = g.settle();
        assert_eq!(s.hidden(), name.starts_with('.'), "{name:?}");
        assert_eq!(s.rust(), name.ends_with(".rs"), "{name:?}");
        assert_eq!(s.test(), name.contains("_test"), "{name:?}");
        assert_eq!(s.plus(), name.contains("a+b"), "{name:?}");
        assert_eq!(
            s.kind(),
            if name.ends_with(".graph") { "program" } else { "other" },
            "{name:?}"
        );
    }
}
