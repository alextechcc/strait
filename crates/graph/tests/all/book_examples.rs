//! The examples of the book (`book/src`, an mdBook), as the book writes them now, building.
//! This file takes the place of `book.rs`, which held the book's examples in the earlier
//! notation. The test names keep the book's old section numbers (`s5_…` is the chapter
//! Match); `book/src/section-numbers.md` maps them to pages.
//!
//! Each test is one code block of the book (or the blocks of a section that build on each
//! other), compiled with `compile_book`, with the results its comments give. Where an
//! example makes Rust items (section 12, and the structs Rust runs of sections 5 and 6), it
//! is also run through `graph!`. What the conformance tests (`crates/graph-compiler/tests/
//! sections/`, one module per section) check claim by claim is not checked again
//! here: this file is about the examples themselves building.

use crate::book_support as book_support;
use book_support::*;

// ---------------------------------------------------------------- 2. Basic syntax

#[test]
fn s2_statements() {
    let src = "answer:   42;\ngreeting: \"hello\";\nratio:    1 / 3;           // exact: one third, not 0.333…\n";
    shows(src, "answer", "42");
    shows(src, "greeting", "\"hello\"");
    shows(&format!("{src}three: ratio * 3;"), "three", "1");
    // value first
    shows(&format!("{src}after: answer + 1;"), "after", "43");
}

/// Numbers, text and Bools: the sets of numbers, which never round, and Rust's floats.
#[test]
fn s2_numbers_and_floats() {
    let sets = "a: 1.5 is Float64;          // true: 1.5 is 3 / 2\n\
                b: 0.1 is Float64;          // false: one tenth is no binary fraction\n\
                c: 0.1 is Decimal;          // true\n\
                d: 0.375.binary;            // { exponent: -3, significand: 3 }\n";
    shows(sets, "a", "true");
    shows(sets, "b", "false");
    shows(sets, "c", "true");
    shows(sets, "d", "{ exponent: -3, significand: 3 }");
    let floats = "sum:   0.1f64 + 0.2f64;     // 0.30000000000000004f64\n\
                  same:  0.1f64 == 0.1;       // false: comparisons are exact\n\
                  inf:   (1f64 / 0f64).holds; // Infinity\n\
                  mixed: 1.5f32 + 1.5f64;     // 3f64: an F32 beside an F64 is an F64\n\
                  shown: 0.1f64.display;      // \"0.1\", as Rust's `{}`\n";
    shows(floats, "sum", "0.30000000000000004f64");
    shows(floats, "same", "false");
    shows(floats, "inf", "Infinity");
    shows(floats, "mixed", "3f64");
    shows(floats, "shown", "\"0.1\"");
    // the money example: exact, then rounded where the program means it
    shows("t: round[{ number: 19.99 * 1.08, to: Places: { places: 2 }, ties: TiesToEven }];", "t", "21.59");
    shows("x: (1 / 3 * 3).f64;", "x", "1f64");
}

#[test]
fn s2_patterns() {
    let src = "Small: 1 | 2 | 3;\nAdult: Int: >= 18;\nTeen:  Int: >= 13: < 20;\n\n\
               primes: [2, 3, 5, 7];\nPrime: in primes;          // the same set as 2 | 3 | 5 | 7\n\
               Digit: in 0..=9;           // the whole numbers 0 to 9\n\n\
               Word:   Str: r\"[a-z]+\";    // the texts made only of a to z\n";
    builds(src);
    // Rust's rule: a bare name of the top level in an arm is a test
    let m = |e: &str| format!("{src}r: match {e};");
    shows(&m("2 { Small => true, _ => false }"), "r", "true");
    shows(&m("9 { Small => true, _ => false }"), "r", "false");
    shows(&m("5 { Prime => true, _ => false }"), "r", "true");
    shows(&m("15 { Teen => true, _ => false }"), "r", "true");
    shows(&m("40 { Adult => true, _ => false }"), "r", "true");
    shows(&m("\"abc\" { Word => true, _ => false }"), "r", "true");
    shows(&m("\"aBc\" { Word => true, _ => false }"), "r", "false");
    shows(&m("9 { Digit => true, _ => false }"), "r", "true");
    shows(&m("10 { Digit => true, _ => false }"), "r", "false");
}

/// Basic syntax, "Names": a quoted name, and a word of the language before a statement's `:`.
#[test]
fn s2_names() {
    let src = "row:   { \"data-row\": \"4\", \"title\": \"Home\" };\n\
               key:   row.\"data-row\";  // \"4\"\n\
               title: row.title;       // \"Home\": \"title\" is title\n\
               label: { for: \"email\", text: \"Your email\" };\n\
               which: label.for;  // \"email\"\n";
    shows(src, "key", "\"4\"");
    shows(src, "title", "\"Home\"");
    shows(src, "which", "\"email\"");
}

// ---------------------------------------------------------------- 3. Narrowing, combining and copying

#[test]
fn s3_narrowing() {
    let src =
        "a: Int32;\na: > 0;\na: 3;              // a is 3: it is an Int32, above zero, and 3\n";
    shows(src, "a", "3");
    shows(&format!("{src}b: a: Int8;"), "b", "3");
}

#[test]
fn s3_a_set_may_be_empty_a_value_may_not() {
    does_not_build("odd: Int8: > 200;      // does not build: odd has no value\n");
}

#[test]
fn s3_structs() {
    let src = "point: { x: 3, y: 4 };\npx:    point.x;             // 3\n\
               Point: { x: Int32, y: Int32 };\n\
               room:  { w: 3, h: 4, area: w * h };\nroom_area: room.area;   // 12\n\
               T: { a: Int32, b: a, c: a - b };         // b is what a holds, so c is always 0\n";
    shows(src, "px", "3");
    shows(src, "room_area", "12");
    shows(&format!("{src}c: (T: {{ a: 7 }}).c;"), "c", "0");
    does_not_build(&format!("{src}bad: point.colour;"));
}

const ROOM: &str = "\
Point: { x: Int32, y: Int32 };
origin_x: Point: { x: 0 };              // the Points whose x is 0
named:    Point: { name: Str };         // the Points that also have a name
Room:    { w: Int32, h: Int32, area: w * h };
kitchen: Room: { w: 3, h: 4 };
size:    kitchen.area;                   // 12
wide: Room: { w: 10 };                  // still waits for h
hall: wide: { h: 2 };                   // area 20
origin: { x: 0, y: 0 };
above:  { ..origin, y: 5 };              // { x: 0, y: 5 }
room2:  { ..kitchen, w: 5 };             // area 20: the copied area is w * h, with the new w
Room3:  { ..Room, d: Int32, volume: area * d };
";

#[test]
fn s3_combining_and_copying() {
    builds(ROOM);
    shows(ROOM, "size", "12");
    shows(ROOM, "hall.area", "20");
    shows(ROOM, "above", "{ x: 0, y: 5 }");
    shows(ROOM, "room2.area", "20");
    shows(
        &format!("{ROOM}v: (Room3: {{ w: 2, h: 3, d: 4 }}).volume;"),
        "v",
        "24",
    );
    // a struct with an empty field is empty: every field of it fails
    fails(&format!("{ROOM}bad: Room: {{ w: \"wide\" }};"), "bad.w");
    fails(
        &format!("{ROOM}bad: Room: {{ w: \"wide\", h: 2 }};"),
        "bad.h",
    );
    // `..` checks nothing: the copy need not be a Room
    builds(&format!("{ROOM}big: {{ ..kitchen, area: \"big\" }};"));
}

#[test]
fn s3_names_inside_the_copys_braces() {
    let src = "node:  { node: 1, n: 10 };\nmoved: { ..node, n: node.n + 1 };\ninner: moved.node;\n";
    shows(src, "moved.n", "11");
    shows(src, "inner", "1");
}

const SHAPE: &str = "\
number_kinds: [Rational, F32, F64];
NumberKind:   in number_kinds;             // one of the three sets

Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };

Rectangle: Shape: {
    ..Shape,
    width:     number_type,
    height:    number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};
FloatRect: Rectangle: { number_type: == F64 };
my_box:    FloatRect: { width: 1f64, height: 3f64 };
box_area:  my_box.area;                  // 3.0
";

#[test]
#[ignore = "OPEN_QUESTIONS #1: fields that hold sets (`number_type`)"]
fn s3_shape_and_rectangle() {
    shows(SHAPE, "box_area", "3f64");
}

#[test]
#[ignore = "OPEN_QUESTIONS #1: fields that hold sets (`number_type`)"]
fn s3_rectangle_in_pieces() {
    let src = "number_kinds: [Rational, F32, F64];\nNumberKind: in number_kinds;\n\
               Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };\n\
               Rectangle: Shape: { ..Shape, width: number_type, height: number_type };\n\
               Rectangle: { area: width * height };\n\
               Rectangle: { perimeter: width * 2 + height * 2 };\n\
               r: Rectangle: { number_type: == F64, width: 1f64, height: 3f64 };\n";
    shows(src, "r.area", "3f64");
}

#[test]
fn s3_conditions() {
    let src = "Span: { lo: Int32, hi: Int32, lo <= hi: true };\ns:    Span: { lo: 2, hi: 9 };\n\
               Window: { from: Int32: <= to, to: Int32 };\n";
    shows(src, "s.hi", "9");
    fails(&format!("{src}t: Span: {{ lo: 9, hi: 2 }};"), "t");
    shows(
        &format!("{src}w: (Window: {{ from: 1, to: 5 }}).to;"),
        "w",
        "5",
    );
    // "A path narrows the name it starts at"
    let server = "server: { port: Int32, log: { level: 0..=3, to: Str } };\n\
                  server.log.level: 2;\nlevel: server.log.level;  // 2\n";
    shows(server, "level", "2");
    let piece = "server: { port: Int32, log: { level: 0..=3, to: Str } };\n\
                 server: { log: { level: 2 } };\nlevel: server.log.level;\n";
    shows(piece, "level", "2");
    does_not_build("server: { port: Int32, log: { level: 0..=3, to: Str } };\nserver.log.level: 7;\n");
    // a path through `build` says how the name is made, not what its values are: it narrows
    // nothing (the name's settings, `settings.rs`)
    shows("App: { n: Int32 };\nApp.build.memoize: Memoized;\nk: [f for [f, _] in App.fields];\n", "k", "[\"n\"]");
    let p = source("App: { n: Int32 };\nApp.build.memoize: Memoized;\n").evaluate().unwrap();
    assert_eq!(p.settings("App").unwrap(), "{ memoize: Memoized }");
    does_not_build("b: Int32;\nb + 1: 10;\n");
}

#[test]
fn s3_a_struct_with_an_empty_field_is_empty() {
    // section 3: given 300, nothing is both an `Int8` and 300, so the whole struct is `never`
    let src = "S: { n: Int32, small: Int8: n };\n";
    shows(&format!("{src}x: (S: {{ n: 5 }}).small;"), "x", "5");
    fails(&format!("{src}x: (S: {{ n: 300 }}).n;"), "x");
}

