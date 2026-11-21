//! The examples of `Language.md` that the compiler can build today, compiled and checked.
//! The book is ahead of the compiler: structs that say only what is known and are combined
//! with `&` (its section 3), `for` and names that mention themselves (7 and 8) and the
//! library as fields (9). Its section 11 gives the form each of those takes here. The
//! `// N.` comments below number the sections of an earlier edition of the book.

mod statements {
    graph::graph! {
        // 2. statements
        answer: 42;
        greeting: "hello";
        ratio: 1 / 3;                        // exact: one third, not 0.333…
        three_thirds: ratio * 3;
        export answer; export greeting; export three_thirds;

        // said twice: each inside the other, in either order
        a: Int32;
        a: 3;
        b: 7;
        b: Int8;
        export a; export b;

        // value first
        answer + 1 -> next;
        export next;
    }
    #[test]
    fn statements() {
        assert_eq!((ANSWER, GREETING, THREE_THIRDS), (42, "hello", 1));
        assert_eq!((A, B, NEXT), (3, 7, 43));
    }
}

mod data {
    graph::graph! {
        // 4. lists and structs
        pair: [10, 20];
        point: { x: 3, y: 4 };
        empty: [];
        second: pair.1;
        px: point.x;
        longer: [1, 2, ..pair];
        size: { of: longer, ..len }.is;
        none: { of: empty, ..len }.is;
        export second; export px; export size; export none;

        // the fields of a struct are one scope
        room: { w: 3, h: 4, area: w * h };
        floor: room.area;
        export floor;

        // taking apart
        [first, other]: pair;
        { x: left, y: up }: point;
        sum: first + other + left + up;
        export sum;

        // including
        wider: { z: 5, ..point };
        zx: wider.z + wider.x;
        same: { x: 3, ..point };            // says nothing new: allowed
        sx: same.x;
        export zx; export sx;
    }
    #[test]
    fn data() {
        assert_eq!((SECOND, PX, SIZE, NONE, FLOOR, SUM), (20, 3, 4, 0, 12, 37));
        assert_eq!((ZX, SX), (8, 3));
    }
}

mod sets {
    graph::graph! {
        // 3. a pattern writes a set
        Small: 1 | 2 | 3;
        Shade: "light" | "dark";
        Adult: Int & >= 18;
        Teen: Int & >= 13 & < 20;
        primes: [2, 3, 5, 7];
        Prime: { of: primes, ..one_of }.is;

        age: Adult;                          // a name for the same set
        mine: age;
        mine: 30;                            // 30 is inside it
        export mine;

        two_is_small: match 2 { Small => true, _ => false };
        nine_is_small: match 9 { Small => true, _ => false };
        five_is_prime: match 5 { Prime => true, _ => false };
        teen: match 15 { Teen => true, _ => false };
        export two_is_small; export nine_is_small; export five_is_prime; export teen;
    }
    #[test]
    fn sets() {
        assert_eq!(MINE, 30);
        assert!(TWO_IS_SMALL && !NINE_IS_SMALL && FIVE_IS_PRIME && TEEN);
    }
}

mod not_yet_known {
    graph::graph! {
        // 5. fields not yet known
        Shape: { r: Float64, area: r * r * 3.0, double_area: area * 2.0 };
        unit: { r: 1.0, ..Shape };
        six: unit.double_area;
        twelve: { r: 2.0, ..Shape }.area;
        export six; export twelve;

        // a few at a time
        Box: { w: Int32, h: Int32, d: Int32, volume: w * h * d };
        flat: { d: 1, ..Box };               // still waits for w and h
        v: { w: 2, h: 3, ..flat }.volume;
        export v;

        // a field of it waits for the same fields
        area_of_r: Shape.area;
        three: { r: 1.0, ..area_of_r };
        export three;

        // conditions among the fields
        Span: { lo: Int32, hi: Int32, lo <= hi: true };
        s: { lo: 2, hi: 9, ..Span };
        width: s.hi - s.lo;
        export width;

        // a struct that includes itself
        fact: { n: Int32, is: Int, is: match n < 2 { true => 1, false => n * { n: n - 1, ..fact }.is } };
        f5: { n: 5, ..fact }.is;
        total: { xs: [..Int32], is: Int, is: match xs { [] => 0, [x, ..rest] => x + { xs: rest, ..total }.is } };
        t: { xs: [1, 2, 3, 4], ..total }.is;
        export f5; export t;
    }
    #[test]
    fn not_yet_known() {
        assert_eq!((SIX, TWELVE, V, THREE, WIDTH), (6.0, 12.0, 6, 3.0, 7));
        assert_eq!((F5, T), (120, 10));
    }
}

