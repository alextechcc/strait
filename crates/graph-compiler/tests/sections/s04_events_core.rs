//! The core pieces the events design (`DESIGN_EVENTS.md`, 2026-11-27) is written with:
//! `a ?? b` and fields of `None` (Values that may be missing), and taking apart inside braces
//! (Taking apart), with the `match` whose arms are struct values built with `..` copies that
//! a `Recurrence`' step is. Positions counted from the end are in `s04_data`.

use super::support::*;

// ---------------------------------------------------------------- `??` and fields of `None`

#[test]
fn otherwise_is_the_left_unless_it_is_none() {
    shows("a: None ?? 3;", "a", "3");
    shows("a: 2 ?? 3;", "a", "2");
    // looser than `or` and `+`, tighter than `|`
    shows("a: None ?? 0 + 1;", "a", "1");
    shows("a: None ?? None ?? 4;", "a", "4");
    // the right is worked out only where it is read
    shows("a: 2 ?? [1][5].nope;", "a", "2");
}

#[test]
fn a_field_of_none_is_none() {
    shows("a: None.x;", "a", "None");
    shows("user: { address: None };\na: user.address.city;", "a", "None");
    shows("user: { address: None };\na: user.address.city ?? \"unknown\";", "a", "\"unknown\"");
    shows("user: { address: { city: \"Oslo\" } };\na: user.address.city ?? \"unknown\";", "a", "\"Oslo\"");
}

#[test]
fn otherwise_of_a_value_given_later() {
    let src = "M: { n: Int32 | None, v: (n ?? 0) + 1 };\n";
    shows(&format!("{src}m: M: {{ n: None }};"), "m.v", "1");
    shows(&format!("{src}m: M: {{ n: 5 }};"), "m.v", "6");
    // the newest member of a list, or a start where there is none
    shows("xs: [1, 2, 3];\nv: xs[-1] ?? 0;", "v", "3");
    shows("xs: [];\nv: xs[-1] ?? 0;", "v", "0");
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

/// The step of the design's door, written by hand (a `Recurrence` gives `history[1]` and the newest step).
const DOOR: &str = "\
Init: id; Push: id; Lock: id; Unlock: id;
Closed: id; Open: id; Locked: id;
Door: {
    before: { state: Closed | Open | Locked } | None,
    event:  Init | Push | Lock | Unlock,
    { state: Closed | Open | Locked }: match [before.state, event] {
        [_, Init]        => { state: Closed },
        [Closed, Push]   => { state: Open },
        [Open,   Push]   => { state: Closed },
        [Closed, Lock]   => { state: Locked },
        [Locked, Unlock] => { state: Closed },
        _                => before,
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
    // `before.state` at the first step is `None`, which only `_` takes
    shows(DOOR, "d0.before.state", "None");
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
