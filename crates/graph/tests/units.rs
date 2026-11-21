//! Units from Rust. The earlier test (in the earlier notation) ran `examples/units.rs` (the units
//! library in the earlier notation) and checked that a static conversion is one
//! multiplication. Here the book's own units library (section 11,
//! `examples/units_book/units.graph`) runs `pace` from Rust, and a cut-down library like
//! the earlier `LIB` checks what is decided while compiling.
//!
//! Changes of meaning, against the earlier notation:
//! - `{ … , ..Unit }` filled in fields; now `Unit & { … }` (`&` narrows, `..` copies).
//! - `{ of: [m, km], ..one_of }.is` is now `in [m, km]`.
//! - `{ of: here, ..Mismatch }.is` (a failure tag carrying a value) is now a plain tag
//!   `Mismatch`; reading `.value` of a conversion that is `Mismatch` reads a field a tag does
//!   not have, so it does not build (was E-NOT-APPLICABLE).
//! - `{ of: [a, b], ..same }.is` is now `(same & { a: a, b: b }).value`.

fn expand(src: &str) -> String {
    graph_codegen::book_expand(src.parse().expect("tokens"), None).to_string()
}

// The earlier `example_runs` ran `examples/units.rs`, in the earlier notation. Its successor
// is `examples/units_book.rs`, which runs `pace`; it writes the units library out inside
// `graph!` until `include` is built, and this checks that it is the same program.
#[test]
fn the_example_holds_the_units_library() {
    let example = include_str!("../examples/units_book.rs");
    for line in include_str!("../examples/units_book/units.graph").lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        assert!(example.contains(line), "the example lacks: {line}");
    }
}