mod matching {
    graph::graph! {
        // 6. match
        sign: { n: Int32, is: match n { 0 => "zero", > 0 => "positive", _ => "negative" } };
        describe: { v: _, is: match v {
            0             => "zero",
            [p, q]        => "a pair",
            { x: px, y: py } => "a point",
            []            => "empty",
            Str           => "text",
            _             => "something else",
        } };
        d0: { v: 0, ..describe }.is;
        d1: { v: [1, 2], ..describe }.is;
        d2: { v: { x: 1, y: 2 }, ..describe }.is;
        d3: { v: "s", ..describe }.is;
        d4: { v: 2.5, ..describe }.is;
        export d0; export d1; export d2; export d3; export d4;

        // a name for the value, and a set it must be in
        big: match 7 { n & > 5 => n * 2, _ => 0 };
        export big;

        // and, or, not
        both: 3 > 2 and not (1 > 2) or false;
        export both;

        // failures are values
        tag Odd;
        half: { n: Int32, is: match n % 2 { 0 => { of: [n, 2], ..quot }.is, _ => Odd } };
        quarter: { n: Int32, is: match ({ n: n, ..half }.is) {
            Odd => Odd,
            h   => { n: { of: [Int32, h], ..wrap }.is, ..half }.is,
        } };
        twelve: match ({ n: 12, ..quarter }.is) { Odd => -1, k => k };
        six: match ({ n: 6, ..quarter }.is) { Odd => -1, k => k };
        export twelve; export six;
        export sign as Sign;
    }
    #[test]
    fn matching() {
        assert_eq!((D0, D1, D2, D3, D4), ("zero", "a pair", "a point", "text", "something else"));
        assert_eq!((BIG, BOTH, TWELVE, SIX), (14, true, 3, -1));
        let mut g = Sign::new(SignInputs { n: -4 });
        assert_eq!(g.settle().is(), "negative");
    }
}

mod types {
    graph::graph! {
        // 7. sets as types
        Celsius: Float64 & >= -273.15;
        warmer: { t: Celsius, by: Float64, sum: t + by, is: Celsius, is: match sum { ok & Celsius => ok, _ => t } };
        export warmer as Warmer;

        // what arrives from outside is wide; a match narrows it until it fits
        clamp: { n: Int32, is: Int8, is: match n { Int8 => n, > 127 => 127, _ => -128 } };
        export clamp as Clamp;

        // a struct whose fields are all still to be said is a type, and a Rust struct
        Point: { x: Int32, y: Int32 };
        Window: { from: Int32 & <= to, to: Int32 };
        shift: { p: Point, by: Int32, is: { x: { of: [Int32, p.x + by], ..wrap }.is, y: p.y, ..Point } };
        export shift as Shift;
        w: { from: 1, to: 5, ..Window };
        wide: w.to - w.from;
        export wide;

        // "anything with an area"
        HasArea: { area: Float64, .. };
        Circle: { r: Float64, area: r * r * 3.0 };
        Square: { side: Float64, area: side * side };
        measure: { shape: HasArea, is: shape.area * 2.0 };
        m1: { shape: { r: 1.0, ..Circle }, ..measure }.is;
        m2: { shape: { side: 2.0, ..Square }, ..measure }.is;
        export m1; export m2;

        // brands
        metres: here;
        feet: here;
        Metres: { brand: metres, value: Float64 };
        Feet: { brand: feet, value: Float64 };
        climb: { by: Metres, is: by.value * 2.0 };
        up: { by: { value: 3.0, ..Metres }, ..climb }.is;
        export up;
    }
    #[test]
    fn types() {
        let mut g = Warmer::new(WarmerInputs { t: 20.0, by: 1.5 }).unwrap();
        assert_eq!(*g.settle().is(), 21.5);
        assert!(Warmer::new(WarmerInputs { t: -300.0, by: 0.0 }).is_err());
        let mut c = Clamp::new(ClampInputs { n: 300 });
        assert_eq!(*c.settle().is(), 127);
        c.set_n(-5);
        assert_eq!(*c.settle().is(), -5);
        let mut s = Shift::new(ShiftInputs { p: Point { x: 1, y: 2 }, by: 10 });
        assert_eq!(*s.settle().is(), Point { x: 11, y: 2 });
        assert_eq!((WIDE, M1, M2, UP), (4, 6.0, 8.0, 6.0));
    }
}

