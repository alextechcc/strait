//! Fields said a few at a time, `match` on ranges, `show`, text and list entries, Rust
//! types bound to sets, structs as types, identity, and structs as values.

mod partial {
    graph::graph! {
        plus: { a: _, b: _, is: a + b };
        inc: { a: 1, ..plus };  // one field said: still waits for `b`
        dbl: { x: _, is: x * 2 };
        ten: { x: { b: 4, ..inc }.is, ..dbl }.is;
        export ten;
        six: { of: [[1, 2, 3], 0, { acc: _, x: _, is: acc + x }], ..fold }.is;
        export six;

        triple: { xs: [..Int32], is: { of: [xs, { x: _, is: { of: [Int32, x * 3], ..wrap }.is }], ..map }.is };
        export triple as Triple;

        size: { x: Int32, is: match x { > 10 => "big", Int32 & > 3 & <= 10 => "medium", _ => "small" } };
        export size as Size;
    }
    #[test]
    fn fields_a_few_at_a_time_and_ranges() {
        assert_eq!((TEN, SIX), (10, 6));
        let mut g = Triple::new(TripleInputs { xs: vec![1, 2].into() });
        assert_eq!(g.settle().is().to_vec(), [3, 6]);
        let mut s = Size::new(SizeInputs { x: 11 });
        assert_eq!(s.settle().is(), "big");
        s.set_x(4);
        assert_eq!(s.settle().is(), "medium");
        s.set_x(0);
        assert_eq!(s.settle().is(), "small");
    }
}

mod showing {
    graph::graph! {
        tag Circle { r: Float64 };
        tag Square { side: Float64 };
        Shape: Circle | Square;
        about: { s: Shape,
            area: match s { { of: c, ..Circle } => c.r * c.r * 3.0, { of: q, ..Square } => q.side * q.side },
            text: { of: ["{}", { of: s, ..show }.is], ..format }.is,
            debug: { of: ["{:?} has area {}", s, area], ..format }.is,
        };
        export about as About;
        known: { of: { a: [1, 2], b: { of: "x", ..Some }.is, c: 5 / 2 }, ..show }.is;
        export known;
        P: { x: Int32, y: Int32 };
        // (`show` of a list or a map that is not known until run time still writes the
        // earlier notation, so only the Optional and the struct are checked here)
        shown: { o: { of: Float64, ..Some }.is | None, p: P,
            so: { of: o, ..show }.is, sp: { of: p, ..show }.is };
        export shown as Shown;
    }
    #[test]
    fn tags_and_show() {
        let mut g = About::new(AboutInputs { s: Shape::Square(Square { side: 2.0 }) });
        let s = g.settle();
        assert_eq!((*s.area(), s.text().as_str(), s.debug().as_str()), (4.0, "{ of: { side: 2 }, ..Square }", "{ of: { side: 2 }, ..Square } has area 4"));
        g.set_s(Shape::Circle(Circle { r: 1.0 }));
        let s = g.settle();
        assert_eq!((*s.area(), s.text().as_str()), (3.0, "{ of: { r: 1 }, ..Circle }"));

        assert_eq!(KNOWN, "{ a: [1, 2], b: { of: \"x\", ..Some }, c: 5/2 }");
        let mut g = Shown::new(ShownInputs { o: Some(1.5), p: P { x: 1, y: 2 } });
        let s = g.settle();
        assert_eq!((s.so().as_str(), s.sp().as_str()), ("{ of: 1.5, ..Some }", "{ x: 1, y: 2, ..P }"));
        g.set_o(None);
        assert_eq!(g.settle().so(), "None");
    }
}