/// Structs, "Saying a struct has no other fields": each block, with what its comments say.
#[test]
fn s3_saying_a_struct_has_no_other_fields() {
    let first = "Point: Closed[{ x: Int32, y: Int32 }];\n\
                 Room:  Closed[{ width: Int32, h: Int32, area: width * h }];\n\n\
                 p:       Point: { x: 1, y: 2 };       // fine\n\
                 kitchen: Room: { width: 3, h: 4 };    // fine: its area is 12\n";
    shows(first, "p", "{ x: 1, y: 2 }");
    shows(first, "kitchen.area", "12");
    does_not_build(&format!("{first}q: Point: {{ x: 1, yy: 2 }};"));
    does_not_build(&format!("{first}ps: [Point; _];\nps: [{{ x: 3, z: 4 }}];"));
    let wider = "Shape: { x: Int32, y: Int32 };\nPoint: Closed[Shape];\n\
                 Named: Closed[{ ..Shape, name: Str }];\n\
                 n:     Named: { x: 1, y: 2, name: \"start\" };\n";
    shows(wider, "n.name", "\"start\"");
    does_not_build(&format!("{wider}m: Point: {{ name: \"a\" }};"));
    let shapes = "Circle: Closed[{ r: Int32 }];\n\
                  Square: Closed[{ side: Int32 }];\n\
                  area:   { shape: Circle | Square, value: match shape {\n\
                      c: Circle => c.r * c.r * 3,\n\
                      s: Square => s.side * s.side,\n\
                  } };\n";
    shows(&format!("{shapes}a: (area: {{ shape: {{ r: 2 }} }}).value;"), "a", "12");
    shows(&format!("{shapes}a: (area: {{ shape: {{ side: 3 }} }}).value;"), "a", "9");
}

// ---------------------------------------------------------------- 4. Data structures

const DATA: &str = "\
pair:   [10, 20];           // { first: 10, rest: { first: 20, rest: { len: 0 } } }
empty:  [];                 // { len: 0 }
longer: [1, 2, ..pair];     // 1, 2, 10, 20
point:  { x: 3, y: 4 };
[one, two]:         pair;           // one is 10, two is 20
[head, ..tail]:     longer;         // head is 1, tail is [2, 10, 20]
{ x: left, y: up }: point;          // left is 3, up is 4
{ x: across }:      point;          // only the field wanted
[[a, b], { y: c }]: [pair, point];  // patterns nest
";

#[test]
fn s4_lists_and_taking_apart() {
    shows(DATA, "longer", "[1, 2, 10, 20]");
    shows(DATA, "pair.len", "2");
    shows(DATA, "empty.len", "0");
    shows(&format!("{DATA}second: pair[1];"), "second", "20");
    shows(DATA, "one", "10");
    shows(DATA, "two", "20");
    shows(DATA, "head", "1");
    shows(DATA, "tail", "[2, 10, 20]");
    shows(DATA, "left", "3");
    shows(DATA, "up", "4");
    shows(DATA, "across", "3");
    shows(DATA, "b", "20");
    shows(DATA, "c", "4");
}

// Lists, "Positions from the end, and past the ends": the blocks as the book writes them.
#[test]
fn s4_positions_from_the_end() {
    let a = "xs:     [5, 6, 7];\n\
             last:   xs[-1];      // 7\n\
             before: xs[-2];      // 6\n\
             none:   xs[3];       // None: past the end\n\
             far:    xs[-4];      // None: past the start\n\
             first:  [][0] or 0;  // 0: an empty list has no member\n";
    shows(a, "last", "7");
    shows(a, "before", "6");
    shows(a, "none", "None");
    shows(a, "far", "None");
    shows(a, "first", "0");
    let b = "ys:    [1, 4, 9, 16];\n\
             facts: [1, ..[facts[n - 1] * n for n in 1..10]];  // 1, 1, 2, 6, …: n - 1 is never below 0\n\
             diffs: [ys[i] - ys[i - 1] for i in 1..ys.len];    // [3, 5, 7]\n";
    shows(&format!("{b}f3: facts[3];"), "f3", "6");
    shows(b, "diffs", "[3, 5, 7]");
    // walked from 0, the first member reads the last
    shows(&format!("{b}d0: [ys[i] - ys[i - 1] for i in 0..ys.len][0];"), "d0", "-15");
    blocks_are_in(&["data/lists.md"], &[a, b, DATA_LISTS_REST, ANY_REST]);
}

/// Lists, "Any rest": the block as the book writes it.
const ANY_REST: &str = "\
newest: match [7, 8, 9] { [e, ..] => e, [] => 0 };        // 7: the first, and any rest
step:   match [7, 8, 9] { [b, a, ..] => b - a, _ => 0 };  // -1: the first two
ends:   match [7, 8, 9] { [a, .., b] => a + b, _ => 0 };  // 16: the first and the last
some:   [5, 0, 6] is [.., 0, ..];                         // true: some member is 0
Named:  [Str, ..];                                        // lists starting with a text
";

#[test]
fn s4_any_rest() {
    shows(ANY_REST, "newest", "7");
    shows(ANY_REST, "step", "-1");
    shows(ANY_REST, "ends", "16");
    shows(ANY_REST, "some", "true");
    holds(&format!("{ANY_REST}ok: [\"a\", 1] is Named;"), "ok");
    shows(&format!("{ANY_REST}no: [1, \"a\"] is Named;"), "no", "false");
    // `[e..]` is one member in a range, warned about; `[_: e..]` says so
    let w = |src: &str| source(src).evaluate().unwrap().warnings().iter().map(|w| w.code).collect::<Vec<_>>();
    assert_eq!(w("e: 3;\nx: match [5] { [e..] => 1, _ => 0 };"), ["W-RANGE-MEMBER"]);
    assert!(w("e: 3;\nx: match [5] { [_: e..] => 1, _ => 0 };").is_empty());
}

/// The other blocks of the Lists page, checked elsewhere (`s4_lists_and_taking_apart`,
/// `s8_lists_with_no_end`).
const DATA_LISTS_REST: &str = "\
pair:   [10, 20];        // Cons: { first: 10, rest: Cons: { first: 20, rest: Empty } }
empty:  [];              // Empty
longer: [1, 2, ..pair];  // 1, 2, 10, 20
naturals: [n for n in 0..];                // 0, 1, 2, 3, …
squares:  [n * n for n in naturals];       // 0, 1, 4, 9, …
first5:   squares[..5];                    // [0, 1, 4, 9, 16]: five members, kept
ones:     [1, ..ones];                     // 1, 1, 1, …
powers:   [1, ..[p * 2 for p in powers]];  // 1, 2, 4, 8, …
";

// Values that may be missing: no silent absence, and `or`.
#[test]
fn s10_values_that_may_be_missing_otherwise() {
    let src = "user:  { name: \"ann\", address: None };\n\
               city:  match user.address { None => \"unknown\", a => a.city };  // \"unknown\"\n\
               xs:    [3, 1, 2];\n\
               last:  xs[-1] or 0;  // 2\n\
               fifth: xs[4] or 0;   // 0\n";
    shows(src, "city", "\"unknown\"");
    shows(src, "last", "2");
    shows(src, "fifth", "0");
}

// Values that may be missing, "Failures, and `or`": a kind joins `Failure` by a statement.
#[test]
fn s10_failures_and_or() {
    let src = "ParseError: Failure: { line: Int };\n\
               bad:        ParseError: { line: 3 };\n\
               told:       bad is Failure;  // true\n\
               port: { name: \"web\" }.fields[\"port\"] or 8080;       // 8080: no such field\n\
               wait: (Err: { error: \"offline\" }) or 0;                            // 0\n";
    shows(src, "told", "true");
    shows(src, "port", "8080");
    shows(src, "wait", "0");
    // Failures are values: a kind of failure says it is one
    let half = "Odd: Failure: { id };\n\
                half: { n: Int, value: match n % 2 { 0 => (n / 2).floor, _ => Odd } };\n\
                q: (half: { n: 7 }).value or 0;\n\
                h: (half: { n: 8 }).value or 0;\n";
    shows(half, "q", "0");
    shows(half, "h", "4");
}

// Taking apart, "Taking apart inside braces": the blocks as the book writes them.
#[test]
fn s4_taking_apart_inside_braces() {
    let t = "T: { { a: Int32, b: Int32 }: { a: 1, b: 2 }, c: a + b };  // T is { a: 1, b: 2, c: 3 }\n";
    shows(t, "T", "{ a: 1, b: 2, c: 3 }");
    let frame = "\
Square: { id, side: Int32 };
Rect:   { id, w: Int32, h: Int32 };
Frame: {
    shape: Square | Rect,
    { w: Int32, h: Int32 }: match shape {
        s: Square => { w: s.side, h: s.side },
        r: Rect   => r,
    },
    area: w * h,
};
square: Frame: { shape: Square: { side: 3 } };   // w 3, h 3, area 9
wide:   Frame: { shape: Rect: { w: 4, h: 2 } };  // area 8
";
    shows(frame, "square.w", "3");
    shows(frame, "square.area", "9");
    shows(frame, "wide.h", "2");
    shows(frame, "wide.area", "8");
}

// Section 4, "Again and again": the blocks as the book writes them.
#[test]
fn s4_again_and_again() {
    let written = "zeros:  [0; 4];                     // [0, 0, 0, 0]\n\
                   twice:  [0, 1; 2];                  // [0, 1, 0, 1]\n\
                   Point3: [F64; 3];               // [F64, F64, F64]\n";
    shows(written, "zeros", "[0, 0, 0, 0]");
    shows(written, "twice", "[0, 1, 0, 1]");
    assert_eq!(type_of(written, "Point3"), "[F64, F64, F64]");
    let counts = "Reading: { x: Int32 };\n\
                  Ints:     [Int32; _];                     // any number of Int32s\n\
                  Few:      [Reading; <= 64];               // at most 64\n\
                  Some:     [Str; >= 1: <= 16];            // 1 to 16\n\
                  Sizes:    [UInt8; in [2, 4, 8]];          // 2, 4 or 8 of them\n\
                  Packet:   { count: UInt8, body: [UInt8; count] };   // as many as `count` says\n\
                  Threes:   [_, _, _; _];                   // a length that is a multiple of 3\n\
                  Rgb:      [Int32, Int64, Int8; _];        // the three in turn, again and again\n";
    holds(&format!("{counts}ok: [1, 2] is Ints;"), "ok");
    holds(&format!("{counts}ok: [\"a\"] is Some;"), "ok");
    shows(&format!("{counts}ok: [] is Some;"), "ok", "false");
    holds(&format!("{counts}ok: [1, 2, 3, 4] is Sizes;"), "ok");
    holds(&format!("{counts}ok: [1, 2, 3, 4, 5, 6] is Threes;"), "ok");
    holds(&format!("{counts}ok: [1, 2, 3, 4, 5, 6] is Rgb;"), "ok");
    shows(
        &format!("{counts}b: (Packet: {{ count: 2, body: [7, 8] }}).body;"),
        "b",
        "[7, 8]",
    );
    holds(
        &format!("{counts}ok: [1, 2, 3] is ([Int32, Int64, Int8; _]: {{ len: <= 30 }});"),
        "ok",
    );
    does_not_build(&format!("{counts}R7: Rgb: {{ len: 7 }};"));
    let vary = "Mixed:   [Int32 | Str; _];          // each member a number or a text: [1, \"a\", 2]\n\
                OneKind: [Int32; _] | [Str; _];     // all numbers, or all texts: not [1, \"a\"]\n\
                Same:    { k: Int32, xs: [k; _] };  // all the one value k: [7, 7, 7]\n";
    holds(&format!("{vary}ok: [1, \"a\", 2] is Mixed;"), "ok");
    shows(&format!("{vary}ok: [1, \"a\"] is OneKind;"), "ok", "false");
    shows(
        &format!("{vary}x: (Same: {{ k: 7, xs: [7, 7, 7] }}).xs;"),
        "x",
        "[7, 7, 7]",
    );
    let parts = "Header: Str;\nChecksum: Int32;\n\
                 Frame:   [Header, ..[Int32, Int64, Int8; _], Checksum];\n\
                 HasZero: [..List, 0, ..List];       // some member is 0\n";
    holds(&format!("{parts}ok: [\"h\", 1, 2, 3, 9] is Frame;"), "ok");
    holds(&format!("{parts}ok: [4, 0, 5] is HasZero;"), "ok");
    let both = "InThrees: [Int32; _]: [_, _, _; _];         // Int32s, in threes\n\
                Labelled: [Str, ..List]: [..List, Int32];   // starts with a text, ends with a number\n\
                Three:    List: { len: 3 };                 // [_, _, _]\n";
    holds(&format!("{both}ok: [1, 2, 3] is InThrees;"), "ok");
    holds(&format!("{both}ok: [\"n\", 2] is Labelled;"), "ok");
    assert_eq!(type_of(both, "Three"), "[_, _, _]");
    let apart = "[first, ..middle, last]: [1, 2, 3, 4];   // first is 1, middle is [2, 3], last is 4\n";
    shows(apart, "first", "1");
    shows(apart, "middle", "[2, 3]");
    shows(apart, "last", "4");
    holds("ok: [1, 2, 3] is [.._, 2, .._];", "ok");
}

