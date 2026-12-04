//! The core pieces the events design (`DESIGN_EVENTS.md`, 2026-11-27) is written with:
//! `a or b` and reads into a `Failure` (Values that may be missing), and taking apart inside braces
//! (Taking apart), with the `match` whose arms are struct values built with `..` copies that
//! a rule's step over a list is. Positions counted from the end are in `s04_data`.

use super::support::*;

// ---------------------------------------------------------------- `or` and reads into a `Failure`

#[test]
fn or_is_the_left_unless_it_is_a_failure() {
    shows("a: None or 3;", "a", "3");
    shows("a: 2 or 3;", "a", "2");
    shows("a: Missing or 3;", "a", "3");
    shows("a: (Err: { error: \"late\" }) or 3;", "a", "3");
    // tighter than `|`, looser than `+`; a chain falls through to the first that is no failure
    shows("a: None or 0 + 1;", "a", "1");
    shows("a: None or None or 4;", "a", "4");
    // of two Bools, either (the language's own `or`)
    shows("a: false or true;", "a", "true");
    shows("a: false or false;", "a", "false");
    // the table says so too
    shows("a: operators.or[{ left: None, right: 5 }];", "a", "5");
}

#[test]
fn or_works_out_its_right_side_only_where_the_left_is_a_failure() {
    // (OPEN_QUESTIONS 151, reversed by the designer: nothing is worked out unless it is read)
    // a right side with no value is never read beside a left that is no failure
    shows("a: 2 or never;", "a", "2");
    shows("a: 2 or (Int: \"a\");", "a", "2");
    shows("xs: [1, 2];\na: xs[0] or never;", "a", "1");
    shows("a: \"x\" or 1 / 0;", "a", "\"x\"");
    // a failure on the left gives the right side, worked out then
    shows("a: None or (Int: 4);", "a", "4");
    shows("xs: [1, 2];\na: xs[5] or xs[1] * 10;", "a", "20");
    // and a right side with no value is then no value
    does_not_build("a: None or never;");
    // a right side that is an `or` itself, read where the left arrives: worked out as where it
    // is written, not as the rule reading itself
    let e = "E: { n: Int32 | None, xs: [Int32; _], i: Int32, v: n or (xs[i] or -1) };\n";
    builds(e);
    shows(&format!("{e}a: (E: {{ n: None, xs: [4], i: 0 }}).v;"), "a", "4");
    shows(&format!("{e}a: (E: {{ n: None, xs: [4], i: 3 }}).v;"), "a", "-1");
    shows(&format!("{e}a: (E: {{ n: 2, xs: [4], i: 0 }}).v;"), "a", "2");
}

#[test]
fn a_kind_joins_failure_by_a_statement() {
    let src = "ParseError: Failure: { line: Int };\ne: ParseError: { line: 3 };\n";
    shows(&format!("{src}k: e is Failure;"), "k", "true");
    shows(&format!("{src}k: {{ line: 3 }} is Failure;"), "k", "false");
    shows(&format!("{src}k: e or 0;"), "k", "0");
    // a kind's own fields are read once a `match` has taken it apart
    shows(&format!("{src}k: match e {{ p: ParseError => p.line, _ => 0 }};"), "k", "3");
    // the library's: `None`, `Missing`, `NotUnique`; not the values of an order or a float
    shows("k: [None is Failure, Missing is Failure, NotUnique is Failure];", "k", "[true, true, true]");
    shows("k: [Unordered is Failure, NotANumber is Failure, Less is Failure];", "k", "[false, false, false]");
}

fn may_fail(src: &str) -> graph_compiler::book::Error {
    match source(src).evaluate() {
        Ok(_) => panic!("expected a read into a failure not to build\n--- program ---\n{src}"),
        Err(e) => {
            assert_eq!(e.code, "E-MAY-FAIL", "{e}\n--- program ---\n{src}");
            e
        }
    }
}

/// A member of a list given later, read at a position not known (`said[k]`), may be `None`:
/// a read into it is `E-MAY-FAIL`, naming the read, not "nothing says `said[k]` has a field"
/// (`E-NO-FIELD`), as it was.
#[test]
fn a_read_into_a_member_of_a_list_given_later_may_fail() {
    let e = may_fail("s: { said: [Str; _], k: Nat, n: said[k].len };");
    assert_eq!(e.message, "`.len` reads `said[k]`, which may be `None`");
    // the same once given a default, or matched
    builds("s: { said: [Str; _], k: Nat, n: (said[k] or \"\").len };");
    builds("s: { said: [Str; _], k: Nat, n: match said[k] { None => 0, w => w.len } };");
}