mod library {
    graph::graph! {
        // 8. the library: `of` and `is`
        xs: [3, 1, 2];
        n: { of: xs, ..len }.is;
        low: { of: [4, 9], ..min }.is;
        doubled: { of: [xs, { x: _, is: x * 2 }], ..map }.is;
        sum: { of: [xs, 0, { acc: _, x: _, is: acc + x }], ..fold }.is;
        big: { of: [xs, { x: _, is: x > 1 }], ..filter }.is;
        bigs: { of: big, ..len }.is;
        d0: doubled.0;
        sorted: { of: xs, ..list.sort }.is;
        s0: sorted.0;
        export n; export low; export sum; export bigs; export d0; export s0;

        words: { line: Str,
            parts: { of: [{ of: line, ..text.trim }.is, " "], ..text.split }.is,
            count: { of: parts, ..len }.is,
            shout: { of: { of: [{ of: parts, ..list.reverse }.is, " "], ..text.join }.is, ..text.upper }.is,
        };
        export words as Words;

        line: { of: ["{} of {:?}", 2, "three"], ..format }.is;
        shown: { of: { a: [1, 2], b: "x" }, ..show }.is;
        export line; export shown;

        // a struct's fields, as a list
        fields: { of: { x: 1, y: 2 }, ..entries }.is;
        listed: { of: fields, ..show }.is;
        export listed;
    }
    #[test]
    fn library() {
        assert_eq!((N, LOW, SUM, BIGS, D0, S0), (3, 4, 6, 2, 6, 1));
        let mut g = Words::new(WordsInputs { line: "  a bc d ".into() });
        let s = g.settle();
        assert_eq!((*s.count(), s.shout().as_str()), (3, "D BC A"));
        assert_eq!((LINE, SHOWN), ("2 of \"three\"", "{ a: [1, 2], b: \"x\" }"));
        assert_eq!(LISTED, "[[.x, 1], [.y, 2]]");
    }
}

mod known_and_unknown {
    graph::graph! {
        // 9. one of several
        inc: { x: Int32, is: x + 1 };
        dbl: { x: Int32, is: x * 2 };
        Op: { of: [inc, dbl], ..one_of }.is;
        run: { op: Op, n: Int32, is: { of: [Int32, { x: n, ..op }.is], ..wrap }.is };
        export run as Run;

        // looking inside
        trip: { km: Float64, hours: Float64, speed: km / hours, fast: speed > 100.0 };
        steps: trip.graph;
        count: { of: steps, ..len }.is;
        export count;
        kind: { of: (5).type, ..show }.is;
        export kind;
    }
    #[test]
    fn known_and_unknown() {
        let mut g = Run::new(RunInputs { op: Op::Dbl, n: 21 });
        assert_eq!(*g.settle().is(), 42);
        g.set_op(Op::Inc);
        assert_eq!(*g.settle().is(), 22);
        assert_eq!(KIND, "5");
        assert!(COUNT > 3);
    }
}

mod programs {
    graph::graph! {
        // 10. programs and Rust
        scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
        export scale as Scale;

        counter: {
            clicks: { of: Int32, ..Events }.is,
            step: Int32,
            count: { of: [Int64, 0], ..Kept }.is,
            next: { count: { of: [Int64, count + { of: clicks, ..len }.is * step], ..wrap }.is },
            big: next.count > 5,
        };
        export counter as Counter;
    }
    #[test]
    fn programs() {
        let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
        g.settle();
        g.set_a(4.0);
        let s = g.settle();
        assert!(s.double_changed() && !s.triple_changed());
        assert_eq!(*s.double(), 8.0);

        let mut c = Counter::new(CounterInputs { step: 2 });
        c.push_clicks(1);
        c.push_clicks(1);
        assert_eq!(*c.settle().count(), 4);
        c.push_clicks(1);
        let s = c.settle();
        assert_eq!((*s.count(), *s.big()), (6, true));
    }
}
