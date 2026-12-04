//! The whole value: `self` (book: Names, "The whole value: `self`"; OPEN_QUESTIONS 149): every
//! struct has a member `self`, the struct itself, given by one statement of the prelude,
//! `(s: {}).self: s;`. Inside braces it is a name, every field the value is given later
//! included; `^self` is the struct one out.

use crate::support::*;

const BOX: &str = "Box: { w: Int32, h: Int32, area: self.w * self.h };\n";

#[test]
fn self_reads_the_fields_of_the_value() {
    shows(&format!("{BOX}v: (Box: {{ w: 2, h: 3 }}).area;"), "v", "6");
}

#[test]
fn self_sees_what_narrowing_adds_later() {
    // `names` is written before anybody adds `colour`
    let src = "Thing: { size: Int32, names: [k for [k, _] in self] };\n\
               red: Thing: { size: 1, colour: \"red\" };\n";
    shows(&format!("{src}v: red.names;"), "v", "[\"colour\", \"entries\", \"names\", \"self\", \"size\"]");
    shows(&format!("{src}v: Thing.names;"), "v", "[\"entries\", \"names\", \"self\", \"size\"]");
    shows(&format!("{src}v: (red: {{ weight: 3 }}).names;"), "v", "[\"colour\", \"entries\", \"names\", \"self\", \"size\", \"weight\"]");
}

#[test]
fn a_walk_reads_only_the_values_it_uses() {
    // `given` walks the whole value, itself and `self` included, and keeps the members by
    // their names: its own value is never read, so nothing needs itself
    let src = "Thing: { size: Int32,\n\
               given: [x for [k: != \"given\": != \"size\", x] in self.entries] };\n\
               red: Thing: { size: 1, colour: \"red\", weight: 3 };\n";
    shows(&format!("{src}v: red.given;"), "v", "[\"red\", 3]");
}

#[test]
fn a_field_that_needs_itself_through_self_has_no_value() {
    // as `a: a + 1`
    fails("P: { a: self.a + 1 };\nv: P.a;", "v");
    fails("P: { a: self.b, b: self.a };\nv: P.a;", "v");
    // a walk that reads every value reads the field being worked out
    fails("P: { x: 1, all: [w for [_, w] in self] };\nv: P.all;", "v");
}

#[test]
fn self_is_a_member_every_struct_has() {
    // walked as any field, read from outside, and what every struct has
    shows("P: { x: 1, ks: [k for [k, _] in self] };\nv: P.ks;", "v", "[\"entries\", \"ks\", \"self\", \"x\"]");
    shows("p: { x: 1 };\nv: p.self.x;", "v", "1");
    shows("v: every_struct;", "v", "[\"entries\", \"self\"]");
    shows("v: [k for [k, _] in {}];", "v", "[\"entries\", \"self\"]");
    // the data of a struct leaves it out
    shows("v: ({ x: 1, y: 2 }).entries;", "v", "[[\"x\", 1], [\"y\", 2]]");
    // said of a struct, it is the struct: `{ self: 3 }` is empty
    does_not_build("p: { self: 3 };");
    // outside every braces there is no `self`
    does_not_build("v: self;");
}

#[test]
fn self_is_the_same_value_however_it_is_reached() {
    let src = "P: { x: Int32, me: self };\nq: P: { x: 4 };\n";
    shows(&format!("{src}v: q.me.x;"), "v", "4");
    shows(&format!("{src}v: q.me.me.x;"), "v", "4");
    shows(&format!("{src}v: q.self.me.self.x;"), "v", "4");
}

#[test]
fn self_is_given_to_another_struct() {
    // in the braces handed to `double`, `self` is that struct: the value around is `^self`
    let src = "double: { point: { x: Int32 }, value: point.x * 2 };\n\
               P: { x: Int32, twice: (double: { point: ^self }).value };\n";
    shows(&format!("{src}v: (P: {{ x: 4 }}).twice;"), "v", "8");
    shows(&format!("{src}v: (P: {{ x: 5 }}).twice;"), "v", "10");
}

#[test]
fn a_copy_has_its_own_self() {
    let src = "Thing: { size: 1, names: [k for [k, _] in self] };\n\
               other: { ..Thing, colour: \"red\" };\n";
    shows(&format!("{src}v: other.names;"), "v", "[\"colour\", \"entries\", \"names\", \"self\", \"size\"]");
}

#[test]
fn self_after_two_dots_is_the_value_copied() {
    // `{ ..self, … }`: `self` keeps its outer meaning in those braces
    let src = "Log: { events: List, before: { ..self, events: self.events[1..] } };\nl: Log: { events: [3, 2, 1] };\n";
    shows(&format!("{src}v: l.before.events;"), "v", "[2, 1]");
    shows(&format!("{src}v: l.before.before.events;"), "v", "[1]");
}

#[test]
fn written_where_no_statement_is() {
    shows("v: ({ cents: 250, euros: self.cents / 100 }).euros;", "v", "2.5");
}

#[test]
fn a_struct_inside_reaches_the_one_around_it() {
    // inside the braces of `inner`, `self` is `inner`, and `^self` the outer value
    let src = "Outer: { n: Int32, inner: { twice: ^self.n * 2, deep: { n: ^^self.n } } };\n";
    shows(&format!("{src}v: (Outer: {{ n: 4 }}).inner.twice;"), "v", "8");
    shows(&format!("{src}v: (Outer: {{ n: 4 }}).inner.deep.n;"), "v", "4");
    // a `match` arm and a list are no structs
    let src = "P: { n: Int32, m: match n { 0 => [self], _ => [self, self] } };\n";
    shows(&format!("{src}v: (P: {{ n: 1 }}).m[1].n;"), "v", "1");
}

