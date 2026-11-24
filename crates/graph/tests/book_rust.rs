//! Book section 12, "Rust", on the new pipeline (`graph!`): every name the program
//! defines becomes a Rust item, structs Rust runs, stores (section 10), `extern`, and checks
//! that the generated code is specialised (one `f64` division for `pace`, a Rust `match` for
//! a choice of structs).

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod book_support;

use graph::graph_std::{FromKnown, Known, Store};

// ---------------------------------------------------------------- a struct Rust runs

mod scale {
    graph::graph! {
        scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
        export scale;
    }
}

#[test]
fn scale_runs_and_recomputes_only_what_changed() {
    use scale::*;
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    {
        let s = g.settle();
        assert_eq!(s.double(), 2.0);
        assert_eq!(s.triple(), 3.0);
    }
    g.set_a(4.0);
    let s = g.settle(); // only `double` is recomputed
    assert!(s.double_changed() && !s.triple_changed());
    assert_eq!(s.double(), 8.0);
}

// ---------------------------------------------------------------- constants

mod consts {
    graph::graph! {
        answer:   42;
        greeting: "hello";
        big:      answer > 40;
        half:     1.float / 2.float;
        ratio:    1 / 3;              // exact and not whole: a `const` `Ratio<i32>`
        export answer;
        export ratio;
        export big;
        export greeting;
        export half;
    }
}

#[test]
fn known_numbers_texts_and_bools_are_constants() {
    assert_eq!(consts::answer, 42);
    assert_eq!(consts::greeting, "hello");
    assert!(consts::big);
    assert_eq!(consts::half, 0.5);
    assert_eq!(consts::ratio, graph_std::Ratio::new(1, 3));
}

// ---------------------------------------------------------------- stores

mod reading {
    graph::graph! {
        Reading: { x: Int32, y: Int32, z: Int32 };
        up:      Reading: { x: 0, y: 0, z: 1 };
        export Reading;
        export up;
    }
}

#[test]
fn a_struct_set_gets_a_generated_store() {
    use reading::*;
    // a store the compiler chose is a plain struct, with no `Store` impl (nothing asks for one)
    let r = Reading { x: 1, y: 2, z: 3 };
    assert_eq!((r.x, r.y, r.z), (1, 2, 3));
    // a known value of the set is built in `const` code
    const UP: Reading = up;
    assert_eq!(UP, Reading { x: 0, y: 0, z: 1 });
}

mod own_store {
    use graph::graph_std::Store;

    graph::graph! {
        Reading: { x: Int32, y: Int32, z: Int32 };
        export Reading = crate::own_store::Reading;
        level:   Reading: { x: 0, y: 0, z: 7 };
        tilt:    { r: Reading, total: r.x + r.y + r.z };
        export Reading;
        export tilt;
        export level;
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
    assert_eq!(g.settle().total(), 6);
    g.set_r(Reading([10, 20, 30]));
    assert_eq!(g.settle().total(), 60);
}

// ---------------------------------------------------------------- one of several

mod step {
    graph::graph! {
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
        export Dbl;
        export Inc;
        export run;
        export Step;
    }
}

#[test]
fn a_choice_of_structs_is_an_enum() {
    use step::*;
    let mut g = Run::new(RunInputs {
        step: Step::Inc(Inc { x: 3 }),
    });
    assert_eq!(g.settle().out(), 4);
    g.set_step(Step::Dbl(Dbl { x: 3 }));
    assert_eq!(g.settle().out(), 6);
    // the stores the compiler chose are plain: an enum of plain structs
    assert!(matches!(Step::Inc(Inc { x: 1 }), Step::Inc(Inc { x: 1 })));
}

fn expand(src: &str) -> String {
    // as `rustc` runs the macro: on a thread with a large stack (the units program goes deep)
    let src = src.to_string();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::expand(
                graph_compiler::Source::tokens(ts).relative_to(None),
                graph_codegen::Tooling::With,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn step_run_is_a_rust_match_with_each_arm_folded() {
    let code = expand(
        r#"
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
        export run;
        "#,
    );
    assert!(!code.contains("compile_error"), "{code}");
    // `export run;` brings the types its input needs: `Step`, `Inc` and `Dbl`
    assert!(code.contains("pub enum Step"), "{code}");
    // `result` is a `const fn` of each alternative, and of the choice one match on which
    // alternative it is, delegating; `out` reads it
    assert!(
        code.contains("pub const fn result (self) -> i64 { self . x as i64 + 1 }"),
        "{code}"
    );
    let m = code.find("match self {").expect(&code);
    let arms = &code[m..];
    assert!(arms.contains("Step :: Inc (s) => s . result ()"), "{arms}");
    assert!(arms.contains("Step :: Dbl (s) => s . result ()"), "{arms}");
    assert!(code.contains("step . result ()"), "{code}");
    // `kind` is known per alternative: a constant of each
    assert!(
        code.contains("pub const KIND : & 'static str = \"inc\""),
        "{code}"
    );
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
        export Step;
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
        positive: { n: Int32: > 0, twice: n * 2 };
        export positive;
    }
}

#[test]
fn an_input_with_a_condition_is_tested_when_given() {
    use checked::*;
    assert!(Positive::new(PositiveInputs { n: 0 }).is_err());
    let mut g = Positive::new(PositiveInputs { n: 5 }).expect("5 is above 0");
    assert_eq!(g.settle().twice(), 10);
    assert!(g.set_n(-1).is_err());
}

// ---------------------------------------------------------------- section 11's pace

fn units_with(extra: &str) -> String {
    let units = book_support::units();
    format!("{units}\n{extra}\nexport pace;")
}

#[test]
fn pace_is_one_f64_division() {
    let code = expand(&units_with(
        "pace: { distance: Kilometres: { amount: Float64 },
                 taken:    Hours: { amount: Float64 },
                 speed:    distance / taken };",
    ));
    assert!(!code.contains("compile_error"), "{code}");
    // the inputs are the two amounts, the output the amount of `speed`
    assert!(code.contains("pub distance_amount : f64"), "{code}");
    assert!(code.contains("pub taken_amount : f64"), "{code}");
    assert!(code.contains("pub speed_amount : f64"), "{code}");
    // one division where the speed is worked out (in `new` and in `settle`: one operation
    // is written where it is used, not in a `fn` of its own), and no operator chosen while
    // running
    assert_eq!(code.matches(" / ").count(), 2, "{code}");
    assert_eq!(
        code.matches("distance_amount / taken_amount").count(),
        1,
        "{code}"
    );
    assert_eq!(
        code.matches("self . distance_amount / self . taken_amount")
            .count(),
        1,
        "{code}"
    );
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
        export trip;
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
    assert_eq!(g.settle().speed_per_hour(), 2.5);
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
        clamp: { n: Int32, value: Int8: match n {
            m: Int8 => m,
            > 127    => 127,
            _        => -128,
        } };
        export clamp;
    }
}

#[test]
fn a_match_on_a_value_from_rust_is_tested_while_running() {
    use clamp::*;
    let mut g = Clamp::new(ClampInputs { n: 5 });
    assert_eq!(g.settle().value(), 5);
    g.set_n(1000);
    assert_eq!(g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(g.settle().value(), -128);
}

#[test]
fn a_struct_that_combines_with_itself_on_values_from_rust_is_reported() {
    let code = expand(
        "fact: { n: Nat: <= 20, value: Int64: match n {
             0 | 1   => 1,
             m: > 1 => m * (fact: { n: m - 1 }).value,
         } };
         export fact;",
    );
    // exported by its own line, it is refused, saying why (no Rust item made silently)
    assert!(!code.contains("pub struct Fact "), "{code}");
    assert!(code.contains("compile_error"), "{code}");
    assert!(code.contains("E-UNSUPPORTED"), "{code}");
}

