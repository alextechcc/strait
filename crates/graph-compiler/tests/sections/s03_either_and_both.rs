//! Book, Operations on sets, "Either and both": `|` and `:` as the prelude's `either` and
//! `both`, a union's `any_of` and `id`, a struct that writes `has` standing for a set, and such
//! a type's own `both` and `either` (DESIGN_TYPES §2–3, OPEN_QUESTIONS 125).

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
    // the prelude's rule says so of a union written by hand
    assert_eq!(type_of(&format!("{EV}u: Union: {{ any_of: [OnClick, OnKey] }};\nt: u.target;"), "t"), "Str");
    assert_eq!(type_of("A: { n: 1 };\nB: { n: 2 };\nu: Union: { any_of: [A, B] };\nt: u.n;", "t"), "1 | 2");
}

#[test]
fn a_unions_id_is_the_kinds() {
    // OPEN_QUESTIONS 125 D (a): `id` is `Union`'s; the kinds are the alternatives' ids
    shows(&format!("{EV}b: Ev.id == Union.id;"), "b", "true");
    shows(&format!("{EV}u: [OnClick.id, OnKey.id];\nv: (Ev.id is in u);"), "v", "false");
    shows(&format!("{EV}k: [a.id for a in Ev.any_of] == [OnClick.id, OnKey.id];"), "k", "true");
    // a union written by hand is one
    shows(&format!("{EV}u: Union: {{ any_of: [OnClick, OnKey] }};\nb: u is Union;"), "b", "true");
    // `x is Union` asks of a value: a value of `Ev` is one of its alternatives
    shows(&format!("{EV}b: Ev is Union;"), "b", "false");
}

#[test]
fn a_union_written_by_hand_stands_for_its_alternatives() {
    let src = format!("{EV}u: Union: {{ any_of: [OnClick, OnKey] }};\nc: OnClick: {{ target: \"p\" }};\nb: c is u;\nn: 3 is u;\nm: 3 is s;\ns: Union: {{ any_of: [1, 3] }};");
    shows(&src, "b", "true");
    shows(&src, "n", "false");
    shows(&src, "m", "true");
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
    shows("n: [k for [k, _] in Union];", "n", "[\"any_of\", \"either\", \"has\", \"id\", \"self\"]");
}

// ---------------------------------------------------------------- `has`: a struct that stands for a set

#[test]
fn a_struct_that_writes_has_stands_for_what_it_lets_in() {
    let even = "Even: { has: { x: Rational, value: x % 2 == 0 } };\n";
    shows(&format!("{even}b: 4 is Even;"), "b", "true");
    shows(&format!("{even}b: 3 is Even;"), "b", "false");
    shows(&format!("{even}n: 4: Even;"), "n", "4");
    fails(&format!("{even}n: 3: Even;"), "n");
    // a struct that writes no `has` is data
    shows("P: { x: Rational };\nb: 4 is P;", "b", "false");
}

#[test]
fn a_set_of_numbers_the_prelude_writes() {
    shows("b: 5 is w;\nw: Within: { lo: 0, hi: 9 };", "b", "true");
    shows("b: 0 is w;\nw: Within: { lo: Excluded: { at: 0 }, hi: None };", "b", "false");
    shows("b: 1000 is w;\nw: Within: { lo: Excluded: { at: 0 }, hi: None };", "b", "true");
    shows("b: -3 is c;\nc: Congruent: { m: 4, r: 1 };", "b", "true");
    // met with numbers it is their set: `Int: Within: { … }` is the whole numbers between
    assert_eq!(type_of("a: Int: Within: { lo: 0, hi: 255 };", "a"), "UInt8");
    assert_eq!(type_of("a: Int: Congruent: { m: 2, r: 0 };", "a"), type_of("a: Int: % 2 == 0;", "a"));
    // a `Within` holds a number
    fails("w: Within: { lo: 5, hi: 1 };", "w");
}

// ---------------------------------------------------------------- a type's own `both` and `either`