mod text {
    graph::graph! {
        t: { s: Str, sep: Str,
            parts: { of: [s, sep], ..text.split }.is,
            joined: { of: [parts, "+"], ..text.join }.is,
            upper: { of: { of: s, ..text.trim }.is, ..text.upper }.is,
            has: { of: [s, sep], ..text.contains }.is,
            at: { of: [s, sep], ..text.find }.is,
            head: { of: [s, 0, 3], ..text.substring }.is,
            n: { of: { of: s, ..text.trim }.is, ..text.parse_int }.is,
            f: { of: s, ..text.parse_float }.is,
            before: s < sep,
            swapped: { of: [s, sep, "/"], ..text.replace }.is,
            letters: { of: { of: s, ..text.chars }.is, ..len }.is,
            edges: { of: [s, "a"], ..text.starts_with }.is and { of: [s, "c"], ..text.ends_with }.is,
        };
        export t as T;

        k: {
            joined: { of: [{ of: ["a,b,c", ","], ..text.split }.is, "+"], ..text.join }.is,
            at: { of: ["héllo", "l"], ..text.find }.is,
            n: { of: "42", ..text.parse_int }.is,
            lt: "a" < "b",
        };
        joined: k.joined; export joined;
        at: match k.at { { of: i, ..Some } => i, None => -1 }; export at;
        n: match k.n { { of: j, ..Some } => j, None => -1 }; export n;
        is_lt: k.lt; export is_lt;
    }
    #[test]
    fn text_functions() {
        assert_eq!((JOINED, AT, N, IS_LT), ("a+b+c", 2, 42, true));
        let mut g = T::new(TInputs { s: "a,b,c".into(), sep: ",".into() });
        let s = g.settle();
        assert_eq!(s.parts().to_vec(), ["a", "b", "c"]);
        assert_eq!((s.joined().as_str(), s.upper().as_str(), *s.has(), *s.at()), ("a+b+c", "A,B,C", true, Some(1)));
        assert_eq!((s.head().as_str(), *s.n(), *s.f(), *s.before()), ("a,b", None, None, false));
        assert_eq!((s.swapped().as_str(), *s.letters(), *s.edges()), ("a/b/c", 5, true));
        g.set_s(" 12 ".to_string());
        let s = g.settle();
        assert_eq!((*s.n(), *s.f()), (Some(12), None));
    }
}

mod lists {
    graph::graph! {
        l: { xs: [..Int32], ys: [..Str], n: UInt8,
            any_big: { of: [xs, { x: _, is: x > 2 }], ..list.any }.is,
            all_big: { of: [xs, { x: _, is: x > 2 }], ..list.all }.is,
            count: { of: [xs, { x: _, is: x > 1 }], ..list.count }.is,
            found: { of: [xs, { x: _, is: x > 1 }], ..list.find }.is,
            first: { of: ys, ..list.first }.is,
            take: { of: [xs, n], ..list.take }.is,
            drop: { of: [xs, n], ..list.drop }.is,
            reverse: { of: xs, ..list.reverse }.is,
            zip: { of: [xs, ys], ..list.zip }.is,
            labels: { of: [xs, ys, { x: _, y: _, is: { of: ["{}{}", x, y], ..format }.is }], ..list.zip_with }.is,
        };
        export l as L;
    }
    #[test]
    fn list_functions() {
        let mut g = L::new(LInputs { xs: vec![1, 2, 3].into(), ys: vec!["a".to_string(), "b".to_string()].into(), n: 2 });
        let s = g.settle();
        assert_eq!((*s.any_big(), *s.all_big(), *s.count(), *s.found(), s.first().clone()), (true, false, 2, Some(2), Some("a".to_string())));
        assert_eq!((s.take().to_vec(), s.drop().to_vec(), s.reverse().to_vec()), (vec![1, 2], vec![3], vec![3, 2, 1]));
        assert_eq!(s.zip().to_vec(), [(1, "a".to_string()), (2, "b".to_string())]);
        assert_eq!(s.labels().to_vec(), ["1a", "2b"]);
    }
}

mod more_lists {
    graph::graph! {
        #[failure] tag Negative { value: Int32 };
        checked: { x: Int32, is: match x < 0 { true => { of: { value: x }, ..Negative }.is, false => x } };

        m: { xs: [..Int32], fs: [..Float64], names: [..Str],
            sum: { of: xs, ..list.sum }.is,
            total: { of: fs, ..list.sum }.is,
            sorted: { of: xs, ..list.sort }.is,
            by_name: { of: [xs, { x: _, is: -x }], ..list.sort_by }.is,
            sorted_names: { of: names, ..list.sort }.is,
            all_ok: { of: [xs, checked], ..list.try_map }.is,
        };
        export m as M;

        smallest_two: { of: { of: [{ of: [3, 1, 2], ..list.sort }.is, 2], ..list.take }.is, ..list.sum }.is;
        export smallest_two;
    }
    #[test]
    fn sums_sorts_and_collects() {
        assert_eq!(SMALLEST_TWO, 3);
        let mut g = M::new(MInputs { xs: vec![3, 1, 2].into(), fs: vec![0.5, 0.25].into(), names: vec!["b".to_string(), "a".to_string()].into() });
        let s = g.settle();
        assert_eq!((*s.sum(), *s.total()), (6, 0.75));
        assert_eq!((s.sorted().to_vec(), s.by_name().to_vec(), s.sorted_names().to_vec()), (vec![1, 2, 3], vec![3, 2, 1], vec!["a".to_string(), "b".to_string()]));
        assert_eq!(s.all_ok().clone().map(|v| v.to_vec()), Ok(vec![3, 1, 2]));
        g.set_xs(vec![1, -5, -6]);
        assert_eq!(g.settle().all_ok().clone().map(|v| v.to_vec()), Err(Negative { value: -5 }));
    }
}