// ---------------------------------------------------------------- kept fields

mod acc {
    // `total` inside the braces of `next` would mean `next.total` itself (section 3), so the
    // sum has a name of its own
    graph::graph! {
        acc: { step: Int32, total: Int64, grown: total + step,
               next: { total: Int64: match grown { t: Int64 => t, _ => 0 } },
               big: next.total > 5 };
        export acc;
    }
}

#[test]
fn kept_fields_are_what_next_said_at_the_settle_before() {
    use acc::*;
    let mut g = Acc::new(AccInputs { step: 2, total: 1 });
    {
        let s = g.settle();
        assert_eq!(s.total(), 3); // next.total
        assert!(!s.big());
    }
    assert_eq!(g.total(), 3);
    {
        let s = g.settle();
        assert_eq!(s.total(), 5);
    }
    g.set_step(10);
    let s = g.settle();
    assert_eq!(s.total(), 15);
    assert!(s.big());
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
        tri: { a: Float64, b: Float64, c: (hypot: { of: [a, b] }).value };
        held: { t: Token, same: t, id: (token_id: { of: [t] }).value };
        export held;
        export tri;
    }
}

#[test]
fn a_rust_function_is_a_struct_with_of_and_value() {
    use rust_items::*;
    let mut g = Tri::new(TriInputs { a: 3.0, b: 4.0 });
    assert_eq!(g.settle().c(), 5.0);
}

#[test]
fn a_rust_type_with_no_definition_is_carried() {
    use rust_items::*;
    let mut g = Held::new(HeldInputs { t: crate::Token(7) });
    let s = g.settle();
    assert_eq!(*s.same(), crate::Token(7));
    assert_eq!(s.id(), 7);
}

// ---------------------------------------------------------------- list stores

mod lists {
    graph::graph! {
        primes: [2, 3, 5, 7];
        Small:  [Int32; <= 4];
        export Small = graph::graph_std::PoolVec<i32, 4>;
        stats:  { xs: [Int32; _], n: xs.len };
        table:  Small: [1, 2, 3];
        pool:   { ys: Small, m: ys.len };
        export pool;
        export stats;
        export primes;
        export table;
    }
}

#[test]
fn a_known_list_is_a_constant_array() {
    // (was: a `VecList` built in `const` code) a known list with no store named for it is a
    // Rust array (section 12, OPEN_QUESTIONS 48)
    const P: [i32; 4] = lists::primes;
    assert_eq!(P.len(), 4);
    assert_eq!(P[2], 5);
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
        assert_eq!(s.n(), 3);
    }
    g.set_xs(VecList::from(vec![]));
    let s = g.settle();
    assert_eq!(s.n(), 0);
}

#[test]
fn a_set_of_lists_with_its_own_store() {
    use graph::graph_std::{ListStore, PoolVec};
    let ys: PoolVec<i32, 4> = PoolVec::from_members([1, 2]);
    let mut g = lists::Pool::new(lists::PoolInputs { ys });
    assert_eq!(g.settle().m(), 2);
}

#[test]
fn library_names_land_on_the_library_items() {
    let code = expand("stats: { xs: List, n: xs.len };");
    let nav = &code[code.find("mod __graph_navigation").expect(&code)..];
    assert!(nav.contains(":: graph :: library :: List"), "{nav}");
    // the items exist, one per library name
    let _ = graph::library::List;
    let _ = graph::library::split;
}

mod clicks {
    graph::graph! {
        clicks: { got: [Int32; _], total: got.sum,
                  doubled: [c * 2 for c in got], order: got.sorted };
        export clicks;
    }
}

#[test]
fn a_list_from_rust_walked_and_summed_and_a_list_given_back() {
    use graph::graph_std::VecList;
    let mut g = clicks::Clicks::new(clicks::ClicksInputs {
        got: VecList::from(vec![3, 1, 2]),
    });
    let s = g.settle();
    assert_eq!(s.total() as i64, 6);
    // lists worked out while running are given to Rust in the store of `List`
    let d: &VecList<_> = s.doubled();
    assert_eq!(d.iter().map(|x| *x as i64).collect::<Vec<_>>(), [6, 2, 4]);
    let o: &VecList<_> = s.order();
    assert_eq!(o.iter().map(|x| *x as i64).collect::<Vec<_>>(), [1, 2, 3]);
}

// ---------------------------------------------------------------- values or tags

mod maybe {
    graph::graph! {
        tag Fast;
        tag Slow;
        Mode:   Fast | Slow;
        maybe:  { x: Int32 | None, y: Int32: match x { n: Int32 => n, _ => 0 } };
        zero:   { n: Int32, v: match n { 0 => None, m => m } };
        speedy: { fast: Bool, mode: match fast { true => Fast, _ => Slow } };
        a:      { k: "a", v: 1 };
        b:      { k: "b", v: 2 };
        pick:   { which: a | b, out: which.v };
        export maybe;
        export Mode;
        export pick;
        export speedy;
        export zero;
    }
}

#[test]
fn t_or_none_is_an_option() {
    use maybe::*;
    let mut g = Maybe::new(MaybeInputs { x: Some(5) });
    assert_eq!(g.settle().y(), 5);
    g.set_x(None);
    assert_eq!(g.settle().y(), 0);
    let mut z = Zero::new(ZeroInputs { n: 0 });
    assert_eq!(*z.settle().v(), None);
    z.set_n(3);
    assert_eq!(*z.settle().v(), Some(3));
}

#[test]
fn an_output_that_is_one_of_some_tags_is_an_enum() {
    use maybe::*;
    let mut g = Speedy::new(SpeedyInputs { fast: true });
    assert_eq!(*g.settle().mode(), Mode::Fast);
    g.set_fast(false);
    assert_eq!(*g.settle().mode(), Mode::Slow);
}

#[test]
fn an_input_that_is_one_of_some_known_structs_is_an_enum() {
    use maybe::*;
    let mut g = Pick::new(PickInputs {
        which: PickWhich::A,
    });
    assert_eq!(g.settle().out(), 1);
    g.set_which(PickWhich::B);
    assert_eq!(g.settle().out(), 2);
}

// ---------------------------------------------------------------- tests when Rust gives a value

mod doors {
    graph::graph! {
        Celsius: Float64: >= -273.15;
        warm:    { t: Celsius, twice: t * 2.0 };
        P:       { x: Int32: > 0, y: Int32 };
        pt:      { p: P, s: p.x + p.y };
        pos:     { xs: [Int32: > 0; _], n: xs.len };
        export warm;
        export P;
        export pos;
        export pt;
    }
}

#[test]
fn a_float_bound_is_tested_when_given() {
    use doors::*;
    assert!(Warm::new(WarmInputs { t: -300.0 }).is_err());
    let mut g = Warm::new(WarmInputs { t: 20.0 }).expect("above absolute zero");
    assert_eq!(g.settle().twice(), 40.0);
    assert!(g.set_t(-274.0).is_err());
}

