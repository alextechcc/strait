//! The rules of the targets (`crates/graph-codegen/tests/targets/README.md`), each seen in
//! what the generated code does and in what it is made of. Since question 81 a struct Rust
//! runs keeps its inputs once, in its `…Inputs`, and a `OnceCell` for each step worth one;
//! nothing else (no `stale` flag, no `…_changed` flags, no copies of outputs).

use graph::graph_std::{ListStore, PoolVec};

/// The fields of `pub struct <name> { … }` in the expansion.
fn fields<'a>(code: &'a str, name: &str) -> &'a str {
    let fields = &code[code.find(&format!("pub struct {name} {{")).unwrap()..];
    &fields[..fields.find('}').unwrap()]
}

/// Nothing but the inputs and cells: no flags, no copies of what was worked out.
#[track_caller]
fn no_bookkeeping(fields: &str) {
    for word in ["stale", "_changed", "carry", "kept_", "next_"] {
        assert!(!fields.contains(word), "{word}: {fields}");
    }
}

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
        Window: [UInt16; <= 8];
        export Window = graph_std::PoolVec<u16, 8>;
        mean: { samples: Window, k: Float64, m: samples.sum.float / samples.len.float, out: m * k };
        export mean;
    }
}

const MEAN: &str = r#"
    Window: [UInt16; <= 8];
    export Window = graph_std::PoolVec<u16, 8>;
    mean: { samples: Window, k: Float64, m: samples.sum.float / samples.len.float, out: m * k };
    export mean;
"#;

#[test]
fn rule1_the_inputs_are_kept_once_and_a_step_over_a_list_in_a_cell() {
    let code = expand(MEAN);
    // the samples are kept once, with the other inputs; the mean, a walk over them, is a
    // cell, worked out on first read
    let fields = fields(&code, "Mean");
    assert!(fields.contains("inputs : MeanInputs"), "{fields}");
    assert!(fields.contains("OnceCell < f64 >"), "{fields}");
    assert!(!fields.contains(" samples :"), "{fields}");
    no_bookkeeping(fields);
    let w = |xs: &[u16]| PoolVec::<u16, 8>::from_members(xs.iter().copied());
    let mut g = mean::Mean::new(mean::MeanInputs {
        samples: w(&[2, 4]),
        k: 2.0,
    });
    assert_eq!(g.out(), 6.0);
    // other samples with the same mean: the same output
    g.set_samples(w(&[1, 5]));
    assert_eq!(g.out(), 6.0);
    g.set_samples(w(&[4, 4]));
    assert_eq!(g.out(), 8.0);
    assert_eq!(g.inputs().samples.as_slice(), [4, 4]);
}

// ---------------------------------------------------------------- rule 2

mod clamp {
    graph::graph! {
        clamp: { n: Int32, value: Int8: n };
        export clamp;
    }
}

#[test]
fn rule2_an_input_proven_at_the_door_is_read_as_its_narrow_type() {
    let code = expand("clamp: { n: Int32, value: Int8: n }; export clamp;");
    // the inputs alone: `value` is `n` as an `i8`, a cast worked out when read, no cell
    let fields = fields(&code, "Clamp");
    assert!(fields.contains("inputs : ClampInputs"), "{fields}");
    assert!(!fields.contains("OnceCell") && !fields.contains("value"), "{fields}");
    no_bookkeeping(fields);
    let mut g = clamp::Clamp::new(clamp::ClampInputs { n: -5 }).unwrap();
    assert_eq!(g.value(), -5);
    // refused: the inputs and the output stay as they were
    assert!(g.set_n(300).is_err());
    assert_eq!((g.inputs().n, g.value()), (-5, -5));
    g.set_n(7).unwrap();
    assert_eq!(g.value(), 7);
}

// ---------------------------------------------------------------- rule 6

mod smooth {
    graph::graph! {
        smooth: { x: Float64, avg: Float64, out: avg + (x - avg) * 0.5, next: { avg: out } };
        export smooth;
    }
}

#[test]
fn rule6_a_kept_field_is_kept_once_as_an_input() {
    let code = expand(
        "smooth: { x: Float64, avg: Float64, out: avg + (x - avg) * 0.5, next: { avg: out } };
         export smooth;",
    );
    // the kept `avg` is one of the inputs; `next.avg` is the output `out`, worked out when
    // read, not copied into a field of its own
    let fields = fields(&code, "Smooth");
    assert!(fields.contains("inputs : SmoothInputs"), "{fields}");
    assert!(!fields.contains(": f64"), "{fields}");
    no_bookkeeping(fields);
    let mut g = smooth::Smooth::new(smooth::SmoothInputs { x: 4.0, avg: 0.0 });
    // the kept value is what Rust gave; the getter `avg` is `next.avg`
    assert_eq!(g.inputs().avg, 0.0);
    assert_eq!((g.out(), g.avg()), (2.0, 2.0));
    // the next instant takes `next`
    g.step();
    assert_eq!(g.inputs().avg, 2.0);
    assert_eq!(g.out(), 3.0);
    g.step();
    assert_eq!(g.out(), 3.5);
}

