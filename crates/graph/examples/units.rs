//! Units of measure, as one small library in the graph language.
//!
//! The library is written once, with no notion of "static" or "dynamic":
//!
//! * Types are declared as data: a struct whose fields are all still to be said (`Dim`,
//!   `Unit`, `Prefix`, `Quantity`) is a type, and a value of it is a struct that includes
//!   it and says the fields. There are no tags here.
//! * A unit is an ordinary value: an exact scale, a dimension, and its names.
//! * Unit algebra is done by ordinary structs with fields not yet known: `times`, `per`
//!   and `prefixed` wait for two units (or a prefix and a unit) and their `is` is the
//!   combined unit. The compiler does it exactly: 1000/3600 is the rational 5/18, rounded
//!   to a float once, at the end. The names combine with it: "km/h", "kilometers per hour".
//! * Units are compared by what they are, not by where they were defined: two definitions
//!   with the same scale, dimension and names are the same unit.
//! * A *set of units* is a type, made from a list with `one_of`. A value of that type is
//!   one of those units, chosen at run time; in Rust it is a plain enum.
//! * `to` checks dimensions with an ordinary `match`. If every unit the value could be has
//!   the right dimension, the check is decided by the compiler and disappears: the result
//!   is a plain quantity. If some could be wrong, the same `match` is a run-time test, the
//!   result may be a `Mismatch`, and whoever reads it must handle that.
//!
//! So a quantity whose unit is written in the source, one whose unit arrives at run time,
//! and anything in between, go through the same structs.

use graph::{graph, Mismatch};

/// A quantity on the Rust side is the struct the declaration generates.
fn quantity(value: f64, unit: AnyUnit) -> Quantity {
    Quantity { value, unit }
}