#[test]
fn a_stored_field_with_a_narrower_set_is_tested_when_given() {
    use doors::*;
    assert!(Pt::new(PtInputs {
        p: P { x: 0, y: 1 }
    })
    .is_err());
    let mut g = Pt::new(PtInputs {
        p: P { x: 2, y: 3 },
    })
    .expect("x above 0");
    assert_eq!(g.settle().s(), 5);
}

#[test]
fn the_members_of_a_list_are_tested_when_given() {
    use doors::*;
    use graph::graph_std::VecList;
    assert!(Pos::new(PosInputs {
        xs: VecList::from(vec![1, 0])
    })
    .is_err());
    let mut g = Pos::new(PosInputs {
        xs: VecList::from(vec![1, 2]),
    })
    .expect("all above 0");
    assert_eq!(g.settle().n(), 2);
}

// ---------------------------------------------------------------- lists at the edge of Rust

pub fn evens(n: i32) -> graph::graph_std::VecList<i32> {
    graph::graph_std::VecList::from((0..n).map(|i| i * 2).collect::<Vec<_>>())
}

pub fn total(xs: &graph::graph_std::VecList<i32>) -> i64 {
    xs.iter().map(|x| *x as i64).sum()
}

mod edge {
    graph::graph! {
        extern evens: fn (Int32) => [Int32; _] = crate::evens;
        extern total: fn ([Int32; _]) => Int64 = crate::total;
        e: { n: Int32, xs: (evens: { of: [n] }).value, k: xs.len, t: (total: { of: [xs] }).value };
        export e;
    }
}

#[test]
fn rust_functions_take_and_give_lists_in_the_list_store() {
    let mut g = edge::E::new(edge::EInputs { n: 4 });
    let s = g.settle();
    assert_eq!(s.k(), 4);
    assert_eq!(s.t(), 12);
    assert_eq!(s.xs().iter().copied().collect::<Vec<_>>(), [0, 2, 4, 6]);
}

mod lists_of_more {
    graph::graph! {
        Pt:     { x: Int32, y: Int32 };
        words:  { ws: [Str; _], n: ws.len, loud: [w.upper for w in ws] };
        points: { ps: [Pt; _], xs: [p.x for p in ps], n: ps.len };
        export points;
        export Pt;
        export words;
    }
}

#[test]
fn lists_of_texts_and_structs_in_the_list_store() {
    use graph::graph_std::VecList;
    use lists_of_more::*;
    let mut g = Words::new(WordsInputs {
        ws: VecList::from(vec!["a".to_string(), "bc".to_string()]),
    });
    let s = g.settle();
    assert_eq!(s.n(), 2);
    assert_eq!(s.loud().iter().cloned().collect::<Vec<_>>(), ["A", "BC"]);
    let mut p = Points::new(PointsInputs {
        ps: VecList::from(vec![Pt { x: 1, y: 2 }, Pt { x: 3, y: 4 }]),
    });
    let s = p.settle();
    assert_eq!(s.n(), 2);
    assert_eq!(s.xs().iter().copied().collect::<Vec<_>>(), [1, 3]);
}

mod written {
    graph::graph! {
        twice: { n: Int32, xs: [n, n * 2] };
        export twice;
    }
}

#[test]
fn a_list_written_out_of_values_from_rust() {
    let mut g = written::Twice::new(written::TwiceInputs { n: 3 });
    let s = g.settle();
    // a list of known length whose members have different Rust types: a tuple
    let xs: &(i32, i64) = s.xs();
    assert_eq!(*xs, (3, 6));
}

mod choose {
    graph::graph! {
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        pick: { n: Int32, big: Bool, step: match big { true => Inc: { x: n }, _ => Dbl: { x: n } } };
        export Dbl;
        export Inc;
        export pick;
        export Step;
    }
}

#[test]
fn an_output_that_is_a_choice_of_structs_is_their_enum() {
    use choose::*;
    let mut g = Pick::new(PickInputs { n: 4, big: true });
    assert_eq!(g.settle().step(), Step::Inc(Inc { x: 4 }));
    g.set_big(false);
    assert_eq!(g.settle().step(), Step::Dbl(Dbl { x: 4 }));
}

// ---------------------------------------------------------------- exact against float

#[test]
fn an_exact_bound_is_compared_with_a_float_exactly() {
    use graph_compiler::value::{f64_to_rat, rat};
    let c = rat(-5463) / rat(20); // -273.15, exactly
    let n = -273.15f64; // the nearest float, which is not -273.15
    let below = f64::from_bits(n.to_bits() + 1); // one float further from zero
    let above = f64::from_bits(n.to_bits() - 1); // one float nearer to zero
    for t in [
        n,
        below,
        above,
        -273.0,
        -274.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        let exact = !t.is_nan()
            && (t.is_infinite() && t > 0.0 || !t.is_infinite() && f64_to_rat(t).unwrap() >= c);
        let given = doors::Warm::new(doors::WarmInputs { t }).is_ok();
        assert_eq!(given, exact, "t = {t:e}");
    }
}

// ---------------------------------------------------------------- names

mod clash {
    graph::graph! {
        tag High;
        tag Low;
        Grade: High | Low;
        grade: { mark: Int32, value: match mark > 50 { true => High, _ => Low } };
        export grade;
    }
}

#[test]
fn a_struct_rust_runs_and_a_set_with_the_same_rust_name() {
    // `Grade` is the set's; the struct `grade` keeps its name as written
    let mut g = clash::grade::new(clash::gradeInputs { mark: 70 });
    assert_eq!(*g.settle().value(), clash::Grade::High);
}

mod succ {
    graph::graph! {
        succ: { o: Int32 | None, value: Int64: match o { None => 0, v => v + 1 } };
        export succ;
    }
}

#[test]
fn a_match_on_an_input_that_may_be_none() {
    let mut g = succ::Succ::new(succ::SuccInputs { o: Some(4) });
    assert_eq!(g.settle().value(), 5);
    g.set_o(None);
    assert_eq!(g.settle().value(), 0);
}

mod units_in {
    graph::graph! {
        Dims: { m: Int32, s: Int32 };
        m:    { dims: Dims: { m: 1, s: 0 }, scale: 1 };
        km:   { dims: Dims: { m: 1, s: 0 }, scale: 1000 };
        dist: { unit: in [m, km], amount: Float64, metres: amount * unit.scale.float };
        few:  { k: in [1, 2, 5], twice: k * 2 };
        export dist;
    }
}

#[test]
fn an_input_that_is_one_of_some_known_values() {
    use units_in::*;
    let mut g = Dist::new(DistInputs {
        unit: DistUnit::Km,
        amount: 1.5,
    });
    assert_eq!(g.settle().metres(), 1500.0);
    g.set_unit(DistUnit::M);
    assert_eq!(g.settle().metres(), 1.5);
}

mod anon {
    graph::graph! {
        shape: { s: { kind: "sq", side: Int32, area: side * side } | { kind: "rect", w: Int32, h: Int32, area: w * h },
                 area: s.area };
        export shape;
    }
}

#[test]
fn an_input_that_is_a_choice_of_unnamed_structs() {
    use anon::*;
    let mut g = Shape::new(ShapeInputs {
        s: ShapeS::V0(ShapeS0 { side: 3 }),
    });
    assert_eq!(g.settle().area(), 9);
    g.set_s(ShapeS::V1(ShapeS1 { w: 2, h: 5 }));
    assert_eq!(g.settle().area(), 10);
}