/// A tag, a set of values and a union of tags can each stand for a Rust type that already
/// exists, instead of one the macro generates.
mod bound_types {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Point {
        pub x: f64,
        pub y: f64,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum Axis {
        Across,
        Up,
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct Label(pub String);
    #[derive(Clone, Debug, PartialEq)]
    pub enum Item {
        Point(Point),
        Label(Label),
    }

    graph::graph! {
        #[rust(Point)] tag Point { x: Float64, y: Float64 };
        #[rust(Label)] tag Label Str;
        across: { dx: 1, dy: 0 }; up: { dx: 0, dy: 1 };
        #[rust(Axis)] Axis: { of: [across, up], ..one_of }.is;
        #[rust(Item)] Item: Point | Label;

        // `p: Point` alone would say `p` is the tag itself; `Point | Point` is the set of
        // values that carry it
        along: { p: Point | Point, axis: Axis, is: match p { { of: q, ..Point } => q.x * axis.dx + q.y * axis.dy } };
        export along as Along;

        label: { i: Item, is: match i {
            { of: p, ..Point } => { of: { of: ["{},{}", p.x, p.y], ..format }.is, ..Label }.is,
            { of: words, ..Label } => { of: words, ..Label }.is,
        } };
        export label as LabelOf;

        include "tests/geometry.graph" as geo;
        local: { twice: { x: _, is: x * 2 }, _hidden: 3 };
        twelve: { w: { x: 2, ..local.twice }.is, h: 3, ..geo.area }.is;
        export twelve;
    }

    #[test]
    fn rust_types_and_modules() {
        let mut g = Along::new(AlongInputs { p: Point { x: 1.0, y: 2.0 }, axis: Axis::Up });
        assert_eq!(*g.settle().is(), 2.0);
        g.set_axis(Axis::Across);
        assert_eq!(*g.settle().is(), 1.0);
        let mut g = LabelOf::new(LabelOfInputs { i: Item::Point(Point { x: 1.0, y: 2.5 }) });
        assert_eq!(*g.settle().is(), Label("1,2.5".into()));
        g.set_i(Item::Label(Label("kept".into())));
        assert_eq!(*g.settle().is(), Label("kept".into()));
        assert_eq!(TWELVE, 12);
    }
}

/// Types are sets: a struct whose field has a condition is a type whose values always
/// meet it, and an open struct is an interface.
mod data_types {
    graph::graph! {
        Above5: { value: Int32 & > 5 };

        // known: checked by the compiler
        seven: { value: 7, ..Above5 };
        seven_is_its_type: match seven { Above5 => true, _ => false }; export seven_is_its_type;
        shown: { of: ["{:?}", seven], ..format }.is; export shown;

        // run-time: a value from Rust is tested at the door, and what its type says is
        // then known, so building another from it needs no test
        again: { p: Above5, is: { value: p.value, ..Above5 } };
        export again as Again;

        // run-time: a value not known to meet the condition has to be tested first
        moved: { p: Above5, d: Int8, n: { of: [Int32, p.value + d], ..saturate }.is,
            is: match n { Int32 & > 5 => { value: n, ..Above5 }, _ => p } };
        export moved as Moved;

        // an interface is an open struct: anything with an `area`
        HasArea: { area: Float64, .. };
        Circle: { r: Float64 & > 0.0, area: r * r * 3.0 };
        Square: { side: Float64 & > 0.0, area: side * side };
        measure: { shape: HasArea, is: shape.area };
        total: { shape: { r: 2.0, ..Circle }, ..measure }.is + { shape: { side: 3.0, ..Square }, ..measure }.is; export total;

        // which shape is chosen at run time
        pick: { big: Bool, size: Float64, is: match size {
            Float64 & > 0.0 => match big {
                true => { shape: { r: size, ..Circle }, ..measure }.is,
                false => { shape: { side: size, ..Square }, ..measure }.is,
            },
            _ => { of: 0, ..to_float64 }.is,
        } };
        export pick as Pick;

        // a type made from a value: a struct whose result is a type
        above: { lo: _, is: { value: Int32 & > lo } };
        Above10: { lo: 10, ..above }.is;
        eleven: { value: 11, ..Above10 }.value; export eleven;
    }

