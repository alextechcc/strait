//! Conformance tests for the book's units case study (`book/src/units`, old section 11), and
//! "Running is giving more", which uses it.
//!
//! The case study is an example library, not part of the standard library: its whole
//! program is in `crates/graph/examples/units/units.graph` and `units_book/pace.graph`,
//! copied from the book (`support::units` and `support::pace` include them). Each
//! test appends a small program to it and checks one result the section gives, or one
//! claim that something does not build. Results are checked inside the language where the
//! book does not fix how a value is written.

use crate::support::*;

/// The quantities the section's examples use.
const TRIP: &str = "
trip:  Kilometres & { amount: 12.5 };
time:  Hours & { amount: 1 / 4 };
extra: Metres & { amount: 500 };
";

fn with(extra: &str) -> String {
    // `pace` includes the units library, whose names it sees (section 12)
    let pace = crate::support::pace();
    format!("{pace}\n{TRIP}\n{extra}\n")
}

#[test]
fn units_library_builds() {
    builds(&with(""));
}

#[test]
fn quantities_of_the_examples() {
    let src = with("ok: trip.amount == 12.5 and time.amount == 1 / 4 and extra.amount == 500;");
    holds(&src, "ok");
    holds(&with("ok: trip.unit.short_name == \"km\";"), "ok");
    holds(&with("ok: trip.dims.m == 1 and trip.dims.s == 0;"), "ok");
}

// speed: trip / time;   // 50 km/h

#[test]
fn speed_amount_is_fifty() {
    holds(&with("speed: trip / time;\nok: speed.amount == 50;"), "ok");
}

#[test]
fn speed_unit_is_km_per_h() {
    let src = with("speed: trip / time;\nu: speed.unit;\nok: u.short_name == \"km/h\" and u.scale == 5 / 18 and u.offset == 0;");
    holds(&src, "ok");
}

#[test]
fn speed_dims_are_metres_per_second() {
    let src = with(
        "speed: trip / time;\nd: speed.dims;\n\
         ok: d.m == 1 and d.s == -1 and d.kg == 0 and d.A == 0 and d.K == 0 and d.mol == 0 and d.cd == 0;",
    );
    holds(&src, "ok");
    let src =
        with("speed: trip / time;\nu: speed.unit.dims;\nok: u.m == 1 and u.s == -1 and u.kg == 0;");
    holds(&src, "ok");
}

#[test]
fn speed_dims_are_the_same_as_written_out() {
    holds(
        &with(
            "speed: trip / time;\n\
             ok: (same & { a: speed.dims, b: { ..no_dims, m: 1, s: -1 } }).value;",
        ),
        "ok",
    );
}

#[test]
fn speed_is_a_quantity() {
    holds(
        &with("speed: trip / time;\nok: match speed { _ & Quantity => true, _ => false };"),
        "ok",
    );
}

// longer: trip + extra;   // 13 km

#[test]
fn longer_is_thirteen_km() {
    holds(
        &with(
            "longer: trip + extra;\nok: longer.amount == 13 and longer.unit.short_name == \"km\";",
        ),
        "ok",
    );
    holds(
        &with("longer: trip + extra;\nok: longer.dims.m == 1 and longer.dims.s == 0;"),
        "ok",
    );
}

// area: trip * trip;   // 156.25 km·km

#[test]
fn area_is_km_by_km() {
    holds(
        &with(
            "area: trip * trip;\n\
             ok: area.amount == 156.25 and area.unit.short_name == \"km·km\" and area.unit.scale == 1000000;",
        ),
        "ok",
    );
    holds(
        &with("area: trip * trip;\nok: area.dims.m == 2 and area.dims.s == 0;"),
        "ok",
    );
}

// double: 2 * trip;   // 25 km

#[test]
fn double_is_twenty_five_km() {
    holds(
        &with("double: 2 * trip;\nok: double.amount == 25 and double.unit.short_name == \"km\";"),
        "ok",
    );
}

#[test]
fn number_on_the_right_scales_too() {
    holds(
        &with("x: trip * 2;\nok: x.amount == 25 and x.unit.short_name == \"km\";"),
        "ok",
    );
    holds(
        &with("x: trip / 5;\nok: x.amount == 5 / 2 and x.unit.short_name == \"km\";"),
        "ok",
    );
}

// metres: (convert & { from: trip, to: metre }).value;   // 12500 m

#[test]
fn metres_is_twelve_thousand_five_hundred_m() {
    holds(
        &with(
            "metres: (convert & { from: trip, to: metre }).value;\n\
             ok: metres.amount == 12500 and metres.unit.short_name == \"m\" and metres.dims.m == 1;",
        ),
        "ok",
    );
}

#[test]
fn convert_temperature_uses_the_offset() {
    // Not one of the section's results, but what `convert` says: 20 °C is 293.15 K.
    holds(
        &with(
            "k: (convert & { from: DegreesC & { amount: 20 }, to: kelvin }).value;\n\
             ok: k.amount == 293.15;",
        ),
        "ok",
    );
}

// further: trip > extra;   // true

#[test]
fn further_is_true() {
    shows(&with("further: trip > extra;"), "further", "true");
}

#[test]
fn comparing_quantities_in_other_orders() {
    shows(&with("r: extra > trip;"), "r", "false");
    shows(&with("r: extra < trip;"), "r", "true");
    shows(&with("r: trip <= trip;"), "r", "true");
}