/// The htmx board's rows, in small: a row of a walk over a list given later gives its `words`
/// (`Str`) a member read at a position, `said[k]`, which may be `None`; the row has a value
/// only where it is not. Needed, the walk says so (`E-MAY-FAIL`). It said `E-NO-FIELD` "nothing
/// says this value has a field `first`" where a list pattern took the walk apart (the walk,
/// left to be read a member at a time, was made a value with no fields), or `E-NEVER` "its set
/// may be empty".
#[test]
fn a_row_given_a_member_that_may_be_none_says_so() {
    let rows = "Item: { words: Str };\ns: { said: [Str; _], order: [Nat; _], rows: [Item: { words: said[k] } for k in order],\n";
    for read in [
        "n: rows.len };",
        "n: match rows { [row, ..later] => row.words, _ => \"\" } };",
        "n: match [one for row in rows for one in [row]] { [row, ..later] => row.words, _ => \"\" } };",
    ] {
        let e = may_fail(&format!("{rows}{read}"));
        assert_eq!(e.message, "this has a value only where `said[…]` is no `None`, and `said[…]` may be `None`", "{read}");
    }
    // given a default, the rows build
    builds("Item: { words: Str };\ns: { said: [Str; _], order: [Nat; _], rows: [Item: { words: said[k] or \"\" } for k in order], n: match rows { [row, ..later] => row.words, _ => \"\" } };");
}

#[test]
fn a_read_into_a_value_that_may_be_a_failure_does_not_build() {
    // no silent absence: `user.address.city` does not build while `address` may be `None`
    let e = may_fail("user: { address: None };\na: user.address.city;");
    assert_eq!(e.message, "`.city` reads `user.address`, which is `None`");
    let e = may_fail("U: { address: { city: Str } | None, city: address.city };");
    assert_eq!(e.message, "`.city` reads `address`, which may be `None`");
    assert!(e.help.as_deref().unwrap().contains("match address { None => …, v => v.city }"), "{e}");
    may_fail("xs: [{ n: 1 }];\nv: xs[3].n;");
    may_fail("a: None.x;");
    // a failure struct among the alternatives, though the field is in both
    let e = may_fail("Note: { error: Str };\nR: { r: Note | Err, v: r.error };");
    assert_eq!(e.message, "`.error` reads `r`, which may be `Err`");
    shows("Note: { error: Str };\nR: { r: Note | Err, v: match r { Err => \"failed\", n => n.error } };\nk: (R: { r: Err: { error: \"late\" } }).v;", "k", "\"failed\"");
    // matched, it builds; and `or` gives a default in its place
    shows("user: { address: None };\na: match user.address { None => \"unknown\", at => at.city };", "a", "\"unknown\"");
    shows("user: { address: { city: \"Oslo\" } };\na: match user.address { None => \"unknown\", at => at.city };", "a", "\"Oslo\"");
    shows("xs: [{ n: 1 }];\nv: (xs[3] or { n: 0 }).n;", "v", "0");
}

#[test]
fn or_of_a_value_given_later() {
    let src = "M: { n: Int32 | None, v: (n or 0) + 1 };\n";
    shows(&format!("{src}m: M: {{ n: None }};"), "m.v", "1");
    shows(&format!("{src}m: M: {{ n: 5 }};"), "m.v", "6");
    // the newest member of a list, or a start where there is none
    shows("xs: [1, 2, 3];\nv: xs[-1] or 0;", "v", "3");
    shows("xs: [];\nv: xs[-1] or 0;", "v", "0");
}

// ---------------------------------------------------------------- taking apart inside braces

