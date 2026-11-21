//! Book section 12, "Rust", on the new pipeline (`graph!`): every name the program
//! defines becomes a Rust item, structs Rust runs, stores (section 10), `extern`, and checks
//! that the generated code is specialised (one `f64` division for `pace`, a Rust `match` for
//! a choice of structs).

use graph::graph_std::{FromKnown, Known, Store};

// ---------------------------------------------------------------- a struct Rust runs

mod scale {
    graph::graph! {
        scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
    }
}

#[test]
fn scale_runs_and_recomputes_only_what_changed() {
    use scale::*;
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    {
        let s = g.settle();
        assert_eq!(*s.double(), 2.0);
        assert_eq!(*s.triple(), 3.0);
    }
    g.set_a(4.0);
    let s = g.settle(); // only `double` is recomputed
    assert!(s.double_changed() && !s.triple_changed());
    assert_eq!(*s.double(), 8.0);
}

// ---------------------------------------------------------------- constants

mod consts {
    graph::graph! {
        answer:   42;
        greeting: "hello";
        big:      answer > 40;
        half:     1.float / 2.float;
        ratio:    1 / 3;              // exact and not whole: no Rust form, so no item
    }
}

#[test]
fn known_numbers_texts_and_bools_are_constants() {
    assert_eq!(consts::answer, 42);
    assert_eq!(consts::greeting, "hello");
    assert!(consts::big);
    assert_eq!(consts::half, 0.5);
}

// ---------------------------------------------------------------- stores

mod reading {
    graph::graph! {
        Reading: { x: Int32, y: Int32, z: Int32 };
        up:      Reading & { x: 0, y: 0, z: 1 };
    }
}

#[test]
fn a_struct_set_gets_a_generated_store() {
    use reading::*;
    let r = Reading { x: 1, y: 2, z: 3 };
    let l = r.look();
    assert_eq!((l.x, l.y, l.z), (1, 2, 3));
    let made = Reading::make(ReadingParts { x: 4, y: 5, z: 6 });
    assert_eq!(made, Reading { x: 4, y: 5, z: 6 });
    // a known value of the set is built in `const` code
    const UP: Reading = up;
    assert_eq!(UP, Reading { x: 0, y: 0, z: 1 });
}

mod own_store {
    use graph::graph_std::Store;

    graph::graph! {
        Reading: { x: Int32, y: Int32, z: Int32 };
        extern Reading = crate::own_store::Reading;
        level:   Reading & { x: 0, y: 0, z: 7 };
        tilt:    { r: Reading, total: r.x + r.y + r.z };
    }

    /// The user's own store of `Reading`: all three in one array.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Reading(pub [i32; 3]);

    impl Store for Reading {
        type Look<'a> = ReadingLook<'a>;
        type Parts = ReadingParts;
        fn look(&self) -> ReadingLook<'_> {
            ReadingLook {
                x: self.0[0],
                y: self.0[1],
                z: self.0[2],
            }
        }
        fn make(p: ReadingParts) -> Self {
            Reading([p.x, p.y, p.z])
        }
        fn from_look(l: ReadingLook<'_>) -> Self {
            Reading([l.x, l.y, l.z])
        }
    }

    impl<K: graph::graph_std::Known<Data = ReadingParts>> graph::graph_std::FromKnown<K> for Reading {
        const VALUE: Self = Reading([K::DATA.x, K::DATA.y, K::DATA.z]);
    }
}

#[test]
fn extern_fixes_the_store() {
    use own_store::*;
    assert_eq!(level, Reading([0, 0, 7]));
    let mut g = Tilt::new(TiltInputs {
        r: Reading([1, 2, 3]),
    });
    assert_eq!(*g.settle().total(), 6);
    g.set_r(Reading([10, 20, 30]));
    assert_eq!(*g.settle().total(), 60);
}

// ---------------------------------------------------------------- one of several

mod step {
    graph::graph! {
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
    }
}

#[test]
fn a_choice_of_structs_is_an_enum() {
    use step::*;
    let mut g = Run::new(RunInputs {
        step: Step::Inc(Inc { x: 3 }),
    });
    assert_eq!(*g.settle().out(), 4);
    g.set_step(Step::Dbl(Dbl { x: 3 }));
    assert_eq!(*g.settle().out(), 6);
    // the stores answer the looks of the definition
    assert!(matches!(
        Step::Inc(Inc { x: 1 }).look(),
        StepLook::Inc(IncLook { x: 1 })
    ));
}