mod acc {
    graph::graph! {
        acc: { step: Int32, total: Int64, grown: total + step,
               next: { total: Int64: match grown { t: Int64 => t, _ => 0 } } };
        export acc;
        room: { w: Int32, h: Int32, left: w % h };
        export room;
    }
}

#[test]
fn rule6_an_int64_sum_that_may_not_fit_is_rusts_checked_add() {
    let code = expand(
        "acc: { step: Int32, total: Int64, grown: total + step,
                next: { total: Int64: match grown { t: Int64 => t, _ => 0 } } };
         export acc;",
    );
    assert!(
        code.contains("self . inputs . total . checked_add (self . inputs . step as i64)"),
        "{code}"
    );
    let mut g = acc::Acc::new(acc::AccInputs {
        step: 1,
        total: i64::MAX - 1,
    });
    assert_eq!(g.total(), i64::MAX);
    g.step();
    assert_eq!(g.inputs().total, i64::MAX);
    // `i64::MAX + 1` is not an `Int64`: the `match` gives 0
    assert_eq!(g.total(), 0);
}

#[test]
fn rule6_a_remainder_is_worked_out_at_its_operands_type() {
    let code = expand("room: { w: Int32, h: Int32, left: w % h }; export room;");
    // `h != 0` is tested at the door, so the remainder has no divide-by-zero branch, and
    // `wrapping_rem` is exact (`i32::MIN % -1` is 0, which a compile-time assertion checks)
    assert!(code.contains("self . inputs . w . wrapping_rem (self . inputs . h)"), "{code}");
    assert!(code.contains("if inputs . h == 0"), "{code}");
    assert!(code.contains("assert ! (i32 :: MIN . wrapping_rem (- 1) == 0)"), "{code}");
    let mut g = acc::Room::new(acc::RoomInputs { w: i32::MIN, h: -1 }).unwrap();
    assert_eq!(g.left(), 0);
    g.set_w(-7).unwrap();
    assert_eq!(g.left(), 0);
    g.set_h(4).unwrap();
    assert_eq!(g.left(), -3);
}

// ---------------------------------------------------------------- Q18: `_` in export paths

mod underscore {
    graph::graph! {
        Window: [UInt16; <= 4];
        export Window = graph_std::PoolVec<_, 4>;
        export List = graph_std::VecList<_>;
        w: { xs: Window, ys: [Int32; _], n: xs.len + ys.len };
        export w;
    }
}

#[test]
fn q18_an_underscore_in_an_export_path_is_the_members_store() {
    let code = expand(
        "Window: [UInt16; <= 4];
         export Window = graph_std::PoolVec<_, 4>;
         export List = graph_std::VecList<_>;
         w: { xs: Window, ys: [Int32; _], n: xs.len + ys.len };
         export w;",
    );
    assert!(
        code.contains("graph_std :: PoolVec < u16 , WINDOW_LEN >"),
        "{code}"
    );
    assert!(code.contains("pub const WINDOW_LEN : usize = 4"), "{code}");
    assert!(code.contains("graph_std :: VecList < i32 >"), "{code}");
    let g = underscore::W::new(underscore::WInputs {
        xs: PoolVec::from_members([1u16, 2]),
        ys: graph::graph_std::VecList::from_vec(vec![5, 6, 7]),
    });
    assert_eq!(g.n(), 5);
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
    // made in `const` code (the targets read `out` there too, `Run::new(…).out()`: the
    // generated getters are not yet `const fn`)
    const G: Run = Run::new(RunInputs {
        step: Step::Inc(Inc { x: 3 }),
    });
    assert_eq!(G.out(), 4);
    // the choice's field is a `const fn` of the exported `Step`
    const DOUBLED: i64 = Step::Dbl(Dbl { x: 4 }).result();
    assert_eq!(DOUBLED, 8);
    let mut g = Run::new(RunInputs {
        step: Step::Dbl(Dbl { x: 4 }),
    });
    assert_eq!(g.out(), 8);
    g.set_step(Step::Inc(Inc { x: 7 }));
    assert_eq!(g.out(), 8);
}

// ---------------------------------------------------------------- `Default` for the inputs

mod defaults {
    graph::graph! {
        Point: { x: Int32, y: Int32 };
        Label: { at: Point, text: Str };
        d: { p: Point, l: Label, xs: [Int32; _], n: Float64, total: xs.len + p.x + l.at.y, half: n / 2.0 };
        export d;
        export Point;
        export Label;
    }
}

