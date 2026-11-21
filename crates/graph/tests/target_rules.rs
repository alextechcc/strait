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
            graph_codegen::book_expand(ts, None).to_string()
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
    assert_eq!(*g.settle().out(), 6.0);
    // other samples with the same mean: nothing to do
    g.set_samples(w(&[1, 5]));
    assert!(!g.is_stale());
    g.set_samples(w(&[4, 4]));
    assert!(g.is_stale());
    assert_eq!(*g.settle().out(), 8.0);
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
    // kept as an `i8`; the output is a look at it, not kept again
    assert!(fields.contains("n : i8"), "{fields}");
    assert!(!fields.contains("value :"), "{fields}");
    let mut g = clamp::Clamp::new(clamp::ClampInputs { n: -5 }).unwrap();
    assert_eq!(*g.settle().value(), -5);
    assert!(g.set_n(300).is_err());
    assert!(!g.is_stale());
    g.set_n(7).unwrap();
    let s = g.settle();
    assert!(s.value_changed());
    assert_eq!(*s.value(), 7);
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
    // `next.avg` is the output `out`: read there once a settle has carried it
    assert!(!fields.contains("next_"), "{fields}");
    assert!(fields.contains("carry : bool"), "{fields}");
    let mut g = smooth::Smooth::new(smooth::SmoothInputs { x: 4.0, avg: 0.0 });
    // before the first settle, `avg` is what Rust gave
    assert_eq!(*g.avg(), 0.0);
    assert_eq!(*g.settle().out(), 2.0);
    assert_eq!(*g.avg(), 2.0);
    // the settle after takes `next`
    assert!(g.is_stale());
    assert_eq!(*g.settle().out(), 3.0);
    assert_eq!(*g.settle().out(), 3.5);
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
    assert!(
        code.contains("total . checked_add ((step as i64))"),
        "{code}"
    );
    let mut g = acc::Acc::new(acc::AccInputs {
        step: 1,
        total: i64::MAX - 1,
    });
    g.settle();
    assert_eq!(*g.total(), i64::MAX);
    g.settle();
    assert_eq!(*g.total(), 0);
}

#[test]
fn rule6_a_remainder_is_worked_out_at_its_operands_type() {
    let code = expand("room: { w: Int32, h: Int32, left: w % h }; export room;");
    assert!(code.contains("(w) . wrapping_rem (h)"), "{code}");
    let mut g = acc::Room::new(acc::RoomInputs { w: i32::MIN, h: -1 }).unwrap();
    assert_eq!(*g.settle().left(), 0);
    g.set_w(-7);
    assert_eq!(*g.settle().left(), 0);
    g.set_h(4).unwrap();
    assert_eq!(*g.settle().left(), -3);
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
    assert!(code.contains("graph_std :: PoolVec < u16 , 4 >"), "{code}");
    assert!(code.contains("graph_std :: VecList < i32 >"), "{code}");
    let mut g = underscore::W::new(underscore::WInputs {
        xs: PoolVec::from_members([1u16, 2]),
        ys: graph::graph_std::VecList::from_vec(vec![5, 6, 7]),
    });
    assert_eq!(*g.settle().n(), 5);
}