/// "Everything is a struct" in small (T-types-as-data, Part 6): a value with one stored
/// field, its other fields worked out from it, one of them the value itself.
const MONEY: &str = r#"
Money: { cents: Int,
    display: f"{(cents / 100).floor}.{cents % 100:02} EUR",
    is_debt: cents < 0,
    owed: match is_debt { true => Money: { cents: 0 - ^cents }, false => self },
};
operators.add[pair: { left: Money, right: Money }]: Money: { cents: pair.left.cents + pair.right.cents };
operators.eq[pair: { left: Money, right: Money }]: pair.left.cents == pair.right.cents;
price: Money: { cents: 1250 };
debt:  Money: { cents: -300 };
"#;

#[test]
fn money_shows_itself_adds_and_gives_itself() {
    shows(&format!("{MONEY}out: f\"{{price}}\";"), "out", "\"12.50 EUR\"");
    shows(&format!("{MONEY}out: f\"{{price + debt}}\";"), "out", "\"9.50 EUR\"");
    shows(&format!("{MONEY}out: (price + price).cents;"), "out", "2500");
    // `owed` of a price is the price itself: `self`, not a copy made from its fields
    shows(&format!("{MONEY}out: price.owed == price;"), "out", "true");
    shows(&format!("{MONEY}out: f\"{{debt.owed}}\";"), "out", "\"3.00 EUR\"");
    shows(&format!("{MONEY}out: debt.owed.owed.owed.cents;"), "out", "300");
}

#[test]
#[ignore = "not built: the evaluator does not see that `doubled` never ends; the prelude's `Sound` rule made `[a: Money, b: Money]` work out every field of `m`, `doubled` among them, which found the cycle (TODO.md)"]
fn a_value_that_holds_a_new_one_like_it_without_end_is_refused() {
    // every `Money` would hold a `doubled`, which holds a `doubled`, without end: nothing
    // built in finitely many steps is that (a struct with an empty field is empty)
    let src = MONEY.replace("is_debt: cents < 0,", "is_debt: cents < 0, doubled: self + self,");
    does_not_build(&src);
}

#[test]
fn a_rule_over_the_values_own_keys() {
    // every member whose name ends `_cost` is at most the `limit` of the same value
    let src = "Budget: { limit: Int, self[k: r\".*_cost\"]: Int: <= limit };\n";
    shows(
        &format!("{src}trip: Budget: {{ limit: 100, hotel_cost: 80, food_cost: 30 }};\nout: trip.hotel_cost;"),
        "out",
        "80",
    );
    does_not_build(&format!("{src}over: Budget: {{ limit: 100, hotel_cost: 120 }};"));
    // the same rule, another limit
    builds(&format!("{src}big: Budget: {{ limit: 200, hotel_cost: 120 }};"));
}

#[test]
fn what_braces_say_of_self_they_say_of_the_value() {
    // `self: X` narrows the whole value by `X`
    shows("P: { x: Int32, self: { y: x + 1 } };\nv: (P: { x: 2 }).y;", "v", "3");
    does_not_build("P: { x: Int32, self: { x: 1 } };\nq: P: { x: 2 };");
}

#[test]
fn a_piece_combined_in_sees_the_whole_value() {
    // a "derive" written in the language: `described` walks whatever it is combined with
    // (in the braces handed to `join`, the value around is `^self`)
    let src = "described: { summary: (join: { parts: [f\"{k}\" for [k: != \"summary\", _] in ^self.entries], by: \", \" }).text };\n\
               Point: { x: Int32, y: Int32 }: described;\n";
    shows(&format!("{src}out: (Point: {{ x: 1, y: 2 }}).summary;"), "out", "\"x, y\"");
    // a field the definition reads by name is one it says the value has:
    // the definition is checked as it stands, like any value
    does_not_build("Area: { area: self.w * self.h };");
    let src = "Area: { w: Int32, h: Int32, area: self.w * self.h };\nRoom: { w: Int32, name: Str }: Area;\n";
    shows(&format!("{src}out: (Room: {{ w: 3, h: 4 }}).area;"), "out", "12");
}

#[test]
fn self_outside_every_braces_is_nothing() {
    let e = source("Up: Int: > self - 1;").evaluate().err().expect("refused").to_string();
    assert!(e.contains("nothing called `self`"), "{e}");
}

/// `html.graph` (graph-html): an element's text of HTML reads the element it is the text of as
/// `self` (`self: f"<{element}…>"`, its attributes read by walking `^self`).
const HTML: &str = include_str!("../../../graph-html/html.graph");

#[test]
fn a_field_read_through_self_from_inside_the_values_own_field() {
    // `modal: dialog: { id: "modal", … }`: its `html` walks the modal for its attributes while
    // its `self` is being worked out. Met from inside its own field, the modal is taken as
    // having a value there, unchecked.
    let src = format!("{HTML}\nout: modal.html;");
    shows(
        &src,
        "out",
        "\"<dialog class=\\\"modal\\\" id=\\\"modal\\\"><div class=\\\"modal-box\\\"><div class=\\\"modal-action\\\">\
         <form method=\\\"dialog\\\"><button class=\\\"btn\\\">Close</button></form></div></div></dialog>\"",
    );
}