#[test]
fn the_inputs_and_plain_stores_have_a_default() {
    use defaults::*;
    let g = D::new(Default::default());
    assert_eq!(g.total(), 0);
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
    let g = M::new(MInputs {
        l,
        p: Point { x: 0, y: 0, z: 5 },
    });
    assert_eq!(g.s(), 7);
}

// ---------------------------------------------------------------- codegen loop 1: what has a cell

mod ends {
    graph::graph! {
        Ends: { ys: [Int32; _], first: ys[0] ?? 0, last: ys[-1] ?? 0, n: ys.len,
                total: ys.sum };
        export Ends;
    }
}

/// Rule 3: a step is worth a cell by what working it out costs, not by what it reads. A
/// list's length or one member at a position is a few operations whatever the list holds:
/// no cell; a walk of it (`sum`) has one.
#[test]
fn rule3_reading_a_list_at_a_position_has_no_cell_walking_it_has_one() {
    let code = expand(
        "Ends: { ys: [Int32; _], first: ys[0] ?? 0, last: ys[-1] ?? 0, n: ys.len, total: ys.sum };
         export Ends;",
    );
    let f = fields(&code, "Ends");
    assert_eq!(f.matches("OnceCell").count(), 1, "only `total` keeps a cell: {f}");
    assert!(f.contains("total"), "{f}");
    let mut g = ends::Ends::new(ends::EndsInputs { ys: vec![5, 6, 7].into() });
    assert_eq!((g.first(), g.last(), g.n(), g.total()), (5, 7, 3, 18));
    g.set_ys(vec![]);
    assert_eq!((g.first(), g.last(), g.n(), g.total()), (0, 0, 0, 0));
}

mod unread {
    graph::graph! {
        Unread: { xs: [Int32; _], first: match [x * 2 for x in xs] { [d, .._] => d, [] => -1 },
                  n: [x * 2 for x in xs].len };
        export Unread;
    }
}

/// A member of a list made by a `for` is the `for`'s work on the member of the list it walks
/// there, and its length is that list's: the list `[x * 2 for x in xs]` is never made, so no
/// step, no cell and no `fn` is written for it.
#[test]
fn a_list_made_by_a_for_and_read_only_by_position_is_not_made() {
    let code = expand(
        "Unread: { xs: [Int32; _], first: match [x * 2 for x in xs] { [d, .._] => d, [] => -1 },
                   n: [x * 2 for x in xs].len };
         export Unread;",
    );
    assert!(!code.contains("OnceCell"), "{code}");
    assert!(!code.contains("Vector"), "{code}");
    let mut g = unread::Unread::new(unread::UnreadInputs { xs: vec![4, 5].into() });
    assert_eq!((g.first(), g.n()), (8, 2));
    g.set_xs(vec![]);
    assert_eq!((g.first(), g.n()), (-1, 0));
}

mod pick {
    graph::graph! {
        Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 };
        export Pick;
    }
}

/// A struct with a condition and no cell: `new` tests the condition where it is made, written
/// in place (the generator cannot name it for what it tests), and `update` makes the struct
/// anew from what `f` leaves; refused, nothing changes.
#[test]
fn a_condition_with_no_cell_is_tested_in_new_and_update_makes_the_struct_anew() {
    let code = expand("Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 }; export Pick;");
    assert!(!code.contains("fn condition"), "{code}");
    assert!(!code.contains("fn check"), "{code}");
    assert!(code.contains("* self = Self :: new (next) ?"), "{code}");
    let ids = |xs: &[i32]| graph::graph_std::VecList::from_vec(xs.to_vec());
    let mut g = pick::Pick::new(pick::PickInputs { ids: ids(&[1, 2]), sel: 2 }).unwrap();
    assert_eq!(g.twice(), 4);
    assert!(g.set_sel(9).is_err());
    assert_eq!(g.inputs().sel, 2);
    g.update(|i| {
        i.ids = ids(&[9]);
        i.sel = 9;
    })
    .unwrap();
    assert_eq!(g.twice(), 18);
    assert!(pick::Pick::new(pick::PickInputs { ids: ids(&[]), sel: 0 }).is_err());
}

mod echo {
    graph::graph! {
        Echo: { name: Str, tags: [Str; _], shown: name, all: tags };
        export Echo;
    }
}

/// An output that is an input as it is given is lent from the inputs: no step, no copy.
#[test]
fn an_output_that_is_an_input_is_lent_from_the_inputs() {
    let code = expand("Echo: { name: Str, tags: [Str; _], shown: name, all: tags }; export Echo;");
    assert!(!code.contains("OnceCell"), "{code}");
    let mut g = echo::Echo::new(echo::EchoInputs { name: "ann".into(), tags: vec!["a".to_string()].into() });
    assert_eq!(g.shown(), "ann");
    assert_eq!(g.all().as_slice(), ["a"]);
    g.set_name("bo");
    assert_eq!(g.shown(), "bo");
    assert_eq!(g.to_outputs().shown, "bo");
}