    #[test]
    fn types_are_data() {
        assert!(SEVEN_IS_ITS_TYPE);
        assert_eq!(SHOWN, "{ value: 7, ..Above5 }");
        assert_eq!((TOTAL, ELEVEN), (21.0, 11));

        assert!(Again::new(AgainInputs { p: Above5 { value: 3 } }).is_err(), "3 is not above 5: refused at the door");
        let mut g = Again::new(AgainInputs { p: Above5 { value: 9 } }).unwrap();
        assert_eq!(*g.settle().is(), Above5 { value: 9 });

        let mut g = Moved::new(MovedInputs { p: Above5 { value: 9 }, d: 1 }).unwrap();
        assert_eq!(*g.settle().is(), Above5 { value: 10 });
        g.set_d(-9);
        assert_eq!(*g.settle().is(), Above5 { value: 9 }, "0 is not above 5, so the old value stays");

        let mut g = Pick::new(PickInputs { big: true, size: 2.0 });
        assert_eq!(*g.settle().is(), 12.0);
        g.set_big(false);
        assert_eq!(*g.settle().is(), 4.0);
    }

    #[test]
    fn a_value_that_is_not_of_its_type_does_not_build() {
        let lib = "Above5: { value: Int32 & > 5 };";
        let out = graph_codegen::expand(format!("{lib} x: {{ value: 3, ..Above5 }}.value; export x;").parse().unwrap(), None).to_string();
        assert!(out.contains("E-REFUTED"), "{out}");
        let out = graph_codegen::expand(format!("{lib} f: {{ n: Int32, is: {{ value: n, ..Above5 }}.value }}; export f as F;").parse().unwrap(), None).to_string();
        assert!(out.contains("E-UNPROVEN"), "{out}");
    }
}

/// Everything has a type under `.type`, and a type is a set: `match` asks whether a value
/// is in it.
mod everything_has_a_type {
    graph::graph! {
        fits: match 5 { Int8 => true, _ => false }; export fits;
        too_big: match 500 { Int8 => true, _ => false }; export too_big;
        own: match 5 { (5).type => true, _ => false }; export own;
        other: match 5 { ("x").type => true, _ => false }; export other;
        f: { n: Int32, s: Str,
            small: match n { Int8 => true, _ => false },
            own: match n { n.type => true, _ => false },
            text: match n { s.type => true, _ => false } };
        export f as F;
    }
    #[test]
    fn types_are_sets_to_match_on() {
        assert_eq!((FITS, TOO_BIG, OWN, OTHER), (true, false, true, false));
        let mut g = F::new(FInputs { n: 300, s: "a".into() });
        let s = g.settle();
        assert_eq!((*s.small(), *s.own(), *s.text()), (false, true, false));
        g.set_n(3);
        assert!(*g.settle().small());
    }
}

/// A struct is its definition: the same text referring to the same things is the same
/// struct, wherever it is written. Types are structs and sets, so the same holds for types.
mod identity {
    graph::graph! {
        f: { x: _, is: x + 1 }; g: { x: _, is: x + 1 }; h: { x: _, is: x + 2 }; r: { y: _, is: y + 1 };
        twice: { of: [f, g], ..same }.is; export twice;
        different: { of: [f, h], ..same }.is; export different;
        in_place: { of: [{ x: _, is: x + 1 }, { x: _, is: x + 1 }], ..same }.is; export in_place;
        renamed: { of: [f, r], ..same }.is; export renamed;

        adder: { n: _, is: { x: _, is: x + n } };
        same_capture: { of: [{ n: 1, ..adder }.is, { n: 1, ..adder }.is], ..same }.is; export same_capture;
        other_capture: { of: [{ n: 1, ..adder }.is, { n: 2, ..adder }.is], ..same }.is; export other_capture;
        two: 2; deux: 2;
        through_names: { of: [{ x: _, is: x * two }, { x: _, is: x * deux }], ..same }.is; export through_names;

        fa: { n: Int32, is: Int, is: match n < 2 { true => n, false => { n: n - 1, ..fa }.is + { n: n - 2, ..fa }.is } };
        fb: { n: Int32, is: Int, is: match n < 2 { true => n, false => { n: n - 1, ..fb }.is + { n: n - 2, ..fb }.is } };
        recursive: { of: [fa, fb], ..same }.is; export recursive;

        A: { value: Int & > 5 }; B: { value: Int & > 5 };
        one_type: { of: [{ value: 7, ..A }, { value: 7, ..B }], ..same }.is; export one_type;
        metres: here; feet: here;
        M: { brand: metres, value: _ };
        F: { brand: feet, value: _ };
        branded: { of: [{ value: 1, ..M }.type, { value: 1, ..F }.type], ..same }.is; export branded;
    }

