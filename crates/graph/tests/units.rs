//! Units from Rust. The earlier test (in the earlier notation) ran `examples/units.rs` (the units
//! library in the earlier notation) and checked that a static conversion is one
//! multiplication. Here the book's own units library (section 11,
//! `examples/units/units.graph`, through `examples/units_book/pace.graph`) runs `pace` from
//! Rust, and a cut-down library like the earlier `LIB` checks what is decided while
//! compiling.
//!
//! Changes of meaning, against the earlier notation:
//! - `{ … , ..Unit }` filled in fields; now `Unit: { … }` (`:` narrows, `..` copies).
//! - `{ of: [m, km], ..one_of }.is` is now `in [m, km]`.
//! - `{ of: here, ..Mismatch }.is` (a failure tag carrying a value) is now a plain tag
//!   `Mismatch`; reading `.value` of a conversion that is `Mismatch` reads a field a tag does
//!   not have, so it does not build (was E-NOT-APPLICABLE).
//! - `{ of: [a, b], ..same }.is` is now `(same: { a: a, b: b }).value`.

fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string()
}

// The earlier `example_runs` ran `examples/units.rs`, in the earlier notation. Its successor
// is `examples/units_book.rs`, which includes the units library and runs `pace`; so does
// this test.
mod pace {
    graph::graph! {
        include "examples/units_book/pace.graph";
    }
}

#[test]
fn pace_runs_with_the_amounts_from_rust() {
    // section 11: `pace` takes two f64s, `distance.amount` and `taken.amount`, and the
    // amount of `speed` is one division; its unit and dimensions are known to the compiler
    let mut g = pace::Pace::new(pace::PaceInputs {
        distance_amount: 12.5,
        taken_amount: 0.25,
    });
    assert_eq!(g.settle().speed().amount, 50.0);
    g.set_taken_amount(0.5);
    assert_eq!(g.settle().speed().amount, 25.0);
}

#[test]
fn pace_is_one_division() {
    let code = expand("include \"examples/units_book/pace.graph\";");
    let start = code.find("pub struct Pace ").expect(&code);
    let pace = &code[start..];
    let pace = &pace[..pace.find("# [cfg (rust_analyzer)]").unwrap_or(pace.len())];
    // one division where the speed is worked out: in `new` and in `settle` (one operation is
    // written where it is used, not in a `fn` of its own)
    assert_eq!(pace.matches(" / ").count(), 2, "{pace}");
    assert_eq!(
        pace.matches("distance_amount / taken_amount").count(),
        1,
        "{pace}"
    );
    assert!(!pace.contains("NotMine"), "{pace}");
}

/// The same library as the earlier test, cut down: dimensions, three units, two sets of
/// units, quantities, and `to`, whose dimension check is one `match`.
const LIB: &str = "Dim: { length: Int8, time: Int8 };
Unit: { scale: Rational: > 0, dim: Dim };
km: Unit: { scale: 1000, dim: { length: 1, time: 0 } };
m:  Unit: { scale: 1, dim: { length: 1, time: 0 } };
s:  Unit: { scale: 1, dim: { length: 0, time: 1 } };
Len: in [m, km];
AnyUnit: in [m, km, s];
Quantity: { value: Float64, unit: AnyUnit };
tag Mismatch;
to: { q: Quantity, u: Unit, value: match (same: { a: q.unit.dim, b: u.dim }).value {
    true => Quantity: { value: q.value * (q.unit.scale / u.scale), unit: u },
    _    => Mismatch,
} };";

