//! Book section 7, "Walking with for": lists written by `for`, structs from pairs, joins.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

// ---------------------------------------------------------------------------------------
// 7. Walking with for
// ---------------------------------------------------------------------------------------

pub(crate) const XS: &str = "xs: [3, 1, 2];\n";

#[test]
fn for_in_brackets_changes_each_member() {
    shows(
        &format!("{XS}doubled: [x * 2 for x in xs];"),
        "doubled",
        "[6, 2, 4]",
    );
}

#[test]
fn for_pattern_chooses_members() {
    shows(&format!("{XS}big: [x for x: > 1 in xs];"), "big", "[3, 2]");
}

#[test]
fn for_pattern_takes_members_apart() {
    shows(
        "pairs: [[1, \"one\"], [2, \"two\"]];\nfirsts: [a for [a, b] in pairs];",
        "firsts",
        "[1, 2]",
    );
}

#[test]
fn members_that_do_not_fit_the_pattern_are_left_out() {
    shows(
        "xs: [[1, 2], [3], [4, 5]];\nys: [a for [a, b] in xs];",
        "ys",
        "[1, 4]",
    );
}

#[test]
fn a_pattern_keeps_members() {
    shows(&format!("{XS}evens: [x for x: % 2 == 0 in xs];"), "evens", "[2]");
    // a later pattern may read an earlier walked name
    shows("ys: [1, 2, 3];\nup: [[a, b] for a in ys for b: > a in ys];", "up", "[[1, 2], [1, 3], [2, 3]]");
    // a test of several walked names is a pattern on a list that holds its result
    shows(
        "ys: [1, 2, 3];\nsum4: [[a, b] for [a, b, true] in [[a, b, a + b == 4] for a in ys for b in ys]];",
        "sum4",
        "[[1, 3], [2, 2], [3, 1]]",
    );
}

#[test]
fn a_condition_after_the_in_parts_is_refused() {
    let e = source(&format!("{XS}evens: [x for x in xs for x % 2: 0];")).evaluate().err().expect("refused");
    assert_eq!(e.code, "E-SYNTAX");
    assert!(e.message.contains("keeps the members its pattern fits"), "{}", e.message);
    assert!(
        e.help.as_deref().unwrap_or("").contains("`for x: % 2 == 0 in xs`"),
        "{:?}",
        e.help
    );
}

#[test]
fn two_in_parts_give_every_combination() {
    shows(
        "grid: [[x, y] for x in 0..3 for y in 0..2];",
        "grid",
        "[[0, 0], [0, 1], [1, 0], [1, 1], [2, 0], [2, 1]]",
    );
}

#[test]
fn name_in_two_in_parts_joins_two_walks() {
    shows(
        "prices: { apple: 3, pear: 2 };\ncounts: { apple: 4, pear: 5 };\n\
         cost[k for [k, p] in (data: { struct: prices }).value for [k, c] in (data: { struct: counts }).value]: p * c;",
        "cost",
        "{ apple: 12, pear: 10 }",
    );
}

#[test]
fn join_keeps_only_names_in_both() {
    shows(
        "prices: { apple: 3, pear: 2 };\ncounts: { apple: 4, kiwi: 5 };\n\
         cost[k for [k, p] in (data: { struct: prices }).value for [k, c] in (data: { struct: counts }).value]: p * c;",
        "cost",
        "{ apple: 12 }",
    );
}

#[test]
fn for_in_braces_walks_fields() {
    shows(
        "point: { x: 3, y: 4 };\ntwice[k for [k, v] in (data: { struct: point }).value]: v * 2;",
        "twice",
        "{ x: 6, y: 8 }",
    );
}

// A struct is walked as its fields whatever they are called: one with fields called `first`
// and `len` is no list (a list is a value of the library's `Empty` or `Cons`), and neither is
// `main` of a program that names its own `first`, which the postlude's passes walk whenever
// a field of the postlude is read (`data`, and so `==` by fields)
#[test]
fn a_struct_with_fields_called_first_and_len_is_walked_as_its_fields() {
    shows("s: { first: 1, len: 2, b: 3 };\nr: [k for [k, _] in s];", "r", "[\"b\", \"first\", \"len\", \"self\"]");
    shows("s: { first: 1, b: 2 };\nr[k for [k, v] in (data: { struct: s }).value]: v * 2;", "r", "{ b: 4, first: 2 }");
    shows("first: 1;\nr: [k for [k, _] in main];", "r", "[\"first\", \"r\", \"self\"]");
    shows("first: 1;\nP: { a: Int32 };\noperators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];\nr: (P: { a: 1 }) == (P: { a: 1 });", "r", "true");
    // a struct given as a set, not known yet, is walked as its fields too
    shows("f: { s: { first: Int32, len: Int32 }, r: [k for [k, _] in s] };\nr: f.r;", "r", "[\"first\", \"len\", \"self\"]");
    // and walking one as a list is refused, whatever its fields are called
    does_not_build("s: { first: 1, rest: [], len: 1 };\nr: [x for x in s];");
}