    #[test]
    fn a_struct_is_its_definition() {
        assert!(TWICE && IN_PLACE && SAME_CAPTURE && THROUGH_NAMES && RECURSIVE && ONE_TYPE);
        assert!(!DIFFERENT && !RENAMED && !OTHER_CAPTURE && !BRANDED);
    }

    #[test]
    fn the_same_struct_on_both_sides_is_not_a_choice() {
        let code = |src: &str| graph_codegen::expand(src.parse().unwrap(), None).to_string();
        let same = code("g: { b: Bool, n: Int32, is: { of: [Int32, { x: n, ..(match b { true => { x: _, is: x + 1 }, false => { x: _, is: x + 1 } }) }.is], ..wrap }.is }; export g as G;");
        let differ = code("g: { b: Bool, n: Int32, is: { of: [Int32, { x: n, ..(match b { true => { x: _, is: x + 1 }, false => { x: _, is: x + 2 } }) }.is], ..wrap }.is }; export g as G;");
        let test = "if self . p_b";
        assert!(!same.contains(test) && differ.contains(test), "one struct needs no test of `b`");
    }
}

/// Structs with fields not yet known are values. One that is known is not stored; one of
/// several is stored as which of them it is, and can be an input, an output, or kept state.
mod structs_are_values {
    graph::graph! {
        inc: { x: Int32, is: x + 1 }; dbl: { x: Int32, is: x * 2 };
        Op: { of: [inc, dbl], ..one_of }.is;

        run: { op: Op, n: Int32, is: { of: [Int32, { x: n, ..op }.is], ..wrap }.is };
        export run as Run;

        pick: { b: Bool, is: match b { true => inc, false => dbl } };
        export pick as Pick;

        // a set nobody named still works inside a graph
        dec: { x: Int32, is: x - 1 };
        at: { i: UInt8, n: Int32, is: match i {
            UInt8 & < 3 => { of: [Int32, { x: n, ..(match i { 0 => inc, 1 => dbl, _ => dec }) }.is], ..wrap }.is,
            _ => n,
        } };
        export at as At;

        machine: { set: { of: Op, ..Events }.is, n: Int32, op: { of: [Op, inc], ..Kept }.is,
            now: match set { [] => op, [chosen, ..later] => chosen },
            next: { op: now },
            out: { of: [Int32, { x: n, ..now }.is], ..wrap }.is,
        };
        export machine as Machine;

        metres: here; feet: here;
        MetresOf: { brand: metres, value: Float64 };
        FeetOf: { brand: feet, value: Float64 };
        in_metres: { metric: Bool, x: Float64,
            q: match metric { true => { value: x, ..MetresOf }, false => { value: x, ..FeetOf } },
            is: match ({ of: [q.brand, metres], ..same }.is) { true => q.value, false => q.value * 0.5 },
        };
        export in_metres as InMetres;
    }

    #[test]
    fn stored_as_which_of_them() {
        let mut g = Run::new(RunInputs { op: Op::Inc, n: 5 });
        assert_eq!(*g.settle().is(), 6);
        g.set_op(Op::Dbl);
        assert_eq!(*g.settle().is(), 10);

        let mut g = Pick::new(PickInputs { b: true });
        assert_eq!(*g.settle().is(), Op::Inc);
        g.set_b(false);
        assert_eq!(*g.settle().is(), Op::Dbl);

        let mut g = At::new(AtInputs { i: 2, n: 5 });
        assert_eq!(*g.settle().is(), 4);
        g.set_i(1);
        assert_eq!(*g.settle().is(), 10);

        let mut g = Machine::new(MachineInputs { n: 5 });
        assert_eq!((*g.settle().out(), *g.op()), (6, Op::Inc));
        g.push_set(Op::Dbl);
        assert_eq!(*g.settle().out(), 10);
        g.set_n(7);
        assert_eq!((*g.settle().out(), *g.op()), (14, Op::Dbl), "the struct chosen earlier is still the one in use");

        let mut g = InMetres::new(InMetresInputs { metric: true, x: 3.0 });
        assert_eq!(*g.settle().is(), 3.0);
        g.set_metric(false);
        assert_eq!(*g.settle().is(), 1.5);
    }
}