mod pace {
    // examples/units_book/units.graph, as the book writes it (section 11)
    graph::graph! {

        Dims:    { m: Int, kg: Int, s: Int, A: Int, K: Int, mol: Int, cd: Int };
        no_dims: Dims & { m: 0, kg: 0, s: 0, A: 0, K: 0, mol: 0, cd: 0 };

        Unit:     { dims: Dims, scale: Rational & > 0, offset: Rational, short_name: Str };
        Quantity: { unit: Unit, dims: unit.dims, amount: Rational | Float64 };

        length_dims:      { ..no_dims, m: 1 };
        time_dims:        { ..no_dims, s: 1 };
        temperature_dims: { ..no_dims, K: 1 };

        Length:      Quantity & { dims: length_dims };
        Time:        Quantity & { dims: time_dims };
        Temperature: Quantity & { dims: temperature_dims };

        metre:     { dims: length_dims,      scale: 1,    offset: 0,      short_name: "m" };
        kilometre: { dims: length_dims,      scale: 1000, offset: 0,      short_name: "km" };
        second:    { dims: time_dims,        scale: 1,    offset: 0,      short_name: "s" };
        hour:      { dims: time_dims,        scale: 3600, offset: 0,      short_name: "h" };
        kelvin:    { dims: temperature_dims, scale: 1,    offset: 0,      short_name: "K" };
        celsius:   { dims: temperature_dims, scale: 1,    offset: 273.15, short_name: "°C" };

        Metres:     Length & { unit: metre };
        Kilometres: Length & { unit: kilometre };
        Seconds:    Time & { unit: second };
        Hours:      Time & { unit: hour };
        DegreesC:   Temperature & { unit: celsius };

        Quantity: {
            add: { left: _, right: _, value: match [left, right] {
                [a & Quantity, b & Quantity] => Quantity & {
                    ..a,
                    dims:   a.dims & b.dims,       // a length and a time leave nothing
                    amount: a.amount + (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                                        / a.unit.scale,
                },
                _ => NotMine,
            } },

            sub: { left: _, right: _, value: match [left, right] {
                [a & Quantity, b & Quantity] => Quantity & {
                    ..a,
                    dims:   a.dims & b.dims,
                    amount: a.amount - (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                                        / a.unit.scale,
                },
                _ => NotMine,
            } },

            mul: { left: _, right: _, value: match [left, right] {
                [a & Quantity, b & Quantity] => Quantity & {
                    unit:   {
                        dims:       { [k, x + y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                        scale:      a.unit.scale * b.unit.scale,
                        offset:     0,
                        short_name: (format & { text: "{}·{}",
                                                with: [a.unit.short_name, b.unit.short_name] }).value,
                    },
                    amount: a.amount * b.amount,
                    a.unit.offset == 0 and b.unit.offset == 0: true,
                },
                [a & Quantity, n & Numeric]  => Quantity & { ..a, amount: a.amount * n },
                [n & Numeric,  a & Quantity] => a * n,
                _                            => NotMine,
            } },

            div: { left: _, right: _, value: match [left, right] {
                [a & Quantity, b & Quantity] => Quantity & {
                    unit:   {
                        dims:       { [k, x - y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                        scale:      a.unit.scale / b.unit.scale,
                        offset:     0,
                        short_name: (format & { text: "{}/{}",
                                                with: [a.unit.short_name, b.unit.short_name] }).value,
                    },
                    amount: a.amount / b.amount,
                    a.unit.offset == 0 and b.unit.offset == 0: true,
                },
                [a & Quantity, n & Numeric] => Quantity & { ..a, amount: a.amount / n },
                _                           => NotMine,
            } },

            cmp: { left: _, right: _, value: match [left, right] {
                [a & Quantity, b & Quantity] => match (a - b).amount {
                    < 0  => Less,
                    > 0  => Greater,
                    == 0 => Same,
                    _    => Unordered,
                },
                _ => NotMine,
            } },
        };

        convert: { from: Quantity, to: Unit, value: Quantity & {
            ..from,
            unit:   to,
            dims:   from.dims,                // and so also to.dims: the two must agree
            amount: (from.amount * from.unit.scale + from.unit.offset - to.offset) / to.scale,
        } };

        close: { a: Quantity, b: Quantity, within: Quantity,
                 gap:   a - b,
                 value: gap.amount.abs <= (convert & { from: within, to: gap.unit }).value.amount };

        pace: { distance: Kilometres & { amount: Float64 },
                taken:    Hours & { amount: Float64 },
                speed:    distance / taken };
    }
}

#[test]
fn pace_runs_with_the_amounts_from_rust() {
    // section 11: `pace` takes two f64s, `distance.amount` and `taken.amount`, and the
    // amount of `speed` is one division; its unit and dimensions are known to the compiler
    let mut g = pace::Pace::new(pace::PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    assert_eq!(*g.settle().speed_amount(), 50.0);
    g.set_taken_amount(0.5);
    assert_eq!(*g.settle().speed_amount(), 25.0);
}

#[test]
fn pace_is_one_division() {
    let code = expand(include_str!("../examples/units_book/units.graph"));
    let start = code.find("pub struct Pace ").expect(&code);
    let pace = &code[start..];
    let settle = &pace[pace.find("fn __settle").unwrap()..];
    let settle = &settle[..settle.find("fn settled").unwrap()];
    assert_eq!(settle.matches(" / ").count(), 1, "{settle}");
    assert!(!settle.contains("NotMine"), "{settle}");
}

/// The same library as the earlier test, cut down: dimensions, three units, two sets of
/// units, quantities, and `to`, whose dimension check is one `match`.
const LIB: &str = "Dim: { length: Int8, time: Int8 };
Unit: { scale: Rational & > 0, dim: Dim };
km: Unit & { scale: 1000, dim: { length: 1, time: 0 } };
m:  Unit & { scale: 1, dim: { length: 1, time: 0 } };
s:  Unit & { scale: 1, dim: { length: 0, time: 1 } };
Len: in [m, km];
AnyUnit: in [m, km, s];
Quantity: { value: Float64, unit: AnyUnit };
tag Mismatch;
to: { q: Quantity, u: Unit, value: match (same & { a: q.unit.dim, b: u.dim }).value {
    true => Quantity & { value: q.value * (q.unit.scale / u.scale), unit: u },
    _    => Mismatch,
} };";

#[test]
fn a_static_conversion_is_one_multiplication() {
    let src = format!("{LIB}\nf: {{ d: Float64, value: (to & {{ q: Quantity & {{ value: d, unit: km }}, u: m }}).value.value }};");
    let out = expand(&src);
    let start = out.find("pub struct F ").expect(&out);
    let f = &out[start..];
    let f = &f[..f.find("mod __graph_navigation").unwrap_or(f.len())];
    assert!(f.contains("* 1000f64"), "{f}");
    assert!(!f.contains("Unit") && !f.contains("Quantity") && !f.contains("Mismatch"), "{f}");
    assert!(f.contains("pub fn value (& self) -> & f64"), "the output is a plain number: {f}");
    assert!(f.contains("type Trap = :: core :: convert :: Infallible"), "a decided conversion cannot trap");
}

#[test]
fn a_wrong_static_conversion_does_not_build() {
    let src = format!("{LIB}\nf: {{ d: Float64, value: (to & {{ q: Quantity & {{ value: d, unit: km }}, u: s }}).value.value }};");
    let out = expand(&src);
    assert!(out.contains("compile_error") && out.contains("E-NO-FIELD"), "{out}");
}

#[test]
#[ignore = "not built: an input that is one of some known structs (`u: Len`, `in [m, km]`) as a Rust `enum`"]
fn a_run_time_unit_from_a_set_of_one_dimension_needs_no_check() {
    let src = format!("{LIB}\nf: {{ v: Float64, u: Len, value: (to & {{ q: Quantity & {{ value: v, unit: u }}, u: m }}).value.value }};");
    let out = expand(&src);
    assert!(!out.contains("compile_error") && !out.contains("`f`: E-"), "{out}");
    assert!(out.contains("pub fn value (& self) -> & f64"), "{out}");
    assert!(!out.contains("Mismatch"), "no failure exists: {out}");
}

#[test]
#[ignore = "not built: an input that is one of some known structs (`u: AnyUnit`), and an output that is a value or a tag"]
fn a_set_of_mixed_dimensions_requires_the_failure_to_be_handled() {
    let handled = format!("{LIB}\nf: {{ v: Float64, u: AnyUnit, value: match (to & {{ q: Quantity & {{ value: v, unit: u }}, u: m }}).value {{ Mismatch => Mismatch, p => p.value }} }};");
    let out = expand(&handled);
    assert!(!out.contains("compile_error") && !out.contains("`f`: E-"), "{out}");
    let unhandled = format!("{LIB}\nf: {{ v: Float64, u: AnyUnit, value: (to & {{ q: Quantity & {{ value: v, unit: u }}, u: m }}).value.value }};");
    let out = expand(&unhandled);
    assert!(out.contains("E-NO-FIELD"), "{out}");
}
