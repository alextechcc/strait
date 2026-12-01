//! Naming the value being defined (book: Narrowing, combining and copying, "Naming the value
//! being defined"; OPEN_QUESTIONS 72): `e: { … }` on the right of a statement names the
//! whole value, every field it is given later included.

use crate::support::*;

const BOX: &str = "Box: b: { w: Int32, h: Int32, area: b.w * b.h };\n";

#[test]
fn the_name_reads_the_fields_of_the_value() {
    shows(&format!("{BOX}v: (Box: {{ w: 2, h: 3 }}).area;"), "v", "6");
}

#[test]
fn the_name_sees_what_narrowing_adds_later() {
    // `names` is written before anybody adds `colour`
    let src = "Thing: t: { size: Int32, names: [k for k: _ in t] };\n\
               red: Thing: { size: 1, colour: \"red\" };\n";
    shows(&format!("{src}v: red.names;"), "v", "[\"colour\", \"names\", \"size\"]");
    shows(&format!("{src}v: Thing.names;"), "v", "[\"names\", \"size\"]");
    shows(&format!("{src}v: (red: {{ weight: 3 }}).names;"), "v", "[\"colour\", \"names\", \"size\", \"weight\"]");
}

#[test]
fn a_walk_reads_only_the_values_it_uses() {
    // `given` walks the whole value, itself included, and keeps the members by their
    // names: its own value is never read, so nothing needs itself
    let src = "Thing: t: { size: Int32,\n\
               given: [x for (k: != \"given\": != \"size\"): x in t] };\n\
               red: Thing: { size: 1, colour: \"red\", weight: 3 };\n";
    shows(&format!("{src}v: red.given;"), "v", "[\"red\", 3]");
}

#[test]
fn a_field_that_needs_itself_through_the_name_has_no_value() {
    // as `a: a + 1`
    fails("P: p: { a: p.a + 1 };\nv: P.a;", "v");
    fails("P: p: { a: p.b, b: p.a };\nv: P.a;", "v");
    // a walk that reads every value reads the field being worked out
    fails("P: p: { x: 1, all: [w for _: w in p] };\nv: P.all;", "v");
}

#[test]
fn a_name_in_scope_is_that_name_and_a_name_nobody_reads_is_nowhere() {
    // `Base` is a name of the file: the usual `:`
    shows("Base: { x: 1 };\nP: Base: { y: Base.x + 1 };\nv: P.y;", "v", "2");
    // a misspelt set is still an error: nothing reads `Bas`
    does_not_build("Base: { x: 1 };\nP: Bas: { y: 2 };");
}

#[test]
fn the_name_is_not_one_of_the_fields() {
    does_not_build("P: p: { p: 1, q: p };");
    shows("P: p: { x: 1, ks: [k for k: _ in p] };\nv: P.ks;", "v", "[\"ks\", \"x\"]");
}

#[test]
fn the_name_is_the_same_value_however_it_is_reached() {
    let src = "P: p: { x: Int32, me: p };\nq: P: { x: 4 };\n";
    shows(&format!("{src}v: q.me.x;"), "v", "4");
    shows(&format!("{src}v: q.me.me.x;"), "v", "4");
}

#[test]
fn the_name_is_given_to_another_struct() {
    let src = "double: { of: { x: Int32 }, value: of.x * 2 };\n\
               P: p: { x: Int32, twice: (double: { of: p }).value };\n";
    shows(&format!("{src}v: (P: {{ x: 4 }}).twice;"), "v", "8");
    shows(&format!("{src}v: (P: {{ x: 5 }}).twice;"), "v", "10");
}

#[test]
fn copying_names_the_copy() {
    let src = "Thing: t: { size: 1, names: [k for k: _ in t] };\n\
               other: { ..Thing, colour: \"red\" };\n";
    shows(&format!("{src}v: other.names;"), "v", "[\"colour\", \"names\", \"size\"]");
}

#[test]
fn written_where_no_statement_is() {
    shows("v: (m: { cents: 250, euros: m.cents / 100 }).euros;", "v", "2.5");
}

#[test]
fn a_struct_inside_names_the_one_around_it() {
    // inside the braces of `inner`, `o` is still the outer value
    let src = "Outer: o: { n: Int32, inner: { twice: o.n * 2 } };\n";
    shows(&format!("{src}v: (Outer: {{ n: 4 }}).inner.twice;"), "v", "8");
}

