//! Data structures, "Reading a field by its name" and "Members at a key" (OPEN_QUESTIONS 159):
//! brackets read a value's entries, `.` its fields, and the two never meet. A struct has only
//! the entries it writes; its fields are read by a name worked out through `s.fields`, the
//! struct's fields seen as entries, and an entry or a field that may be none is given a default
//! with `or`.

use super::support::*;

const POINT: &str = "point: { x: 3, y: 4 };\n";

fn with(extra: &str) -> String {
    format!("{POINT}{extra}")
}

fn refused(src: &str) -> graph_compiler::book::Error {
    source(src).evaluate().err().expect("refused")
}

// ---------------------------------------------------------------- fields are no entries

#[test]
fn a_struct_that_writes_no_entries_has_none() {
    let e = refused(&with("a: point[\"x\"];"));
    assert_eq!(e.code, "E-NO-ENTRIES", "{e}");
    assert!(e.help.as_deref().is_some_and(|h| h.contains("`point.x`")), "{e:?}");
    let e = refused(&with("a: [k for [k, _] in point];"));
    assert_eq!(e.code, "E-NO-ENTRIES", "{e}");
    assert!(e.help.as_deref().is_some_and(|h| h.contains(".fields")), "{e:?}");
}

#[test]
fn a_lists_entries_are_its_positions() {
    shows("xs: [5, 6, 7];\nv: xs[1];", "v", "6");
    shows("xs: [5, 6, 7];\nv: xs[3] or 0;", "v", "0");
    let e = refused("xs: [5, 6, 7];\nv: xs[\"len\"];");
    assert_eq!(e.code, "E-NO-ENTRIES", "{e}");
    assert!(e.help.as_deref().is_some_and(|h| h.contains("`xs.len`")), "{e:?}");
}

#[test]
fn a_record_holds_fields_and_entries_side_by_side() {
    let src = "stock: { owner: \"Ann\", self[item for [item, n] in [[\"tea\", 3], [\"owner\", 9]]]: n };\n\
               o: stock.owner;\nso: stock[\"owner\"] or 0;\ntea: stock[\"tea\"] or 0;\njam: stock[\"jam\"] or 0;\n\
               keys: [k for [k, _] in stock];\nnames: [k for [k, _] in stock.fields];";
    shows(src, "o", "\"Ann\"");
    shows(src, "so", "9");
    shows(src, "tea", "3");
    shows(src, "jam", "0");
    shows(src, "keys", "[\"owner\", \"tea\"]");
    shows(src, "names", "[\"owner\"]");
}

#[test]
fn an_entry_named_like_what_every_struct_has_is_data() {
    let src = "m[k for [k, v] in [[\"self\", 1], [\"len\", 2], [\"fields\", 3]]]: v;\n\
               a: m[\"self\"] or 0;\nb: m[\"len\"] or 0;\nc: m[\"fields\"] or 0;";
    shows(src, "a", "1");
    shows(src, "b", "2");
    shows(src, "c", "3");
}

#[test]
fn a_rule_writes_entries() {
    shows("double[n: Int]: n * 2;\nv: double[4];", "v", "8");
    shows("half[n: Int: % 2 == 0]: n / 2;\nv: half[7] or 0;", "v", "0");
    shows("v: operators.add[{ left: 3, right: 4 }];", "v", "7");
    // a rule over a set that cannot be listed lists none of its keys
    let e = refused("double[n: Int]: n * 2;\nv: [k for [k, _] in double];");
    assert_eq!(e.code, "E-WALK", "{e}");
    // keys below 0
    shows("neg[k for k in [-2, 3]]: k * 10;\nv: neg[-2];", "v", "-20");
}

#[test]
fn entries_written_one_by_one_are_walked() {
    let src = "close[\"(\"]: \")\";\nclose[\"[\"]: \"]\";\nc: close[\"(\"];\nks: [k for [k, _] in close];";
    shows(src, "c", "\")\"");
    shows(src, "ks", "[\"(\", \"[\"]");
    shows("empty[k for [k, v] in []]: v;\nv: [k for [k, _] in empty];", "v", "[]");
}

#[test]
fn a_name_dot_cannot_write_is_an_entry() {
    shows(
        "ops[k for [k, v] in [[\"+\", \"add\"], [\"*\", \"mul\"]]]: v;\nf: ops[\"*\"];",
        "f",
        "\"mul\"",
    );
}

#[test]
fn entries_are_printed_after_the_fields() {
    shows(
        "s: { a: 1, self[k for [k, v] in [[\"b\", 2]]]: v };",
        "s",
        "{ a: 1, self[\"b\"]: 2 }",
    );
}

// ---------------------------------------------------------------- fields by a worked-out name

#[test]
fn fields_reads_a_field_by_its_name() {
    shows(&with("a: point.fields[\"x\"];"), "a", "3");
    shows(&with("which: \"y\";\nb: point.fields[which];"), "b", "4");
    shows(&with("c: point.fields[\"q\"] or 0;"), "c", "0");
    shows(&with("names: [k for [k, _] in point.fields];"), "names", "[\"x\", \"y\"]");
    // what every struct has is no field it lists
    shows(&with("s: point.fields[\"self\"] or 0;"), "s", "0");
}

