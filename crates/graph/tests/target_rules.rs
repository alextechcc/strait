//! The rules of the targets (`crates/graph-codegen/tests/targets/README.md`), each seen in
//! what the generated code does and in what it is made of.

use graph::graph_std::{ListStore, PoolVec};

fn expand(src: &str) -> String {
    // as `rustc` runs the macro: on a thread with a large stack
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

// ---------------------------------------------------------------- rule 1

mod mean {
    graph::graph! {
        Window: [UInt16 for _ in Finite] & { len: <= 8 };
        export Window = graph_std::PoolVec<u16, 8>;
        mean: { samples: Window, k: Float64, m: samples.sum.float / samples.len.float, out: m * k };
        export mean;
    }
}

const MEAN: &str = r#"
    Window: [UInt16 for _ in Finite] & { len: <= 8 };
    export Window = graph_std::PoolVec<u16, 8>;
    mean: { samples: Window, k: Float64, m: samples.sum.float / samples.len.float, out: m * k };
    export mean;
"#;

#[test]
fn rule1_an_input_read_through_one_value_is_kept_as_that_value() {
    let code = expand(MEAN);
    // the samples are not kept: what the struct reads of them is
    let fields = &code[code.find("pub struct Mean {").unwrap()..];
    let fields = &fields[..fields.find('}').unwrap()];
    assert!(
        !fields.contains("{ samples :") && !fields.contains(", samples :"),
        "{fields}"
    );
    let w = |xs: &[u16]| PoolVec::<u16, 8>::from_members(xs.iter().copied());
    let mut g = mean::Mean::new(mean::MeanInputs {
        samples: w(&[2, 4]),
        k: 2.0,
    });
    assert_eq!(g.settle().out(), 6.0);
    // other samples with the same mean: nothing to do
    g.set_samples(w(&[1, 5]));
    assert!(!g.is_stale());
    g.set_samples(w(&[4, 4]));
    assert!(g.is_stale());
    assert_eq!(g.settle().out(), 8.0);
}

// ---------------------------------------------------------------- rule 2

mod clamp {
    graph::graph! {
        clamp: { n: Int32, value: Int8 & n };
        export clamp;
    }
}

#[test]
fn rule2_an_input_proven_at_the_door_is_kept_at_its_narrow_type() {
    let code = expand("clamp: { n: Int32, value: Int8 & n }; export clamp;");
    let fields = &code[code.find("pub struct Clamp {").unwrap()..];
    let fields = &fields[..fields.find('}').unwrap()];
    // what the setter gave, as an `i8`, and what the last settle reported; no input, no flag
    assert!(fields.contains("next_value : i8"), "{fields}");
    assert!(fields.contains("value : i8"), "{fields}");
    assert!(
        !fields.contains(" n :") && !fields.contains("stale"),
        "{fields}"
    );
    let mut g = clamp::Clamp::new(clamp::ClampInputs { n: -5 }).unwrap();
    assert_eq!(g.settle().value(), -5);
    assert!(g.set_n(300).is_err());
    assert!(!g.is_stale());
    g.set_n(7).unwrap();
    // a setter does not move the settled outputs
    assert_eq!(g.settled().value(), -5);
    let s = g.settle();
    assert!(s.value_changed());
    assert_eq!(s.value(), 7);
    assert!(!g.settle().value_changed());
}

// ---------------------------------------------------------------- rule 6

mod smooth {
    graph::graph! {
        smooth: { x: Float64, avg: Float64, out: avg + (x - avg) * 0.5, next: { avg: out } };
        export smooth;
    }
}

#[test]
fn rule6_a_kept_field_is_not_kept_twice() {
    let code = expand(
        "smooth: { x: Float64, avg: Float64, out: avg + (x - avg) * 0.5, next: { avg: out } };
         export smooth;",
    );
    let fields = &code[code.find("pub struct Smooth {").unwrap()..];
    let fields = &fields[..fields.find('}').unwrap()];
    // `next.avg` is the output `out` (the field `avg`): read there once a settle has carried
    // it, not copied into a field of its own; what Rust gave is `kept_avg`
    assert_eq!(fields.matches(": f64").count(), 3, "{fields}");
    assert!(
        fields.contains("kept_avg : f64") && fields.contains(", avg : f64"),
        "{fields}"
    );
    assert!(!fields.contains("next_"), "{fields}");
    assert!(fields.contains("carry : bool"), "{fields}");
    let mut g = smooth::Smooth::new(smooth::SmoothInputs { x: 4.0, avg: 0.0 });
    // before the first settle, `avg` is what Rust gave
    assert_eq!(g.avg(), 0.0);
    assert_eq!(g.settle().out(), 2.0);
    assert_eq!(g.avg(), 2.0);
    // the settle after takes `next`
    assert!(g.is_stale());
    assert_eq!(g.settle().out(), 3.0);
    assert_eq!(g.settle().out(), 3.5);
}

mod acc {
    graph::graph! {
        acc: { step: Int32, total: Int64, grown: total + step,
               next: { total: Int64 & match grown { t & Int64 => t, _ => 0 } } };
        export acc;
        room: { w: Int32, h: Int32, left: w % h };
        export room;
    }
}

#[test]
fn rule6_an_int64_sum_that_may_not_fit_is_rusts_checked_add() {
    let code = expand(
        "acc: { step: Int32, total: Int64, grown: total + step,
                next: { total: Int64 & match grown { t & Int64 => t, _ => 0 } } };
         export acc;",
    );
    assert!(code.contains("total . checked_add (step as i64)"), "{code}");
    let mut g = acc::Acc::new(acc::AccInputs {
        step: 1,
        total: i64::MAX - 1,
    });
    g.settle();
    assert_eq!(g.total(), i64::MAX);
    g.settle();
    assert_eq!(g.total(), 0);
}