/// "Everything is a struct" in small (T-types-as-data, Part 6): a value with one stored
/// field, its other fields worked out from the value by its name, one of them the value
/// itself.
const MONEY: &str = r#"
Money: m: { cents: Int,
    display: f"{(m.cents / 100).floor}.{m.cents % 100:02} EUR",
    is_debt: m.cents < 0,
    owed: match m.is_debt { true => Money: { cents: 0 - m.cents }, false => m },
    add: { left: _, right: _, value: match [left, right] {
        [a: Money, b: Money] => Money: { cents: a.cents + b.cents },
        _                      => never,
    } },
    eq: { left: _, right: _, value: match [left, right] {
        [a: Money, b: Money] => a.cents == b.cents,
        _                      => never,
    } },
};
price: Money: { cents: 1250 };
debt:  Money: { cents: -300 };
"#;

#[test]
fn money_shows_itself_adds_and_gives_itself() {
    shows(&format!("{MONEY}out: f\"{{price}}\";"), "out", "\"12.50 EUR\"");
    shows(&format!("{MONEY}out: f\"{{price + debt}}\";"), "out", "\"9.50 EUR\"");
    shows(&format!("{MONEY}out: (price + price).cents;"), "out", "2500");
    // `owed` of a price is the price itself: `m`, not a copy made from its fields
    shows(&format!("{MONEY}out: price.owed == price;"), "out", "true");
    shows(&format!("{MONEY}out: f\"{{debt.owed}}\";"), "out", "\"3.00 EUR\"");
    shows(&format!("{MONEY}out: debt.owed.owed.owed.cents;"), "out", "300");
}

#[test]
#[ignore = "not built: the evaluator does not see that `doubled` never ends; the prelude's `Sound` rule made `[a: Money, b: Money]` work out every field of `m`, `doubled` among them, which found the cycle (TODO.md)"]
fn a_value_that_holds_a_new_one_like_it_without_end_is_refused() {
    // every `Money` would hold a `doubled`, which holds a `doubled`, without end: nothing
    // built in finitely many steps is that (as before the name: a struct with an empty
    // field is empty)
    let src = MONEY.replace("is_debt: m.cents < 0,", "is_debt: m.cents < 0, doubled: m + m,");
    does_not_build(&src);
}

#[test]
fn a_rule_reads_the_value_by_its_name() {
    // every member whose name ends `_cost` is at most the `limit` of the same value
    let src = "Budget: b: { limit: Int }: { k: Int: <= b.limit for k in r\".*_cost\" };\n";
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
fn a_piece_combined_in_sees_the_whole_value() {
    // a "derive" written in the language: `described` walks whatever it is combined with
    let src = "described: d: { summary: (join: { parts: [f\"{k}\" for (k: != \"summary\"): _ in d], by: \", \" }).text };\n\
               Point: { x: Int32, y: Int32 }: described;\n";
    shows(&format!("{src}out: (Point: {{ x: 1, y: 2 }}).summary;"), "out", "\"x, y\"");
    // a field the definition reads by name is one it says the value has:
    // the definition is checked as it stands, like any value
    does_not_build("Area: a: { area: a.w * a.h };");
    let src = "Area: a: { w: Int32, h: Int32, area: a.w * a.h };\nRoom: { w: Int32, name: Str }: Area;\n";
    shows(&format!("{src}out: (Room: {{ w: 3, h: 4 }}).area;"), "out", "12");
}

#[test]
fn the_name_read_outside_its_braces_says_so() {
    let e = source("Up: n: Int: > n - 1;").evaluate().err().expect("refused").to_string();
    assert!(e.contains("names the value being defined"), "{e}");
}

/// `html.graph` (graph-html): its components name the value they define.
const HTML: &str = include_str!("../../../graph-html/html.graph");

#[test]
fn a_field_read_by_the_name_from_inside_the_values_own_field() {
    // `modal: m: Component: { …, view: dialog: attrs: { id: m.id, … } }`: `m.id` is read
    // while `m`'s `html` is being worked out (its `view` is part of it). Met from inside its
    // own field, `m` is taken as having a value there, unchecked. (`m.id` is the tail of the
    // field `id`, so it goes on in a loop, `tail_chain`; the loop once worked `m`'s other
    // fields out there, while `html` had none, and kept what that gave: `E-UNSUPPORTED`, a
    // `format` of a list that is a set of many lists.)
    let src = format!("{HTML}\nout: modal.html;");
    shows(
        &src,
        "out",
        "\"<dialog class=\\\"modal\\\" id=\\\"modal\\\"><div class=\\\"modal-box\\\"><div class=\\\"modal-action\\\">\
         <form method=\\\"dialog\\\"><button class=\\\"btn\\\">Close</button></form></div></div></dialog>\"",
    );
}
