//! Outputs known when compiling (rust-gaps G1): each is an associated `const` of the struct
//! Rust runs, named by its path, read through a `const fn` getter of the settled view like
//! any other output, and a field of `…Outputs` (filled in from the constant), so that
//! `…Outputs` lists every output. Each constant is the evaluator's value.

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
    let out = s.to_outputs();
    assert_eq!((out.t_rate, out.t_label, out.double_rate, out.shown, out.fixed), (20, "20%", 40, "20%", 10));
    assert_eq!(out.gross, Ratio::new(42, 5));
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