#[test]
fn a_struct_pattern_in_braces_defines_the_fields_it_names() {
    let src = "T: { { a: Int32, b: Int32 }: { a: 1, b: 2 }, c: a + b };\nt: T;\n";
    shows(src, "t.c", "3");
    shows(src, "t", "{ a: 1, b: 2, c: 3 }");
    // each field is in the set its pattern says
    does_not_build("T: { { a: Int8 }: { a: 300 } };\nt: T.a;");
    // `{ y }` and `{ x: left }` as before
    let p = "point: { x: 3, y: 4 };\n";
    shows(&format!("{p}U: {{ {{ y }}: point, z: y + 1 }};"), "U", "{ y: 4, z: 5 }");
    shows(&format!("{p}V: {{ {{ x: left }}: point, z: left + 1 }};"), "V", "{ left: 3, z: 4 }");
    shows(&format!("{p}W: {{ {{ x: Int32: > 0, y: _ }}: point, s: x + y }};"), "W.s", "7");
}

#[test]
fn a_name_the_left_reads_from_around_is_a_test_not_a_new_name() {
    // `Int32` is the library's: the pattern asks for it, it does not define `Int32`
    let p = "point: { x: 3, y: 4 };\n";
    shows(&format!("{p}{{ x: Int32 }}: point;"), "x", "3");
    shows(&format!("{p}{{ x: Int32 }}: point;\nk: 5 is Int32;"), "k", "true");
    shows("[Str, n]: [\"a\", 2];\nk: 5 is Str;", "k", "false");
    shows("[Str, n]: [\"a\", 2];", "n", "2");
    // a name the same scope writes on its own is narrowed, as `limit` beside `[limit, x]`
    shows("limit: Int32;\n[limit, x]: [10, 20];", "limit", "10");
}

#[test]
fn an_arm_names_a_field_whose_pattern_names_nothing_when_the_name_is_new() {
    let p = "point: { x: 3, y: 4 };\n";
    shows(&format!("{p}a: match point {{ {{ x: 0 }} => 0, {{ x: Int32: > 0 }} => x * 10, _ => 1 }};"), "a", "30");
    shows(&format!("{p}b: [y for {{ y: > 3 }} in [point, {{ x: 1, y: 2 }}]];"), "b", "[4]");
    // a name something in scope says something about is read, as everywhere
    shows(&format!("{p}x: 99;\nc: match point {{ {{ x: Int32 }} => x, _ => 0 }};"), "c", "99");
}

/// The step of the design's door, written by hand (a rule over the steps gives its member at the rest and the newest step).
const DOOR: &str = "\
Init: id; Push: id; Lock: id; Unlock: id;
Closed: id; Open: id; Locked: id;
Door: {
    before: { state: Closed | Open | Locked } | None,
    event:  Init | Push | Lock | Unlock,
    { state: Closed | Open | Locked }: match [before, event] {
        [_, Init]                    => { state: Closed },
        [{ state: Closed }, Push]   => { state: Open },
        [{ state: Open },   Push]   => { state: Closed },
        [{ state: Closed }, Lock]   => { state: Locked },
        [{ state: Locked }, Unlock] => { state: Closed },
        _                            => before,
    },
};
d0: Door: { before: None, event: Init };
d1: Door: { before: d0, event: Push };
d2: Door: { before: d1, event: Push };
d3: Door: { before: d2, event: Lock };
d4: Door: { before: d3, event: Push };
";

#[test]
fn a_step_takes_its_fields_apart_from_one_match() {
    shows(DOOR, "d0.state", "Closed");
    shows(DOOR, "d1.state", "Open");
    shows(DOOR, "d2.state", "Closed");
    shows(DOOR, "d3.state", "Locked");
    // `_ => before`: a push while locked changes nothing
    shows(DOOR, "d4.state", "Locked");
    // `before` at the first step is `None`, which only `_` takes; nothing reads into it
    shows(DOOR, "d0.before", "None");
    fails(DOOR, "d0.before.state");
}

#[test]
fn a_step_copies_the_value_before_with_one_field_changed() {
    let src = "\
Init: id;
SetTarget: { value: Int32 };
Thermo: {
    before: { target: Int32, temperature: Int32 } | None,
    event:  Init | SetTarget,
    { target: Int32, temperature: Int32 }: match event {
        Init         => { target: 20, temperature: 20 },
        t: SetTarget => { ..before, target: t.value },
    },
    heating: temperature < target,
};
t0: Thermo: { before: None, event: Init };
t1: Thermo: { before: t0, event: SetTarget: { value: 25 } };
";
    shows(src, "t0.target", "20");
    shows(src, "t0.heating", "false");
    shows(src, "t1.target", "25");
    shows(src, "t1.temperature", "20");
    shows(src, "t1.heating", "true");
}
