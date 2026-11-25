//! Outputs known when compiling (rust-gaps G1, G2): each is an associated `const` of the
//! struct Rust runs, named by its path, read through a `const fn` getter of the settled view
//! like any other output. A whole struct known when compiling (`speed.unit`) is one constant
//! of a plain struct type with the library's name (`Unit`), not one per leaf. Constants are
//! not fields of `…Outputs`. Each constant is the evaluator's value.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod support;

/// The evaluator's value at `path` of `src`, as the language writes it, without the quotes
/// of a text.
fn evaluated(src: &str, path: &str) -> String {
    let v = support::value(src, path);
    v.strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .map(str::to_string)
        .unwrap_or(v)
}

// ---------------------------------------------------------------- the designer's example

const PRICE: &str = r#"
Tax: { net: Int32, rate: 20, label: f"{rate}%", tax: net * rate / 100 };
Price: { n: Int32, t: Tax: { net: n }, gross: n + t.tax, double_rate: t.rate * 2,
         shown: t.label, fixed: (Tax: { net: 50 }).tax };
"#;

mod price {
    // (inside `graph!` Rust reads `f"` as an unknown prefix, so the `f` is written apart)
    graph::graph! {
        Tax: { net: Int32, rate: 20, label: f "{rate}%", tax: net * rate / 100 };
        Price: { n: Int32, t: Tax: { net: n }, gross: n + t.tax, double_rate: t.rate * 2,
                 shown: t.label, fixed: (Tax: { net: 50 }).tax };
        export Price;
    }
}

#[test]
fn known_outputs_of_price_are_constants() {
    use graph_std::Ratio;
    use price::*;
    // constants, usable where Rust needs one
    const RATE: i32 = Price::T_RATE;
    const LABEL: &str = Price::T_LABEL;
    const DOUBLE: i32 = Price::DOUBLE_RATE;
    const SHOWN: &str = Price::SHOWN;
    const FIXED: i32 = Price::FIXED;
    let src = format!("{PRICE}p: Price: {{ n: 7 }};");
    assert_eq!(RATE.to_string(), evaluated(&src, "p.t.rate"));
    assert_eq!(LABEL, evaluated(&src, "p.t.label"));
    assert_eq!(DOUBLE.to_string(), evaluated(&src, "p.double_rate"));
    assert_eq!(SHOWN, evaluated(&src, "p.shown"));
    assert_eq!(FIXED.to_string(), evaluated(&src, "p.fixed"));
    assert_eq!((RATE, LABEL, DOUBLE, SHOWN, FIXED), (20, "20%", 40, "20%", 10));

    // read like the outputs worked out as the program runs
    let mut g = Price::new(PriceInputs { n: 7 });
    let s = g.settle();
    assert_eq!(s.gross(), Ratio::new(42, 5));
    assert_eq!((s.t_rate(), s.t_label(), s.double_rate(), s.shown(), s.fixed()), (20, "20%", 40, "20%", 10));
    // `…Outputs` holds what each value works out, not the constants
    let out = s.to_outputs();
    assert_eq!(out, PriceOutputs { t: Tax { tax: Ratio::new(7, 5) }, gross: Ratio::new(42, 5) });
}

// ---------------------------------------------------------------- two levels deep

const TWO: &str = r#"
In: { x: Int32, k: 3, d: x * k };
Mid: { y: Int32, i: In: { x: y }, kk: i.k + 1, e: i.d + kk };
Top: { z: Int32, m: Mid: { y: z }, w: m.e, kn: m.kk * 10, lbl: f"{m.kk}-{m.i.k}" };
"#;

mod two {
    graph::graph! {
        In: { x: Int32, k: 3, d: x * k };
        Mid: { y: Int32, i: In: { x: y }, kk: i.k + 1, e: i.d + kk };
        Top: { z: Int32, m: Mid: { y: z }, w: m.e, kn: m.kk * 10, lbl: f "{m.kk}-{m.i.k}" };
        export Top;
    }
}

#[test]
fn known_values_two_levels_deep() {
    use two::*;
    let src = format!("{TWO}t: Top: {{ z: 5 }};");
    assert_eq!(Top::KN.to_string(), evaluated(&src, "t.kn"));
    assert_eq!(Top::LBL, evaluated(&src, "t.lbl"));
    assert_eq!(Top::M_KK.to_string(), evaluated(&src, "t.m.kk"));
    assert_eq!(Top::M_I_K.to_string(), evaluated(&src, "t.m.i.k"));
    let mut g = Top::new(TopInputs { z: 5 });
    let s = g.settle();
    assert_eq!(s.w().to_string(), evaluated(&src, "t.w"));
    assert_eq!((s.kn(), s.lbl(), s.m_kk(), s.m_i_k()), (40, "4-3", 4, 3));
}

// ---------------------------------------------------------------- a known tag-match result

