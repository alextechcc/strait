//! A field read by its name (book: Data structures, "Reading a field by its name") in the
//! Rust `graph!` writes: a name known when compiling is the field, a name chosen as the
//! program runs a `match` on the text, fields chosen by a walk a plain struct; and the same
//! answers as the evaluator. The hand-written target is
//! `crates/graph-codegen/tests/targets/fields_by_name.rs`.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod book_support;
use book_support::*;

fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::Without,
    )
    .to_string()
}

const PICK: &str = r#"
    Point:  { x: Int32, y: Int32, z: Int32 };
    Prices: { k: Int32 for k in Str };
    pick: {
        k: "x" | "y" | "z",
        p: Point,
        v: p[k],
        w: p["y"],
        flat: { n: p[n] for n in in ["x", "z"] },
        prices: Prices,
        item: Str,
        price: match (get: { from: prices, at: item }).value { Missing => -1, c => c },
    };
"#;

mod pick {
    graph::graph! {
        Point:  { x: Int32, y: Int32, z: Int32 };
        Prices: { k: Int32 for k in Str };
        pick: {
            k: "x" | "y" | "z",
            p: Point,
            v: p[k],
            w: p["y"],
            flat: { n: p[n] for n in in ["x", "z"] },
            prices: Prices,
            item: Str,
            price: match (get: { from: prices, at: item }).value { Missing => -1, c => c },
        };
        export pick;
    }
}

#[test]
fn a_name_chosen_as_the_program_runs_is_a_match_on_the_text() {
    let code = expand(&format!("{PICK} export pick;"));
    let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let code = squeeze(&code);
    assert!(code.contains(&squeeze("match self.inputs.k.0.as_str() { \"x\" =>")), "{code}");
    // a known name is the field
    assert!(code.contains(&squeeze("pub fn w(&self) -> i32 { (&self.inputs.p).y }")), "{code}");
    // a map is looked up once
    assert!(code.contains(&squeeze(".prices.get(&self.inputs.item)")), "{code}");
    assert!(!code.contains("contains_key"), "{code}");
}

#[test]
fn the_evaluator_and_rust_agree() {
    use pick::*;
    let prices: graph::Map<String, i32> =
        [("tea".to_string(), 3)].into_iter().collect();
    let p = Point { x: 1, y: 2, z: 3 };
    for k in ["x", "y", "z"] {
        for item in ["tea", "milk"] {
            let g = Pick::new(PickInputs {
                p,
                prices: prices.clone(),
                item: item.into(),
                k: K::new(k.into()).unwrap(),
            });
            let at = format!("(pick: {{ k: \"{k}\", p: {{ x: 1, y: 2, z: 3 }} }})");
            assert_eq!(g.v().to_string(), value(&format!("{PICK} v: {at}.v;"), "v"), "{k}");
            assert_eq!(g.w().to_string(), value(&format!("{PICK} v: {at}.w;"), "v"));
            let flat = g.flat();
            assert_eq!(
                format!("{{ x: {}, z: {} }}", flat.x, flat.z),
                value(&format!("{PICK} v: {at}.flat;"), "v")
            );
            let want = if item == "tea" { 3 } else { -1 };
            assert_eq!(g.price(), want);
        }
    }
    assert!(K::new("q".into()).is_err());
}

/// A struct whose names are numbers (book: "a struct whose names are numbers (`{ i: n for
/// [i, n] in pairs }`) is read by them the same way"): shown, walked, read by `s[k]` and by
/// `get`, in the evaluator and in Rust alike.
const NUMBERED: &str = r#"
    words: { i: w for [i, w] in [[0, "zero"], [1, "one"], [2, "two"]] };
    say: { k: 0 | 1 | 2, word: words[k], got: (get: { from: words, at: k }).value, all: words };
"#;

mod numbered {
    graph::graph! {
        words: { i: w for [i, w] in [[0, "zero"], [1, "one"], [2, "two"]] };
        say: { k: 0 | 1 | 2, word: words[k], got: (get: { from: words, at: k }).value, all: words };
        export say;
    }
}

#[test]
fn a_struct_whose_names_are_numbers_is_read_by_them() {
    shows(NUMBERED, "words", "{ 0: \"zero\", 1: \"one\", 2: \"two\" }");
    shows(&format!("{NUMBERED} v: words[1];"), "v", "\"one\"");
    shows(&format!("{NUMBERED} v: (get: {{ from: words, at: 2 }}).value;"), "v", "\"two\"");
    shows(&format!("{NUMBERED} v: (get: {{ from: words, at: 7 }}).value;"), "v", "Missing");
    shows(&format!("{NUMBERED} v: [k for k: _ in words];"), "v", "[0, 1, 2]");
    use numbered::*;
    for k in 0..3 {
        let s = Say::new(SayInputs { k: K::new(k).unwrap() });
        let want = value(&format!("{NUMBERED} v: words[{k}];"), "v");
        assert_eq!(format!("{:?}", s.word()), want, "{k}");
        assert_eq!(s.got(), &SayGot::Value(want.trim_matches('"').to_string()));
        assert_eq!([s.all()._0, s.all()._1, s.all()._2], ["zero", "one", "two"]);
    }
}