#[test]
fn field_name_as_a_value() {
    shows("s[.x for _ in [0]]: 1;", "s", "{ x: 1 }");
}

#[test]
fn two_pairs_with_one_name_and_one_value_give_one_field() {
    shows(
        "s[k for k in [.a, .a, .b]]: 1;",
        "s",
        "{ a: 1, b: 1 }",
    );
}

#[test]
fn two_values_for_one_name_give_not_unique() {
    holds(
        "s[k for [k, v] in [[.a, 1], [.a, 2]]]: v;\nok: s == NotUnique;",
        "ok",
    );
}

#[test]
fn a_walk_in_braces_giving_a_name_two_values_has_no_value() {
    // the braces are a struct, and `self: X` narrows it by `X` (`{ self: 3 }` is empty): a
    // walk on `self` whose pairs give a name two values is `NotUnique`, no struct, so the
    // braces are empty, where `s[k for …]: v` is `NotUnique` (OPEN_QUESTIONS 155, open)
    does_not_build("s: { self[k for [k, v] in [[.a, 1], [.a, 2]]]: v };");
    shows("s: { self[k for [k, v] in [[.a, 1], [.a, 1], [.b, 2]]]: v };", "s", "{ a: 1, b: 2 }");
    // from Rust, those pairs are not in the struct's set (Narrowing), never one of the values
    let src = "s: { xs: [[Str, Str]; _], m: { self[k for [k, v] in xs]: v } };\n";
    assert_eq!(type_of(src, "s.m"), "a map of Str to Str");
    // (`r`, not `v`: a pattern's `v` would read a name `v` of the file)
    does_not_build(&format!("{src}r: (s: {{ xs: [[\"a\", \"x\"], [\"a\", \"y\"]] }}).m;"));
    shows(&format!("{src}r: (s: {{ xs: [[\"a\", \"x\"], [\"a\", \"x\"]] }}).m;"), "r", "{ a: \"x\" }");
}

#[test]
fn walk_the_positions_to_have_them() {
    shows(
        &format!("{XS}numbered: [[i, xs[i]] for i in 0..xs.len];"),
        "numbered",
        "[[0, 3], [1, 1], [2, 2]]",
    );
}

#[test]
fn list_of_any_number_of_int32s() {
    let l = "L: [Int32; _];\n";
    holds(
        &format!("{l}ok: match [1, 2, 3] {{ _: L => true, _ => false }};"),
        "ok",
    );
    holds(
        &format!("{l}ok: match [] {{ _: L => true, _ => false }};"),
        "ok",
    );
    shows(
        &format!("{l}ok: match [\"a\"] {{ _: L => true, _ => false }};"),
        "ok",
        "false",
    );
}

#[test]
fn for_walks_lists_and_structs() {
    does_not_build("xs: [x for x in 5];");
    // a struct is walked as its `[name, value]` pairs
    shows("point: { x: 3, y: 4 };\nxs: [v for [_: != \"self\", v] in point];", "xs", "[3, 4]");
}

#[test]
fn a_member_kept_by_a_field_it_works_out_is_in_its_set_when_walked_again() {
    // `deleted` is worked out from what each row is given; the walk keeps the rows whose
    // `deleted` is `false`, and a member of what it kept, walked again, is one of those: its
    // fields are its own (not the first walk's member's), and the test it passed holds of it
    let rows = "Row: { events: [Str; _], deleted: events is [.., \"x\", ..] };
xs: [[Str; _]; _];";
    builds(&format!(
        "{rows}
rows: [[i, Row: {{ events: x }}] for [i, x] in xs.enumerated];
kept: [p for p: [_, {{ deleted: false }}] in rows];
ks: [k for [k, _] in kept];
rs: [r.events for [_, r] in kept];"
    ));
    builds(&format!(
        "{rows}
rows: OrderedMap: {{ pairs: [[i, Row: {{ events: x }}] for [i, x] in xs.enumerated] }};
kept: OrderedMap: {{ pairs: [pair for pair: [_, {{ deleted: false }}] in rows.pairs] }};
ks: kept.keys;
vs: kept.values;"
    ));
    // the same with rows that are things of their own, made as the program runs
    builds(
        "Add: { id, value: Str };
Delete: { id };
Row: EventHandler: { title: Str, events: [Delete; _], deleted: events is [.., _: Delete, ..] };
Todos: EventHandler: {
    events: [Add; _],
    rows: OrderedMap: { pairs: [
        [added.place, Row: { id: id[added.place], title: added.value }]
        for added in events.reversed
    ] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    titles: [r.title for r in kept.values],
};
todos: Todos: { id };",
    );
}