const MODE: &str = r#"
tag Fast; tag Slow;
Mode: { m: Fast, x: Int32, speed: match m { Fast => 10, Slow => 1 }, out: x * speed };
P: { v: Int32, md: Mode: { x: v }, s: md.speed, o: md.out };
"#;

mod mode {
    graph::graph! {
        tag Fast; tag Slow;
        Mode: { m: Fast, x: Int32, speed: match m { Fast => 10, Slow => 1 }, out: x * speed };
        P: { v: Int32, md: Mode: { x: v }, s: md.speed, o: md.out };
        export P;
    }
}

#[test]
fn a_known_match_on_a_tag_is_a_constant() {
    use mode::*;
    let src = format!("{MODE}p: P: {{ v: 3 }};");
    assert_eq!(P::S.to_string(), evaluated(&src, "p.s"));
    assert_eq!(P::MD_SPEED.to_string(), evaluated(&src, "p.md.speed"));
    let mut g = P::new(PInputs { v: 3 });
    let s = g.settle();
    assert_eq!((s.s(), s.md_speed()), (10, 10));
    assert_eq!(s.o().to_string(), evaluated(&src, "p.o"));
}

// ---------------------------------------------------------------- a known `join` across structs

const JOIN: &str = r#"
Cfg: { names: ["a", "b", "c"], sep: ", ", n: Int32 };
P: { q: Int32, c: Cfg: { n: q }, joined: (join: { parts: c.names, by: c.sep }).text, tot: q + 1 };
"#;

mod join {
    graph::graph! {
        Cfg: { names: ["a", "b", "c"], sep: ", ", n: Int32 };
        P: { q: Int32, c: Cfg: { n: q }, joined: (join: { parts: c.names, by: c.sep }).text, tot: q + 1 };
        export P;
    }
}

#[test]
fn a_known_join_across_structs_is_a_constant() {
    use join::*;
    let src = format!("{JOIN}p: P: {{ q: 1 }};");
    const JOINED: &str = P::JOINED;
    assert_eq!(JOINED, evaluated(&src, "p.joined"));
    assert_eq!(JOINED, "a, b, c");
    // the known list and text it is made from are constants too (no `String` made)
    const NAMES: [&str; 3] = P::C_NAMES;
    assert_eq!(NAMES, ["a", "b", "c"]);
    assert_eq!(P::C_SEP, evaluated(&src, "p.c.sep"));
    let mut g = P::new(PInputs { q: 1 });
    let s = g.settle();
    assert_eq!((s.joined(), s.c_names(), s.tot()), ("a, b, c", ["a", "b", "c"], 2));
}

// ---------------------------------------------------------------- a known struct with a list

const CFG: &str = r#"Cfg: { names: ["a", "b"], n: 3 };"#;

mod cfg {
    graph::graph! {
        Cfg: { names: ["a", "b"], n: 3 };
        export Cfg;
    }
}

#[test]
fn a_known_struct_with_a_list_is_a_constant() {
    // a constant of a plain struct (as without the list), not a runner with no inputs
    const C: cfg::Cfg = cfg::Cfg;
    assert_eq!(C.names, ["a", "b"]);
    assert_eq!(C.n.to_string(), evaluated(CFG, "Cfg.n"));
    assert_eq!(format!("{:?}", C.names), evaluated(CFG, "Cfg.names"));
}

// ---------------------------------------------------------------- known structs: units

/// The evaluator's exact number at `at` (`5 / 18`, `1.0021`, `1000`) as a `Ratio`.
fn evaluated_ratio(src: &str, at: &str) -> graph_std::Ratio<i64> {
    use graph_std::Ratio;
    let t = evaluated(src, at);
    let t = t.trim();
    if let Some((a, b)) = t.split_once('/') {
        return Ratio::new(a.trim().parse().unwrap(), b.trim().parse().unwrap());
    }
    match t.split_once('.') {
        Some((w, f)) => {
            let den = 10i64.pow(f.len() as u32);
            let neg = w.starts_with('-');
            let w: i64 = w.parse().unwrap();
            let f: i64 = f.parse().unwrap();
            Ratio::new(w * den + if neg { -f } else { f }, den)
        }
        None => Ratio::from_integer(t.parse().unwrap()),
    }
}

/// A `Ratio<i32>` as a `Ratio<i64>`, to compare with the evaluator's.
fn wide(r: graph_std::Ratio<i32>) -> graph_std::Ratio<i64> {
    graph_std::Ratio::new(i64::from(*r.numer()), i64::from(*r.denom()))
}

/// The value of every field of a `Dims` against the evaluator's at `at`.
fn check_dims(src: &str, at: &str, d: units::Dims) {
    let fields = [
        ("m", d.m),
        ("kg", d.kg),
        ("s", d.s),
        ("A", d.a),
        ("K", d.k),
        ("mol", d.mol),
        ("cd", d.cd),
    ];
    for (f, v) in fields {
        assert_eq!(v.to_string(), evaluated(src, &format!("{at}.{f}")), "{at}.{f}");
    }
}