fn expand(src: &str) -> String {
    let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
    graph_codegen::book_expand(ts, None).to_string()
}

#[test]
fn step_run_is_a_rust_match_with_each_arm_folded() {
    let code = expand(
        r#"
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
        "#,
    );
    assert!(!code.contains("compile_error"), "{code}");
    // one match on which alternative the step is, each arm reading the bound alternative
    let m = code
        .find("match :: graph_std :: Store :: look (& self . p_step . clone ())")
        .expect(&code);
    let arms = &code[m..];
    assert!(arms.contains("StepLook :: Inc (__alt0) =>"), "{arms}");
    assert!(arms.contains("StepLook :: Dbl (__alt1) =>"), "{arms}");
    assert!(arms.contains("__alt0 . x"), "{arms}");
    assert!(arms.contains("__alt1 . x"), "{arms}");
    // nothing dispatches on kinds of value: `kind` and `result` are not stored
    assert!(!code.contains("pub kind :"), "{code}");
    assert!(!code.contains("pub result :"), "{code}");
}

#[test]
fn a_struct_default_store_holds_only_given_fields_not_known() {
    let code = expand(
        r#"
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        "#,
    );
    assert!(code.contains("pub struct Inc { pub x : i32 , }"), "{code}");
    assert!(
        code.contains("pub enum Step { Inc (Inc) , Dbl (Dbl) , }"),
        "{code}"
    );
}

// ---------------------------------------------------------------- inputs with a condition

mod checked {
    graph::graph! {
        positive: { n: Int32 & > 0, twice: n * 2 };
    }
}

#[test]
fn an_input_with_a_condition_is_tested_when_given() {
    use checked::*;
    assert!(Positive::new(PositiveInputs { n: 0 }).is_err());
    let mut g = Positive::new(PositiveInputs { n: 5 }).expect("5 is above 0");
    assert_eq!(*g.settle().twice(), 10);
    assert!(g.set_n(-1).is_err());
}

// ---------------------------------------------------------------- section 11's pace

fn units_with(extra: &str) -> String {
    let units = include_str!("../examples/units_book/units.graph");
    format!("{units}\n{extra}")
}

#[test]
fn pace_is_one_f64_division() {
    let code = expand(&units_with(
        "pace: { distance: Kilometres & { amount: Float64 },
                 taken:    Hours & { amount: Float64 },
                 speed:    distance / taken };",
    ));
    assert!(!code.contains("compile_error"), "{code}");
    // the inputs are the two amounts, the output the amount of `speed`
    assert!(code.contains("pub distance_amount : f64"), "{code}");
    assert!(code.contains("pub taken_amount : f64"), "{code}");
    assert!(code.contains("pub speed_amount : f64"), "{code}");
    // one division, and no operator chosen while running
    assert_eq!(code.matches(" / ").count(), 1, "{code}");
    assert!(!code.contains("NotMine"), "{code}");
    if std::env::var_os("SHOW_PACE").is_some() {
        println!("{code}");
    }
}

// ---------------------------------------------------------------- on hold

#[test]
#[ignore = "OPEN_QUESTIONS #11: counter's `total` is an `Int`, and whether `clicks` is reset after each settle"]
fn counter_kept_fields() {}

#[test]
#[ignore = "OPEN_QUESTIONS #11: what set a value read from a source lies in"]
fn sources_read_with_get() {}

#[test]
#[ignore = "OPEN_QUESTIONS #18: `extern List = graph_std::VecList;` and which store keeps `rest`"]
fn list_stores() {}

// Keep the store traits in use for the `use` at the top.
#[allow(dead_code)]
fn _uses<K: Known, S: FromKnown<K> + Store>() {}

// ---------------------------------------------------------------- structs inside structs

mod nested {
    graph::graph! {
        trip: { leg: { km: Float64, note: "by road" }, hours: Float64,
                speed: { per_hour: leg.km / hours, unit: "km/h" } };
    }
}

#[test]
fn a_given_struct_gives_its_fields_and_a_computed_struct_its_fields_not_known() {
    use nested::*;
    // `leg` has no store, so its given field is an input of its own; `speed` gives the one
    // field that is not known
    let mut g = Trip::new(TripInputs {
        leg_km: 10.0,
        hours: 4.0,
    });
    assert_eq!(*g.settle().speed_per_hour(), 2.5);
}