#[test]
fn rule6_a_remainder_is_worked_out_at_its_operands_type() {
    let code = expand("room: { w: Int32, h: Int32, left: w % h }; export room;");
    // `h` passed `h != 0` at the door: kept as a `NonZeroI32`, so the remainder has no
    // divide-by-zero branch
    assert!(code.contains("w . wrapping_rem (h . get ())"), "{code}");
    assert!(code.contains("h : NonZeroI32"), "{code}");
    assert!(
        code.contains("let Some (h) = NonZeroI32 :: new (inputs . h) else"),
        "{code}"
    );
    let mut g = acc::Room::new(acc::RoomInputs { w: i32::MIN, h: -1 }).unwrap();
    assert_eq!(g.settle().left(), 0);
    g.set_w(-7);
    assert_eq!(g.settle().left(), 0);
    g.set_h(4).unwrap();
    assert_eq!(g.settle().left(), -3);
}

// ---------------------------------------------------------------- Q18: `_` in export paths

mod underscore {
    graph::graph! {
        Window: [UInt16 for _ in Finite] & { len: <= 4 };
        export Window = graph_std::PoolVec<_, 4>;
        export List = graph_std::VecList<_>;
        w: { xs: Window, ys: [Int32 for _ in Finite], n: xs.len + ys.len };
        export w;
    }
}

#[test]
fn q18_an_underscore_in_an_export_path_is_the_members_store() {
    let code = expand(
        "Window: [UInt16 for _ in Finite] & { len: <= 4 };
         export Window = graph_std::PoolVec<_, 4>;
         export List = graph_std::VecList<_>;
         w: { xs: Window, ys: [Int32 for _ in Finite], n: xs.len + ys.len };
         export w;",
    );
    assert!(
        code.contains("graph_std :: PoolVec < u16 , WINDOW_LEN >"),
        "{code}"
    );
    assert!(code.contains("pub const WINDOW_LEN : usize = 4"), "{code}");
    assert!(code.contains("graph_std :: VecList < i32 >"), "{code}");
    let mut g = underscore::W::new(underscore::WInputs {
        xs: PoolVec::from_members([1u16, 2]),
        ys: graph::graph_std::VecList::from_vec(vec![5, 6, 7]),
    });
    assert_eq!(g.settle().n(), 5);
}

// ---------------------------------------------------------------- rule 5: a choice of numbers is `const`

mod step {
    graph::graph! {
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
        export run;
        export Step;
    }
}

#[test]
fn rule5_a_struct_of_plain_copy_choices_is_const() {
    use step::*;
    // made, set and settled in `const` code
    const OUT: i64 = {
        let mut g = Run::new(RunInputs {
            step: Step::Inc(Inc { x: 3 }),
        });
        g.set_step(Step::Dbl(Dbl { x: 4 }));
        g.settle().out()
    };
    assert_eq!(OUT, 8);
    let mut g = Run::new(RunInputs {
        step: Step::Dbl(Dbl { x: 4 }),
    });
    g.settle();
    g.set_step(Step::Dbl(Dbl { x: 4 }));
    assert!(!g.is_stale());
}

// ---------------------------------------------------------------- `Default` for the inputs

mod defaults {
    graph::graph! {
        Point: { x: Int32, y: Int32 };
        Label: { at: Point, text: Str };
        d: { p: Point, l: Label, xs: [Int32 for _ in Finite], n: Float64, total: xs.len + p.x };
        export d;
        export Point;
        export Label;
    }
}

#[test]
fn the_inputs_and_plain_stores_have_a_default() {
    use defaults::*;
    let mut g = D::new(Default::default());
    assert_eq!(g.settle().total(), 0);
    let l: Label = Default::default();
    assert_eq!(l.at, Point { x: 0, y: 0 });
}

// ---------------------------------------------------------------- a module per included file

mod modules {
    graph::graph! {
        include "tests/include_modules/shapes.graph";
        Point: { x: Int32, y: Int32, z: Int32 };
        m: { l: Label, p: Point, s: l.at.x + p.z };
        export m;
    }
}

#[test]
fn an_included_file_has_a_module_of_its_own() {
    use modules::*;
    // the program's `Point` and the file's are two types; the file's `Label` is used here
    let l = Label {
        at: shapes::Point { x: 2, y: 0 },
        text: "a".into(),
    };
    let mut g = M::new(MInputs {
        l,
        p: Point { x: 0, y: 0, z: 5 },
    });
    assert_eq!(g.settle().s(), 7);
}