/// The same for a `Unit`.
fn check_unit(src: &str, at: &str, u: units::Unit) {
    check_dims(src, &format!("{at}.dims"), u.dims);
    assert_eq!(wide(u.scale), evaluated_ratio(src, &format!("{at}.scale")), "{at}.scale");
    assert_eq!(wide(u.offset), evaluated_ratio(src, &format!("{at}.offset")), "{at}.offset");
    assert_eq!(u.short_name, evaluated(src, &format!("{at}.short_name")), "{at}.short_name");
}

mod units {
    graph::graph! {
        include "examples/units_book/pace.graph";
    }
}

fn pace_src() -> String {
    format!(
        "{}\npace: {{ distance: Kilometres: {{ amount: Float64 }}, taken: Hours: {{ amount: Float64 }}, speed: distance / taken }};\n\
         run: pace: {{ distance: Kilometres: {{ amount: 10.0.float }}, taken: Hours: {{ amount: 0.5.float }} }};",
        support::units()
    )
}

#[test]
fn every_known_struct_of_pace_is_the_evaluators() {
    use graph_std::Ratio;
    use units::*;
    let src = pace_src();
    // one constant per known struct, usable where Rust needs one
    const SPEED: Unit = Pace::SPEED_UNIT;
    assert_eq!((SPEED.short_name, SPEED.scale), ("km/h", Ratio::new(5, 18)));
    check_unit(&src, "run.speed.unit", Pace::SPEED_UNIT);
    check_dims(&src, "run.speed.dims", Pace::SPEED_DIMS);
    check_unit(&src, "run.distance.unit", Pace::DISTANCE_UNIT);
    check_dims(&src, "run.distance.dims", Pace::DISTANCE_DIMS);
    check_unit(&src, "run.taken.unit", Pace::TAKEN_UNIT);
    check_dims(&src, "run.taken.dims", Pace::TAKEN_DIMS);
    // read like the other outputs, through the settled view
    let mut g = Pace::new(PaceInputs { distance_amount: 10.0, taken_amount: 0.5 });
    let s = g.settle();
    assert_eq!(format!("{}.float", s.speed().amount), evaluated(&src, "run.speed.amount"));
    assert_eq!(
        (s.speed_unit(), s.speed_dims(), s.distance_unit(), s.distance_dims(), s.taken_unit(), s.taken_dims()),
        (Pace::SPEED_UNIT, Pace::SPEED_DIMS, Pace::DISTANCE_UNIT, Pace::DISTANCE_DIMS, Pace::TAKEN_UNIT, Pace::TAKEN_DIMS)
    );
    // one `Unit` and one `Dims` type for every quantity, and nothing of them in a value
    assert_eq!(std::mem::size_of::<Pace>(), 32);
    assert_eq!(std::mem::size_of::<PaceOutputs>(), 8);
}

mod sensor {
    graph::graph! {
        include "examples/sensor/sensor.graph";
    }
}

#[test]
fn every_known_struct_of_the_monitor_is_the_evaluators() {
    use graph_std::Ratio;
    use sensor::*;
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/sensor/sensor.graph")).unwrap();
    let text = text.replace("include \"../units/units.graph\";", &support::units());
    let src = format!("{text}\nm: monitor: {{ samples: [100, 200], avg: 0.float, last: 0.float, alarm: false }};");
    const CAL: Calibration = Monitor::SENSOR_CAL;
    assert_eq!((CAL.offset, CAL.gain), (12, Ratio::new(10021, 10000)));
    assert_eq!(CAL.offset.to_string(), evaluated(&src, "m.sensor.cal.offset"));
    assert_eq!(wide(CAL.gain), evaluated_ratio(&src, "m.sensor.cal.gain"));
    // the units of `sensor` are the same Rust types as `pace`'s, made in this expansion
    let (pu, pd, vu, vd) = (
        Monitor::SENSOR_PRESSURE_UNIT,
        Monitor::SENSOR_PRESSURE_DIMS,
        Monitor::SENSOR_VOLTS_UNIT,
        Monitor::SENSOR_VOLTS_DIMS,
    );
    let unit = |u: sensor::Unit| units::Unit {
        dims: units::Dims { m: u.dims.m, kg: u.dims.kg, s: u.dims.s, a: u.dims.a, k: u.dims.k, mol: u.dims.mol, cd: u.dims.cd },
        scale: u.scale,
        offset: u.offset,
        short_name: u.short_name,
    };
    check_unit(&src, "m.sensor.pressure.unit", unit(pu));
    check_dims(&src, "m.sensor.pressure.dims", unit(pu).dims);
    assert_eq!(pd, pu.dims);
    check_unit(&src, "m.sensor.volts.unit", unit(vu));
    assert_eq!(vd, vu.dims);
    let mut g = Monitor::new(MonitorInputs::default());
    let s = g.settle();
    assert_eq!((s.sensor_cal(), s.sensor_pressure_unit(), s.sensor_volts_dims()), (CAL, pu, vd));
}