mod texts {
    graph::graph! {
        Person: { name: Str, age: Int32 };
        ann:    Person: { name: "Ann", age: 30 };
        greet:  { p: Person, line: (format: { text: "{} is {}", with: [p.name, p.age] }).value };
        export greet;
        export Person;
        export ann;
    }
}

#[test]
fn a_struct_store_keeps_texts() {
    use texts::*;
    let mut g = Greet::new(GreetInputs {
        p: Person {
            name: "Ann".into(),
            age: 30,
        },
    });
    assert_eq!(g.settle().line(), "Ann is 30");
    // a known value with a text is a constant, its text in fixed memory
    const ANN: Person = ann;
    assert_eq!(ANN.name, "Ann");
    assert!(matches!(ANN.name, std::borrow::Cow::Borrowed(_)));
}

// ---------------------------------------------------------------- the library's fields while running

mod lib_running {
    graph::graph! {
        nums: { t: Str, x: Float64,
                f: Float64: match t.float { v: Float64 => v, _ => -1.float },
                down: x.floor, near: x.round,
                shown: (format: { text: "{:?} and {:?}", with: [x, t] }).value };
        export nums;
    }
}

#[test]
fn library_fields_of_values_from_rust() {
    use lib_running::*;
    let mut g = Nums::new(NumsInputs {
        t: "2.5".into(),
        x: -1.5,
    });
    {
        let s = g.settle();
        assert_eq!(s.f(), 2.5);
        assert_eq!(s.down(), -2.0);
        assert_eq!(s.near(), -2.0);
        assert_eq!(s.shown(), "-1.5.float and \"2.5\"");
    }
    g.set_t("two".to_string());
    assert_eq!(g.settle().f(), -1.0);
}

// ---------------------------------------------------------------- sets made from lists

mod listed {
    graph::graph! {
        vowels: in ["a", "e", "i", "e"];
        small: in [5, 2, 3];
        check:  { c: Str, v: match c { _: vowels => true, _ => false } };
        member: { names: [Str; _], who: Str, ok: match who { _: in names => true, _ => false } };
        export check;
        export member;
        export small;
        export vowels;
    }
}

#[test]
fn a_known_set_made_from_a_list_is_a_constant_set() {
    assert!(listed::vowels.contains(&"e"));
    assert!(!listed::vowels.contains(&"o"));
    assert!(listed::small.contains(&3));
    assert!(listed::vowels.is_well_formed());
    let mut g = listed::Check::new(listed::CheckInputs { c: "i".into() });
    assert!(g.settle().v());
}

#[test]
fn membership_of_a_set_made_from_a_list_from_rust() {
    use graph::graph_std::VecList;
    let mut g = listed::Member::new(listed::MemberInputs {
        names: VecList::from(vec!["ann".to_string(), "bo".to_string()]),
        who: "bo".into(),
    });
    assert!(g.settle().ok());
    g.set_who("cy".to_string());
    assert!(!g.settle().ok());
}

// ---------------------------------------------------------------- everything known is folded

fn constant_steps(src: &str) -> Vec<String> {
    let src = src.to_string();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::constant_steps(ts).expect("builds")
        })
        .unwrap()
        .join()
        .unwrap()
}

/// A literal converted while the program runs, such as `(2i32 as i64)`.
fn converted_literals(code: &str) -> Vec<String> {
    let toks: Vec<&str> = code.split_whitespace().collect();
    let mut out = Vec::new();
    for w in toks.windows(4) {
        let lit = w[1].trim_start_matches('-');
        let is_lit = lit.chars().next().is_some_and(|c| c.is_ascii_digit())
            && [
                "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32", "f64",
            ]
            .iter()
            .any(|s| lit.ends_with(s));
        if w[0] == "(" && is_lit && w[2] == "as" {
            out.push(w.join(" "));
        }
    }
    out
}

const STEP_RUN: &str = r#"
    Inc:  { kind: "inc", x: Int32, result: x + 1 };
    Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
    Step: Inc | Dbl;
    run:  { step: Step, out: step.result };
"#;
const SCALE: &str = "scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };";
const ACC: &str = "acc: { step: Int32, total: Int64, grown: total + step,
    next: { total: Int64: match grown { t: Int64 => t, _ => 0 } }, big: next.total > 5 };";

#[test]
fn no_run_time_step_reads_only_constants() {
    for src in [STEP_RUN, SCALE, ACC] {
        assert_eq!(constant_steps(src), Vec::<String>::new(), "{src}");
        let code = expand(src);
        assert_eq!(converted_literals(&code), Vec::<String>::new(), "{src}");
    }
}

#[test]
fn pace_has_no_run_time_step_over_constants() {
    let src = units_with(
        "pace: { distance: Kilometres: { amount: Float64 },
                 taken:    Hours: { amount: Float64 },
                 speed:    distance / taken };",
    );
    assert_eq!(constant_steps(&src), Vec::<String>::new());
}

// ---------------------------------------------------------------- maps

mod maps {
    graph::graph! {
        rates: { pairs: [[Str, Int32]; _], m: { k: v for [k, v] in pairs } };
        seen:  { names: [Str; _], set: { n: None for n in names } };
        export rates;
        export seen;
    }
}