#[test]
fn two_sets_meet_by_their_types_both() {
    let src = "a: Within: { lo: 0, hi: 10 };\nb: Within: { lo: 5, hi: 20 };\nm: a: b;\nlo: m.lo;\nhi: m.hi;";
    shows(src, "lo", "5");
    shows(src, "hi", "10");
    // two statements about one name are a `both` too
    shows("w: Within: { lo: 0, hi: 10 };\nw: Within: { lo: 5, hi: 20 };\nlo: w.lo;", "lo", "5");
    // nothing in both: empty (the answer's own check, `Within` holds a number)
    fails("a: Within: { lo: 0, hi: 10 };\nb: Within: { lo: 15, hi: 20 };\nm: a: b;", "m");
    // the Chinese remainder theorem
    let crt = "a: Congruent: { m: 4, r: 1 };\nb: Congruent: { m: 6, r: 3 };\nc: a: b;\nk: [c.m, c.r];";
    shows(crt, "k", "[12, 9]");
    fails("a: Congruent: { m: 4, r: 1 };\nb: Congruent: { m: 6, r: 2 };\nc: a: b;", "c");
}

#[test]
fn two_sets_join_by_their_types_either() {
    let src = "a: Within: { lo: 0, hi: 10 };\nb: Within: { lo: 5, hi: 20 };\nj: a | b;\nk: [j.lo, j.hi];";
    shows(src, "k", "[0, 20]");
    // a gap between them: a `Union` of the two
    let gap = "a: Within: { lo: 0, hi: 3 };\nb: Within: { lo: 7, hi: 9 };\nj: a | b;\nn: j.any_of.len;\nin_gap: 5 is j;\nin_b: 8 is j;";
    shows(gap, "n", "2");
    shows(gap, "in_gap", "false");
    shows(gap, "in_b", "true");
    // a class that holds the other
    shows("a: Congruent: { m: 2, r: 0 };\nb: Congruent: { m: 4, r: 2 };\nj: a | b;\nk: j.m;", "k", "2");
}

#[test]
fn the_braces_that_give_a_type_its_fields_are_data() {
    // `Within: { lo: 0, hi: 9 }` meets `Within` with braces that are no set: field by field
    shows("w: Within: { lo: 0, hi: 9 };\nk: [w.lo, w.hi];", "k", "[0, 9]");
    // a type that writes `both` but no `has` is data: met field by field
    does_not_build("S: { lo: Rational, both: { left: _, right: _, value: 1 } };\na: S: { lo: 0 };\nb: S: { lo: 1 };\nm: a: b;");
}

#[test]
fn the_laws_of_sets_that_meet_and_join() {
    for s in ["spans", "spans_apart", "classes"] {
        shows(&format!("r: (holds: {{ structure: {s} }}).broken;"), "r", "[]");
    }
    // a `both` that keeps its left side is not commutative, nor exact
    let bad = "Bad: { lo: Rational, hi: Rational, has: { x: Rational, value: lo <= x and x <= hi },\n\
               both: { left: _, right: _, value: match [left, right] { [a: Bad, b: Bad] => a, _ => never } } };\n\
               bads: MeetSemilattice: { has: { x: _, value: x is Bad },\n\
               samples: [Bad: { lo: 0, hi: 5 }, Bad: { lo: 3, hi: 9 }], points: [0, 4, 8] };\n";
    shows(&format!("{bad}r: (holds: {{ structure: bads }}).broken;"), "r", "[\"both_commutative\", \"both_exact\"]");
    // as for the other families, a program that says so does not build
    does_not_build(&format!("{bad}lawful: true: (holds: {{ structure: bads }}).value;"));
}