// Section 4, "Ranges": the blocks as the book writes them.
#[test]
fn s4_ranges() {
    let lists = "upto:  [i for i in 0..5];             // [0, 1, 2, 3, 4]\n\
                 days:  [d for d in 1..=7];            // [1, 2, 3, 4, 5, 6, 7]\n\
                 none:  [i for i in 3..3];             // []: 3..3 has no members\n";
    shows(lists, "upto", "[0, 1, 2, 3, 4]");
    shows(lists, "days", "[1, 2, 3, 4, 5, 6, 7]");
    shows(lists, "none", "[]");
    shows("xs: [9, 8, 7, 6, 5]; p: xs[1..=3];", "p", "[8, 7, 6]");
    let sets = "Digit:   0..=9;              // the whole numbers 0 to 9\n\
                Month:   1..=12;\n\
                Port:    0..65536;\n\
                Natural: 0..;                // 0, 1, 2, … with no end\n\
                date:    { month: Month, day: 1..=31 };\n\
                Hand:    [Str; 1..=5];       // one to five texts: the count is `>= 1: <= 5`\n";
    holds(&format!("{sets}ok: 9 is Digit;"), "ok");
    shows(&format!("{sets}ok: 13 is Month;"), "ok", "false");
    holds(&format!("{sets}ok: 8080 is Port;"), "ok");
    holds(&format!("{sets}ok: [\"a\", \"b\"] is Hand;"), "ok");
    shows(&format!("{sets}ok: [] is Hand;"), "ok", "false");
    shows(
        &format!("{sets}d: (date: {{ month: 2, day: 29 }}).day;"),
        "d",
        "29",
    );
    fails(&format!("{sets}d: (date: {{ month: 2, day: 32 }}).day;"), "d");
    shows(&format!("{sets}n: Digit.len;"), "n", "10");
    holds(&format!("{sets}ok: (1 / 2) is (>= 0: <= 9);"), "ok");
    shows(&format!("{sets}ok: (1 / 2) is Digit;"), "ok", "false");
    shows("r: [i * 5 for i in 0..=4];", "r", "[0, 5, 10, 15, 20]");
    // a range is a pattern as it stands, and `in` of it is the same set
    shows("f: { n: Int, w: match n { 0..=9 => \"digit\", _ => \"more\" } };\nx: (f: { n: 12 }).w;", "x", "\"more\"");
    holds(&format!("{sets}ok: 12345678 is Natural;"), "ok");
    holds("Digit: in 0..=9;\nok: 9 is Digit;", "ok");
}

#[test]
fn s4_structs_are_types_and_interfaces() {
    let src = "Point: { x: Int32, y: Int32 };\n\
               mirror: { p: Point, flipped: Point: { x: p.y, y: p.x } };\n\
               there:  (mirror: { p: { x: 1, y: 2 } }).flipped;     // { x: 2, y: 1 }\n\
               HasArea: { area: F64 };\n\
               Circle:  { r: F64, area: r * r * 3.0 };\n\
               Square:  { side: F64, area: side * side };\n\
               measure: { shape: HasArea, twice: shape.area * 2.0 };\n\
               m1: (measure: { shape: Circle: { r: 1f64 } }).twice;   // 6.0\n";
    shows(src, "there", "{ x: 2, y: 1 }");
    holds(&format!("{src}ok: m1 == 6f64;"), "ok");
}

/// Members at a key: a rule's member read with brackets (OPEN_QUESTIONS 139).
#[test]
fn s4_members_at_a_key() {
    let double = "double[n: Int]: n * 2;\n\na: double[4];   // 8\nb: double[-3];  // -6\n";
    shows(double, "a", "8");
    shows(double, "b", "-6");
    let joined = "joined[key: { parts: [Str; _], by: Str }]: (join: { parts: key.parts, by: key.by }).text;\n\n\
                  dashed: joined[{ parts: [\"a\", \"b\", \"c\"], by: \"-\" }];  // \"a-b-c\"\n";
    shows(joined, "dashed", "\"a-b-c\"");
    let money = "Money: { cents: Int, plus[other: Money]: Money: { cents: ^cents + other.cents } };\n\n\
                 a:     Money: { cents: 300 };\nb:     Money: { cents: 450 };\n\
                 total: a.plus[b];  // Money: { cents: 750 }\n";
    shows(&format!("{money}c: total.cents;"), "c", "750");
    holds(&format!("{money}ok: total is Money;"), "ok");
    shows(&format!("{money}c: a.plus[b].plus[a].cents;"), "c", "1050");
    let half = "half[n: Int: % 2 == 0]: n / 2;\n\n\
                three: half[6];       // 3\nnone:  half[7];       // None\nsome:  half[7] or 0;  // 0\n";
    shows(half, "three", "3");
    shows(half, "none", "None");
    shows(half, "some", "0");
    does_not_build("half[n: Int: % 2 == 0]: n / 2;\nv: half.x;");
    shows("half[n: Int: % 2 == 0]: n / 2;\nv: half[\"x\"];", "v", "None");
    let fib = "fib[n: Nat]: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] };\n\n\
               big: fib[90];  // 2880067194370816120\n";
    shows(fib, "big", "2880067194370816120");
    // "In Rust": a rule that reads itself says the set of its members, and is a `fn` there
    let said = "fib[n: Nat]: UInt64: match n {\n  0 => 0,\n  1 => 1,\n  \
                m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 },\n};\n\n\
                nth: { n: UInt8, number: fib[n] };\n";
    shows(&format!("{said}v: (nth: {{ n: 94 }}).number;"), "v", "0");
    shows(&format!("{said}v: (nth: {{ n: 90 }}).number;"), "v", "2880067194370816120");
}

#[test]
fn s4_brands() {
    let src = "metres: id;\nfeet:   id;\n\
               Metres: { unit: metres, value: F64 };\n\
               Feet:   { unit: feet,   value: F64 };\n";
    builds(src);
    holds(&format!("{src}ok: metres != feet;"), "ok");
    holds(
        &format!(
            "{src}m: Metres: {{ value: 1f64 }};\nok: match m {{ Feet => false, _ => true }};"
        ),
        "ok",
    );
}

// ---------------------------------------------------------------- Structs: Identity

const KINDS_AND_THINGS: &str = "\
OnClick:    { id, x: Int32 };  // on a definition: one id, shared by every OnClick
clicked:    OnClick: { x: 1 };
again:      OnClick: { x: 2 };
one_kind:   clicked.id == again.id;  // true: both are OnClicks
Door:       { open: Bool };
front_door: Door: { id, open: false };  // on a value: one door
back_door:  Door: { id, open: false };
two_doors:  front_door.id == back_door.id;  // false
";

const TODOS: &str = "\
Row: { id: Id, text: Str };
Todos: { adds: [Str; _], rows: [Row: { id: id[n], text: adds[n] } for n in 0..adds.len] };
shopping: Todos: { id, adds: [\"milk\", \"eggs\"] };
";

#[test]
fn identity_kinds_and_things() {
    let src = KINDS_AND_THINGS;
    shows(src, "one_kind", "true");
    shows(src, "two_doors", "false");
    shows(src, "clicked", "{ id: OnClick, x: 1 }");
    shows(&format!("{src}x: front_door.id;"), "x", "front_door");
    shows(&format!("{src}x: front_door is Entity;"), "x", "true");
    shows(&format!("{src}x: clicked is Entity;"), "x", "true");
    shows("Increment: { id };", "Increment", "{ id: Increment }");
    does_not_build("T: { id }: { id };\nt: T;");
}

#[test]
fn identity_keys_in_a_for() {
    let src = format!(
        "{TODOS}first: shopping.rows[0].id;                         // shopping → rows → 0\n\
         apart: shopping.rows[0].id == shopping.rows[1].id;  // false\n"
    );
    shows(&src, "first", "shopping → rows → 0");
    shows(&src, "apart", "false");
    rejected("Row:  { id: Id, n: Int32 };\nrows: [Row: { id, n } for n in 0..3];");
}

#[test]
fn identity_is_a_path() {
    let src = format!(
        "{TODOS}chores: Todos: {{ id, adds: [\"sweep\"] }};\n\
         two_rows: shopping.rows[0].id == chores.rows[0].id;  // false\n"
    );
    shows(&src, "two_rows", "false");
    shows(&format!("{src}x: chores.rows[0].id;"), "x", "chores → rows → 0");
}

#[test]
fn identity_a_thing_inside_a_thing() {
    let src = "Door:       { open: Bool };\n\
Hall:       { front: Door: { id, open: false }, back: Door: { id, open: true } };\n\
upstairs:   Hall: { id };\n\
downstairs: Hall: { id };\n\
front:      upstairs.front.id;                         // upstairs → front\n\
apart:      upstairs.front.id == downstairs.front.id;  // false\n\
two_doors:  upstairs.front.id == upstairs.back.id;     // false\n";
    shows(src, "front", "upstairs → front");
    shows(src, "apart", "false");
    shows(src, "two_doors", "false");
}

#[test]
fn identity_a_copy_keeps_its_ids() {
    let src = format!(
        "{TODOS}more: {{ ..shopping, adds: [\"milk\", \"eggs\", \"tea\"] }};\n\
         one_list: more.id == shopping.id;                 // true: the same list\n\
         one_row: more.rows[0].id == shopping.rows[0].id;  // true: the same row\n"
    );
    shows(&src, "one_list", "true");
    shows(&src, "one_row", "true");
}

#[test]
fn identity_is_not_equality() {
    let src = "Door: { open: Bool };\n\
               front_door: Door: { id, open: false };\n\
               opened: { ..front_door, open: true };\n\
               one_door: opened.id == front_door.id;                    // true: the same door\n\
               one_value: (same: { a: opened, b: front_door }).value;  // false: it is open now\n";
    shows(src, "one_door", "true");
    shows(src, "one_value", "false");
    does_not_build(&format!("{KINDS_AND_THINGS}x: front_door.id < back_door.id;"));
}

// ---------------------------------------------------------------- 5. Match

const MATCH: &str = "\
sign: { n: Int32, word: match n {
    0   => \"zero\",
    > 0 => \"positive\",
    _   => \"negative\",
} };
describe: { v: _, word: match v {
    0         => \"zero\",
    [p, q]    => \"a pair\",
    []        => \"empty\",
    Str       => \"text\",
    _         => \"something else\",
} };
";