#[test]
fn navigation_mirrors_the_scopes() {
    let code = expand("scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };");
    let nav = &code[code.find("mod __graph_navigation").expect(&code)..];
    assert!(nav.contains("let scale = ()"), "{nav}");
    assert!(nav.contains("let a = ()"), "{nav}");
    assert!(nav.contains("let _ = & a"), "{nav}");
    // a library set with a Rust form is a use of that Rust type
    assert!(nav.contains("Option < f64 >"), "{nav}");
}

mod clamp {
    graph::graph! {
        clamp: { n: Int32, value: Int8 & match n {
            m & Int8 => m,
            > 127    => 127,
            _        => -128,
        } };
    }
}

#[test]
fn a_match_on_a_value_from_rust_is_tested_while_running() {
    use clamp::*;
    let mut g = Clamp::new(ClampInputs { n: 5 });
    assert_eq!(*g.settle().value(), 5);
    g.set_n(1000);
    assert_eq!(*g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(*g.settle().value(), -128);
}

#[test]
fn a_struct_that_combines_with_itself_on_values_from_rust_is_reported() {
    let code = expand(
        "fact: { n: Nat & <= 20, value: Int64 & match n {
             0 | 1   => 1,
             m & > 1 => m * (fact & { n: m - 1 }).value,
         } };",
    );
    // no Rust item for it, and a note says why
    assert!(!code.contains("pub struct Fact "), "{code}");
    assert!(code.contains("__graph_notes"), "{code}");
}

// ---------------------------------------------------------------- kept fields

mod acc {
    // `total` inside the braces of `next` would mean `next.total` itself (section 3), so the
    // sum has a name of its own
    graph::graph! {
        acc: { step: Int32, total: Int64, grown: total + step,
               next: { total: Int64 & match grown { t & Int64 => t, _ => 0 } },
               big: next.total > 5 };
    }
}

#[test]
fn kept_fields_are_what_next_said_at_the_settle_before() {
    use acc::*;
    let mut g = Acc::new(AccInputs { step: 2, total: 1 });
    {
        let s = g.settle();
        assert_eq!(*s.total(), 3); // next.total
        assert!(!*s.big());
    }
    assert_eq!(*g.total(), 3);
    {
        let s = g.settle();
        assert_eq!(*s.total(), 5);
    }
    g.set_step(10);
    let s = g.settle();
    assert_eq!(*s.total(), 15);
    assert!(*s.big());
}

// ---------------------------------------------------------------- Rust functions and types

pub fn hypot(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}

/// A Rust type the program carries and gives back to Rust without looking inside.
#[derive(Clone, Debug, PartialEq)]
pub struct Token(pub u32);

pub fn token_id(t: &Token) -> i32 {
    t.0 as i32
}

mod rust_items {
    graph::graph! {
        extern hypot: fn (Float64, Float64) => Float64 = crate::hypot;
        extern Token = crate::Token;
        extern token_id: fn (Token) => Int32 = crate::token_id;
        tri: { a: Float64, b: Float64, c: (hypot & { of: [a, b] }).value };
        held: { t: Token, same: t, id: (token_id & { of: [t] }).value };
    }
}

#[test]
fn a_rust_function_is_a_struct_with_of_and_value() {
    use rust_items::*;
    let mut g = Tri::new(TriInputs { a: 3.0, b: 4.0 });
    assert_eq!(*g.settle().c(), 5.0);
}

#[test]
fn a_rust_type_with_no_definition_is_carried() {
    use rust_items::*;
    let mut g = Held::new(HeldInputs { t: crate::Token(7) });
    let s = g.settle();
    assert_eq!(*s.same(), crate::Token(7));
    assert_eq!(*s.id(), 7);
}

// ---------------------------------------------------------------- list stores

mod lists {
    graph::graph! {
        primes: [2, 3, 5, 7];
        Small:  [Int32 for _ in Finite] & { len: <= 4 };
        extern Small = graph::graph_std::PoolVec<i32, 4>;
        stats:  { xs: [Int32 for _ in Finite], n: xs.len };
        table:  Small & [1, 2, 3];
        pool:   { ys: Small, m: ys.len };
    }
}

