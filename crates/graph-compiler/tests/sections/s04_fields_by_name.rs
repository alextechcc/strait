//! Data structures, "Reading a field by its name": `s[k]` reads the member of `s` that `k`
//! names. A text names a field, a whole number a position of a list; the read must be known
//! to be there, as `s.x` and `xs[i]` must, and `get` is the read that answers `Missing`.

use super::support::*;

const POINT: &str = "point: { x: 3, y: 4 };\n";

fn with(extra: &str) -> String {
    format!("{POINT}{extra}")
}

// ---------------------------------------------------------------- a name known when compiling

#[test]
fn a_known_text_is_the_field_of_that_name() {
    shows(&with("a: point[\"x\"];"), "a", "3");
    shows(&with("which: \"y\";\nb: point[which];"), "b", "4");
    // exactly `.name`: the same set
    assert_eq!(type_of(&with("a: point[\"x\"];"), "a"), type_of(&with("a: point.x;"), "a"));
}

#[test]
fn a_known_text_that_names_no_field_is_the_error_of_dot() {
    let src = with("a: point[\"z\"];");
    let e = source(&src).evaluate().err().expect("refused");
    assert_eq!(e.code, "E-NO-FIELD");
    assert!(e.message.contains("nothing says `point` (a struct) has a field `z`"), "{e}");
    does_not_build(&with("a: point.z;"));
}

#[test]
fn any_value_with_fields_is_read_by_name() {
    // a number's operator field, a list's own field
    shows("v: (3[\"add\"]: { left: 3, right: 4 }).value;", "v", "7");
    shows("xs: [5, 6, 7];\nv: xs[\"len\"];", "v", "3");
    // positions are unchanged
    shows("xs: [5, 6, 7];\nv: xs[1];", "v", "6");
}

#[test]
fn a_name_dot_cannot_write_is_read_with_brackets() {
    shows(
        "ops: { k: v for [k, v] in [[\"+\", \"add\"], [\"*\", \"mul\"]] };\nf: ops[\"*\"];",
        "f",
        "\"mul\"",
    );
}

// ---------------------------------------------------------------- one of some names

#[test]
fn one_of_some_names_is_the_union_of_their_fields() {
    let src = with("f: { k: \"x\" | \"y\", v: point[k] };\nw: f.v;");
    assert_eq!(type_of(&src, "w"), "3 | 4");
    // given a name, the one it names
    shows(&with("f: { k: \"x\" | \"y\", v: point[k] };\nw: (f: { k: \"y\" }).v;"), "w", "4");
    // a field the name cannot be is not in the set
    let src = "s: { a: 1, b: 2, c: 3 };\nf: { k: \"a\" | \"b\", v: s[k] };\nw: f.v;";
    assert_eq!(type_of(src, "w"), "1 | 2");
}

#[test]
fn a_name_chosen_as_the_program_runs_reads_the_field_it_names() {
    // (read with `c` nobody narrows, `c` is all of `Bool`, and each arm takes its part,
    // OPEN_QUESTIONS 95, 123; for Rust `c` is an input and the arm is chosen as the program runs)
    let src = "s: { a: 1, b: 2 };\nf: { c: Bool, v: s[match c { true => \"a\", false => \"b\" }] };\nw: f.v;";
    assert_eq!(type_of(src, "w"), "1 | 2");
    let left = program("s: { a: 1, b: 2 };\nf: { c: Bool, v: s[match c { true => \"a\", false => \"b\" }] };").what_is_left("f").unwrap();
    assert!(left.contains("match c"), "{left}");
    shows(
        "s: { a: 1, b: 2 };\nf: { c: Bool, v: s[match c { true => \"a\", false => \"b\" }] };\nw: (f: { c: false }).v;",
        "w",
        "2",
    );
}

#[test]
fn a_name_that_may_name_no_field_does_not_build() {
    let e = source(&with("f: { k: \"x\" | \"q\", v: point[k] };\nw: f.v;"))
        .evaluate()
        .err()
        .expect("refused");
    assert_eq!(e.code, "E-NO-FIELD");
    assert!(e.message.contains("`point`") && e.message.contains("`q`"), "{e}");
    assert!(e.because.iter().any(|b| b.contains("\"q\"")), "{e:?}");
}

// ---------------------------------------------------------------- any text

#[test]
fn any_text_must_be_narrowed_first() {
    let e = source(&with("f: { k: Str, v: point[k] };\nw: f.v;"))
        .evaluate()
        .err()
        .expect("refused");
    assert_eq!(e.code, "E-NO-FIELD");
    assert!(e.help.as_deref().is_some_and(|h| h.contains("`get`")), "{e:?}");
    // narrowed with a `match`, as a position is
    let src = with("f: { k: Str, v: match k { n: (\"x\" | \"y\") => point[n], _ => 0 } };\nw: f.v;");
    // (a field nobody narrows is its set, OPEN_QUESTIONS 95, and each arm takes its part, #123)
    assert_eq!(type_of(&src, "w"), "3 | 4 | 0");
    shows(
        &with("f: { k: Str, v: match k { n: (\"x\" | \"y\") => point[n], _ => 0 } };\nw: (f: { k: \"q\" }).v;"),
        "w",
        "0",
    );
}

