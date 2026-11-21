//! The units example runs, and its static half really is static.
#[path = "../examples/units.rs"]
#[allow(dead_code)] // the example is a whole program; this test only runs its `main`
mod units;

#[test]
fn example_runs() {
    units::main();
}

/// The same library as the example, cut down: dimensions, three units, two sets of
/// units, quantities, and `to`, whose dimension check is one `match`.
const LIB: &str = "Dim: { length: Int8, time: Int8 }; Unit: { scale: Rational & > 0, dim: Dim }; km: { scale: 1000, dim: { length: 1, time: 0, ..Dim }, ..Unit }; m: { scale: 1, dim: { length: 1, time: 0, ..Dim }, ..Unit }; s: { scale: 1, dim: { length: 0, time: 1, ..Dim }, ..Unit }; Len: { of: [m, km], ..one_of }.is; Any: { of: [m, km, s], ..one_of }.is; Quantity: { value: Float64, unit: Any }; to: { q: _, u: _, is: match ({ of: [q.unit.dim, u.dim], ..same }.is) { true => { value: q.value * (q.unit.scale / u.scale), unit: u, ..Quantity }, false => { of: here, ..Mismatch }.is } };";

/// Reads the `value` of a conversion directly: this builds only where the conversion
/// cannot be a `Mismatch`, which has no such field.
const VALUE_OF: &str = "E-NOT-APPLICABLE";

#[test]
fn a_static_conversion_is_one_multiplication() {
    let src = format!("{LIB} f: {{ d: Float64, is: {{ q: {{ value: d, unit: km, ..Quantity }}, u: m, ..to }}.is.value }}; export f as F;");
    let out = graph_codegen::expand(src.parse().unwrap(), None).to_string();
    let code = &out[..out.find("fn __graph_navigation").unwrap()];
    assert!(code.contains("self . p_d . clone () * 1000f64"), "{code}");
    let f = &code[code.find("pub struct F ").unwrap()..];
    assert!(!f.contains("Unit") && !f.contains("Quantity") && !f.contains("Mismatch"), "{f}");
    assert!(code.contains("pub is : f64"), "the output is a plain number");
    assert!(code.contains("type Trap = :: core :: convert :: Infallible"), "a decided conversion cannot trap");
}

#[test]
fn a_wrong_static_conversion_does_not_build() {
    let src = format!("{LIB} f: {{ d: Float64, is: {{ q: {{ value: d, unit: km, ..Quantity }}, u: s, ..to }}.is.value }}; export f as F;");
    let out = graph_codegen::expand(src.parse().unwrap(), None).to_string();
    assert!(out.contains("compile_error") && out.contains(VALUE_OF), "{out}");
}

#[test]
fn a_run_time_unit_from_a_set_of_one_dimension_needs_no_check() {
    let src = format!("{LIB} f: {{ v: Float64, u: Len, is: {{ q: {{ value: v, unit: u, ..Quantity }}, u: m, ..to }}.is.value }}; export f as F;");
    let out = graph_codegen::expand(src.parse().unwrap(), None).to_string();
    assert!(!out.contains("compile_error"), "{out}");
    let code = &out[..out.find("fn __graph_navigation").unwrap()];
    assert!(code.contains("pub enum Len { M , Km , }") || code.contains("pub enum Len { Km , M , }"), "{code}");
    assert!(code.contains("type Trap = :: core :: convert :: Infallible"), "the check is decided for every member");
    assert!(code.contains("pub is : f64"), "the output is a plain number");
    assert!(!code.contains("Mismatch"), "no failure exists: {code}");
}

#[test]
fn a_set_of_only_wrong_units_does_not_build() {
    let src = format!("{LIB} f: {{ v: Float64, u: Len, is: {{ q: {{ value: v, unit: u, ..Quantity }}, u: s, ..to }}.is.value }}; export f as F;");
    let out = graph_codegen::expand(src.parse().unwrap(), None).to_string();
    assert!(out.contains("compile_error") && out.contains(VALUE_OF), "{out}");
}

#[test]
fn a_set_of_mixed_dimensions_requires_the_failure_to_be_handled() {
    let handled = format!("{LIB} f: {{ v: Float64, u: Any, is: match ({{ q: {{ value: v, unit: u, ..Quantity }}, u: m, ..to }}.is) {{ {{ of: why, ..Mismatch }} => {{ of: why, ..Mismatch }}.is, p => p.value }} }}; export f as F;");
    let out = graph_codegen::expand(handled.parse().unwrap(), None).to_string();
    assert!(out.contains("Result < f64 , :: graph_runtime :: Mismatch >"), "{out}");
    let unhandled = format!("{LIB} f: {{ v: Float64, u: Any, is: {{ q: {{ value: v, unit: u, ..Quantity }}, u: m, ..to }}.is.value }}; export f as F;");
    let out = graph_codegen::expand(unhandled.parse().unwrap(), None).to_string();
    assert!(out.contains("compile_error") && out.contains(VALUE_OF), "{out}");
}