#[test]
fn a_known_list_is_built_by_its_store_in_const_code() {
    use graph::graph_std::{ListStore, ListView};
    let p: &graph::graph_std::VecList<i32> = &lists::primes;
    assert_eq!(p.view().len(), 4);
    assert_eq!(p.view().get(2), Some(5));
}

#[test]
fn a_known_list_of_a_set_with_its_own_store() {
    use graph::graph_std::{ListStore, ListView};
    let t: graph::graph_std::PoolVec<i32, 4> = lists::table;
    assert_eq!(t.view().iter().collect::<Vec<_>>(), vec![1, 2, 3]);
}

#[test]
fn a_list_from_rust_is_kept_by_the_list_store() {
    use graph::graph_std::VecList;
    let mut g = lists::Stats::new(lists::StatsInputs {
        xs: VecList::from(vec![4, 5, 6]),
    });
    {
        let s = g.settle();
        assert_eq!(*s.n(), 3);
    }
    g.set_xs(VecList::from(vec![]));
    let s = g.settle();
    assert_eq!(*s.n(), 0);
}

#[test]
fn a_set_of_lists_with_its_own_store() {
    use graph::graph_std::{ListStore, PoolVec};
    let ys: PoolVec<i32, 4> = PoolVec::from_members([1, 2]);
    let mut g = lists::Pool::new(lists::PoolInputs { ys });
    assert_eq!(*g.settle().m(), 2);
}

#[test]
fn library_names_land_on_the_library_items() {
    let code = expand("stats: { xs: [Int32 for _ in Finite], n: xs.len };");
    let nav = &code[code.find("mod __graph_navigation").expect(&code)..];
    assert!(nav.contains(":: graph_std :: library :: Finite"), "{nav}");
    // the items exist, one per library name
    let _ = graph::graph_std::library::List;
    let _ = graph::graph_std::library::split;
}

mod clicks {
    graph::graph! {
        clicks: { got: [Int32 for _ in Finite], total: got.sum,
                  doubled: [c * 2 for c in got], order: got.sorted };
    }
}

#[test]
fn a_list_from_rust_walked_and_summed_and_a_list_given_back() {
    use graph::graph_std::VecList;
    let mut g = clicks::Clicks::new(clicks::ClicksInputs {
        got: VecList::from(vec![3, 1, 2]),
    });
    let s = g.settle();
    assert_eq!(*s.total() as i64, 6);
    // lists worked out while running are given to Rust in the store of `List`
    let d: &VecList<_> = s.doubled();
    assert_eq!(d.iter().map(|x| *x as i64).collect::<Vec<_>>(), [6, 2, 4]);
    let o: &VecList<_> = s.order();
    assert_eq!(o.iter().map(|x| *x as i64).collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
#[ignore]
fn zz_probe() {
    for src in [
        "m: { x: Int32 | None, y: match x { n & Int32 => n, _ => 0 } };",
        "tag Fast; tag Slow; Mode: Fast | Slow; s: { fast: Bool, mode: match fast { true => Fast, false => Slow } };",
        "a: { k: \"a\", v: 1 }; b: { k: \"b\", v: 2 }; s: { which: a | b, out: which.v };",
        "Inc: { kind: \"inc\", x: Int32, result: x + 1 }; Dbl: { kind: \"dbl\", x: Int32, result: x * 2 }; s: { n: Int32, big: Bool, step: match big { true => Inc & { x: n }, false => Dbl & { x: n } } };",
        "s: { n: Int32, v: match n { 0 => None, m => m } };",
        "Celsius: Float64 & >= -273.15; s: { t: Celsius, u: t * 2.0 };",
        "P: { x: Int32 & > 0, y: Int32 }; s: { p: P, q: p.x + p.y };",
        "s: { xs: [Int32 & > 0 for _ in Finite], n: xs.sum };",
        "s: { n: Int32, xs: [n, n] };",
        "s: { t: Str, f: t.float };",
        "s: { x: Float64, f: x.floor };",
        "s: { x: Int32, r: (format & { text: \"{:?}\", with: [x] }).value };",
    ] {
        let code = expand(src);
        let e = code.find("compile_error").map(|i| &code[i..(i + 250).min(code.len())]);
        let notes = code.find("__graph_notes").map(|i| &code[i..(i + 300).min(code.len())]);
        println!("PROBE {src}\n  err {e:?}\n  notes {notes:?}");
    }
}