// near: (close & { a: trip, b: metres, within: Metres & { amount: 1 } }).value;   // true

#[test]
fn near_is_true() {
    shows(
        &with(
            "metres: (convert & { from: trip, to: metre }).value;\n\
             near:   (close & { a: trip, b: metres,\n                   within: Metres & { amount: 1 } }).value;",
        ),
        "near",
        "true",
    );
}

// Each of these is never, so none of them builds wherever its value is needed.

#[test]
fn length_plus_time_is_never() {
    fails(&with("bad: trip + time;"), "bad");
}

#[test]
fn length_plus_time_has_no_amount() {
    fails(&with("bad: trip + time;"), "bad.amount");
}

#[test]
fn length_plus_number_is_never() {
    fails(&with("bad: trip + 1;"), "bad");
}

#[test]
fn temperature_times_length_is_never() {
    fails(&with("bad: (DegreesC & { amount: 20 }) * trip;"), "bad");
}

#[test]
fn length_in_hours_is_never() {
    fails(&with("bad: Length & { unit: hour, amount: 1 };"), "bad");
    fails(
        &with("bad: Length & { unit: hour, amount: 1 };"),
        "bad.dims.m",
    );
}

#[test]
fn convert_length_to_hours_is_never() {
    fails(
        &with("bad: (convert & { from: trip, to: hour }).value;"),
        "bad",
    );
}

#[test]
fn quantities_have_no_eq() {
    // "trip == metres does not build at all: a quantity has no eq."
    does_not_build(&with(
        "metres: (convert & { from: trip, to: metre }).value;\nbad: trip == metres;",
    ));
}

// pace, and section 13's "Running is giving more"

#[test]
fn pace_speed_unit_is_known_before_the_amounts() {
    holds(
        &with("ok: pace.speed.unit.short_name == \"km/h\" and pace.speed.unit.scale == 5 / 18;"),
        "ok",
    );
    holds(
        &with("ok: pace.speed.dims.m == 1 and pace.speed.dims.s == -1;"),
        "ok",
    );
}

#[test]
fn pace_speed_amount_waits_for_the_amounts() {
    fails(&with(""), "pace.speed.amount");
}

#[test]
fn giving_pace_its_inputs_leaves_its_value() {
    let src = with(
        "given: pace & { distance: { amount: 12.5.float }, taken: { amount: 0.25.float } };\n\
         ok: given.speed.amount == 50 and given.speed.unit.short_name == \"km/h\";",
    );
    holds(&src, "ok");
    let src = with(
        "given: pace & { distance: { amount: 12.5.float }, taken: { amount: 0.25.float } };\n\
         ok: match given.speed.amount { _ & Float64 => true, _ => false };",
    );
    holds(&src, "ok");
}

#[test]
fn pace_takes_only_float_amounts() {
    fails(
        &with("given: pace & { distance: { amount: 12.5 }, taken: { amount: 0.25.float } };"),
        "given.distance.amount",
    );
}

/// The error a program is refused with, when it does not build.
fn refused_with(src: &str) -> String {
    match source(src).evaluate() {
        Ok(_) => panic!("expected the program not to build"),
        Err(e) => format!("{}: {}", e.code, e.one_line()),
    }
}

#[test]
fn a_pair_no_side_has_a_value_for_is_named_with_the_arm_each_side_reached() {
    // section 9: `a * b` is `((a.mul | b.mul) & { left: a, right: b }).value`
    let e = refused_with(&with("hot: DegreesC & { amount: 20 };\nr: hot * trip;"));
    assert!(
        e.starts_with("E-NEVER: `r` has no value: neither side's `mul` has a value for [DegreesC, Kilometres]; because Quantity's `mul` reaches `_ => never` on line"),
        "{e}"
    );
    // a struct with no value as the answer: said by what the program wrote, not by the
    // operator's own field `value`
    let e = refused_with(&with("r: trip + time;"));
    assert!(e.contains("[Kilometres, Hours]") && e.contains("its field `dims` is empty"), "{e}");
    assert!(!e.contains("field `value`"), "{e}");
    let e = refused_with(&with("r: trip + 1;"));
    assert!(e.contains("a number's `add` knows only two numbers"), "{e}");
}

#[test]
fn a_type_written_later_multiplies_a_quantity_from_its_own_side() {
    let m = "Matrix: { a: Rational, mul: { left: _, right: _, value: match [left, right] {\n\
                 [q & Quantity, m & Matrix] => 42,\n\
                 _                          => never,\n\
             } } };\nmx: Matrix & { a: 1 };\n";
    shows(&with(&format!("{m}r: trip * mx;")), "r", "42");
    // `Quantity` knows nothing of `Matrix`, and `Matrix` does not take `[Matrix, Quantity]`
    let e = refused_with(&with(&format!("{m}r: mx * trip;")));
    assert!(
        e.contains("neither side's `mul` has a value for [Matrix, Kilometres]; because Matrix's `mul` reaches `_ => never`"),
        "{e}"
    );
    // a struct of another type is not taken for a quantity: `mx` fits no arm of `Quantity`'s
    shows(&with(&format!("{m}r: (trip * 2).amount;")), "r", "25");
}