#[test]
fn s5_match() {
    let w = |e: &str, word: &str| shows(&format!("{MATCH}r: {e};"), "r", &format!("\"{word}\""));
    w("(sign: { n: -4 }).word", "negative");
    w("(sign: { n: 0 }).word", "zero");
    w("(describe: { v: [1, 2] }).word", "a pair");
    w("(describe: { v: \"s\" }).word", "text");
    w("(describe: { v: 2.5 }).word", "something else");
}

#[test]
fn s5_is() {
    let src = "Adult: Int: >= 18;\nage: 30;\nname: \"bob\";\nn: 3;\ncolours: [\"red\", \"green\"];\nc: \"red\";\n\
               adult: age is Adult;\nok:    name is r\"[a-z]+\";\nsmall: n is < 4;                   // the same as n < 4\nknown: c is in colours;\ndigit: n is in 0..=9;\n";
    for n in ["adult", "ok", "small", "known", "digit"] {
        shows(src, n, "true");
    }
    shows(&src.replace("age: 30", "age: 12"), "adult", "false");
}

mod sign {
    graph::graph! {
        sign: { n: Int32, word: match n {
            0   => "zero",
            > 0 => "positive",
            _   => "negative",
        } };
        sign.build.visible: true;
    }
}

#[test]
fn s5_sign_runs() {
    let mut g = sign::Sign::new(sign::SignInputs { n: -4 });
    assert_eq!(g.word(), "negative");
    g.set_n(0);
    assert_eq!(g.word(), "zero");
}

const ARMS: &str = "\
HasArea: { area: F64 };
Circle:  { r: F64, area: r * r * 3.0 };
Square:  { side: F64, area: side * side };
c: Circle: { r: 1f64 };
kind: match c {
    Circle => \"circle\",
    Square => \"square\",
};                                  // \"circle\"
Odd: id;
half: { n: Int, value: match n % 2 {
    0 => (n / 2).floor,
    _ => Odd,
} };
quarter: { n: Int, value: match (half: { n }).value {
    Odd => Odd,
    h   => (half: { n: h }).value,
} };
NoArea: id;
area_of: { thing: _, area: match thing {
    s: HasArea => s.area,
    _           => NoArea,
} };
";

#[test]
fn s5_arms_over_structs_failures_and_interfaces() {
    shows(ARMS, "kind", "\"circle\"");
    shows(
        &format!("{ARMS}r: (quarter: {{ n: 12 }}).value;"),
        "r",
        "3",
    );
    shows(
        &format!("{ARMS}r: (quarter: {{ n: 6 }}).value;"),
        "r",
        "Odd",
    );
    shows(
        &format!("{ARMS}r: (area_of: {{ thing: 5 }}).area;"),
        "r",
        "NoArea",
    );
    holds(
        &format!("{ARMS}ok: (area_of: {{ thing: c }}).area == 3f64;"),
        "ok",
    );
}

// ---------------------------------------------------------------- 6. Compile time and run time

#[test]
fn s6_clamp_needs_a_match() {
    // `value` may be never for an `n` from Rust, so where it is needed it does not build
    fails(
        "clamp: { n: Int32, value: Int8: n };\nv: (clamp: { n: 300 }).value;",
        "v",
    );
    // and then the whole struct is `never` (section 3): its `n` cannot be read either
    fails(
        "clamp: { n: Int32, value: Int8: n };\nv: (clamp: { n: 300 }).n;",
        "v",
    );
    shows(
        "clamp: { n: Int32, value: Int8: n };\nv: (clamp: { n: 5 }).value;",
        "v",
        "5",
    );
}

mod run_time {
    graph::graph! {
        clamp: { n: Int32, value: Int8: match n {
            m: Int8 => m,
            > 127    => 127,
            _        => -128,
        } };
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
        clamp.build.visible: true;
        Dbl.build.visible: true;
        Inc.build.visible: true;
        run.build.visible: true;
        Step.build.visible: true;
    }
}

#[test]
fn s6_what_arrives_while_the_program_runs() {
    use run_time::*;
    let mut c = Clamp::new(ClampInputs { n: 300 });
    assert_eq!(c.value(), 127);
    c.set_n(-5);
    assert_eq!(c.value(), -5);

    let mut r = Run::new(RunInputs {
        step: Step::Dbl(Dbl { x: 21 }),
    });
    assert_eq!(r.out(), 42);
    r.set_step(Step::Inc(Inc { x: 21 }));
    assert_eq!(r.out(), 22);
}

mod warmer {
    graph::graph! {
        Celsius: F64: >= -273.15;
        warmer:  { t: Celsius, by: F64, total: t + by, value: Celsius: match total {
            fine: Celsius => fine,
            _            => t,
        } };
        warmer.build.visible: true;
    }
}

#[test]
fn s6_warmer_runs() {
    use warmer::*;
    let mut w = Warmer::new(WarmerInputs { t: Celsius::new(20.0).unwrap(), by: 1.5 });
    assert_eq!(w.value().get(), 21.5);
    w.set_by(-400.0);
    assert_eq!(
        w.value().get(),
        20.0,
        "below absolute zero: the old value stays"
    );
    assert!(Celsius::new(-300.0).is_err());
    assert!(Celsius::new(-273.15).is_ok());
}