#[test]
fn get_is_the_read_that_answers_missing() {
    shows(&with("g: (get: { from: point, at: \"q\" }).value;"), "g", "Missing");
    shows(&with("g: (get: { from: point, at: \"y\" }).value;"), "g", "4");
}

// ---------------------------------------------------------------- open and closed structs

#[test]
fn only_and_open_structs_are_read_the_same_way() {
    let only = "P: (Closed: { of: { x: Int32, y: Int32 } }).value;\np: P: { x: 1, y: 2 };\n";
    assert_eq!(type_of(&format!("{only}f: {{ k: \"x\" | \"y\", v: p[k] }};\nw: f.v;"), "w"), "1 | 2");
    does_not_build(&format!("{only}f: {{ k: \"x\" | \"q\", v: p[k] }};\nw: f.v;"));
    // the open one: a value has the fields it is known to have
    does_not_build("p: { x: 1, y: 2 };\nf: { k: \"x\" | \"q\", v: p[k] };\nw: f.v;");
}

// ---------------------------------------------------------------- maps

#[test]
fn a_maps_known_names_are_read_by_name() {
    let m = "m: { k: v for [k, v] in [[\"a\", 1], [\"b\", 2]] };\n";
    shows(&format!("{m}x: m[\"b\"];"), "x", "2");
    assert_eq!(type_of(&format!("{m}f: {{ k: \"a\" | \"b\", v: m[k] }};\nw: f.v;"), "w"), "1 | 2");
    does_not_build(&format!("{m}x: m[\"c\"];"));
}

#[test]
fn a_name_in_str_of_a_map_from_rust_is_read_with_get() {
    let src = "Prices: { k: Int32 for k in Str };\nf: { prices: Prices, at: Str, v: prices[at] };\nw: f.v;";
    let e = source(src).evaluate().err().expect("refused");
    assert_eq!(e.code, "E-NO-FIELD", "{e}");
    assert!(e.help.as_deref().is_some_and(|h| h.contains("`get`")), "{e:?}");
    builds("Prices: { k: Int32 for k in Str };\nf: { prices: Prices, at: Str, v: match (get: { from: prices, at }).value { Missing => -1, c => c } };\nw: f.v;");
}

// ---------------------------------------------------------------- the motivating uses

#[test]
fn a_syntax_table_reads_each_operator_by_the_name_its_row_gives() {
    let src = "Binary:     { left: Number | F64, right: Number | F64 };\n\
               binary_ops: { k: v for [k, v] in [[\"+\", \"add\"], [\"*\", \"mul\"]] };\n\
               binary:     { op: { ..Binary, value: ((left[f] | right[f]): { left, right }).value }\n\
               \x20             for op: f in binary_ops };\n\
               three:      (binary[\"+\"]: { left: 1, right: 2 }).value;\n\
               six:        (binary[\"*\"]: { left: 2, right: 3 }).value;\n";
    shows(src, "three", "3");
    shows(src, "six", "6");
}

#[test]
fn fields_chosen_by_a_walk() {
    let src = "Point: { x: Int32, y: Int32, z: Int32 };\n\
               flat:  { p: Point, value: { n: p[n] for n in in [\"x\", \"z\"] } };\n\
               v:     (flat: { p: { x: 1, y: 2, z: 3 } }).value;";
    shows(src, "v", "{ x: 1, z: 3 }");
}

#[test]
fn a_config_read_by_a_key() {
    let src = "config: { port: 80, host: \"local\" };\nkey: \"port\";\nv: config[key];";
    shows(src, "v", "80");
}

// ---------------------------------------------------------------- a list is what Empty or Cons made

// A whole number reads a position of a list and the field of that name of any other struct.
// What tells them apart is what made the value (`List: Empty | Cons`), never what its fields
// are called: a struct with fields called `first`, `len` and `rest` is read by its names.
#[test]
fn a_struct_with_fields_called_first_and_len_is_read_by_its_names() {
    shows("s: { i: n for [i, n] in [[0, \"a\"], [\"first\", 1]] };\nr: s[0];", "r", "\"a\"");
    shows(
        "s: { i: n for [i, n] in [[0, \"a\"], [\"len\", 5], [\"rest\", 2]] };\nr: s[0];",
        "r",
        "\"a\"",
    );
    // the same struct by its other names, and a list written out with the library's shapes
    // by its positions
    shows("s: { i: n for [i, n] in [[0, \"a\"], [\"len\", 5]] };\nr: s[\"len\"];", "r", "5");
    shows("s: Cons: { first: 10, rest: Cons: { first: 20, rest: Empty } };\nr: s[1];", "r", "20");
}