/// `== S` holds the set `S` itself as one value (OPEN_QUESTIONS 1 (a)): a struct given it is
/// one struct, and a read of the field (or of a list member so written) is the set.
#[test]
fn a_set_held_as_one_value() {
    let src = "Word: r\"[a-z]+\";\nNum: r\"[0-9]+\";\nholder: { set: _, value: \"ab\" is set };\n";
    shows(&format!("{src}a: (holder: {{ set: == Word }}).value;"), "a", "true");
    shows(&format!("{src}a: (holder: {{ set: == Num }}).value;"), "a", "false");
    shows(&format!("{src}h: holder: {{ set: == Word }};"), "h", "{ set: == r\"[a-z]+\", value: true }");
    assert_eq!(type_of(&format!("{src}h: holder: {{ set: == Word }};\ns: h.set;"), "s"), "r\"[a-z]+\"");
    shows(&format!("{src}k: [== Word, == Num];"), "k", "[== r\"[a-z]+\", == r\"[0-9]+\"]");
    shows(&format!("{src}k: [== Word, == Num];\na: \"12\" is k[1];"), "a", "true");
    shows(&format!("{src}k: [\"a\" is s for s in [== Word, == Num]];"), "k", "[true, false]");
    // a text is not the set itself
    shows(&format!("{src}a: \"ab\" is (== Word);"), "a", "false");
    // a walk that passes the set on holds it again
    let walk = "walk: { cs: [Str; _], set: _, n: Nat, best: Nat,\n  value: Nat: match n > cs.len {\n    true => best,\n    false => match (join: { parts: cs[..n], by: \"\" }).text {\n      p_: set => (walk: { cs, set: == ^set, n: ^n + 1, best: ^n }).value,\n      _ => best,\n    },\n  },\n};\n";
    shows(&format!("{src}{walk}a: (walk: {{ cs: \"abc de\".chars, set: == Word, n: 1, best: 0 }}).value;"), "a", "3");
    // the alternatives of a union are held so
    shows(&format!("{EV}k: Ev.any_of;"), "k", "[== { id: OnClick, target: Str }, == { id: OnKey, key: Str, target: Str }]");
}

/// A field holding a union held as one value (`F: == Ev`) reads as that union: its `any_of`,
/// narrowing it to one alternative, and a `match` by it. Written `F: Ev`, the field is some
/// value of the union, which has no `any_of` (as `Ev is Union` is `false`).
#[test]
fn a_field_holding_a_union_reads_as_that_union() {
    let src = format!("{EV}m: {{ F: == Ev, K: == OnKey }};\n");
    shows(&format!("{src}n: m.F.any_of.len;"), "n", "2");
    shows(&format!("{src}k: [a.id for a in m.F.any_of];"), "k", "[OnClick, OnKey]");
    shows(&format!("{src}k: (m.F: OnKey: {{ target: \"t\", key: \"k\" }}).key;"), "k", "\"k\"");
    shows(&format!("{src}k: (m.K: {{ target: \"t\", key: \"k\" }}).key;"), "k", "\"k\"");
    shows(&format!("{src}k: match (OnKey: {{ target: \"t\", key: \"k\" }}) {{ c_: m.F => c_.target }};"), "k", "\"t\"");
    shows(&format!("{src}k: (OnClick: {{ target: \"t\" }}) is m.K;"), "k", "false");
}

// A user's own copy of `Within`, ends of several kinds (a number, an `Excluded`, `None`), with
// its own helpers: its definition is checked with its fields as their sets, where an end
// narrowed to `Excluded` inside a part narrowed to the type is that struct (TODO.md, types-2)
#[test]
fn a_users_own_within_with_ends_of_several_kinds_builds() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/book/prelude/numbers.graph")).unwrap();
    let a = src.find("Within: Span: Checked: {").unwrap();
    let b = src.find("/// The numbers that leave `r` when divided by `m`").unwrap();
    let mut mine = src[a..b].to_string();
    for (x, y) in [("Within", "Mine"), ("end_place", "my_place"), ("end_further", "my_further"), ("ends_apart", "my_apart")] {
        mine = mine.replace(x, y);
    }
    let prog = format!(
        "{mine}w1: Mine: {{ lo: 0, hi: 10 }};\nw2: Mine: {{ lo: 5, hi: Excluded: {{ at: 20 }} }};\nm: (w1: w2).lo;\nu: (w1 | w2).hi;\nr: 5 is w1;\n"
    );
    shows(&prog, "m", "5");
    shows(&prog, "u", "{ at: 20, id: Excluded }");
    shows(&prog, "r", "true");
}