#[test]
fn maps_whose_names_arrive_from_rust() {
    use graph::graph_std::VecList;
    use maps::*;
    let pair = |k: &str, v: i32| (k.to_string(), v);
    let mut g = Rates::new(RatesInputs {
        pairs: VecList::from(vec![pair("a", 1), pair("b", 2), pair("a", 1)]),
    });
    match g.settle().m() {
        RatesM::Value(m) => {
            assert_eq!(m.value(&"b".to_string()), Some(&2));
            assert_eq!(m.len(), 2);
        }
        other => panic!("{other:?}"),
    }
    g.set_pairs(VecList::from(vec![pair("a", 1), pair("a", 3)]));
    assert_eq!(*g.settle().m(), RatesM::NotUnique);
    // a set held as data: the library's set store
    let mut s = Seen::new(SeenInputs {
        names: VecList::from(vec!["ann".to_string(), "bo".to_string(), "ann".to_string()]),
    });
    match s.settle().set() {
        SeenSet::Value(names) => assert!(names.contains(&"bo".to_string())),
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------- pools, kept state, events

mod pooled {
    graph::graph! {
        Window:  [UInt16; <= 8];
        export Window = graph_std::PoolVec<u16, 8>;
        Event:   { level: Str, message: Str };
        Events:  [Event; <= 2];
        export Events = graph_std::PoolVec<Event, 2>;
        limit: 80.float;
        mon: {
            samples: Window,
            avg: Float64, last: Float64, alarm: Bool,
            p: samples.sum.float / samples.len.float,
            smooth: avg + (p - avg) * 0.25,
            rate: p - last,
            high: smooth > limit,
            events: Events: match [high, alarm] {
                [true, false] => [Event: { level: "warn", message: (format: { text: "pressure {:.1} kPa is above {} kPa", with: [smooth, limit] }).value }],
                [false, true] => [Event: { level: "info", message: "pressure is back below the limit" }],
                _ => [],
            },
            next: { avg: smooth, last: p, alarm: high },
        };
        export mon;
    }
}

#[test]
fn events_in_a_pool_once_per_crossing() {
    use graph::graph_std::{ListStore, ListView, PoolVec};
    use pooled::*;
    let w = |xs: &[u16]| PoolVec::<u16, 8>::from_members(xs.iter().copied());
    let mut g = Mon::new(MonInputs {
        samples: w(&[50]),
        avg: 50.0,
        last: 50.0,
        alarm: false,
    });
    let mut log = Vec::new();
    for r in [
        &[50u16][..],
        &[200, 200],
        &[200],
        &[200],
        &[200],
        &[200],
        &[10],
        &[10],
        &[10],
        &[10],
        &[10],
    ] {
        g.set_samples(w(r));
        let s = g.settle();
        for e in s.events().view().iter() {
            log.push(e.level.to_string());
        }
    }
    assert_eq!(log, ["warn", "info"]);
}

// ---------------------------------------------------------------- lists of structs made while running

mod nodes {
    graph::graph! {
        Attr:  { name: Str, value: Str };
        Open:  { node: "open", kind: Str, attrs: [Attr; _] };
        Text:  { node: "text", words: Str };
        Close: { node: "close", kind: Str };
        Node:  Open | Text | Close;
        s: { names: [Str; _], cls: Str,
             out: [Text: { words: n } for n in names],
             el: [Open: { kind: "p", attrs: [{ name: "class", value: cls }] }, Text: { words: cls }, Close: { kind: "p" }] };
        export Node;
        export s;
    }
}

#[test]
fn structs_made_while_running_are_kept_by_their_stores() {
    use graph::graph_std::VecList;
    use nodes::*;
    let mut g = S::new(SInputs {
        names: VecList::from(vec!["a".to_string(), "b".to_string()]),
        cls: "big".into(),
    });
    let s = g.settle();
    let out: Vec<String> = s.out().iter().map(|t| t.words.to_string()).collect();
    assert_eq!(out, ["a", "b"]);
    let el = s.el().as_slice();
    assert_eq!(el.len(), 3);
    match &el[0] {
        Node::Open(o) => {
            assert_eq!(o.kind, "p");
            assert_eq!(o.attrs.as_slice()[0].value, "big");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(&el[1], Node::Text(t) if t.words == "big"));
    assert!(matches!(&el[2], Node::Close(c) if c.kind == "p"));
}

mod widened {
    graph::graph! {
        s: { b: Bool, x: Str, out: match b { true => ["a", x], _ => ["b", x] } };
        export s;
    }
}

#[test]
fn lists_that_differ_in_known_members_are_kept_as_their_sets() {
    let mut g = widened::S::new(widened::SInputs {
        b: false,
        x: "y".into(),
    });
    assert_eq!(
        g.settle().out().as_slice(),
        ["b".to_string(), "y".to_string()]
    );
}

// ---------------------------------------------------------------- review 1: exact comparisons and overflow

mod review1 {
    graph::graph! {
        c:    { n: Int32, w: n < 5 / 2, le: n <= 5 / 2, ge: n >= 5 / 2, ng: n > -5 / 2,
                arm: match n { _: < 5 / 2 => 1, _ => 0 } };
        mix:  { a: Int32, f: Float64, le: a <= f, lt: a < f, gt: f < a };
        remq: { a: Int32, b: Int32, s: match b { 0 => -99, _ => Int32: match a % b { m: Int32 => m, _ => -1 } } };
        divq: { a: Int32, b: Int32: > 0, q: (a / b).floor };
        export c;
        export mix;
        export remq;
    }
}

#[test]
fn an_integer_against_an_exact_constant_that_is_not_whole() {
    use review1::*;
    let mut g = C::new(CInputs { n: 2 });
    let s = g.settle();
    assert!(s.w() && s.le() && !s.ge());
    assert_eq!(s.arm(), 1);
    g.set_n(3);
    let s = g.settle();
    assert!(!s.w() && !s.le() && s.ge());
    assert_eq!(s.arm(), 0);
    g.set_n(-2);
    assert!(g.settle().ng());
    g.set_n(-3);
    assert!(!g.settle().ng());
}

#[test]
fn an_integer_against_a_float_while_running_exactly() {
    use review1::*;
    let mut g = Mix::new(MixInputs { a: 2, f: 2.5 });
    let s = g.settle();
    assert!(s.le() && s.lt() && !s.gt());
    g.set_f(2.0);
    let s = g.settle();
    assert!(s.le() && !s.lt());
    g.set_f(f64::NAN);
    let s = g.settle();
    assert!(!s.le() && !s.lt() && !s.gt());
    g.set_a(i32::MAX);
    g.set_f(1e300);
    assert!(g.settle().lt());
}

#[test]
fn remainder_and_quotient_never_overflow() {
    use review1::*;
    let mut g = Remq::new(RemqInputs { a: i32::MIN, b: -1 });
    assert_eq!(g.settle().s(), 0);
    g.set_b(7);
    assert_eq!(g.settle().s() as i64, (i32::MIN % 7) as i64);
}

/// The Rust of `pace`, all of it, laid out one item per line: the two inputs, the speed and
/// its flags, `new` working it out, setters marking it, `settle` doing the one division; and
/// the quantities' units and dimensions, known when compiling, as constants with getters.
/// Pinned so that nothing that does no work grows back.
#[test]
fn pace_expansion_is_only_what_the_program_does() {
    let code = expand(&units_with(
        "pace: { distance: Kilometres: { amount: Float64 },
                 taken:    Hours: { amount: Float64 },
                 speed:    distance / taken };",
    ));
    let start = code.find("pub struct Pace ").expect(&code);
    let end = code[start..]
        .find("# [cfg (rust_analyzer)]")
        .map(|e| start + e)
        .expect(&code);
    let got = code[start..end]
        .replace(" impl ", "\nimpl ")
        .replace(" pub ", "\npub ");
    if std::env::var_os("SHOW_PACE").is_some() {
        println!("{got}");
    }
    let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(words(&got), words(PACE_EXPANSION), "\n--- got ---\n{got}");
}

const PACE_EXPANSION: &str = r##"
pub struct Pace { distance_amount : f64 , taken_amount : f64 , speed_amount : f64 , stale : bool , speed_amount_changed : bool , } # [derive (Clone , Copy , Debug , PartialEq , Default)]
pub struct PaceInputs {
pub distance_amount : f64 ,
pub taken_amount : f64 , } # [derive (Clone , Copy)]
pub struct PaceSettled < 'a > { g : & 'a Pace , } # [derive (Clone , Copy , Debug , PartialEq)]
pub struct PaceOutputs {
pub distance_dims_a : i32 ,
pub distance_dims_k : i32 ,
pub distance_dims_cd : i32 ,
pub distance_dims_kg : i32 ,
pub distance_dims_m : i32 ,
pub distance_dims_mol : i32 ,
pub distance_dims_s : i32 ,
pub distance_unit_dims_a : i32 ,
pub distance_unit_dims_k : i32 ,
pub distance_unit_dims_cd : i32 ,
pub distance_unit_dims_kg : i32 ,
pub distance_unit_dims_m : i32 ,
pub distance_unit_dims_mol : i32 ,
pub distance_unit_dims_s : i32 ,
pub distance_unit_offset : i32 ,
pub distance_unit_scale : i32 ,
pub distance_unit_short_name : & 'static str ,
pub taken_dims_a : i32 ,
pub taken_dims_k : i32 ,
pub taken_dims_cd : i32 ,
pub taken_dims_kg : i32 ,
pub taken_dims_m : i32 ,
pub taken_dims_mol : i32 ,
pub taken_dims_s : i32 ,
pub taken_unit_dims_a : i32 ,
pub taken_unit_dims_k : i32 ,
pub taken_unit_dims_cd : i32 ,
pub taken_unit_dims_kg : i32 ,
pub taken_unit_dims_m : i32 ,
pub taken_unit_dims_mol : i32 ,
pub taken_unit_dims_s : i32 ,
pub taken_unit_offset : i32 ,
pub taken_unit_scale : i32 ,
pub taken_unit_short_name : & 'static str ,
pub speed_amount : f64 ,
pub speed_dims_a : i32 ,
pub speed_dims_k : i32 ,
pub speed_dims_cd : i32 ,
pub speed_dims_kg : i32 ,
pub speed_dims_m : i32 ,
pub speed_dims_mol : i32 ,
pub speed_dims_s : i32 ,
pub speed_unit_dims_a : i32 ,
pub speed_unit_dims_k : i32 ,
pub speed_unit_dims_cd : i32 ,
pub speed_unit_dims_kg : i32 ,
pub speed_unit_dims_m : i32 ,
pub speed_unit_dims_mol : i32 ,
pub speed_unit_dims_s : i32 ,
pub speed_unit_offset : i32 ,
pub speed_unit_scale : :: graph_std :: Ratio < i32 > ,
pub speed_unit_short_name : & 'static str , }
impl Pace { # [doc = " `distance_dims_a`, known when compiling."]
pub const DISTANCE_DIMS_A : i32 = 0i32 ; # [doc = " `distance_dims_k`, known when compiling."]
pub const DISTANCE_DIMS_K : i32 = 0i32 ; # [doc = " `distance_dims_cd`, known when compiling."]
pub const DISTANCE_DIMS_CD : i32 = 0i32 ; # [doc = " `distance_dims_kg`, known when compiling."]
pub const DISTANCE_DIMS_KG : i32 = 0i32 ; # [doc = " `distance_dims_m`, known when compiling."]
pub const DISTANCE_DIMS_M : i32 = 1i32 ; # [doc = " `distance_dims_mol`, known when compiling."]
pub const DISTANCE_DIMS_MOL : i32 = 0i32 ; # [doc = " `distance_dims_s`, known when compiling."]
pub const DISTANCE_DIMS_S : i32 = 0i32 ; # [doc = " `distance_unit_dims_a`, known when compiling."]
pub const DISTANCE_UNIT_DIMS_A : i32 = 0i32 ; # [doc = " `distance_unit_dims_k`, known when compiling."]
pub const DISTANCE_UNIT_DIMS_K : i32 = 0i32 ; # [doc = " `distance_unit_dims_cd`, known when compiling."]
pub const DISTANCE_UNIT_DIMS_CD : i32 = 0i32 ; # [doc = " `distance_unit_dims_kg`, known when compiling."]
pub const DISTANCE_UNIT_DIMS_KG : i32 = 0i32 ; # [doc = " `distance_unit_dims_m`, known when compiling."]
pub const DISTANCE_UNIT_DIMS_M : i32 = 1i32 ; # [doc = " `distance_unit_dims_mol`, known when compiling."]
pub const DISTANCE_UNIT_DIMS_MOL : i32 = 0i32 ; # [doc = " `distance_unit_dims_s`, known when compiling."]
pub const DISTANCE_UNIT_DIMS_S : i32 = 0i32 ; # [doc = " `distance_unit_offset`, known when compiling."]
pub const DISTANCE_UNIT_OFFSET : i32 = 0i32 ; # [doc = " `distance_unit_scale`, known when compiling."]
pub const DISTANCE_UNIT_SCALE : i32 = 1000i32 ; # [doc = " `distance_unit_short_name`, known when compiling."]
pub const DISTANCE_UNIT_SHORT_NAME : & 'static str = "km" ; # [doc = " `taken_dims_a`, known when compiling."]
pub const TAKEN_DIMS_A : i32 = 0i32 ; # [doc = " `taken_dims_k`, known when compiling."]
pub const TAKEN_DIMS_K : i32 = 0i32 ; # [doc = " `taken_dims_cd`, known when compiling."]
pub const TAKEN_DIMS_CD : i32 = 0i32 ; # [doc = " `taken_dims_kg`, known when compiling."]
pub const TAKEN_DIMS_KG : i32 = 0i32 ; # [doc = " `taken_dims_m`, known when compiling."]
pub const TAKEN_DIMS_M : i32 = 0i32 ; # [doc = " `taken_dims_mol`, known when compiling."]
pub const TAKEN_DIMS_MOL : i32 = 0i32 ; # [doc = " `taken_dims_s`, known when compiling."]
pub const TAKEN_DIMS_S : i32 = 1i32 ; # [doc = " `taken_unit_dims_a`, known when compiling."]
pub const TAKEN_UNIT_DIMS_A : i32 = 0i32 ; # [doc = " `taken_unit_dims_k`, known when compiling."]
pub const TAKEN_UNIT_DIMS_K : i32 = 0i32 ; # [doc = " `taken_unit_dims_cd`, known when compiling."]
pub const TAKEN_UNIT_DIMS_CD : i32 = 0i32 ; # [doc = " `taken_unit_dims_kg`, known when compiling."]
pub const TAKEN_UNIT_DIMS_KG : i32 = 0i32 ; # [doc = " `taken_unit_dims_m`, known when compiling."]
pub const TAKEN_UNIT_DIMS_M : i32 = 0i32 ; # [doc = " `taken_unit_dims_mol`, known when compiling."]
pub const TAKEN_UNIT_DIMS_MOL : i32 = 0i32 ; # [doc = " `taken_unit_dims_s`, known when compiling."]
pub const TAKEN_UNIT_DIMS_S : i32 = 1i32 ; # [doc = " `taken_unit_offset`, known when compiling."]
pub const TAKEN_UNIT_OFFSET : i32 = 0i32 ; # [doc = " `taken_unit_scale`, known when compiling."]
pub const TAKEN_UNIT_SCALE : i32 = 3600i32 ; # [doc = " `taken_unit_short_name`, known when compiling."]
pub const TAKEN_UNIT_SHORT_NAME : & 'static str = "h" ; # [doc = " `speed_dims_a`, known when compiling."]
pub const SPEED_DIMS_A : i32 = 0i32 ; # [doc = " `speed_dims_k`, known when compiling."]
pub const SPEED_DIMS_K : i32 = 0i32 ; # [doc = " `speed_dims_cd`, known when compiling."]
pub const SPEED_DIMS_CD : i32 = 0i32 ; # [doc = " `speed_dims_kg`, known when compiling."]
pub const SPEED_DIMS_KG : i32 = 0i32 ; # [doc = " `speed_dims_m`, known when compiling."]
pub const SPEED_DIMS_M : i32 = 1i32 ; # [doc = " `speed_dims_mol`, known when compiling."]
pub const SPEED_DIMS_MOL : i32 = 0i32 ; # [doc = " `speed_dims_s`, known when compiling."]
pub const SPEED_DIMS_S : i32 = - 1i32 ; # [doc = " `speed_unit_dims_a`, known when compiling."]
pub const SPEED_UNIT_DIMS_A : i32 = 0i32 ; # [doc = " `speed_unit_dims_k`, known when compiling."]
pub const SPEED_UNIT_DIMS_K : i32 = 0i32 ; # [doc = " `speed_unit_dims_cd`, known when compiling."]
pub const SPEED_UNIT_DIMS_CD : i32 = 0i32 ; # [doc = " `speed_unit_dims_kg`, known when compiling."]
pub const SPEED_UNIT_DIMS_KG : i32 = 0i32 ; # [doc = " `speed_unit_dims_m`, known when compiling."]
pub const SPEED_UNIT_DIMS_M : i32 = 1i32 ; # [doc = " `speed_unit_dims_mol`, known when compiling."]
pub const SPEED_UNIT_DIMS_MOL : i32 = 0i32 ; # [doc = " `speed_unit_dims_s`, known when compiling."]
pub const SPEED_UNIT_DIMS_S : i32 = - 1i32 ; # [doc = " `speed_unit_offset`, known when compiling."]
pub const SPEED_UNIT_OFFSET : i32 = 0i32 ; # [doc = " `speed_unit_scale`, known when compiling."]
pub const SPEED_UNIT_SCALE : :: graph_std :: Ratio < i32 > = :: graph_std :: Ratio :: < i32 > :: new_raw (5 , 18) ; # [doc = " `speed_unit_short_name`, known when compiling."]
pub const SPEED_UNIT_SHORT_NAME : & 'static str = "km/h" ; # [must_use]
pub const fn new (inputs : PaceInputs) -> Self { let PaceInputs { distance_amount , taken_amount , } = inputs ; Self { distance_amount , taken_amount , speed_amount : distance_amount / taken_amount , stale : false , speed_amount_changed : false , } } # [doc = r" Set this input; what reads it is worked out again by `settle`."]
pub const fn set_distance_amount (& mut self , v : f64) { if self . distance_amount . to_bits () != v . to_bits () { self . distance_amount = v ; self . stale = true ; } } # [doc = r" Set this input; what reads it is worked out again by `settle`."]
pub const fn set_taken_amount (& mut self , v : f64) { if self . taken_amount . to_bits () != v . to_bits () { self . taken_amount = v ; self . stale = true ; } } # [doc = r" Would `settle` do any work?"]
pub const fn is_stale (& self) -> bool { self . stale } # [doc = r" Bring every output up to date with the current inputs."]
pub const fn settle (& mut self) -> PaceSettled < '_ > { self . speed_amount_changed = false ; if self . stale { let speed_amount = self . distance_amount / self . taken_amount ; self . speed_amount_changed = self . speed_amount . to_bits () != speed_amount . to_bits () ; self . speed_amount = speed_amount ; self . stale = false ; } PaceSettled { g : self } } # [doc = " The outputs of the last settle."]
pub const fn settled (& self) -> PaceSettled < '_ > { PaceSettled { g : self } } }
impl PaceSettled < '_ > {
pub const fn distance_dims_a (self) -> i32 { Pace :: DISTANCE_DIMS_A }
pub const fn distance_dims_k (self) -> i32 { Pace :: DISTANCE_DIMS_K }
pub const fn distance_dims_cd (self) -> i32 { Pace :: DISTANCE_DIMS_CD }
pub const fn distance_dims_kg (self) -> i32 { Pace :: DISTANCE_DIMS_KG }
pub const fn distance_dims_m (self) -> i32 { Pace :: DISTANCE_DIMS_M }
pub const fn distance_dims_mol (self) -> i32 { Pace :: DISTANCE_DIMS_MOL }
pub const fn distance_dims_s (self) -> i32 { Pace :: DISTANCE_DIMS_S }
pub const fn distance_unit_dims_a (self) -> i32 { Pace :: DISTANCE_UNIT_DIMS_A }
pub const fn distance_unit_dims_k (self) -> i32 { Pace :: DISTANCE_UNIT_DIMS_K }
pub const fn distance_unit_dims_cd (self) -> i32 { Pace :: DISTANCE_UNIT_DIMS_CD }
pub const fn distance_unit_dims_kg (self) -> i32 { Pace :: DISTANCE_UNIT_DIMS_KG }
pub const fn distance_unit_dims_m (self) -> i32 { Pace :: DISTANCE_UNIT_DIMS_M }
pub const fn distance_unit_dims_mol (self) -> i32 { Pace :: DISTANCE_UNIT_DIMS_MOL }
pub const fn distance_unit_dims_s (self) -> i32 { Pace :: DISTANCE_UNIT_DIMS_S }
pub const fn distance_unit_offset (self) -> i32 { Pace :: DISTANCE_UNIT_OFFSET }
pub const fn distance_unit_scale (self) -> i32 { Pace :: DISTANCE_UNIT_SCALE }
pub const fn distance_unit_short_name (self) -> & 'static str { Pace :: DISTANCE_UNIT_SHORT_NAME }
pub const fn taken_dims_a (self) -> i32 { Pace :: TAKEN_DIMS_A }
pub const fn taken_dims_k (self) -> i32 { Pace :: TAKEN_DIMS_K }
pub const fn taken_dims_cd (self) -> i32 { Pace :: TAKEN_DIMS_CD }
pub const fn taken_dims_kg (self) -> i32 { Pace :: TAKEN_DIMS_KG }
pub const fn taken_dims_m (self) -> i32 { Pace :: TAKEN_DIMS_M }
pub const fn taken_dims_mol (self) -> i32 { Pace :: TAKEN_DIMS_MOL }
pub const fn taken_dims_s (self) -> i32 { Pace :: TAKEN_DIMS_S }
pub const fn taken_unit_dims_a (self) -> i32 { Pace :: TAKEN_UNIT_DIMS_A }
pub const fn taken_unit_dims_k (self) -> i32 { Pace :: TAKEN_UNIT_DIMS_K }
pub const fn taken_unit_dims_cd (self) -> i32 { Pace :: TAKEN_UNIT_DIMS_CD }
pub const fn taken_unit_dims_kg (self) -> i32 { Pace :: TAKEN_UNIT_DIMS_KG }
pub const fn taken_unit_dims_m (self) -> i32 { Pace :: TAKEN_UNIT_DIMS_M }
pub const fn taken_unit_dims_mol (self) -> i32 { Pace :: TAKEN_UNIT_DIMS_MOL }
pub const fn taken_unit_dims_s (self) -> i32 { Pace :: TAKEN_UNIT_DIMS_S }
pub const fn taken_unit_offset (self) -> i32 { Pace :: TAKEN_UNIT_OFFSET }
pub const fn taken_unit_scale (self) -> i32 { Pace :: TAKEN_UNIT_SCALE }
pub const fn taken_unit_short_name (self) -> & 'static str { Pace :: TAKEN_UNIT_SHORT_NAME }
pub const fn speed_amount (self) -> f64 { self . g . speed_amount } # [doc = r" Whether this output changed in the last settle."]
pub const fn speed_amount_changed (self) -> bool { self . g . speed_amount_changed }
pub const fn speed_dims_a (self) -> i32 { Pace :: SPEED_DIMS_A }
pub const fn speed_dims_k (self) -> i32 { Pace :: SPEED_DIMS_K }
pub const fn speed_dims_cd (self) -> i32 { Pace :: SPEED_DIMS_CD }
pub const fn speed_dims_kg (self) -> i32 { Pace :: SPEED_DIMS_KG }
pub const fn speed_dims_m (self) -> i32 { Pace :: SPEED_DIMS_M }
pub const fn speed_dims_mol (self) -> i32 { Pace :: SPEED_DIMS_MOL }
pub const fn speed_dims_s (self) -> i32 { Pace :: SPEED_DIMS_S }
pub const fn speed_unit_dims_a (self) -> i32 { Pace :: SPEED_UNIT_DIMS_A }
pub const fn speed_unit_dims_k (self) -> i32 { Pace :: SPEED_UNIT_DIMS_K }
pub const fn speed_unit_dims_cd (self) -> i32 { Pace :: SPEED_UNIT_DIMS_CD }
pub const fn speed_unit_dims_kg (self) -> i32 { Pace :: SPEED_UNIT_DIMS_KG }
pub const fn speed_unit_dims_m (self) -> i32 { Pace :: SPEED_UNIT_DIMS_M }
pub const fn speed_unit_dims_mol (self) -> i32 { Pace :: SPEED_UNIT_DIMS_MOL }
pub const fn speed_unit_dims_s (self) -> i32 { Pace :: SPEED_UNIT_DIMS_S }
pub const fn speed_unit_offset (self) -> i32 { Pace :: SPEED_UNIT_OFFSET }
pub const fn speed_unit_scale (self) -> :: graph_std :: Ratio < i32 > { Pace :: SPEED_UNIT_SCALE }
pub const fn speed_unit_short_name (self) -> & 'static str { Pace :: SPEED_UNIT_SHORT_NAME } # [doc = r" The outputs by value."] # [must_use]
pub const fn to_outputs (self) -> PaceOutputs { PaceOutputs { distance_dims_a : Pace :: DISTANCE_DIMS_A , distance_dims_k : Pace :: DISTANCE_DIMS_K , distance_dims_cd : Pace :: DISTANCE_DIMS_CD , distance_dims_kg : Pace :: DISTANCE_DIMS_KG , distance_dims_m : Pace :: DISTANCE_DIMS_M , distance_dims_mol : Pace :: DISTANCE_DIMS_MOL , distance_dims_s : Pace :: DISTANCE_DIMS_S , distance_unit_dims_a : Pace :: DISTANCE_UNIT_DIMS_A , distance_unit_dims_k : Pace :: DISTANCE_UNIT_DIMS_K , distance_unit_dims_cd : Pace :: DISTANCE_UNIT_DIMS_CD , distance_unit_dims_kg : Pace :: DISTANCE_UNIT_DIMS_KG , distance_unit_dims_m : Pace :: DISTANCE_UNIT_DIMS_M , distance_unit_dims_mol : Pace :: DISTANCE_UNIT_DIMS_MOL , distance_unit_dims_s : Pace :: DISTANCE_UNIT_DIMS_S , distance_unit_offset : Pace :: DISTANCE_UNIT_OFFSET , distance_unit_scale : Pace :: DISTANCE_UNIT_SCALE , distance_unit_short_name : Pace :: DISTANCE_UNIT_SHORT_NAME , taken_dims_a : Pace :: TAKEN_DIMS_A , taken_dims_k : Pace :: TAKEN_DIMS_K , taken_dims_cd : Pace :: TAKEN_DIMS_CD , taken_dims_kg : Pace :: TAKEN_DIMS_KG , taken_dims_m : Pace :: TAKEN_DIMS_M , taken_dims_mol : Pace :: TAKEN_DIMS_MOL , taken_dims_s : Pace :: TAKEN_DIMS_S , taken_unit_dims_a : Pace :: TAKEN_UNIT_DIMS_A , taken_unit_dims_k : Pace :: TAKEN_UNIT_DIMS_K , taken_unit_dims_cd : Pace :: TAKEN_UNIT_DIMS_CD , taken_unit_dims_kg : Pace :: TAKEN_UNIT_DIMS_KG , taken_unit_dims_m : Pace :: TAKEN_UNIT_DIMS_M , taken_unit_dims_mol : Pace :: TAKEN_UNIT_DIMS_MOL , taken_unit_dims_s : Pace :: TAKEN_UNIT_DIMS_S , taken_unit_offset : Pace :: TAKEN_UNIT_OFFSET , taken_unit_scale : Pace :: TAKEN_UNIT_SCALE , taken_unit_short_name : Pace :: TAKEN_UNIT_SHORT_NAME , speed_amount : self . g . speed_amount , speed_dims_a : Pace :: SPEED_DIMS_A , speed_dims_k : Pace :: SPEED_DIMS_K , speed_dims_cd : Pace :: SPEED_DIMS_CD , speed_dims_kg : Pace :: SPEED_DIMS_KG , speed_dims_m : Pace :: SPEED_DIMS_M , speed_dims_mol : Pace :: SPEED_DIMS_MOL , speed_dims_s : Pace :: SPEED_DIMS_S , speed_unit_dims_a : Pace :: SPEED_UNIT_DIMS_A , speed_unit_dims_k : Pace :: SPEED_UNIT_DIMS_K , speed_unit_dims_cd : Pace :: SPEED_UNIT_DIMS_CD , speed_unit_dims_kg : Pace :: SPEED_UNIT_DIMS_KG , speed_unit_dims_m : Pace :: SPEED_UNIT_DIMS_M , speed_unit_dims_mol : Pace :: SPEED_UNIT_DIMS_MOL , speed_unit_dims_s : Pace :: SPEED_UNIT_DIMS_S , speed_unit_offset : Pace :: SPEED_UNIT_OFFSET , speed_unit_scale : Pace :: SPEED_UNIT_SCALE , speed_unit_short_name : Pace :: SPEED_UNIT_SHORT_NAME , } } } :: graph_runtime :: impl_graph ! (Pace , PaceInputs , PaceOutputs , PaceSettled , Infallible , ok , Infallible , ok , view) ; } const _ : () = {
"##;

#[test]
fn only_what_is_exported_is_written() {
    let src = r#"
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
        double: { a: Int32, twice: a * 2 };
        limit: 80;
    "#;
    // nothing exported: nothing written
    let code = expand(src);
    assert!(
        !code.contains("pub struct") && !code.contains("pub const"),
        "{code}"
    );
    // a struct Rust runs, and the types its input needs
    let code = expand(&format!("{src}\nexport run;"));
    for want in [
        "pub struct Run ",
        "pub enum Step ",
        "pub struct Inc ",
        "pub struct Dbl ",
    ] {
        assert!(code.contains(want), "{want}: {code}");
    }
    let built = &code[..code.find("# [cfg (rust_analyzer)]").unwrap_or(code.len())];
    assert!(
        !built.contains("pub struct Double ") && !built.contains("limit"),
        "{code}"
    );
    // a constant
    let code = expand(&format!("{src}\nexport limit;"));
    assert!(code.contains("pub const limit"), "{code}");
    assert!(!code.contains("pub struct"), "{code}");
    // the export line is a use of the name, for go-to-definition
    let code = expand(&format!("{src}\nexport double;"));
    let nav = &code[code.find("mod __graph_navigation").expect(&code)..];
    assert!(nav.contains("let _ = & double"), "{nav}");
}

#[test]
fn extern_for_a_defined_name_is_export_now() {
    let code = expand("Reading: { x: Int32 };\nextern Reading = crate::Reading;");
    assert!(
        code.contains("E-EXPORT") && code.contains("export Reading = crate :: Reading"),
        "{code}"
    );
    let code = expand("x: 1;\nexport y;");
    assert!(
        code.contains("E-EXPORT") && code.contains("does not define `y`"),
        "{code}"
    );
}