#[test]
fn one_of_some_names_is_the_union_of_their_fields() {
    let src = with("f: { k: \"x\" | \"y\", v: point.fields[k] };\nw: f.v;");
    assert_eq!(type_of(&src, "w"), "3 | 4");
    shows(&with("f: { k: \"x\" | \"y\", v: point.fields[k] };\nw: (f: { k: \"y\" }).v;"), "w", "4");
    let src = "s: { a: 1, b: 2, c: 3 };\nf: { k: \"a\" | \"b\", v: s.fields[k] };\nw: f.v;";
    assert_eq!(type_of(src, "w"), "1 | 2");
}

#[test]
fn a_name_that_may_name_no_field_is_given_a_default() {
    shows(&with("f: { k: Str, v: point.fields[k] or 0 };\nw: (f: { k: \"q\" }).v;"), "w", "0");
    shows(&with("f: { k: Str, v: point.fields[k] or 0 };\nw: (f: { k: \"y\" }).v;"), "w", "4");
}

#[test]
fn a_name_chosen_as_the_program_runs_reads_the_field_it_names() {
    let src = "s: { a: 1, b: 2 };\nf: { c: Bool, v: s.fields[match c { true => \"a\", false => \"b\" }] };\nw: f.v;";
    assert_eq!(type_of(src, "w"), "1 | 2");
    shows(
        "s: { a: 1, b: 2 };\nf: { c: Bool, v: s.fields[match c { true => \"a\", false => \"b\" }] };\nw: (f: { c: false }).v;",
        "w",
        "2",
    );
}

#[test]
fn fields_written_by_a_walk_and_a_rule_over_field_names() {
    let src = "Point: { x: Int32, y: Int32, z: Int32 };\n\
               flat:  { p: Point, value: { fields[n for n in [\"x\", \"z\"]]: p.fields[n] } };\n\
               v:     (flat: { p: { x: 1, y: 2, z: 3 } }).value;";
    shows(src, "v", "{ x: 1, z: 3 }");
    let budget = "Budget: { limit: Int, fields[k: r\".*_cost\"]: Int: <= limit };\n";
    builds(&format!("{budget}b: Budget: {{ limit: 10, food_cost: 4 }};"));
    does_not_build(&format!("{budget}b: Budget: {{ limit: 10, food_cost: 40 }};"));
}

#[test]
fn closed_closes_the_fields() {
    let only = "P: Closed[{ x: Int32, y: Int32 }];\n";
    builds(&format!("{only}p: P: {{ x: 1, y: 2 }};"));
    does_not_build(&format!("{only}p: P: {{ x: 1, y: 2, z: 3 }};"));
}

// ---------------------------------------------------------------- maps

#[test]
fn a_map_is_read_at_its_keys() {
    let m = "m[k for [k, v] in [[\"a\", 1], [\"b\", 2]]]: v;\n";
    shows(&format!("{m}x: m[\"b\"] or 0;"), "x", "2");
    shows(&format!("{m}x: m[\"c\"] or 0;"), "x", "0");
    assert_eq!(type_of(&format!("{m}f: {{ k: \"a\" | \"b\", v: m[k] }};\nw: f.v;"), "w"), "1 | 2");
}

#[test]
fn map_gives_keys_values_and_len() {
    let src = "tally: Map: { self[k for [k, v] in [[\"b\", 2], [\"a\", 1], [\"len\", 9]]]: v };\n\
               ks: tally.keys;\nvs: tally.values;\nn: tally.len;\nat_len: tally[\"len\"] or 0;";
    shows(src, "ks", "[\"a\", \"b\", \"len\"]");
    shows(src, "vs", "[1, 2, 9]");
    shows(src, "n", "3");
    shows(src, "at_len", "9");
}

#[test]
fn a_map_from_rust_is_read_with_or() {
    builds("Prices[k: Str]: Int32;\nf: { prices: Prices, at: Str, v: prices[at] or -1 };\nw: f.v;");
}

// ---------------------------------------------------------------- the motivating uses

#[test]
fn a_syntax_table_reads_each_operator_by_the_name_its_row_gives() {
    let src = "Binary:     { left: Number, right: Number };\n\
               binary_ops[k for [k, v] in [[\"+\", \"add\"], [\"*\", \"mul\"]]]: v;\n\
               binary[op for [op, f] in binary_ops]: { ..Binary, value: operators.fields[f][{ left, right }] };\n\
               three:      (binary[\"+\"]: { left: 1, right: 2 }).value;\n\
               six:        (binary[\"*\"]: { left: 2, right: 3 }).value;\n";
    shows(src, "three", "3");
    shows(src, "six", "6");
}

#[test]
fn a_config_read_by_a_key() {
    let src = "config: { port: 80, host: \"local\" };\nkey: \"port\";\nv: config.fields[key];";
    shows(src, "v", "80");
}

// A whole number reads a position of a list and an entry of any other value. What tells them
// apart is what made the value (`List: Empty | Cons`), never what its fields are called.
#[test]
fn a_struct_with_entries_called_first_and_len_is_read_by_its_keys() {
    shows("s[i for [i, n] in [[0, \"a\"], [\"first\", 1]]]: n;\nr: s[0];", "r", "\"a\"");
    shows("s[i for [i, n] in [[0, \"a\"], [\"len\", 5]]]: n;\nr: s[\"len\"] or 0;", "r", "5");
    shows("s: Cons: { first: 10, rest: Cons: { first: 20, rest: Empty } };\nr: s[1];", "r", "20");
}