#[test]
fn s6_warmer_while_compiling() {
    let src = "Celsius: F64: >= -273.15;
               warmer:  { t: Celsius, by: F64, total: t + by, value: Celsius: match total {
                   fine: Celsius => fine,
    _            => t,
} };
";
    holds(
        &format!("{src}ok: (warmer: {{ t: 20f64, by: 1.5f64 }}).value == 21.5f64;"),
        "ok",
    );
    holds(
        &format!("{src}ok: (warmer: {{ t: 20f64, by: -400f64 }}).value == 20f64;"),
        "ok",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1: `FloatRect` (a field that holds a set)"]
fn s6_box_area_is_a_constant() {
    shows(
        &format!("{SHAPE}scaled: {{ r: FloatRect, k: F64, area: r.area * k }};"),
        "box_area",
        "3f64",
    );
}

// ---------------------------------------------------------------- 7. Walking with for

const FOR: &str = "\
xs:      [3, 1, 2];
doubled: [x * 2 for x in xs];             // [6, 2, 4]
big:    [x for x: > 1 in xs];            // [3, 2]
pairs:  [[1, \"one\"], [2, \"two\"]];
firsts: [a for [a, b] in pairs];          // [1, 2]
evens: [x for x: % 2 == 0 in xs];        // [2]
small: [x for x: .len < 3 in [[1], [1, 2, 3]]];
rows:  [{ id: 1, done: true }, { id: 2, done: false }];
todo:  [r.id for r: { done: false } in rows];   // [2]
gone:  1;
kept:  [r for r: .id != gone in rows];
ascending: [[a, b] for a in xs for b: > a in xs];
fours: [[a, b] for [a, b, true] in [[a, b, a + b == 4] for a in xs for b in xs]];
grid: [[x, y] for x in 0..3 for y in 0..2];
prices: { self[\"apple\"]: 3, self[\"pear\"]: 2 };
counts: { self[\"apple\"]: 4, self[\"pear\"]: 5 };
cost[k for [k, p] in prices for [k, c] in counts]: p * c;
point:  { x: 3, y: 4 };
twice[k for [k, v] in point.fields]: v * 2;  // self[\"x\"]: 6, self[\"y\"]: 8
numbered: [[i, xs[i]] for i in 0..xs.len];   // [[0, 3], [1, 1], [2, 2]]
";

#[test]
fn s7_for() {
    shows(FOR, "doubled", "[6, 2, 4]");
    shows(FOR, "big", "[3, 2]");
    shows(FOR, "firsts", "[1, 2]");
    shows(FOR, "evens", "[2]");
    shows(FOR, "small", "[[1]]");
    shows(FOR, "todo", "[2]");
    shows(FOR, "kept", "[{ done: false, id: 2 }]");
    shows(FOR, "ascending", "[[1, 3], [1, 2], [2, 3]]");
    shows(FOR, "fours", "[[3, 1], [1, 3], [2, 2]]");
    shows(FOR, "grid.len", "6");
    shows(FOR, "cost", "{ self[\"apple\"]: 12, self[\"pear\"]: 10 }");
    shows(FOR, "twice", "{ self[\"x\"]: 6, self[\"y\"]: 8 }");
    shows(FOR, "numbered", "[[0, 3], [1, 1], [2, 2]]");
}

// ---------------------------------------------------------------- 8. Sets, and names that mention themselves

#[test]
fn s8_sets_written_as_lists() {
    let src =
        "Vowel:   in [\"a\", \"e\", \"i\", \"o\", \"u\"];\nSquares: in [x * x for x in 1..10];\n";
    shows(
        &format!("{src}r: match \"e\" {{ Vowel => true, _ => false }};"),
        "r",
        "true",
    );
    shows(
        &format!("{src}r: match 49 {{ Squares => true, _ => false }};"),
        "r",
        "true",
    );
    shows(
        &format!("{src}r: match 50 {{ Squares => true, _ => false }};"),
        "r",
        "false",
    );
}

#[test]
fn s8_sets_that_can_be_listed() {
    let src = "seen: in [\"ann\", \"bo\", \"ann\"];     // \"ann\" | \"bo\"\ncount: seen.len;                    // 2\n";
    shows(src, "count", "2");
    // (was: `for` walks the set) Q7: `for` walks lists only; a set keeps its members in
    // `members`
    shows(
        &format!("{src}each: [x for x in seen.members];"),
        "each",
        "[\"ann\", \"bo\"]",
    );
    does_not_build(&format!("{src}each: [x for x in seen];"));
}

#[test]
fn s8_names_that_mention_themselves() {
    let src = "Leaf: id;\nInts: [] | [Int32, ..Ints];\nTree: Leaf | { left: Tree, right: Tree };\n\
               powers: [1, ..[powers[i] * 2 for i in 0..63]];     // 1, 2, 4, 8, … 64 members\n\
               tenth:  powers[10];                                // 1024\n\
               facts:  [1, ..[facts[n - 1] * n for n in 1..10]];  // 1, 1, 2, 6, 24, 120, …\n\
               f5:     facts[5];                                  // 120\n\
               xs:    [3, 1, 2];\n\
               sums:  [0, ..[sums[i] + xs[i] for i in 0..xs.len]];\n\
               total: sums[xs.len];                             // 6\n\
               fact: { n: Nat, value: Int: match n {\n    0 | 1   => 1,\n    m: > 1 => m * (fact: { n: m - 1 }).value,\n} };\n\
               f5b: (fact: { n: 5 }).value;                     // 120\n";
    shows(src, "tenth", "1024");
    shows(src, "f5", "120");
    shows(src, "total", "6");
    shows(src, "f5b", "120");
    shows(src, "powers.len", "64");
    shows(
        &format!("{src}Pow2: in powers;\nr: 4096 is Pow2;"),
        "r",
        "true",
    );
    // a statement with nowhere to start builds nothing
    does_not_build(&format!("{src}a: b;\nb: a;"));
    does_not_build(&format!("{src}xs: [1, ..xs];"));
    does_not_build(&format!("{src}zs: [Int32, ..zs];"));
    does_not_build(&format!("{src}s: {{ n: n - 1 }};"));
    shows("X: Int32 | X;\nr: \"s\" is X;", "r", "false");
    shows(
        &format!("{src}r: match [1, 2] {{ Ints => true, _ => false }};"),
        "r",
        "true",
    );
}

// ---------------------------------------------------------------- 9. Operators

#[test]
fn s9_vec2() {
    let src = "Vec2: { x: Rational, y: Rational };\n\
               operators.add[pair: { left: Vec2, right: Vec2 }]: Vec2: {\n    x: pair.left.x + pair.right.x,\n    y: pair.left.y + pair.right.y,\n};\n\
               p: Vec2: { x: 1, y: 2 };\nq: p + p;                                // { x: 2, y: 4 }\n";
    shows(src, "q.x", "2");
    shows(src, "q.y", "4");
}

/// book/src/operators/README.md, "How tightly each operator binds": the prelude's tables.
#[test]
fn s9_operator_tables() {
    let src = "// { associativity: LeftAssociative, field: \"add\", rank: 9 }\n\
               plus:  operators.binary[\"+\"];\n\
               times: operators.binary[\"*\"].rank;  // 10: `*` binds tighter than `+`\n\
               minus: operators.prefix[\"-\"].field;  // \"neg\"\n\
               loose: operators.binary[\":\"].rank;  // 1: `:` is the loosest\n";
    shows(src, "plus", "{ associativity: LeftAssociative, field: \"add\", rank: 9 }");
    shows(src, "times", "10");
    shows(src, "minus", "\"neg\"");
    shows(src, "loose", "1");
    // and the getting-started page's reading of it, and the closing bracket
    shows("r: operators.binary[\"*\"].rank > operators.binary[\"+\"].rank;", "r", "true");
    shows("c: operators.surround[\"[\"].close;", "c", "\"]\"");
}

#[test]
fn s9_literals() {
    // book/src/operators/literals.md
    let src = "a: 1_609.344;\nb: (numeral: { text: \"1_609.344\" }).value;    // the same exact number\nsame: a == b;";
    shows(src, "same", "true");
    let src = "percent: { ..Literal, suffix: \"pct\", value: number / 100 };\nrate: 12pct;";
    shows(&format!("{src}\nok: rate == 3 / 25;"), "ok", "true");
    let src = format!(
        "{UNITS}\ntrip: 5km + 300m;                            // 5.3 km\ntime: 2h;\nspeed: trip / time;                          // 2.65 km/h\n"
    );
    shows(&src, "trip.amount", "5.3");
    shows(&src, "speed.amount", "2.65");
    shows(&src, "speed.unit.short_name", "\"km/h\"");
}

#[test]
fn s9_ordered_by_fields() {
    // OPEN_QUESTIONS 7 and 144: a rule reading `equal_by_fields` and `ordered_by_fields`
    // compares the data fields
    let src = "Point: { x: Int32, y: Int32 };\n\
               operators.eq[pair: { left: Point, right: Point }]: equal_by_fields[pair];\n\
               operators.cmp[pair: { left: Point, right: Point }]: ordered_by_fields[pair];\n";
    builds(src);
    holds(
        &format!("{src}ok: (Point: {{ x: 1, y: 2 }}) == (Point: {{ x: 1, y: 2 }});"),
        "ok",
    );
    holds(
        &format!("{src}ok: (Point: {{ x: 1, y: 2 }}) < (Point: {{ x: 2, y: 0 }});"),
        "ok",
    );
}

// ---------------------------------------------------------------- 10. The library

#[test]
fn s10_fields_a_value_has() {
    let src = "line:  \"  two words \";\nshout: line.trim.upper;         // \"TWO WORDS\"\nlow:   [4, 9].min;              // 4\n\
               words: (split: { text: line.trim, by: \" \" }).parts;            // [\"two\", \"words\"]\n\
               label: (format: { text: \"{} of {:?}\", with: [2, \"three\"] }).value;\n\
               maybe: Int32 | None;\n\
               names: [\"ann\", \"bo\", \"ann\"];\n\
               seen[name for name in names]: None;    // { self[\"ann\"]: None, self[\"bo\"]: None }\n";
    shows(src, "shout", "\"TWO WORDS\"");
    shows(src, "low", "4");
    shows(src, "words", "[\"two\", \"words\"]");
    shows(src, "label", "\"2 of \\\"three\\\"\"");
    shows(src, "seen", "{ self[\"ann\"]: None, self[\"bo\"]: None }");
    shows(
        &format!("{src}r: [1, \"x\"].repr;"),
        "r",
        "\"[1, \\\"x\\\"]\"",
    );
    shows(&format!("{src}r: \"x\".display;"), "r", "\"x\"");
}

/// "What a value is shown as", "Written in full": `{:#?}` laid out as the card lays a value out.
#[test]
fn s10_written_in_full() {
    let src = "Room:     { w: Int32, h: Int32, area: w * h };\nkitchen:  Room: { w: 3, h: 4 };\nfull:     f\"{kitchen:#?}\";\n\
               cal:      [{ offset: 12, gain: 1.0021 }, { offset: -7, gain: 0.9987 }];\ncal_full: f\"{cal:#?}\";\n\
               squares:  [n * n for n in 0..30];\nsq_full:  f\"{squares:#?}\";\n";
    let text = |s: &str| format!("{s:?}");
    shows(src, "full", &text("{\n    h: 4,\n    w: 3,\n    area: 12,\n}"));
    shows(src, "cal_full", &text("[{ gain: 1.0021, offset: 12 }, { gain: 0.9987, offset: -7 }]"));
    shows(src, "sq_full", &text("[\n      0,   1,   4,   9,  16,  25,  36,  49,  64,  81, 100, 121, 144, 169, 196,\n    225, 256, 289, 324, 361, 400, 441, 484, 529, 576, 625, 676, 729, 784, 841,\n]"));
}

#[test]
fn s10_texts_with_holes() {
    let src = r#"n: 3; total: 12; w: 6;
label: f"{n} of {total}";                                          // "3 of 12"
same:  (format: { text: "{} of {}", with: [n, total] }).value;    // the same text
cell:  f"[{n * 100 / total:>w$}%]";                                // "[    25%]"
"#;
    shows(src, "label", "\"3 of 12\"");
    shows(src, "same", "\"3 of 12\"");
    shows(src, "cell", "\"[    25%]\"");
    shows(
        &format!("{src}r: f\"{{n}} of {{total}}\".template;"),
        "r",
        "\"{} of {}\"",
    );
    // the template example
    let page = "page: { name: \"hello\", html: Html: f\"<p>{name}</p>\" };";
    shows(
        &format!("{page}r: page.html.html;"),
        "r",
        "\"<p>hello</p>\"",
    );
    // an `Html` in a hole of another is put in as its `html`, its finished text
    let parts =
        "name: \"hello\";\npart: Html: f\"<b>{name}</b>\";\nwhole: Html: f\"<p>{part}</p>\";";
    shows(
        &format!("{parts}r: whole.html;"),
        "r",
        "\"<p><b>hello</b></p>\"",
    );
    shows(&format!("{parts}r: part.display;"), "r", "\"<b>hello</b>\"");
    shows(&format!("{parts}r: whole is Html;"), "r", "true");
    // a text in a hole of an `Html` is escaped; in a `Template` it is written as it is
    shows(
        "w: \"<i>\";\nr: (Html: f\"<p>{w}</p>\").html;",
        "r",
        "\"<p>&lt;i&gt;</p>\"",
    );
    shows(
        "w: \"<i>\";\nr: f\"<p>{w}</p>\";",
        "r",
        "\"<p><i></p>\"",
    );
    // a quantity's display (section 10, written with section 11's units)
    shows(
        "q: { amount: 12.5, unit: { short_name: \"km\" }, display: f\"{amount} {unit.short_name}\" };\nr: f\"{q}\";",
        "r",
        "\"12.5 km\"",
    );
}

#[test]
fn s10_sets_held_as_data() {
    let src = "names: [\"ann\", \"bo\", \"ann\"];\nusers: in names;                     // \"ann\" | \"bo\"\n\
               known: \"ann\" is users;               // true\ncount: users.len;                    // 2\n";
    shows(src, "known", "true");
    shows(src, "count", "2");
}

#[test]
fn s10_a_map_with_known_fields() {
    let src = "pairs: [[\"a\", \"1\"], [\"b\", \"2\"]];\nrates[k for [k, v] in pairs]: v;\nm: { unit: \"km\" }: rates;\n";
    shows(
        &format!("{src}r: m.unit;"),
        "r",
        "\"km\"",
    );
    shows(
        &format!("{src}r: m[\"b\"] or Missing;"),
        "r",
        "\"2\"",
    );
}

#[test]
#[ignore = "`wrap` is not in the library (book: limits/waiting-on-an-open-question.md): question 1 gave its `into` (`== Int32`), but its form as a member read or a rule (question 139, no `.value`) is not decided (TODO, \"wrap and saturate\")"]
fn s10_wrap() {
    shows(
        "sum32: (wrap: { n: 2000000000 + 2000000000, into: Int32 }).value;",
        "sum32",
        "-294967296",
    );
}

#[test]
fn s10_written_out_is_a_list() {
    shows(
        "written_out: Cons: { first: 10, rest: Cons: { first: 20, rest: Empty } };   // [10, 20]\n",
        "written_out.len",
        "2",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #18: stores (`extern List = graph_std::VecList;`, `Readings`)"]
fn s10_stores() {}

#[test]
fn s10_maps_from_rust() {
    builds(
        "incoming: [[Str, F64]; _];\n\
         rates[k for [k, v] in incoming]: v;\n\
         use:      match rates { NotUnique => 0.0, m => 1.0 };\n",
    );
}

// library/values-by-key-in-order.md
const ORDERED_MAP_DEFINITION: &str = "\
OrderedMap: {
    pairs:  [[_, _]; _],
    keys:   [k for [k, _] in pairs],
    values: [v for [_, v] in pairs],
    at[k for [k, v] in pairs]: v,
};
";

const ROWS: &str = "\
rows:  OrderedMap: { pairs: [[n, f\"row {n}\"] for n in 0..3] };
third: rows.values[2];  // \"row 2\": by position
one:   rows.at[1];      // \"row 1\": by key
ids:   rows.keys;       // [0, 1, 2]
";

const BILL: &str = "\
bill:  OrderedMap: { pairs: [[\"tea\", 3], [\"bun\", 5], [\"tea\", 4]] };
first: bill.values[0];  // 3: the value added first
names: bill.keys;       // [\"tea\", \"bun\", \"tea\"]
clash: bill.at;         // NotUnique: \"tea\" is 3 and 4
";

const TILL: &str = "\
till: {
    items: [[Str, Int32]; _],  // a name and a price, given by Rust
    item:  Str,
    menu:  OrderedMap: { pairs: items },
    count: menu.values.len,
    first: match menu.values { [v, ..] => v, [] => 0 },
    price: match menu.at { NotUnique => -2, found => found[item] or -1 },
};
";

#[test]
fn s10_values_by_key_in_order() {
    // the page's blocks are these, in its order
    blocks_are_in(&["library/values-by-key-in-order.md"], &[ORDERED_MAP_DEFINITION, ROWS, BILL, TILL]);
    // the definition is the prelude's, as written there (a program that writes it again
    // does not build: the map of pairs whose keys may be anything, OPEN_QUESTIONS 94)
    assert!(
        code(graph_compiler::book::library::LIBRARY_SOURCE).contains(&code(ORDERED_MAP_DEFINITION)),
        "the page's `OrderedMap` is not the prelude's"
    );
    shows(ROWS, "third", "\"row 2\"");
    shows(ROWS, "one", "\"row 1\"");
    shows(ROWS, "ids", "[0, 1, 2]");
    shows(BILL, "first", "3");
    shows(BILL, "names", "[\"tea\", \"bun\", \"tea\"]");
    shows(BILL, "clash", "NotUnique");
    // the order is part of the value; `at` is a struct, which keeps none
    let other = format!("{ROWS}back: OrderedMap: {{ pairs: [[2, \"row 2\"], [1, \"row 1\"], [0, \"row 0\"]] }};\n");
    shows(&format!("{other}v: (same: {{ a: rows, b: back }}).value;"), "v", "false");
    shows(&format!("{other}v: (same: {{ a: rows.at, b: back.at }}).value;"), "v", "true");
    // a key `keys` is an entry of `at`
    let k = "m: OrderedMap: { pairs: [[\"keys\", 1]] };\n";
    shows(&format!("{k}v: m.at[\"keys\"] or 0;"), "v", "1");
    shows(&format!("{k}v: m.keys;"), "v", "[\"keys\"]");
    // the pairs given while the program runs
    for (items, item, price, first) in [
        ("[[\"tea\", 3], [\"bun\", 5]]", "bun", "5", "3"),
        ("[[\"tea\", 3]]", "bun", "-1", "3"),
        ("[[\"tea\", 3], [\"tea\", 4]]", "tea", "-2", "3"),
        ("[]", "tea", "-1", "0"),
    ] {
        // (not `v`: a top-level `v` would make the arm `[v, .._]` a test, OPEN_QUESTIONS 38)
        let at = format!("{TILL}run: (till: {{ items: {items}, item: \"{item}\" }});\n");
        shows(&format!("{at}p: run.price;"), "p", price);
        shows(&format!("{at}f: run.first;"), "f", first);
    }
    // a key that may be none of the entries' is `None` there, given a default with `or`
    builds(&format!("{TILL}t: {{ e: [[Str, Int32]; _], k: Str, v: match (OrderedMap: {{ pairs: e }}).at {{ NotUnique => 0, found => found[k] or 0 }} }};"));
    // a position, known or arriving, is the value there or `None` (section 4, Lists)
    let t = format!("{TILL}t: {{ e: [[Str, Int32]; _], i: Int32, v: (OrderedMap: {{ pairs: e }}).values[i] or -1 }};\n");
    for (i, v) in [("0", "1"), ("1", "2"), ("2", "-1"), ("-1", "2"), ("-3", "-1")] {
        shows(&format!("{t}r: (t: {{ e: [[\"a\", 1], [\"b\", 2]], i: {i} }}).v;"), "r", v);
    }
    shows(&format!("{TILL}r: (till: {{ items: [], item: \"tea\" }}).menu.values[0] or 0;"), "r", "0");
}

mod till {
    graph::graph! {
        till: {
            items: [[Str, Int32]; _],
            item:  Str,
            menu:  OrderedMap: { pairs: items },
            count: menu.values.len,
            first: match menu.values { [v, ..] => v, [] => 0 },
            price: match menu.at {
                NotUnique => -2,
                found     => found[item] or -1,
            },
        };
        till.build.visible: true;
    }
}

#[test]
fn s10_values_by_key_in_order_from_rust() {
    use graph::graph_std::VecList;
    use till::*;
    let mut g = Till::new(TillInputs {
        items: VecList::from(vec![("tea".to_string(), 3), ("bun".into(), 5)]),
        item: "bun".into(),
    });
    assert_eq!((g.count(), g.first(), g.price()), (2, 3, 5));
    assert_eq!(g.menu().keys.as_slice(), ["tea", "bun"]);
    g.set_items(VecList::from(vec![("tea".to_string(), 3), ("tea".into(), 4)]));
    assert_eq!(g.price(), -2);
    assert_eq!(g.menu().at, TillMenuAt::NotUnique);
}

// ---------------------------------------------------------------- 11. Case study: units

const UNITS: &str = include_str!("../../examples/units/units.graph");

#[test]
fn s11_units_examples() {
    let src = format!(
        "{UNITS}\ntrip:  Kilometres: {{ amount: 12.5 }};\ntime:  Hours: {{ amount: 1 / 4 }};\n\
         extra: Metres: {{ amount: 500 }};\n\
         speed:  trip / time;\nlonger: trip + extra;\narea:   trip * trip;\ndouble: 2 * trip;\n\
         metres: (convert: {{ from: trip, to: metre }}).value;\nfurther: trip > extra;\n\
         near:   (close: {{ a: trip, b: metres,\n                   within: Metres: {{ amount: 1 }} }}).value;\n"
    );
    shows(&src, "speed.amount", "50");
    shows(&src, "speed.unit.short_name", "\"km/h\"");
    shows(&src, "longer.amount", "13");
    shows(&src, "area.unit.short_name", "\"km·km\"");
    shows(&src, "double.amount", "25");
    shows(&src, "metres.amount", "12500");
    shows(&src, "further", "true");
    shows(&src, "near", "true");
}

// ---------------------------------------------------------------- 12. Rust

mod scale {
    graph::graph! {
        scale: { a: F64, b: F64, double: a * 2.0, triple: b * 3.0 };
        scale.build.visible: true;
    }
}

#[test]
fn s12_scale() {
    use scale::*;
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    let (double, triple) = (g.double(), g.triple());
    g.set_a(4.0); // only `double` reads `a`
    assert!(g.double() != double && g.triple() == triple);
    assert_eq!(g.double(), 8.0);
}

#[test]
#[ignore = "`wrap` is not in the library (as `s10_wrap`), and OPEN_QUESTIONS 11: counter's `total` is an `Int`, and whether `clicks` is reset after each settle"]
fn s12_counter() {
    let code = expand(
        "counter: {
            clicks: [Int32; _],
            step:   Int32,
            count:  Int64,
            total:  count + clicks.len * step,
            next:   { count: (wrap: { n: total, into: Int64 }).value },
            big:    next.count > 5,
        };",
    );
    assert!(!code.contains("compile_error"), "{code}");
}

// ---------------------------------------------------------------- 13. Seeing what is left

#[test]
fn s13_repl_answers() {
    // the questions of the REPL example, asked of the program
    let src = "Adult: Int: >= 18;\nage: Adult;\nage: 30;\nr: age + 1;\n";
    shows(src, "r", "31");
    let src = format!(
        "{UNITS}\ntrip:  Kilometres: {{ amount: 12.5 }};\ntime:  Hours: {{ amount: 1 / 4 }};\n\
         amt: (trip / time).amount;\nshort: (trip / time).unit.short_name;\n"
    );
    // (the library is pasted into the program, so its patterns see the program's names:
    // a top-level `a` would be read by the library's `[a: Quantity, …]`)
    shows(&src, "amt", "50");
    shows(&src, "short", "\"km/h\"");
}

#[test]
fn s13_what_is_left_of_pace() {
    // the program as what is left: `km_per_h` worked out, `speed` one division
    let src = format!(
        "{UNITS}\nkm_per_h: {{ dims: {{ m: 1, kg: 0, s: -1, A: 0, K: 0, mol: 0, cd: 0 }},\n\
         scale: 5 / 18, offset: 0, short_name: \"km/h\" }};\n\
         left: {{ distance: Kilometres: {{ amount: F64 }}, taken: Hours: {{ amount: F64 }},\n\
         speed: Quantity: {{ unit: km_per_h, amount: distance.amount / taken.amount }} }};\n\
         ok: (left: {{ distance: {{ amount: 12.5f64 }}, taken: {{ amount: 0.25f64 }} }}).speed.amount == 50;\n"
    );
    holds(&src, "ok");
}

/// Section 10's `rust:` example and what it says about the three tests of a text.
#[test]
fn s10_starts_with_ends_with_contains() {
    let src = "rust:  (ends_with: { text: \"main.rs\", this: \".rs\" }).value;    // true\n\
               same:  \"main.rs\" is r\".*\\.rs\";\n\
               start: (starts_with: { text: \"main.rs\", this: \"\" }).value;\n\
               has:   (contains: { text: \"main.rs\", this: \"n.r\" }).value;\n";
    holds(src, "rust");
    holds(src, "same");
    holds(src, "start");
    holds(src, "has");
}

/// Section 13, "When a program does not build": every error the page prints is what the
/// compiler prints for the program before it (or, for an error with no program block before
/// it, for the line its excerpt shows), in the file its `-->` line names.
#[test]
fn s13_the_errors_the_page_prints() {
    let blocks = code_blocks(&page("left/when-a-program-does-not-build.md"));
    let mut seen = 0;
    for (k, (info, text)) in blocks.iter().enumerate() {
        let warning = text.starts_with("warning[");
        if info != "text" || !(text.starts_with("error[") || warning) {
            continue;
        }
        let file = text
            .lines()
            .find_map(|l| l.trim().strip_prefix("--> "))
            .and_then(|l| l.split(':').next())
            .expect("the error names its file");
        let program = match k.checked_sub(1).map(|p| &blocks[p]) {
            Some((i, src)) if i == "graph" => src.clone(),
            _ => {
                let line = text
                    .lines()
                    .find_map(|l| l.split_once(" | ").map(|(_, t)| t))
                    .expect("the error shows its line");
                format!("{line}\n")
            }
        };
        let e = match source(&program).evaluate() {
            // a warning: the program builds, and the first warning is the one printed
            Ok(p) if warning => p.warnings().into_iter().next().expect("the program warns"),
            Ok(_) => panic!("builds:\n{program}"),
            Err(e) => e,
        };
        assert_eq!(e.render(Some(file), Some(&program)).trim_end(), text.trim_end(), "\n{program}");
        seen += 1;
    }
    assert!(seen >= 4, "the page prints its errors ({seen})");
}

/// Rust, "A tuning file": the program and its tuning file build together, the tuning file's
/// setting is a setting of the program's `App`; the contradiction prints the error the page prints;
/// a field of what the program means is warned about.
#[test]
fn s12_a_tuning_file() {
    use graph_compiler::book::include::Files;
    let blocks = code_blocks(&page("rust/what-the-compiler-makes.md"));
    let at = blocks.iter().position(|(_, t)| t.starts_with("// app.graph: what the program means")).expect("the page's app");
    let given = |tuning: &str| {
        let v: Vec<(&'static str, &'static str)> = vec![("tuning.graph", &*Box::leak(tuning.to_string().into_boxed_str()))];
        Files::Given(Box::leak(v.into_boxed_slice()))
    };
    let (app, tuning) = (&blocks[at].1, &blocks[at + 1].1);
    let p = source(app).files(given(tuning)).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.settings("App").unwrap(), "{ memoize: Recomputed, visible: true }");
    // the contradiction, as the page prints it
    let (app, tuning, printed) = (&blocks[at + 2].1, &blocks[at + 3].1, &blocks[at + 4].1);
    let e = match source(app).files(given(tuning)).evaluate() {
        Ok(_) => panic!("builds"),
        Err(e) => e,
    };
    assert_eq!(e.render(Some("app.graph"), Some(app)).trim_end(), printed.trim_end());
    // the warning: the first line is the program, the second the tuning file
    let lint = &blocks[at + 5].1;
    let (app, tuning) = lint.split_once('\n').unwrap();
    let p = source(app).files(given(tuning)).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert!(p.warnings().iter().any(|w| w.code == "W-TUNING-MEANING"), "{lint}");
}

// ---------------------------------------------------------------- the pages of the book

/// The book's directory of pages, `book/src`.
fn book_src() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../book/src")
}

/// The pages `SUMMARY.md` lists, in its order, as paths under `book/src`.
fn summary_pages() -> Vec<String> {
    let summary = std::fs::read_to_string(book_src().join("SUMMARY.md")).expect("SUMMARY.md");
    summary
        .lines()
        .filter_map(|l| {
            let at = l.find("](")?;
            let rest = &l[at + 2..];
            Some(rest[..rest.find(')')?].to_string())
        })
        .filter(|p| !p.is_empty())
        .collect()
}

/// The text of a page of the book, `chapter/page.md`.
fn page(path: &str) -> String {
    std::fs::read_to_string(book_src().join(path))
        .unwrap_or_else(|e| panic!("the book has no page {path}: {e}"))
}

/// A fence line: the run of three or more backticks or tildes it starts with, and what
/// follows it.
fn fence(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3).then(|| (&t[..n], t[n..].trim()))
}

/// Whether `line` closes the block `open` began: the same character, as many or more, and
/// nothing after it.
fn closes(open: &str, line: &str) -> bool {
    matches!(fence(line), Some((run, "")) if run.starts_with(&open[..1]) && run.len() >= open.len())
}

/// The fenced code blocks of a page: (info string, text).
fn code_blocks(text: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut cur: Option<(String, String, String)> = None;
    for line in text.lines() {
        match cur.as_mut() {
            Some((run, _, _)) if closes(run, line) => {
                let (_, info, b) = cur.take().unwrap();
                blocks.push((info, b));
            }
            Some((_, _, b)) => {
                b.push_str(line);
                b.push('\n');
            }
            None => {
                if let Some((run, info)) = fence(line) {
                    cur = Some((run.to_string(), info.to_string(), String::new()));
                }
            }
        }
    }
    assert!(cur.is_none(), "a code block is not closed");
    blocks
}

/// The `graph` code blocks of `pages` that are programs (they start with a statement), as
/// the book writes them, page after page.
fn program_blocks(pages: &[&str]) -> Vec<String> {
    pages
        .iter()
        .flat_map(|p| code_blocks(&page(p)))
        .filter(|(info, _)| info == "graph")
        .map(|(_, b)| b)
        .filter(|b| {
            let first = b
                .lines()
                .find(|l| !l.trim().is_empty() && !l.trim().starts_with("//"))
                .unwrap_or("");
            // (a name, or a path from one: `operators.add: { … }`, or a rule after either:
            // `operators.add[pair: …]: …`)
            let name: String = first
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
                .collect();
            // (a block that says it is not in the example is an illustration of the page)
            !name.is_empty()
                && (first[name.len()..].starts_with(':') || first[name.len()..].starts_with('['))
                && !b.trim_start().starts_with("// not in the example")
        })
        .collect()
}

/// The code of a program's text, without its layout: comments, `include` lines and white
/// space are left out, and so is a comma before a closing bracket. Two texts of the same
/// statements in the same order, laid out differently, give the same code.
fn code(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        // the code of the line, without a comment after it
        let line = match line.find("//") {
            Some(i) if line[..i].matches('"').count() % 2 == 0 => &line[..i],
            _ => line,
        };
        if line.trim_start().starts_with("include ") {
            continue;
        }
        out.extend(line.chars().filter(|c| !c.is_whitespace()));
    }
    out.replace(",}", "}").replace(",]", "]").replace(",)", ")")
}

/// Where two codes first differ, with a little of each around it.
fn first_difference(book: &str, have: &str) -> String {
    let at = book
        .chars()
        .zip(have.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let around = |s: &str| s.chars().skip(at.saturating_sub(40)).take(80).collect::<String>();
    format!("the book: …{}…\n the files: …{}…", around(book), around(have))
}

/// Asserts that `files`, one after the other, are exactly the program blocks of `pages`: the
/// same statements in the same order, nothing left out and nothing added. The layout may
/// differ.
#[track_caller]
fn files_are_blocks(pages: &[&str], files: &[&str]) {
    let blocks = program_blocks(pages);
    assert!(!blocks.is_empty(), "no program blocks on {pages:?}");
    let book: String = blocks.iter().map(|b| code(b)).collect();
    let have: String = files.iter().map(|f| code(f)).collect();
    assert!(book == have, "{pages:?} and the files differ:\n {}", first_difference(&book, &have));
}

/// The statements of a code (`code`), each with its `;`: cut at each `;` outside brackets
/// and texts.
fn statements(code: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth, mut in_text, mut escaped) =
        (Vec::new(), String::new(), 0i32, false, false);
    for c in code.chars() {
        cur.push(c);
        if in_text {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_text = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth == 0 => out.push(std::mem::take(&mut cur)),
            _ => {}
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Asserts that every statement of every program block of `pages` is in `files` (which may
/// have more): for an example that shows more than its pages do. The layout may differ.
#[track_caller]
fn blocks_are_in(pages: &[&str], files: &[&str]) {
    let blocks = program_blocks(pages);
    assert!(!blocks.is_empty(), "no program blocks on {pages:?}");
    let have: String = files.iter().map(|f| code(f)).collect();
    for b in &blocks {
        for s in statements(&code(b)) {
            assert!(have.contains(&s), "the example lacks this statement of {pages:?}:\n{s}\n(in the block\n{b})");
        }
    }
}

/// The pages of a chapter, as `SUMMARY.md` lists them: its first page and the pages under it.
fn chapter(dir: &str) -> Vec<String> {
    let prefix = format!("{dir}/");
    summary_pages().into_iter().filter(|p| p.starts_with(&prefix)).collect()
}

#[test]
fn every_page_of_the_summary_is_there_and_its_blocks_say_their_language() {
    let pages = summary_pages();
    assert!(pages.len() > 60, "only {} pages", pages.len());
    let mut graph_blocks = 0;
    for p in &pages {
        for (info, _) in code_blocks(&page(p)) {
            assert!(
                ["graph", "rust", "text", "sh", "toml"].contains(&info.as_str()),
                "{p}: a code block of language {info:?}: a block of the language is ```graph"
            );
            graph_blocks += usize::from(info == "graph");
        }
    }
    assert!(graph_blocks > 100, "only {graph_blocks} graph blocks");
}

/// The `graph` blocks of a page that contain one of `markers`, in the page's order.
fn marked_blocks(path: &str, markers: &[&str]) -> Vec<String> {
    let blocks: Vec<String> = code_blocks(&page(path))
        .into_iter()
        .filter(|(info, b)| info == "graph" && markers.iter().any(|m| b.contains(m)))
        .map(|(_, b)| b)
        .collect();
    for m in markers {
        assert!(blocks.iter().any(|b| b.contains(m)), "{path}: no block has {m:?}");
    }
    blocks
}

/// The program a page of the State chapter makes: its `graph` blocks, in order, but for those
/// that only repeat the library's definitions (`EventMapping`, `Recurrence`, …), which the library
/// already has.
fn state_program(paths: &[&str]) -> String {
    let lib = graph_syntax::book::parse_program_str(graph_compiler::book::library::LIBRARY_SOURCE).unwrap();
    let lib_names: Vec<String> = lib
        .items
        .iter()
        .filter_map(|i| match i {
            graph_syntax::book::Item::Statement(st) => st.left.as_name().map(|n| n.name.to_string()),
            _ => None,
        })
        .collect();
    let mut out = String::new();
    let mut included = false;
    for path in paths {
        for (info, b) in code_blocks(&page(path)) {
            if info != "graph" {
                continue;
            }
            let p = graph_syntax::book::parse_program_str(&b).unwrap_or_else(|e| panic!("{path}: {e}\n{b}"));
            let all_library = p.items.iter().all(|i| match i {
                graph_syntax::book::Item::Statement(st) => st.left.as_name().is_some_and(|n| lib_names.iter().any(|q| *q == n.name)),
                _ => false,
            });
            if !all_library {
                // the HTML library, as `graph-html` has it, once
                let b = match (b.contains("include \"html.graph\";"), included) {
                    (true, false) => {
                        included = true;
                        b.replace("include \"html.graph\";", include_str!("../../../graph-html/html.graph"))
                    }
                    _ => b.replace("include \"html.graph\";", ""),
                };
                out.push_str(&b);
                out.push('\n');
            }
        }
    }
    out
}

/// The rates on the sending page (`quiet`, `at_most`, `in_groups_of`), run on the runtime:
/// the clock's `Tick` answers the newest `TickRequest`.
#[test]
fn the_rates_on_the_sending_page_run() {
    use graph_compiler::book::events::App;
    let src = state_program(&["state/senders.md"]);
    let (mut a, _) = App::new(&src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    let texts = |s: Vec<graph_compiler::book::events::Sent>| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut after = None;
    for t in ["a", "ap", "app"] {
        let out = a.handle_into("typed", &format!("Typed: {{ text: {t:?} }}")).unwrap();
        assert_eq!(texts(out.clone()), vec!["TickRequest: { to: clock, ms: 300 }"]);
        after = out.into_iter().next();
    }
    assert_eq!(texts(a.reply(&after.unwrap(), "Tick").unwrap()), vec!["Query: { to: finder, text: \"app\" }"]);
    let moves: Vec<usize> = [0, 20, 50, 80, 101].iter().map(|t| a.handle_into("pointer", &format!("Moved: {{ x: 1, y: 2, time_ms: {t} }}")).unwrap().len()).collect();
    assert_eq!(moves, vec![1, 0, 1, 0, 1]);
    for c in [1, 2, 6, 4] {
        a.handle_into("samples", &format!("Sample: {{ celsius: {c} }}")).unwrap();
    }
    assert_eq!(a.show("[t.celsius for t in totals]").unwrap(), "[9]");
    assert_eq!(a.show("summed.event.len").unwrap(), "3");
}

#[test]
fn the_state_chapter_runs() {
    use graph_compiler::book::events::App;
    let start = |paths: &[&str]| {
        let src = state_program(paths);
        match App::new(&src) {
            Ok((a, out)) => (a, out.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
            Err(e) => panic!("{paths:?}: {e}\n{src}"),
        }
    };
    let handle = |a: &mut App, e: &str| -> Vec<String> {
        a.handle(e).unwrap_or_else(|x| panic!("{e}: {x}")).iter().map(|s| s.to_string()).collect()
    };
    // the chapter's opening page: the counter
    let (mut a, _) = start(&["state/README.md"]);
    handle(&mut a, "OnClick: { to: counter }");
    assert_eq!(a.show("counter.count").unwrap(), "1");
    // inputs and topics: three fields, a log of the newest notices
    let (mut a, _) = start(&["state/receivers.md"]);
    handle(&mut a, "Typed: { to: email, text: \"ann@x\" }");
    handle(&mut a, "Typed: { to: email, text: \"ann@y\" }");
    handle(&mut a, "Notice: { to: notices, text: \"a\" }");
    handle(&mut a, "Notice: { to: notices, text: \"b\" }");
    assert_eq!(a.show("email.text").unwrap(), "\"ann@y\"");
    assert_eq!(a.show("name.text").unwrap(), "\"\"");
    assert_eq!(a.show("log.lines").unwrap(), "[\"b\", \"a\"]");
    // what a value takes is what its arms name: `Click` and `Reset`, not `OnClick`
    handle(&mut a, "Click: { to: clicks }");
    handle(&mut a, "Click: { to: clicks }");
    assert_eq!(a.show("clicks.count").unwrap(), "2");
    handle(&mut a, "Reset: { to: clicks }");
    assert_eq!(a.show("clicks.count").unwrap(), "0");
    assert!(a.handle("OnClick: { to: clicks }").is_err());
    handle(&mut a, "OnClick: { to: counter }");
    assert_eq!(a.show("counter.count").unwrap(), "1");
    // sending: the viewer's request to `files` and the file's answers; the router
    let (mut a, _) = start(&["state/senders.md"]);
    let out = a.handle("Load: { to: viewer, path: \"a.txt\" }").unwrap();
    assert_eq!(out.iter().map(|s| s.to_string()).collect::<Vec<_>>(), vec!["ReadFile: { to: files, path: \"a.txt\" }"]);
    for answer in ["Opened: { size: 2 }", "Chunk: { text: \"hi\" }", "Ended"] {
        a.reply(&out[0], answer).unwrap();
    }
    assert_eq!(a.show("viewer.shown").unwrap(), "\"hi\"");
    assert_eq!(handle(&mut a, "Alarm: { to: incoming, level: 3 }"), vec!["Alarm: { to: pager, level: 3 }"]);
    handle(&mut a, "Reading: { to: incoming, room: hall, value: 21 }");
    assert_eq!(a.show("hall.steps.len").unwrap(), "1");
    // to itself by its name; with no `to`, outside
    assert!(handle(&mut a, "Pressed: { to: bell }").is_empty());
    assert_eq!(a.show("bell.dings").unwrap(), "1");
    assert_eq!(handle(&mut a, "Pressed: { to: loud }"), vec!["Rang"]);
    handle(&mut a, "Pressed: { to: front_bell }");
    assert_eq!(a.show("[front_bell.events.len, back_bell.events.len]").unwrap(), "[2, 0]");
    // rows in a list: rows keyed by the place of their `Add` (places count from 0)
    let (mut a, _) = start(&["state/things-in-a-list.md"]);
    handle(&mut a, "Add: { to: todos, title: \"milk\" }");
    handle(&mut a, "Add: { to: todos, title: \"eggs\" }");
    handle(&mut a, "Toggle: { to: todos.rows.at[1] }");
    handle(&mut a, "Delete: { to: todos.rows.at[0] }");
    assert_eq!(a.show("todos.shown").unwrap(), "[\"eggs\"]");
    assert_eq!(a.show("todos.rows.at[1].done").unwrap(), "true");
    assert_eq!(a.show("todos.rows.at[0].done").unwrap(), "false");
    // step by step: a door, a filter
    let (mut a, _) = start(&["state/machines.md"]);
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Lock: { to: front_door }");
    assert_eq!(a.show("front_door.status").unwrap(), "Open");
    assert_eq!(a.show("front_door.state.status").unwrap(), "Open");
    assert_eq!(a.show("front_door.states[-1].status").unwrap(), "Closed");
    handle(&mut a, "Reading: { to: kitchen, value: 30f64 }");
    assert_eq!(a.show("room.value").unwrap(), "28f64");
    assert_eq!(a.show("check_filter").unwrap(), "0.9600000000000001f64");
    // watching values, over the series of the page before it
    let (mut a, first) = start(&["state/machines.md", "state/watching.md"]);
    assert_eq!(first, vec!["Cooled: { to: pager }"]);
    assert_eq!(a.show("[[m.old, m.new] for m in notices.reversed]").unwrap(), "[[None, Closed]]");
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Push: { to: back_door }");
    assert_eq!(a.show("[[m.old, m.new] for m in notices.reversed]").unwrap(), "[[None, Closed], [Closed, Open]]");
    // (`alarm` and `too_hot` each send one)
    assert_eq!(handle(&mut a, "Reading: { to: kitchen, value: 60f64 }"), vec!["TooHot: { to: pager }", "TooHot: { to: pager }"]);
    assert!(handle(&mut a, "Reading: { to: kitchen, value: 60f64 }").is_empty());
    // a change inside a handler: the thermostat compares itself one step ago
    assert_eq!(handle(&mut a, "Temperature: { to: hall, celsius: 35 }"), vec!["TooHot: { to: pager }"]);
    assert!(handle(&mut a, "SetTarget: { to: hall, celsius: 22 }").is_empty());
    assert_eq!(handle(&mut a, "Temperature: { to: hall, celsius: 20 }"), vec!["Cooled: { to: pager }"]);
    // the outside world: what the values ask as they are made, a timer while the door is
    // open, a client
    let (mut a, first) = start(&["state/machines.md", "state/the-outside-world.md"]);
    assert_eq!(
        first,
        vec![
            "ReadFile: { to: files, path: \"settings.toml\" }",
            "ReadLines: { to: files, path: \"app.log\" }",
            "OpenRequest: { to: files, path: \"out.log\", mode: Append }",
            "WatchEnv: { to: env, name: \"HOME\" }",
            "StopTimer: { to: clock }",
        ]
    );
    let read = a.handle("Show: { to: viewer, value: \"a.txt\" }").unwrap();
    for answer in ["Opened: { size: 3 }", "Chunk: { text: \"abc\" }", "Ended"] {
        a.reply(&read[0], answer).unwrap();
    }
    assert_eq!(a.show("viewer.shown").unwrap(), "\"abc\"");
    // the watch while `switch` is on: asked as it appears, closed as it goes
    let on = a.handle("Toggle: { to: switch }").unwrap();
    assert_eq!(on.iter().map(|s| s.to_string()).collect::<Vec<_>>(), vec!["WatchEnv: { to: env, name: \"HOME\" }"]);
    a.reply(&on[0], "Found: { value: \"/root\" }").unwrap();
    assert_eq!(a.show("panel.home.value").unwrap(), "\"/root\"");
    assert_eq!(handle(&mut a, "Toggle: { to: switch }"), vec!["Close: { to: env }"]);
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StartTimer: { to: clock, every_ms: 1000 }"]);
    assert!(handle(&mut a, "Tick: { to: timer }").is_empty());
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StopTimer: { to: clock }"]);
    let client = format!("{}\nclient: Entity: {{ id }};\n", state_program(&["state/machines.md", "state/the-outside-world.md"]));
    let (mut c, _) = App::new(&client).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        handle(&mut c, "Request: { to: http, conn: client, method: \"GET\", path: \"/x\" }"),
        vec!["Reply: { to: client, status: 200, body: \"hello /x\" }"]
    );
    // (the page: `the_state_chapters_page_runs`)
}

#[test]
fn the_state_chapters_page_runs() {
    use graph_compiler::book::events::App;
    let src = state_program(&["state/the-page.md"]);
    let (mut a, first) = match App::new(&src) {
        Ok((a, out)) => (a, out.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
        Err(e) => panic!("{e}\n{src}"),
    };
    // the page: sent whole at the start (the heading, then the button with its address), then
    // one `TextChange` for a click the button takes itself
    assert!(first.iter().any(|s| s.contains("Insertion") && s.contains("<h1>Clicks</h1>") && s.contains("address: clicks")), "{first:?}");
    assert_eq!(a.show("clicks.html").unwrap(), "\"<button hears>0 clicks</button>\"");
    let click: Vec<String> = a
        .handle("Click: { to: clicks, target: { value: \"\", checked: false }, time_ms: 0 }")
        .unwrap()
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert!(click.len() == 1 && click[0].contains("TextChange") && click[0].contains("\"1 clicks\""), "{click:?}");
    // a row: its box and its × each send an event with no `to`, which goes to the row around
    // them; the box's `checked` is one `AttributeChange`
    let click = "target: { value: \"\", checked: false }, time_ms: 0";
    a.handle("Add: { to: todos, title: \"milk\" }").unwrap();
    let k = a.show("todos.rows.keys[0]").unwrap();
    let ticked: Vec<String> = a.handle(&format!("Click: {{ to: todos.rows.at[{k}].box, {click} }}")).unwrap().iter().map(|s| s.to_string()).collect();
    assert!(ticked.len() == 1 && ticked[0].contains("AttributeChange") && ticked[0].contains("\"checked\""), "{ticked:?}");
    assert_eq!(a.show(&format!("todos.rows.at[{k}].done")).unwrap(), "true");
    a.handle(&format!("Click: {{ to: todos.rows.at[{k}].remove, {click} }}")).unwrap();
    assert_eq!(a.show("todos.kept.keys").unwrap(), "[]");
    // what is typed into a plain box goes to the value around it that takes `InputEvent`
    a.handle("InputEvent: { to: greeting, target: { value: \"Ann\", checked: false }, time_ms: 0 }").unwrap();
    assert_eq!(a.show("greeting.typed").unwrap(), "\"Ann\"");
}

#[test]
fn s11_the_units_library_is_the_book() {
    // the library is the pages of quantities and operators; `using-it` is the examples of
    // its use (`s11_units_examples`), and `at-run-time` is `pace`
    files_are_blocks(
        &["units/quantities.md", "units/operators.md"],
        &[include_str!("../../examples/units/units.graph")],
    );
    files_are_blocks(
        &["units/at-run-time.md"],
        &[include_str!("../../examples/units_book/pace.graph")],
    );
    // and each example includes the library
    for f in [
        include_str!("../../examples/units_book/pace.graph"),
        include_str!("../../examples/sensor/sensor.graph"),
    ] {
        assert!(f.contains("include \"../units/units.graph\";"), "{f}");
    }
}

#[test]
fn s14_the_sensor_is_the_example_and_builds() {
    let pages = chapter("sensor");
    let pages: Vec<&str> = pages.iter().map(String::as_str).collect();
    files_are_blocks(&pages, &[include_str!("../../examples/sensor/sensor.graph")]);
    // through the Rust boundary, which reads its `build.visible` lines as `graph!` does
    if let Err(d) =
        graph_compiler::Source::text("include \"examples/sensor/sensor.graph\";").lower()
    {
        panic!("{}: {}", d.code, d.message);
    }
}

#[test]
fn s15_the_reactive_page_is_the_example_and_builds() {
    // the example has more than the chapter shows (escaping, a sidebar): its blocks are in
    // it, and in the HTML library it includes, whose shapes are the chapter's
    let pages = chapter("page");
    let pages: Vec<&str> = pages.iter().map(String::as_str).collect();
    blocks_are_in(
        &pages,
        &[
            include_str!("../../examples/reactive_page/page.graph"),
            include_str!("../../../graph-html/html.graph"),
            graph_compiler::book::library::LIBRARY_SOURCE,
        ],
    );
    // through the Rust boundary, which reads its `build.visible` lines as `graph!` does
    if let Err(d) =
        graph_compiler::Source::text("include \"examples/reactive_page/page.graph\";").lower()
    {
        panic!("{}: {}", d.code, d.message);
    }
}

fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string()
}

#[test]
fn s12_extern_store() {
    // `Reading.build.rust: "crate::Reading";` with a store of the user's own is in book_rust.rs;
    // here the definition alone gets a generated store
    let code = expand("Reading: { x: Int32, y: Int32, z: Int32 };\nReading.build.visible: true;");
    assert!(code.contains("pub struct Reading"), "{code}");
}

/// Names, "The whole value: `self`": the page's blocks, as the page writes them.
#[test]
fn s3_the_whole_value_self() {
    let blocks: Vec<String> = code_blocks(&page("names/naming-the-value.md"))
        .into_iter()
        .filter(|(info, _)| info == "graph")
        .map(|(_, b)| b)
        .collect();
    let block = |marker: &str| -> String {
        blocks.iter().find(|b| b.contains(marker)).unwrap_or_else(|| panic!("no block has {marker:?}")).clone()
    };
    let room = block("Room: {");
    shows(&room, "size", "12");
    shows(&room, "has", "[\"area\", \"floor\", \"h\", \"names\", \"w\"]");
    // the prelude's statement, as the page shows it
    assert!(graph_compiler::book::library::LIBRARY_SOURCE.contains(block("(s: {}).self").trim()));
    let doc = block("Doc: {");
    shows(&doc, "label", "\"Notes\"");
    shows(&doc, "to", "\"Notes\"");
    let log = block("Log: {");
    shows(&log, "one", "[2, 1]");
    let budget = block("Budget: {");
    let (fine, over) = budget.split_once("over:").expect("the budget that is over");
    shows(&format!("{fine}v: trip.hotel_cost;"), "v", "80");
    does_not_build(&format!("{fine}over:{over}"));
    let money = block("Money: {");
    shows(&money, "shown", "\"12.50 EUR\"");
    shows(&money, "same", "true");
}