#[test]
fn a_static_conversion_is_one_multiplication() {
    let src = format!("{LIB}\nf: {{ d: Float64, value: (to: {{ q: Quantity: {{ value: d, unit: km }}, u: m }}).value.value }};\nexport f;");
    let out = expand(&src);
    let start = out.find("pub struct F ").expect(&out);
    let f = &out[start..];
    let f = &f[..f.find("mod __graph_navigation").unwrap_or(f.len())];
    // one multiplication where the value is worked out (`new` and the setter), nothing else
    assert!(f.contains("* 1000.0"), "{f}");
    assert_eq!(
        f.matches(" * ").count(),
        f.matches(" * 1000.0").count(),
        "{f}"
    );
    assert!(
        !f.contains("Unit") && !f.contains("Quantity") && !f.contains("Mismatch"),
        "{f}"
    );
    assert!(
        f.contains("fn value (self) -> f64"),
        "the output is a plain number: {f}"
    );
    // its `Graph` impl says neither giving it inputs nor settling can fail
    assert!(
        f.contains("Infallible , ok , Infallible , ok"),
        "a decided conversion cannot trap: {f}"
    );
}

#[test]
fn a_wrong_static_conversion_does_not_build() {
    let src = format!("{LIB}\nf: {{ d: Float64, value: (to: {{ q: Quantity: {{ value: d, unit: km }}, u: s }}).value.value }};");
    let out = expand(&src);
    assert!(
        out.contains("compile_error") && out.contains("E-NO-FIELD"),
        "{out}"
    );
}

#[test]
#[ignore = "not built: an input that is one of some known structs (`u: Len`, `in [m, km]`) as a Rust `enum`"]
fn a_run_time_unit_from_a_set_of_one_dimension_needs_no_check() {
    let src = format!("{LIB}\nf: {{ v: Float64, u: Len, value: (to: {{ q: Quantity: {{ value: v, unit: u }}, u: m }}).value.value }};");
    let out = expand(&src);
    assert!(
        !out.contains("compile_error") && !out.contains("`f`: E-"),
        "{out}"
    );
    assert!(out.contains("pub fn value (& self) -> : f64"), "{out}");
    assert!(!out.contains("Mismatch"), "no failure exists: {out}");
}

#[test]
#[ignore = "not built: an input that is one of some known structs (`u: AnyUnit`), and an output that is a value or a tag"]
fn a_set_of_mixed_dimensions_requires_the_failure_to_be_handled() {
    let handled = format!("{LIB}\nf: {{ v: Float64, u: AnyUnit, value: match (to: {{ q: Quantity: {{ value: v, unit: u }}, u: m }}).value {{ Mismatch => Mismatch, p => p.value }} }};");
    let out = expand(&handled);
    assert!(
        !out.contains("compile_error") && !out.contains("`f`: E-"),
        "{out}"
    );
    let unhandled = format!("{LIB}\nf: {{ v: Float64, u: AnyUnit, value: (to: {{ q: Quantity: {{ value: v, unit: u }}, u: m }}).value.value }};");
    let out = expand(&unhandled);
    assert!(out.contains("E-NO-FIELD"), "{out}");
}

// Quantities written as they are said (book, "Literals"): `12.5km` is the units library's
// maker whose `suffix` is "km", worked out when compiling, so Rust gets the constant.
mod written {
    graph::graph! {
        include "examples/units/units.graph";
        leg: { taken: Hours: { amount: Float64 }, speed: 12.5km / taken };
        export leg;
    }
}

#[test]
fn a_quantity_written_with_a_suffix_is_the_same_in_rust_and_the_evaluator() {
    let mut g = written::Leg::new(written::LegInputs { taken_amount: 0.25 });
    let rust = g.settle().speed_amount();
    assert_eq!(rust, 50.0);
    // the evaluator gives the same, from the same program
    let units = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/units/units.graph");
    let leg = "leg: { taken: Hours: { amount: Float64 }, speed: 12.5km / taken };";
    let src = format!(
        "include {units:?};\n{leg}\nr: (leg: {{ taken: Hours: {{ amount: 0.25.float }} }}).speed;\n\
         ok: r.amount == 50.float and r.unit.short_name == \"km/h\";"
    );
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.show("ok").unwrap(), "true");
    // the kilometres are a constant in the Rust, and no maker is
    let code = expand(&format!("include {units:?};\n{leg}\nexport leg;"));
    assert!(!code.contains("in_kilometres") && !code.contains("Literal"), "{code}");
}