graph! {
    // ---- dimensions: exponents of the base quantities ----------------------------------
    // A struct whose fields are all still to be said is a type. A dimension is a `Dim`
    // with the three exponents said.
    Dim: { length: Int8, mass: Int8, time: Int8 };

    // Arithmetic is exact, so the sum of two `Int8` exponents is a nine-bit number, and
    // putting it back in an `Int8` field has to say what happens if it does not fit.
    // `saturate` is the library entry that clamps.
    exp_add: { x: Int8, y: Int8, is: { of: [Int8, x + y], ..saturate }.is };
    exp_sub: { x: Int8, y: Int8, is: { of: [Int8, x - y], ..saturate }.is };

    dim_add: { a: Dim, b: Dim, is: {
        length: { x: a.length, y: b.length, ..exp_add }.is,
        mass: { x: a.mass, y: b.mass, ..exp_add }.is,
        time: { x: a.time, y: b.time, ..exp_add }.is,
        ..Dim
    } };
    dim_sub: { a: Dim, b: Dim, is: {
        length: { x: a.length, y: b.length, ..exp_sub }.is,
        mass: { x: a.mass, y: b.mass, ..exp_sub }.is,
        time: { x: a.time, y: b.time, ..exp_sub }.is,
        ..Dim
    } };

    Length: { length: 1, mass: 0, time: 0, ..Dim };
    Time: { length: 0, mass: 0, time: 1, ..Dim };

    // ---- units: an exact scale to the coherent unit, a dimension, and names ------------
    // The scale is an exact number above zero: that condition holds for every unit.
    Unit: { scale: Rational & > 0, dim: Dim, short: Str, long: Str, plural: Str };

    // A unit with a regular plural: say four fields, read the unit from `is`.
    base_unit: { scale: Rational & > 0, dim: Dim, short: Str, long: Str, is: {
        scale: scale,
        dim: dim,
        short: short,
        long: long,
        plural: { of: ["{}s", long], ..format }.is,
        ..Unit
    } };

    // Names follow the algebra: "N·m" and "newton meters", "km/h" and "kilometers per hour".
    // `a` and `b` may be anything: what is done with them is checked where `times` and
    // `per` are used, with the units given there.
    times: { a: _, b: _, is: {
        scale: a.scale * b.scale,
        dim: { a: a.dim, b: b.dim, ..dim_add }.is,
        short: { of: ["{}·{}", a.short, b.short], ..format }.is,
        long: { of: ["{} {}", a.long, b.long], ..format }.is,
        plural: { of: ["{} {}", a.long, b.plural], ..format }.is,
        ..Unit
    } };
    per: { a: _, b: _, is: {
        scale: a.scale / b.scale,
        dim: { a: a.dim, b: b.dim, ..dim_sub }.is,
        short: { of: ["{}/{}", a.short, b.short], ..format }.is,
        long: { of: ["{} per {}", a.long, b.long], ..format }.is,
        plural: { of: ["{} per {}", a.plural, b.long], ..format }.is,
        ..Unit
    } };

    // A prefix scales a unit and joins its names: kilo and meter give the kilometer, "km".
    Prefix: { factor: Rational & > 0, symbol: Str, word: Str };
    prefixed: { p: _, u: _, is: {
        scale: p.factor * u.scale,
        dim: u.dim,
        short: { of: ["{}{}", p.symbol, u.short], ..format }.is,
        long: { of: ["{}{}", p.word, u.long], ..format }.is,
        plural: { of: ["{}{}", p.word, u.plural], ..format }.is,
        ..Unit
    } };
    kilo: { factor: 1000, symbol: "k", word: "kilo", ..Prefix };

    meter: { scale: 1, dim: Length, short: "m", long: "meter", ..base_unit }.is;
    mile: { scale: 1609.344, dim: Length, short: "mi", long: "mile", ..base_unit }.is;
    second: { scale: 1, dim: Time, short: "s", long: "second", ..base_unit }.is;
    hour: { scale: 3600, dim: Time, short: "h", long: "hour", ..base_unit }.is;
    kilometer: { p: kilo, u: meter, ..prefixed }.is;

    m_per_s: { a: meter, b: second, ..per }.is;  // exact unit algebra, done by the compiler
    km_per_hour: { a: kilometer, b: hour, ..per }.is;  // scale 5/18, "km/h", "kilometers per hour"
    mph: { a: mile, b: hour, ..per }.is;

    // A product of units, with its names: "N·m", "newton meters".
    Force: { length: 1, mass: 1, time: -2, ..Dim };
    newton: { scale: 1, dim: Force, short: "N", long: "newton", ..base_unit }.is;
    newton_meter: { a: newton, b: meter, ..times }.is;
    torque_text: { of: ["{} ({})", newton_meter.plural, newton_meter.short], ..format }.is;
    export torque_text;

    // A unit is its definition. Writing the kilometer out by hand gives the same unit as
    // the prefix and the meter combined, so either may be used where the other is expected.
    same_definition_same_unit: { of: [kilometer, { scale: 1000, dim: Length, short: "km", long: "kilometer", ..base_unit }.is], ..same }.is;
    export same_definition_same_unit;

    // ---- sets of units are types --------------------------------------------------------
    // Each is a Rust enum (`LengthUnit::Kilometer`, ...), with a variant for each member.
    LengthUnit: { of: [meter, kilometer, mile], ..one_of }.is;
    SpeedUnit: { of: [m_per_s, km_per_hour, mph], ..one_of }.is;
    AnyUnit: { of: [meter, kilometer, mile, second, hour, m_per_s, km_per_hour, mph], ..one_of }.is;

    // ---- quantities: a number and its unit ---------------------------------------------
    // The unit may be any of the units above: written in the source, or chosen at run
    // time. In Rust a quantity is a struct of its two fields, `Quantity { unit, value }`.
    Quantity: { value: Float64, unit: AnyUnit };

    // How a quantity prints: "90 km/h".
    q_show: { q: _, is: { of: ["{} {}", q.value, q.unit.short], ..format }.is };

    q_mul: { a: _, b: _, is: { value: a.value * b.value, unit: { a: a.unit, b: b.unit, ..times }.is, ..Quantity } };
    q_div: { a: _, b: _, is: { value: a.value / b.value, unit: { a: a.unit, b: b.unit, ..per }.is, ..Quantity } };

    // Convert a quantity to another unit. The dimension check is one `match`.
    to: { q: _, u: _, is: match ({ of: [q.unit.dim, u.dim], ..same }.is) {
        true => { value: q.value * (q.unit.scale / u.scale), unit: u, ..Quantity },
        false => { of: here, ..Mismatch }.is,
    } };

    // Adding converts the right operand to the left one's unit.
    q_add: { a: _, b: _, is: match ({ q: b, u: a.unit, ..to }.is) {
        { of: why, ..Mismatch } => { of: why, ..Mismatch }.is,
        p => { value: a.value + p.value, unit: a.unit, ..Quantity },
    } };

    // ---- 1. Units written in the source ---------------------------------------------------
    // The unit of the result, the dimension check and the factor 5/18 are all computed by
    // the compiler. What runs is one float multiplication, and `is` is a plain number:
    // no failure is possible, so there is none to handle.
    kmh_to_ms: { speed: Float64, is: { q: { value: speed, unit: km_per_hour, ..Quantity }, u: m_per_s, ..to }.is.value };
    export kmh_to_ms as KmhToMs;

    speed_si: { d: Float64, t: Float64,
        v: { a: { value: d, unit: mile, ..Quantity }, b: { value: t, unit: hour, ..Quantity }, ..q_div }.is,
        is: { q: v, u: m_per_s, ..to }.is.value,
    };
    export speed_si as SpeedSi;

    total_km: { a: Float64, b: Float64,
        is: { a: { value: a, unit: kilometer, ..Quantity }, b: { value: b, unit: mile, ..Quantity }, ..q_add }.is.value };
    export total_km as TotalKm;

    kmh_in_ms: { of: km_per_hour.scale / m_per_s.scale, ..to_float64 }.is;
    export kmh_in_ms;

    // Text built by the compiler from the units' names and the exact factor.
    kmh_text: { of: [
        "1 {} ({}) = {:.4} {}",
        km_per_hour.long,
        km_per_hour.short,
        km_per_hour.scale / m_per_s.scale,
        m_per_s.plural,
    ], ..format }.is;
    export kmh_text;

    // ---- 2. Units chosen at run time, from a set that is all lengths -----------------------
    // `from` and `into` are run-time values, but every unit they could be is a length, so
    // the dimension check is still decided by the compiler: `is` is a plain number and
    // nothing is tested at run time. Only the scale is selected.
    convert_length: { value: Float64, from: LengthUnit, into: LengthUnit,
        is: { q: { value: value, unit: from, ..Quantity }, u: into, ..to }.is.value };
    export convert_length as ConvertLength;

    // ---- 3. Units chosen at run time, from a set that mixes dimensions ---------------------
    // Now the same `match` cannot be decided, so `is` is a quantity or a `Mismatch`, and
    // Rust receives a `Result`.
    convert: { q: Quantity, into: AnyUnit, is: { q: q, u: into, ..to }.is };
    export convert as Convert;

    // ---- 4. Half and half ------------------------------------------------------------------
    // A quantity from Rust, a target written in the source: the target's scale is folded,
    // and only the quantity's own dimension is compared at run time. Deleting the first
    // arm is a build error: a `Mismatch` has no `value`.
    in_si_speed: { q: Quantity, is: match ({ q: q, u: m_per_s, ..to }.is) {
        { of: why, ..Mismatch } => { of: why, ..Mismatch }.is,
        p => p.value,
    } };
    export in_si_speed as InSiSpeed;

    // ---- 5. Formatting ---------------------------------------------------------------------
    // `format` is a library entry. The unit's names are known for each member of the
    // set, so only the number is formatted when the graph settles.
    describe: { q: Quantity,
        short: { q: q, ..q_show }.is,
        long: { of: ["{} {}", q.value, match q.value == 1.0 { true => q.unit.long, false => q.unit.plural }], ..format }.is,
        fixed: { of: ["{:>10.2} {}", q.value, q.unit.short], ..format }.is,
    };
    export describe as Describe;
}

