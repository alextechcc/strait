//! Fields given a few at a time, `match` on ranges, `repr`, text and list fields, Rust
//! types for sets, structs as types, sameness, and structs as values. Rewritten from the
//! earlier notation test for test, keeping each test's intent; where the book changed what a
//! program means, or has no counterpart for something, the comment says so.

use crate::book_support as book_support;
use book_support::*;

fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string()
}

#[track_caller]
fn makes_rust(src: &str, name: &str) {
    let code = expand(src);
    assert!(!code.contains("compile_error"), "{code}");
    assert!(!code.contains(&format!("`{name}`: E-")), "{code}");
}

// ---------------------------------------------------------------- a few at a time, and ranges

/// Was `plus: { a: _, b: _, is: a + b }`. In the book `a + b` needs both sides known to
/// have `add` (section 9), which `_` is not, so the fields say they are numbers.
const PARTIAL: &str = "plus: { a: Rational, b: Rational, value: a + b };
inc: plus: { a: 1 };  // one field given: still waits for `b`
dbl: { x: Rational, value: x * 2 };
ten: (dbl: { x: (inc: { b: 4 }).value }).value;
six: [1, 2, 3].sum;
size: { x: Int32, value: match x { > 10 => \"big\", _: > 3: <= 10 => \"medium\", _ => \"small\" } };";

#[test]
fn fields_a_few_at_a_time_and_ranges_while_compiling() {
    shows(PARTIAL, "ten", "10");
    shows(PARTIAL, "six", "6");
    let size = |x: i32, w: &str| {
        shows(
            &format!("{PARTIAL}r: (size: {{ x: {x} }}).value;"),
            "r",
            &format!("\"{w}\""),
        )
    };
    size(11, "big");
    size(4, "medium");
    size(0, "small");
}

mod partial {
    graph::graph! {
        triple: { xs: [Int16; _], value: [x * 3 for x in xs] };
        size: { x: Int32, value: match x { > 10 => "big", _: > 3: <= 10 => "medium", _ => "small" } };
        size.build.visible: true;
        triple.build.visible: true;
    }
}

#[test]
fn fields_a_few_at_a_time_and_ranges() {
    use partial::*;
    let g = Triple::new(TripleInputs {
        xs: vec![1, 2].into(),
    });
    assert_eq!(g.value().as_slice(), [3, 6]);
    let mut s = Size::new(SizeInputs { x: 11 });
    assert_eq!(s.value(), "big");
    s.set_x(4);
    assert_eq!(s.value(), "medium");
    s.set_x(0);
    assert_eq!(s.value(), "small");
}

// ---------------------------------------------------------------- show

/// Was tags that carry a value (`tag Circle { r: F64 }`), which the book does not have:
/// a choice is made of structs with a field that tells them apart (section 6). `show` is
/// now `repr` (Rust's `Debug`) and `display` (Rust's `Display`), and a struct has neither
/// until it gives them (section 10), so each shape gives a `repr`. `Some` is gone
/// (`F64 | None`).
const SHAPES: &str = "Circle: { kind: \"circle\", r: F64, area: r * r * 3.0,
    repr: (format: { text: \"Circle {}\", with: [r] }).value };
Square: { kind: \"square\", side: F64, area: side * side,
    repr: (format: { text: \"Square {}\", with: [side] }).value };
Shape: Circle | Square;
about: { s: Shape, area: s.area,
    debug: (format: { text: \"{:?} has area {}\", with: [s, area] }).value };
known: [1, \"x\", 5 / 2].repr;";

#[test]
fn show_of_known_values() {
    shows(
        "known: [1, \"x\", 5 / 2].repr;",
        "known",
        "\"[1, \\\"x\\\", 2.5]\"",
    );
    let shapes = "Square: { kind: \"square\", side: F64, area: side * side,\n\
                      repr: (format: { text: \"Square {}\", with: [side] }).value };\n\
                  s: Square: { side: 2f64 };\n\
                  debug: (format: { text: \"{:?} has area {}\", with: [s, s.area] }).value;\n";
    shows(shapes, "debug", "\"Square 2 has area 4\"");
}

#[test]
fn show_while_compiling() {
    holds(
        &format!("{SHAPES}ok: (about: {{ s: Square: {{ side: 2f64 }} }}).area == 4f64;"),
        "ok",
    );
    holds(
        &format!("{SHAPES}ok: (about: {{ s: Circle: {{ r: 1f64 }} }}).area == 3f64;"),
        "ok",
    );
    shows(
        &format!("{SHAPES}r: (about: {{ s: Square: {{ side: 2f64 }} }}).debug;"),
        "r",
        "\"Square 2 has area 4\"",
    );
}

#[test]
#[ignore = "not built: `show` and `format` of values that arrive from Rust, given to Rust"]
fn tags_and_show() {
    makes_rust(SHAPES, "about");
    makes_rust(
        "shown: { o: F64 | None, so: (format: { text: \"{:?}\", with: [o] }).value };",
        "shown",
    );
    // Run: a Square of side 2 gives area 4 and "Square 2 has area 4"; a Circle of r 1
    // gives area 3; `o: Some(1.5)` is written as the float, `None` as `None`.
}

// ---------------------------------------------------------------- text

/// Inside `join: { parts: … }` the name `parts` would be that field itself (section 3), so
/// the split text is called `pieces`.
/// Was `text.split`, `text.join`, `text.trim`, `text.upper`, `text.parse_int`,
/// `text.parse_float`, `text.replace` and `text.chars`; now the fields and structs of
/// section 10 (`split`, `join`, `.trim`, `.upper`, `.int`, `.f64`, `replace`, `.chars`).
/// `text.contains`, `text.find`, `text.substring`, `text.starts_with` and
/// `text.ends_with` have no counterpart in the book and are not checked.
// `sep` is known not to be empty: `split` and `replace` are `never` for an empty separator,
// so a separator that may be empty does not build (review round 1, #10).
const TEXT: &str = "t: { s: Str, sep: Str: r\"(?s).+\",
    pieces:  (split: { text: s, by: sep }).parts,
    joined:  (join: { parts: pieces, by: \"+\" }).text,
    shout:   s.trim.upper,
    n:       s.trim.int,
    f:       s.f64,
    before:  s < sep,
    swapped: (replace: { text: s, this: sep, with: \"/\" }).text_after,
    letters: s.chars.len,
};";

#[test]
fn text_fields_of_known_texts() {
    let src = "s: \"a,b,c\";\nsep: \",\";\n\
               pieces: (split: { text: s, by: sep }).parts;\n\
               joined: (join: { parts: pieces, by: \"+\" }).text;\n\
               shout: s.trim.upper;\nn: s.trim.int;\nm: \" 12 \".trim.int;\nbefore: s < sep;\n\
               swapped: (replace: { text: s, this: sep, with: \"/\" }).text_after;\n\
               letters: s.chars.len;\nlt: \"a\" < \"b\";\n";
    shows(src, "pieces", "[\"a\", \"b\", \"c\"]");
    shows(src, "joined", "\"a+b+c\"");
    shows(src, "shout", "\"A,B,C\"");
    shows(src, "n", "NotANumber");
    shows(src, "m", "12");
    shows(src, "before", "false");
    shows(src, "swapped", "\"a/b/c\"");
    shows(src, "letters", "5");
    shows(src, "lt", "true");
}

#[test]
fn text_fields_while_compiling() {
    let src = format!("{TEXT}r: t: {{ s: \"a,b,c\", sep: \",\" }};");
    shows(&src, "r.pieces", "[\"a\", \"b\", \"c\"]");
    shows(&src, "r.joined", "\"a+b+c\"");
    shows(&src, "r.shout", "\"A,B,C\"");
    shows(&src, "r.n", "NotANumber");
    shows(&src, "r.f", "NotANumber");
    shows(&src, "r.before", "false");
    shows(&src, "r.swapped", "\"a/b/c\"");
    shows(&src, "r.letters", "5");
    let src = format!("{TEXT}r: t: {{ s: \" 12 \", sep: \",\" }};");
    shows(&src, "r.n", "12");
    shows("lt: \"a\" < \"b\";", "lt", "true");
}

#[test]
fn text_functions() {
    makes_rust(TEXT, "t");
    // Run: s "a,b,c", sep "," gives parts ["a", "b", "c"], joined "a+b+c", upper "A,B,C",
    // n and f NotANumber, before false, swapped "a/b/c", letters 5; s " 12 " gives n 12.
}

// ---------------------------------------------------------------- lists

/// Was `list.any`, `list.all`, `list.count`, `list.find`, `list.first`, `list.take`,
/// `list.drop`, `list.reverse`, `list.zip` and `list.zip_with`; in the book these are `for`
/// (section 7), parts of a list (section 4) and `.reversed` (section 10).
const LISTS: &str = "l: { xs: [Int32; _], ys: [Str; _], n: UInt8,
    any_big: [x for x: > 2 in xs].len > 0,
    all_big: [x for x: <= 2 in xs].len == 0,
    count:   [x for x: > 1 in xs].len,
    found:   match [x for x: > 1 in xs] { [] => None, [f, ..rest] => f },
    first_y: match ys { [] => None, [f, ..rest] => f },
    take:    xs[..n],
    drop:    xs[n..xs.len],
    reverse: xs.reversed,
    zip:     [[xs[i], ys[i]] for i in 0..ys.len],
    labels:  [(format: { text: \"{}{}\", with: [xs[i], ys[i]] }).value for i in 0..ys.len],
};";

#[test]
fn list_fields_while_compiling() {
    let src = format!("{LISTS}r: l: {{ xs: [1, 2, 3], ys: [\"a\", \"b\"], n: 2 }};");
    shows(&src, "r.any_big", "true");
    shows(&src, "r.all_big", "false");
    shows(&src, "r.count", "2");
    shows(&src, "r.found", "2");
    shows(&src, "r.first_y", "\"a\"");
    shows(&src, "r.take", "[1, 2]");
    shows(&src, "r.drop", "[3]");
    shows(&src, "r.reverse", "[3, 2, 1]");
    shows(&src, "r.zip", "[[1, \"a\"], [2, \"b\"]]");
    shows(&src, "r.labels", "[\"1a\", \"2b\"]");
}

#[test]
fn list_fields_of_known_lists() {
    let src = "xs: [1, 2, 3];\nys: [\"a\", \"b\"];\n\
               any_big: [x for x: > 2 in xs].len > 0;\n\
               count: [x for x: > 1 in xs].len;\n\
               take: xs[..2];\nreverse: xs.reversed;\n\
               zip: [[xs[i], ys[i]] for i in 0..ys.len];\n";
    shows(src, "any_big", "true");
    shows(src, "count", "2");
    shows(src, "take", "[1, 2]");
    shows(src, "reverse", "[3, 2, 1]");
    shows(src, "zip", "[[1, \"a\"], [2, \"b\"]]");
}

/// Was `list.sum`, `list.sort`, `list.sort_by`, `list.try_map` with a failure tag that
/// carries a value, and `list.take`. Now `.sum`, `.sorted`, sorting by a key with pairs
/// (section 10), and a `match` on the members that fail; a tag carries no value, so the
/// failure is a struct naming the first member that failed.
const MORE: &str = "Negative: id;
m: { xs: [Int32; _], fs: [F64; _], names: [Str; _],
    int_total:    xs.sum,
    total:        fs.sum,
    in_order:     xs.sorted,
    by_key:       [x for [_, x] in [[-x, x] for x in xs].sorted],
    sorted_names: names.sorted,
    all_ok:       match [x for x: < 0 in xs] { [] => xs, [bad, ..rest] => { failed: Negative, value: bad } },
};
";

#[test]
fn sums_sorts_and_collects_while_compiling() {
    shows(
        "smallest_two: [3, 1, 2].sorted[..2].sum;",
        "smallest_two",
        "3",
    );
    let src = "xs: [3, 1, 2];\nsorted: xs.sorted;\nby_key: [x for [_, x] in [[-x, x] for x in xs].sorted];\n\
               names: [\"b\", \"a\"].sorted;\nfs: [0.5f64, 0.25f64].sum;\n";
    shows(src, "sorted", "[1, 2, 3]");
    shows(src, "by_key", "[3, 2, 1]");
    shows(src, "names", "[\"a\", \"b\"]");
    holds(&format!("{src}ok: fs == 0.75f64;"), "ok");
}

#[test]
#[ignore = "not built: `m` is checked for lists in sets of many lists (sorting, and taking apart such a list)"]
fn sums_sorts_and_collects() {
    let src = format!(
        "{MORE}r: m: {{ xs: [3, 1, 2], fs: [0.5f64, 0.25f64], names: [\"b\", \"a\"] }};"
    );
    shows(&src, "r.int_total", "6");
    shows(&src, "r.in_order", "[1, 2, 3]");
    shows(&src, "r.all_ok", "[3, 1, 2]");
    let src = format!("{MORE}r: (m: {{ xs: [1, -5, -6], fs: [], names: [] }}).all_ok.value;");
    shows(&src, "r", "-5");
}

// ---------------------------------------------------------------- Rust types for sets

/// Was `#[rust(Point)] tag Point { … }`, `#[rust(Axis)]` and `#[rust(Item)]`: Rust types
/// that already exist, standing for a set. The book's way is `Name.build.rust: "path";` with a
/// store (section 12; `book_rust.rs` checks a store of the user's own). Tags that carry a
/// value are gone. `include "file" as geo;` is checked below.
#[test]
fn a_file_included_as_a_name_is_one_struct() {
    let src =
        "include \"tests/geometry.graph\" as geo;\ntwelve: (geo.area: { w: 2, h: 6 }).value;\n\
               sixteen: (geo.perimeter: { w: 2, h: 6 }).value;\n";
    shows(src, "twelve", "12");
    shows(src, "sixteen", "16");
    makes_rust(src, "twelve");
}

#[test]
fn a_file_included_adds_its_statements() {
    shows(
        "include \"tests/geometry.graph\";\nr: (area: { w: 3, h: 4 }).value;",
        "r",
        "12",
    );
    // a file that is not there does not build
    does_not_build("include \"tests/nowhere.graph\";");
}

/// The sum of a list that may be empty (OPEN_QUESTIONS 42, decided (a)): `[].sum` is `0`, the
/// empty list's (`List`'s `0 => 0`), while compiling as in the Rust made; a list with members
/// adds them.
const TOTALS: &str = "totals: { xs: [Int32; _], total: xs.sum };";

const FTOTALS: &str = "ftotals: { xs: [F64; _], total: xs.sum };";

mod ftotals {
    graph::graph! {
        ftotals: { xs: [F64; _], total: xs.sum };
        ftotals.build.visible: true;
    }
}

mod totals {
    graph::graph! {
        totals: { xs: [Int32; _], total: xs.sum };
        totals.build.visible: true;
    }
}

#[test]
fn the_sum_of_a_list_that_may_be_empty_agrees() {
    for xs in [vec![], vec![4], vec![3, -1, 9]] {
        let written = format!("{xs:?}");
        let evaluated = value(&format!("{TOTALS}\nr: (totals: {{ xs: {written} }}).total;"), "r");
        let run = totals::Totals::new(totals::TotalsInputs { xs: xs.clone().into() }).total();
        assert_eq!(evaluated, run.to_string(), "{written}");
    }
    // a sum of `F64`s is an `F64`, `-(0f64)` when the list is empty (`float_zero`): the Rust
    // made is `f64`, and its `sum` starts from `-0.0` too
    let ftotal: f64 = ftotals::Ftotals::new(ftotals::FtotalsInputs { xs: vec![].into() }).total();
    assert_eq!(ftotal.to_bits(), (-0f64).to_bits());
    shows("z: 2.5f64.zero;", "z", "-(0f64)");
    for xs in [vec![2.5], vec![0.1, 0.2]] {
        let written = format!("[{}]", xs.iter().map(|x| format!("{x}f64")).collect::<Vec<_>>().join(", "));
        let evaluated = value(&format!("{FTOTALS}\nr: (ftotals: {{ xs: {written} }}).total;"), "r");
        let run = ftotals::Ftotals::new(ftotals::FtotalsInputs { xs: xs.clone().into() }).total();
        assert_eq!(evaluated, format!("{run:?}f64"), "{written}");
    }
    shows("e: [].sum;", "e", "0");
    shows("e: [x * x for x in [1, 2, 3]][3..].sum;", "e", "0");
}

mod included {
    graph::graph! {
        include "tests/geometry.graph" as geo;
        twelve: (geo.area: { w: 2, h: 6 }).value;
        twelve.build.visible: true;
    }
}

#[test]
fn an_included_file_through_graph() {
    assert_eq!(included::twelve, 12);
}

mod bound_types {
    use graph::graph_std::{FromKnown, Known, Store};

    /// The user's own Rust type for a point.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Point {
        pub x: f64,
        pub y: f64,
    }

    impl Store for Point {
        type Look<'a> = PointLook<'a>;
        type Parts = PointParts;
        fn look(&self) -> PointLook<'_> {
            PointLook {
                x: self.x,
                y: self.y,
            }
        }
        fn make(p: PointParts) -> Self {
            Point { x: p.x, y: p.y }
        }
        fn from_look(l: PointLook<'_>) -> Self {
            Point { x: l.x, y: l.y }
        }
    }

    impl<K: Known<Data = PointParts>> FromKnown<K> for Point {
        const VALUE: Self = Point {
            x: K::DATA.x,
            y: K::DATA.y,
        };
    }

    graph::graph! {
        Point: { x: F64, y: F64 };
        Point.build.rust: "crate::library::bound_types::Point"; Point.build.visible: true;
        across: { dx: 1.0, dy: 0.0 };
        along: { p: Point, up: Bool, value: match up {
            true => p.y,
            _    => p.x * across.dx,
        } };
        along.build.visible: true;
    }
}

#[test]
fn a_rust_type_keeps_a_set() {
    use bound_types::*;
    let mut g = Along::new(AlongInputs {
        p: Point { x: 1.0, y: 2.0 },
        up: true,
    });
    assert_eq!(g.value(), 2.0);
    g.set_up(false);
    assert_eq!(g.value(), 1.0);
}

// ---------------------------------------------------------------- types are sets of data

/// Was `{ value: 7, ..Above5 }` (`..` filled in fields); now `Above5: { value: 7 }` (`:`
/// narrows; `..` copies, section 3). `{:?}` reads a `repr`, which `Above5` now gives. `saturate` and `to_float64` are replaced by a `match`
/// and `0f64`.
const ABOVE: &str = "Above5: { value: Int32: > 5, repr: (format: { text: \"Above5 {}\", with: [^value] }).value };
seven: Above5: { value: 7 };
seven_is_its_type: match seven { Above5 => true, _ => false };
shown: (format: { text: \"{:?}\", with: [seven] }).value;
HasArea: { area: F64 };
Circle: { r: F64: > 0.0, area: r * r * 3.0 };
Square: { side: F64: > 0.0, area: side * side };
measure: { shape: HasArea, value: shape.area };
total: (measure: { shape: Circle: { r: 2f64 } }).value + (measure: { shape: Square: { side: 3f64 } }).value;
above: { lo: Int32, value: { value: Int32: > lo } };
Above10: (above: { lo: 10 }).value;
eleven: (Above10: { value: 11 }).value;";

#[test]
fn types_are_data_while_compiling() {
    shows(ABOVE, "seven_is_its_type", "true");
    shows(ABOVE, "shown", "\"Above5 7\"");
    holds(&format!("{ABOVE}ok: total == 21f64;"), "ok");
    shows(ABOVE, "eleven", "11");
}

mod data_types {
    graph::graph! {
        Above5: { value: Int32: > 5 };
        // a value from Rust is tested when it is given, and what its set says is then known
        again: { p: Above5, value: (Above5: { value: p.value }).value };
        // a value not known to meet the condition is tested first
        moved: { p: Above5, d: Int8, n: p.value + d,
            value: Int32: match n { m: Int32: > 5 => m, _ => p.value } };
        Above5.build.visible: true;
        again.build.visible: true;
        moved.build.visible: true;
    }
}

#[test]
fn types_are_data() {
    use data_types::*;
    // `p: Above5` says more than the Rust struct `Above5` (`value > 5`): its type is made by
    // its `new`, which tests it
    assert!(
        P::new(Above5 { value: 3 }).is_err(),
        "3 is not above 5: refused when given"
    );
    assert!(P::new(Above5 { value: 6 }).is_ok());
    let g = Again::new(AgainInputs {
        p: P::new(Above5 { value: 9 }).unwrap(),
    });
    assert_eq!(g.value(), 9);
    let mut g = Moved::new(MovedInputs {
        p: P::new(Above5 { value: 9 }).unwrap(),
        d: 1,
    });
    assert_eq!(g.value(), 10);
    g.set_d(-9);
    assert_eq!(
        g.value(),
        9,
        "0 is not above 5, so the old value stays"
    );
}

mod struct_output {
    graph::graph! {
        Above5: { value: Int32: > 5 };
        again: { p: Above5, value: Above5: { value: p.value } };
        Above5.build.visible: true;
        again.build.visible: true;
    }
}

#[test]
fn a_struct_output_is_its_store() {
    use struct_output::*;
    let g = Again::new(AgainInputs {
        p: P::new(Above5 { value: 9 }).unwrap(),
    });
    // a listed field that holds a struct is one output, of its store's type, lent
    assert_eq!(g.value(), &Above5 { value: 9 });
}

mod pick {
    graph::graph! {
        HasArea: { area: F64 };
        Circle: { r: F64: > 0.0, area: r * r * 3.0 };
        Square: { side: F64: > 0.0, area: side * side };
        measure: { shape: HasArea, value: shape.area };
        pick: { big: Bool, size: F64, value: match size {
            s: > 0.0 => match big {
                true => (measure: { shape: Circle: { r: s } }).value,
                _    => (measure: { shape: Square: { side: s } }).value,
            },
            _ => 0f64,
        } };
        pick.build.visible: true;
    }
}

#[test]
fn pick_a_shape_at_run_time() {
    let mut g = pick::Pick::new(pick::PickInputs {
        big: true,
        size: 2.0,
    });
    assert_eq!(g.value(), 12.0);
    g.set_big(false);
    assert_eq!(g.value(), 4.0);
}

#[test]
fn a_value_that_is_not_of_its_type_does_not_build() {
    // was E-REFUTED where written; now the value is empty and fails where it is needed
    fails(
        "Above5: { value: Int32: > 5 };\nx: (Above5: { value: 3 }).value;",
        "x",
    );
    // an output that may be empty: `new` tests `n` where Rust gives it (rule 4)
    let code = expand("Above5: { value: Int32: > 5 };\nf: { n: Int32, value: (Above5: { value: n }).value };\nf.build.visible: true;");
    assert!(
        code.contains("pub const fn new (inputs : FInputs) -> Result < Self , Refusal >"),
        "{code}"
    );
}

// ---------------------------------------------------------------- everything has a type

/// Rust's rule makes `Int8 =>` a test (section 5).
#[test]
fn types_are_sets_to_match_on() {
    shows(
        "fits: match 5 { Int8 => true, _ => false };",
        "fits",
        "true",
    );
    shows(
        "too_big: match 500 { Int8 => true, _ => false };",
        "too_big",
        "false",
    );
}

mod everything_has_a_type {
    graph::graph! {
        f: { n: Int32, small: match n { Int8 => true, _ => false } };
        f.build.visible: true;
    }
}

#[test]
fn types_are_sets_to_match_on_at_run_time() {
    let mut g = everything_has_a_type::F::new(everything_has_a_type::FInputs { n: 300 });
    assert!(!g.small());
    g.set_n(3);
    assert!(g.small());
}

// ---------------------------------------------------------------- sameness

/// Was `{ of: [f, g], ..same }.is`; now `(same: { a: f, b: g }).value` (section 10). The
/// structs have `Rational` fields where they had `_` (section 9).
const SAME: &str = "f: { x: Rational, value: x + 1 }; g: { x: Rational, value: x + 1 };
h: { x: Rational, value: x + 2 }; r: { y: Rational, value: y + 1 };
twice:     (same: { a: f, b: g }).value;
different: (same: { a: f, b: h }).value;
in_place:  (same: { a: { x: Rational, value: x + 1 }, b: { x: Rational, value: x + 1 } }).value;
renamed:   (same: { a: f, b: r }).value;
two: 2; deux: 2;
through_names: (same: { a: { x: Rational, value: x * two }, b: { x: Rational, value: x * deux } }).value;
A: { value: Int: > 5 }; B: { value: Int: > 5 };
one_type: (same: { a: A: { value: 7 }, b: B: { value: 7 } }).value;
metres: id; feet: id;
M: { brand: metres, value: _ }; F: { brand: feet, value: _ };
branded: (same: { a: M: { value: 1 }, b: F: { value: 1 } }).value;";

#[test]
#[ignore = "unclear: `same` compares two values field by field (section 10); whether two struct definitions with fields not known (`f`, `g`) are the same, as section 4's \"two things with the same definition are the same thing\" says, is not said for `same`"]
fn a_struct_is_its_definition() {
    for n in ["twice", "in_place", "through_names"] {
        shows(SAME, n, "true");
    }
    for n in ["different", "renamed"] {
        shows(SAME, n, "false");
    }
}

#[test]
fn known_structs_are_the_same_field_by_field() {
    shows(SAME, "one_type", "true");
    shows(SAME, "branded", "false");
}

// ---------------------------------------------------------------- structs are values

/// Was `Op: { of: [inc, dbl], ..one_of }.is`. A choice of structs is told apart by a field
/// that differs (section 6), so each has a `kind`.
const OPS: &str = "inc: { kind: \"inc\", x: Int32, value: x + 1 };
dbl: { kind: \"dbl\", x: Int32, value: x * 2 };
dec: { kind: \"dec\", x: Int32, value: x - 1 };
Op: inc | dbl;
run: { op: Op, n: Int32, value: (op: { x: n }).value };
pick: { b: Bool, value: match b { true => inc, _ => dbl } };
at: { i: UInt8, n: Int32, value: match i {
    0 => (inc: { x: n }).value,
    1 => (dbl: { x: n }).value,
    2 => (dec: { x: n }).value,
    _ => n,
} };
metres: id; feet: id;
MetresOf: { brand: metres, value: F64 };
FeetOf: { brand: feet, value: F64 };
in_metres: { metric: Bool, x: F64,
    q: match metric { true => MetresOf: { value: x }, _ => FeetOf: { value: x } },
    value: match q.brand { == metres => q.value, _ => q.value * 0.5 },
};";

#[test]
fn stored_as_which_of_them_while_compiling() {
    shows(
        &format!("{OPS}r: (run: {{ op: inc, n: 5 }}).value;"),
        "r",
        "6",
    );
    shows(
        &format!("{OPS}r: (run: {{ op: dbl, n: 5 }}).value;"),
        "r",
        "10",
    );
    shows(&format!("{OPS}r: (at: {{ i: 2, n: 5 }}).value;"), "r", "4");
    shows(
        &format!("{OPS}r: (at: {{ i: 1, n: 5 }}).value;"),
        "r",
        "10",
    );
    holds(
        &format!("{OPS}ok: (in_metres: {{ metric: true, x: 3f64 }}).value == 3f64;"),
        "ok",
    );
    holds(
        &format!("{OPS}ok: (in_metres: {{ metric: false, x: 3f64 }}).value == 1.5f64;"),
        "ok",
    );
}

mod structs_are_values {
    graph::graph! {
        inc: { kind: "inc", x: Int32, value: x + 1 };
        dbl: { kind: "dbl", x: Int32, value: x * 2 };
        Op: inc | dbl;
        run: { op: Op, out: op.value };
        dbl.build.visible: true;
        inc.build.visible: true;
        Op.build.visible: true;
        run.build.visible: true;
    }
}

#[test]
fn stored_as_which_of_them() {
    use structs_are_values::*;
    // `run` reads the `value` of the struct given, whose `x` comes with it (the earlier
    // test gave `x` separately, to a struct that was only behaviour)
    let mut g = Run::new(RunInputs {
        op: Op::Inc(Inc { x: 5 }),
    });
    assert_eq!(g.out(), 6);
    g.set_op(Op::Dbl(Dbl { x: 5 }));
    assert_eq!(g.out(), 10);
}

#[test]
#[ignore = "not built: an output that is one of several structs (`pick`), a choice of structs made as the program runs (`at`, `in_metres`), and kept fields that hold a struct (`machine`)"]
fn structs_as_outputs_and_kept_state() {
    makes_rust(OPS, "pick");
    makes_rust(OPS, "at");
    makes_rust(OPS, "in_metres");
    // Run: pick b true gives Inc, false Dbl; at i 2, n 5 gives 4, i 1 gives 10; in_metres
    // metric true, x 3.0 gives 3.0, metric false 1.5. `machine` kept the `Op` chosen last:
    // with `n` 7 after choosing Dbl, `out` is 14.
}

// ---------------------------------------------------------------- sets of numbers in Rust

mod number_sets {
    graph::graph! {
        Gap:  Int: ((>= 1: <= 3) | (>= 7: <= 9));
        Even: Int: % 2 == 0;
        check: { d: Int32, gap: d is Gap, even: d is Even, not_three: d is (Int: != 3) };
        check.build.visible: true;
    }
}

/// A set of several ranges, a step of remainders and a gap are tested in Rust as the
/// compiler reads them (`matches!(d, 1..=3 | 7..=9)`, `d % 2 == 0`).
#[test]
fn sets_of_numbers_are_tested_in_rust() {
    for d in -12..=12 {
        let g = number_sets::Check::new(number_sets::CheckInputs { d });
        assert_eq!(g.gap(), (1..=3).contains(&d) || (7..=9).contains(&d), "{d}");
        assert_eq!(g.even(), d % 2 == 0, "{d}");
        assert_eq!(g.not_three(), d != 3, "{d}");
    }
}

// ---------------------------------------------------------------- checked types

mod checked_by_type {
    graph::graph! {
        span: Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi, width: hi - lo };
        span.build.visible: true;
    }
}

/// A `Checked` struct type (the prelude's `Checked` says its `valid_if` is `true`) refuses,
/// at Rust's door, the inputs that make it `false`.
#[test]
fn a_type_is_checked_at_the_door() {
    let g = checked_by_type::Span::new(checked_by_type::SpanInputs { lo: 2, hi: 9 }).expect("2 <= 9");
    assert_eq!(g.width(), 7);
    assert!(checked_by_type::Span::new(checked_by_type::SpanInputs { lo: 9, hi: 2 }).is_err());
}
