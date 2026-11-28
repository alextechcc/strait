//! Book, Operations on sets, "Either and both": `|` and `:` as the prelude's `either` and
//! `both`, a union's `any_of` (DESIGN_TYPES §2). A type's own `both` and `either` wait on
//! OPEN_QUESTIONS 125.

use crate::support::*;

const EV: &str = "OnClick: { id, target: Str };\nOnKey: { id, target: Str, key: Str };\nEv: OnClick | OnKey;\n";

#[test]
fn a_union_lists_its_alternatives_in_order() {
    shows(&format!("{EV}n: Ev.any_of.len;"), "n", "2");
    shows(&format!("{EV}k: [a.id for a in Ev.any_of];"), "k", "[OnClick, OnKey]");
    shows(&format!("{EV}k: [a.id for a in (OnKey | OnClick).any_of];"), "k", "[OnKey, OnClick]");
    shows("k: (1 | 2 | 3).any_of;", "k", "[1, 2, 3]");
    shows("k: Bool.any_of;", "k", "[true, false]");
}

#[test]
fn the_alternatives_are_the_sets_themselves() {
    // a value nobody narrowed is its set, so `x is a` tests one alternative
    let src = format!("{EV}c: OnClick: {{ target: \"p\" }};\nt: [c is a for a in Ev.any_of];");
    shows(&src, "t", "[true, false]");
    assert_eq!(type_of(&format!("{EV}t: Ev.any_of[1].key;"), "t"), "Str");
}

#[test]
fn other_fields_of_a_union_are_read_through_its_alternatives() {
    assert_eq!(type_of(&format!("{EV}t: Ev.target;"), "t"), "Str");
    shows(&format!("{EV}u: [OnClick.id, OnKey.id];\nv: (Ev.id is in u);"), "v", "true");
}

#[test]
fn a_value_of_a_union_has_no_any_of() {
    // a member is one of the alternatives, which have no `any_of`: what is read of a value
    // while compiling is what Rust reads of it
    does_not_build(&format!("{EV}f: {{ e: Ev, n: e.any_of }};"));
    does_not_build(&format!("{EV}c: OnClick: {{ target: \"p\" }};\nn: c.any_of;"));
}

#[test]
fn union_is_in_the_prelude() {
    // `{ id, any_of: [_; _] }`; whether a union's `id` is `Union`'s (so that `Ev is Union`)
    // is OPEN_QUESTIONS 125 D: today it is read through the alternatives
    shows("n: [k for k: _ in Union];", "n", "[\"any_of\", \"id\"]");
    shows(&format!("{EV}b: Ev is Union;"), "b", "false");
}