pub fn main() {
    // 1. units in the source: plain numbers in, plain numbers out, no Result
    let mut g = KmhToMs::new(KmhToMsInputs { speed: 90.0 });
    let ms: f64 = *g.settle().is();
    assert_eq!(ms, 25.0);
    println!("90 km/h = {ms} m/s            (checked and scaled by the compiler)");

    let v = *SpeedSi::new(SpeedSiInputs { d: 60.0, t: 1.0 }).settle().is();
    assert!((v - 26.8224).abs() < 1e-12);
    let total = *TotalKm::new(TotalKmInputs { a: 1.0, b: 1.0 }).settle().is();
    assert!((total - 2.609344).abs() < 1e-12);
    println!("1 km + 1 mi = {total} km");
    assert_eq!(KMH_IN_MS, 5.0 / 18.0);

    // 2. run-time units from a set of lengths: still no Result, because no failure is possible
    let mut c = ConvertLength::new(ConvertLengthInputs { value: 5.0, from: LengthUnit::Mile, into: LengthUnit::Kilometer });
    let km: f64 = *c.settle().is();
    assert_eq!(km, 8.04672);
    println!("5 mi = {km} km                  (unit chosen at run time, check proven)");
    c.set_into(LengthUnit::Meter);
    assert_eq!(*c.settle().is(), 8046.72);

    // 3. run-time units of any dimension: the check is a value
    let five_miles = quantity(5.0, AnyUnit::Mile);
    let mut c = Convert::new(ConvertInputs { q: five_miles.clone(), into: AnyUnit::Kilometer });
    let r: Result<Quantity, Mismatch> = c.settle().is().clone();
    assert_eq!(r, Ok(quantity(8.04672, AnyUnit::Kilometer)));
    c.set_into(AnyUnit::Hour);
    assert!(c.settle().is().is_err());
    println!("5 mi in hours: {:?}", c.settle().is());

    // 4. a run-time quantity, a target written in the source
    let mut s = InSiSpeed::new(InSiSpeedInputs { q: quantity(90.0, AnyUnit::KmPerHour) });
    assert_eq!(*s.settle().is(), Ok(25.0));
    s.set_q(five_miles);
    assert!(s.settle().is().is_err());
    println!("90 km/h = 25 m/s            (unit checked at run time)");

    // 5. names: combined by the compiler, formatted at run time
    assert!(SAME_DEFINITION_SAME_UNIT);
    assert_eq!(TORQUE_TEXT, "newton meters (N·m)");
    assert_eq!(KMH_TEXT, "1 kilometer per hour (km/h) = 0.2778 meters per second");
    let mut d = Describe::new(DescribeInputs { q: quantity(90.0, AnyUnit::KmPerHour) });
    let s = d.settle();
    assert_eq!((s.short().as_str(), s.long().as_str()), ("90 km/h", "90 kilometers per hour"));
    assert_eq!(s.fixed(), "     90.00 km/h");
    println!("{} = {}", s.short(), s.long());
    d.set_q(quantity(1.0, AnyUnit::Mile));
    assert_eq!(d.settle().long(), "1 mile");
    d.set_q(quantity(2.5, AnyUnit::Mph));
    assert_eq!(d.settle().long(), "2.5 miles per hour");
}
