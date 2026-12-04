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
        Window.build.rust: "graph_std::PoolVec<u16, 8>"; Window.build.visible: true;
        mean: { samples: Window, k: F64, m: samples.sum.f64 / samples.len.f64, out: m * k };
        mean.build.visible: true;
    }
}

const MEAN: &str = r#"
    Window: [UInt16; <= 8];
    Window.build.rust: "graph_std::PoolVec<u16, 8>"; Window.build.visible: true;
    mean: { samples: Window, k: F64, m: samples.sum.f64 / samples.len.f64, out: m * k };
    mean.build.visible: true;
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
        clamp.build.visible: true;
    }
}

#[test]
fn rule2_an_input_proven_at_the_door_is_read_as_its_narrow_type() {
    let code = expand("clamp: { n: Int32, value: Int8: n }; clamp.build.visible: true;");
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

mod acc {
    graph::graph! {
        acc: { step: Int32, total: Int64, grown: total + step,
               kept: Int64: match grown { t: Int64 => t, _ => 0 } };
        acc.build.visible: true;
        room: { w: Int32, h: Int32, left: w % h };
        room.build.visible: true;
    }
}

#[test]
fn rule6_an_int64_sum_that_may_not_fit_is_rusts_checked_add() {
    let code = expand(
        "acc: { step: Int32, total: Int64, grown: total + step,
                kept: Int64: match grown { t: Int64 => t, _ => 0 } };
         acc.build.visible: true;",
    );
    assert!(
        code.contains("self . inputs . total . checked_add (self . inputs . step as i64)"),
        "{code}"
    );
    let mut g = acc::Acc::new(acc::AccInputs { step: 1, total: i64::MAX - 1 });
    assert_eq!(g.kept(), i64::MAX);
    // `i64::MAX + 1` is not an `Int64`: the `match` gives 0
    g.set_total(i64::MAX);
    assert_eq!(g.kept(), 0);
}

#[test]
fn rule6_a_remainder_is_worked_out_at_its_operands_type() {
    let code = expand("room: { w: Int32, h: Int32, left: w % h }; room.build.visible: true;");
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
        Window.build.rust: "graph_std::PoolVec<_, 4>"; Window.build.visible: true;
        List.build.rust: "graph_std::VecList<_>";
        w: { xs: Window, ys: [Int32; _], n: xs.len + ys.len };
        w.build.visible: true;
    }
}

#[test]
fn q18_an_underscore_in_an_export_path_is_the_members_store() {
    let code = expand(
        "Window: [UInt16; <= 4];
         Window.build.rust: \"graph_std::PoolVec<_, 4>\"; Window.build.visible: true;
         List.build.rust: \"graph_std::VecList<_>\";
         w: { xs: Window, ys: [Int32; _], n: xs.len + ys.len };
         w.build.visible: true;",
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
        run.build.visible: true;
        Step.build.visible: true;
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
        d: { p: Point, l: Label, xs: [Int32; _], n: F64, total: xs.len + p.x + l.at.y, half: n / 2.0 };
        d.build.visible: true;
        Point.build.visible: true;
        Label.build.visible: true;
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
        m.build.visible: true;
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

mod own_p {
    graph::graph! {
        include "../graph-html/html.graph";
        P: { label: Str, n: Int32, twice: n * 2, page: (Div: { inner: [Span: { inner: label }] }).html };
        P.build.visible: true;
    }
}

/// A name the program defines hides an included one of its spelling (book, "Where a name is
/// looked for"), also when both are structs Rust runs: the program's `P` is the struct Rust
/// sees, not html.graph's `<p>`, and gives what the evaluator works out. (The generator once
/// took both for the program's `P`.)
#[test]
fn the_programs_struct_hides_an_included_one_of_its_name() {
    let html = concat!(env!("CARGO_MANIFEST_DIR"), "/../graph-html/html.graph");
    let src = format!(
        "include {html:?};\n\
         P: {{ label: Str, n: Int32, twice: n * 2, page: (Div: {{ inner: [Span: {{ inner: label }}] }}).html }};\n\
         twice: (P: {{ label: \"a<b\", n: 21 }}).twice;\n\
         page: (P: {{ label: \"a<b\", n: 21 }}).page;"
    );
    let p = own_p::P::new(own_p::PInputs { label: "a<b".into(), n: 21 });
    assert_eq!(p.twice().to_string(), crate::book_support::value(&src, "twice"));
    assert_eq!(format!("{:?}", p.page()), crate::book_support::value(&src, "page"));
}

// ---------------------------------------------------------------- codegen loop 1: what has a cell

mod ends {
    graph::graph! {
        Ends: { ys: [Int32; _], first: ys[0] or 0, last: ys[-1] or 0, n: ys.len,
                total: ys.sum };
        Ends.build.visible: true;
    }
}

/// Rule 3: a step is worth a cell by what working it out costs, not by what it reads. A
/// list's length or one member at a position is a few operations whatever the list holds:
/// no cell; a walk of it (`sum`) has one.
#[test]
fn rule3_reading_a_list_at_a_position_has_no_cell_walking_it_has_one() {
    let code = expand(
        "Ends: { ys: [Int32; _], first: ys[0] or 0, last: ys[-1] or 0, n: ys.len, total: ys.sum };
         Ends.build.visible: true;",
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
        Unread.build.visible: true;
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
         Unread.build.visible: true;",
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
        Pick.build.visible: true;
    }
}

/// A struct with a condition and no cell: `new` tests the condition where it is made, written
/// in place (the generator cannot name it for what it tests), and `update` makes the struct
/// anew from what `f` leaves; refused, nothing changes.
#[test]
fn a_condition_with_no_cell_is_tested_in_new_and_update_makes_the_struct_anew() {
    let code = expand("Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 }; Pick.build.visible: true;");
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
        Echo.build.visible: true;
    }
}

/// An output that is an input as it is given is lent from the inputs: no step, no copy.
#[test]
fn an_output_that_is_an_input_is_lent_from_the_inputs() {
    let code = expand("Echo: { name: Str, tags: [Str; _], shown: name, all: tags }; Echo.build.visible: true;");
    assert!(!code.contains("OnceCell"), "{code}");
    let mut g = echo::Echo::new(echo::EchoInputs { name: "ann".into(), tags: vec!["a".to_string()].into() });
    assert_eq!(g.shown(), "ann");
    assert_eq!(g.all().as_slice(), ["a"]);
    g.set_name("bo");
    assert_eq!(g.shown(), "bo");
    assert_eq!(g.to_outputs().shown, "bo");
}

// ---------------------------------------------------------------- codegen loop 2

mod thread {
    graph::graph! {
        Thread: { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
        Thread.build.visible: true;
    }
}

/// A list a loop's body reads (`in ids`, for each comment) is lent to the body as the slice
/// the struct keeps: no run-time vector is made of it, and the condition is one expression,
/// written where it is tested.
#[test]
fn a_list_a_loop_reads_is_lent_as_a_slice() {
    let code = expand(
        "Thread: { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
         Thread.build.visible: true;",
    );
    // (codegen loop 3: the body, one expression, is written in the loop, so the slice is
    // read where it is lent)
    assert!(code.contains("inputs . ids . as_slice () . contains"), "{code}");
    assert!(!code.contains("Vector"), "{code}");
    assert!(!code.contains("fn condition"), "{code}");
    use graph::graph_std::VecList;
    let c = |u: i32| thread::Comment { user: u, text: "hi".into() };
    let mut g = thread::Thread::new(thread::ThreadInputs {
        ids: VecList::from_vec(vec![1, 2]),
        comments: VecList::from_vec(vec![c(1), c(2)]),
    })
    .unwrap();
    assert_eq!(g.count(), 2);
    assert!(g.set_comments(VecList::from_vec(vec![c(3)])).is_err());
    assert_eq!(g.count(), 2);
    assert!(g.set_ids(VecList::from_vec(vec![2])).is_err());
    g.update(|i| {
        i.ids = VecList::from_vec(vec![3]);
        i.comments = VecList::from_vec(vec![c(3), c(3), c(3)]);
    })
    .unwrap();
    assert_eq!(g.count(), 3);
}

mod keys {
    graph::graph! {
        Keys: { pairs: [[Str, Int32]; _], names: [k for [k, _] in pairs] };
        Keys.build.visible: true;
    }
}

/// A list a `for` makes for an output is made as the output's `Vec` at once (`iter().map(…)
/// .collect()`), not pushed into a run-time vector one member at a time and then copied.
#[test]
fn a_list_a_for_makes_for_an_output_is_made_as_the_output() {
    let code = expand(
        "Keys: { pairs: [[Str, Int32]; _], names: [k for [k, _] in pairs] };
         Keys.build.visible: true;",
    );
    assert!(!code.contains("Vector"), "{code}");
    assert!(code.contains(". collect :: < Vec < _ > > ()"), "{code}");
    let f = fields(&code, "Keys");
    assert_eq!(f.matches("OnceCell").count(), 1, "the output's cell only: {f}");
    let pairs = |ps: &[(&str, i32)]| {
        graph::graph_std::VecList::from_vec(ps.iter().map(|(k, v)| (k.to_string(), *v)).collect())
    };
    let mut g = keys::Keys::new(keys::KeysInputs { pairs: pairs(&[("a", 1), ("b", 5), ("a", 3)]) });
    assert_eq!(g.names().as_slice(), ["a", "b", "a"]);
    g.set_pairs(pairs(&[]));
    assert!(g.names().as_slice().is_empty());
}

mod one_pass {
    graph::graph! {
        items: [[Str, Int32]; _];
        item:  Str;
        menu:  OrderedMap: { pairs: items };
        till: {
            price: match menu.at {
                NotUnique => -2,
                found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
            },
        };
        till.build.visible: true;
    }
}

/// A map read only where its pairs give no name two values, and the test that they do, are
/// one value made in one pass: `None` when a name comes with two values (`NotUnique`), else
/// the `HashMap`. No second pass tests the names, no persistent map is built.
#[test]
fn a_map_and_whether_its_names_are_unique_are_made_in_one_pass() {
    let code = expand(
        r#"items: [[Str, Int32]; _];
        item:  Str;
        menu:  OrderedMap: { pairs: items };
        till: {
            price: match menu.at {
                NotUnique => -2,
                found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
            },
        }; till.build.visible: true;"#,
    );
    let f = fields(&code, "Till");
    assert_eq!(f.matches("OnceCell").count(), 2, "the map and the price: {f}");
    assert!(f.contains("Option < HashMap < String , i32 > >"), "{f}");
    assert!(!code.contains("graph_runtime :: Map"), "{code}");
    let pairs = |ps: &[(&str, i32)]| {
        graph::graph_std::VecList::from_vec(ps.iter().map(|(k, v)| (k.to_string(), *v)).collect())
    };
    let mut g = one_pass::Till::new(one_pass::TillInputs { menu_pairs: pairs(&[("tea", 3), ("bun", 5)]), item: "bun".into() });
    assert_eq!(g.price(), 5);
    g.set_item("jam");
    assert_eq!(g.price(), -1);
    g.set_menu_pairs(pairs(&[("jam", 4), ("tea", 3), ("jam", 4)]));
    assert_eq!(g.price(), 4);
    g.set_menu_pairs(pairs(&[("jam", 4), ("jam", 1)]));
    assert_eq!(g.price(), -2);
}

mod among {
    graph::graph! {
        Pick: { k: "x" | "y" | "z", n: Int32, v: match k { "x" => n, _ => 0 } };
        Pick.build.visible: true;
    }
}

/// One text among some known ones is a `matches!` on the `str`, written in the set's `new`
/// (no `fn test`), as one number in some ranges is.
#[test]
fn a_text_among_known_texts_is_a_matches_on_the_str() {
    let code = expand(r#"Pick: { k: "x" | "y" | "z", n: Int32, v: match k { "x" => n, _ => 0 } }; Pick.build.visible: true;"#);
    assert!(code.contains(r#"matches ! (v . as_str () , "x" | "y" | "z")"#), "{code}");
    assert!(!code.contains("fn test"), "{code}");
    assert!(among::K::new("y".to_string()).is_ok());
    assert!(among::K::new("w".to_string()).is_err());
    let g = among::Pick::new(among::PickInputs { k: among::K::new("x".into()).unwrap(), n: 4 });
    assert_eq!(g.v(), 4);
}

mod slice_ends {
    graph::graph! {
        Ends: { xs: [Int32; _], both: match xs { [a, ..m, b] => a + b + m.len, _ => 0 },
                first: match xs { [v, .._] => v, [] => -1 } };
        Ends.build.visible: true;
    }
}

/// A choice on a list being long enough whose side reads members at known places from
/// either end (and how many are between) is a slice pattern: `[a, rest @ .., b]`.
#[test]
fn members_at_both_ends_are_a_slice_pattern() {
    let code = expand(
        "Ends: { xs: [Int32; _], both: match xs { [a, ..m, b] => a + b + m.len, _ => 0 },
                 first: match xs { [v, .._] => v, [] => -1 } };
         Ends.build.visible: true;",
    );
    assert!(code.contains("rest @ .."), "{code}");
    assert!(code.contains("[at , ..]"), "{code}");
    assert!(!code.contains(">= 2"), "no length test of its own: {code}");
    let mut g = slice_ends::Ends::new(slice_ends::EndsInputs { xs: vec![5, 6, 7, 8].into() });
    assert_eq!((g.both(), g.first()), (15, 5));
    g.set_xs(vec![2]);
    assert_eq!((g.both(), g.first()), (0, 2));
    g.set_xs(vec![2, 3]);
    assert_eq!((g.both(), g.first()), (5, 2));
    g.set_xs(vec![]);
    assert_eq!((g.both(), g.first()), (0, -1));
}

mod asked {
    graph::graph! {
        Viewer: {
            users[who: Str]: Str,
            selected: in [k for [k, _] in users],
            comments: [{ author: in [k for [k, _] in users], words: Str }; _],
            count:    comments.len,
        };
        Viewer.build.visible: true;
    }
}

/// A key only asked about (no value read at it) is `contains_key`, and a text a struct keeps
/// is looked up where it is kept (`&*c.author`), not copied into a `String` first.
#[test]
fn a_key_only_asked_about_is_contains_key() {
    let code = expand(
        "Viewer: {
            users[who: Str]: Str,
            selected: in [k for [k, _] in users],
            comments: [{ author: in [k for [k, _] in users], words: Str }; _],
            count:    comments.len,
        };
        Viewer.build.visible: true;",
    );
    assert!(code.contains("contains_key"), "{code}");
    assert!(!code.contains(". is_some ()"), "{code}");
    assert!(!code.contains("to_string ()"), "{code}");
    let users: std::collections::HashMap<String, String> =
        [("ann".to_string(), "Ann".to_string())].into_iter().collect();
    let c = |a: &str| asked::Comment { author: a.to_string().into(), words: "hi".into() };
    let g = asked::Viewer::new(asked::ViewerInputs {
        users: users.clone(),
        selected: "ann".into(),
        comments: graph::graph_std::VecList::from_vec(vec![c("ann")]),
    });
    assert_eq!(g.unwrap().count(), 1);
    assert!(asked::Viewer::new(asked::ViewerInputs {
        users,
        selected: "ann".into(),
        comments: graph::graph_std::VecList::from_vec(vec![c("bo")]),
    })
    .is_err());
}

// ---------------------------------------------------------------- codegen loop 3

mod each_member {
    graph::graph! {
        Users:    3 | 5 | 8;
        Fixed:    { comments: [{ user: Users, text: Str }; _], count: comments.len };
        Authored: { author: Int32, comments: [{ user: author, text: Str }; _], count: comments.len };
        Thread:   { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
        Fixed.build.visible: true; Authored.build.visible: true; Thread.build.visible: true;
    }
}

const EACH_MEMBER: &str = "Users:    3 | 5 | 8;
    Fixed:    { comments: [{ user: Users, text: Str }; _], count: comments.len };
    Authored: { author: Int32, comments: [{ user: author, text: Str }; _], count: comments.len };
    Thread:   { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
    Fixed.build.visible: true; Authored.build.visible: true; Thread.build.visible: true;";

/// A test of each member of a list: a member compared with the members of a list is
/// `contains`, one number among known numbers is `matches!`, the loop's body (one
/// expression) is written in the loop, a field bound once and read once is read where it
/// is; and the refusal says what each member must hold, in the language's words.
#[test]
fn a_test_of_each_member_is_written_in_the_loop_and_said_in_the_refusal() {
    let code = expand(EACH_MEMBER);
    assert!(code.contains(". all (| x | inputs . ids . as_slice () . contains (& x . user))"), "{code}");
    assert!(code.contains(". all (| x | x . user == inputs . author)"), "{code}");
    assert!(code.contains(". all (| x | matches ! (x . user , 3 | 5 | 8))"), "{code}");
    assert!(!code.contains("fn member_comments"), "{code}");
    assert!(!code.contains("any (|"), "{code}");
    assert!(code.contains("\"`user: author` does not hold for every comment\""), "{code}");
    assert!(code.contains("\"`user: in ids` does not hold for every comment\""), "{code}");
    assert!(code.contains("\"`user: 3 | 5 | 8` does not hold for every member\""), "{code}");
    assert!(!code.contains("the test"), "{code}");
    use graph::graph_std::VecList;
    let c = |u: i32| each_member::Comment { user: u, text: "hi".into() };
    let t = each_member::Thread::new(each_member::ThreadInputs { ids: VecList::from_vec(vec![1, 2]), comments: VecList::from_vec(vec![c(2)]) });
    assert_eq!(t.unwrap().count(), 1);
    let refused = each_member::Thread::new(each_member::ThreadInputs { ids: VecList::from_vec(vec![1]), comments: VecList::from_vec(vec![c(2)]) });
    assert!(refused.unwrap_err().to_string().contains("`user: in ids` does not hold for every comment"));
    assert!(each_member::Authored::new(each_member::AuthoredInputs { author: 4, comments: VecList::from_vec(vec![c(4), c(4)]) }).is_ok());
    assert!(each_member::Authored::new(each_member::AuthoredInputs { author: 4, comments: VecList::from_vec(vec![c(4), c(5)]) }).is_err());
    assert!(each_member::Comments::new(VecList::from_vec(vec![c(3), c(8)])).is_ok());
    assert!(each_member::Comments::new(VecList::from_vec(vec![c(3), c(4)])).is_err());
}

mod walked {
    graph::graph! {
        Big:   { pairs: [[Str, Int32]; _], big: [v for [_, v: > 2] in pairs] };
        Total: { xs: [Int32; _], total: [x * 2 for x: > 0 in xs].sum };
        Twice: { xs: [Int32; _], ys: [y + 1 for y in [x * 2 for x in xs]] };
        Big.build.visible: true; Total.build.visible: true; Twice.build.visible: true;
    }
}

/// A list a loop makes that one walk over it reads, and nothing else, is walked with it:
/// one iterator (`filter(…).map(…)`, `map(…).sum()`), no run-time vector, no cell of its own.
#[test]
fn a_list_one_walk_reads_is_walked_with_it() {
    let code = expand(
        "Big:   { pairs: [[Str, Int32]; _], big: [v for [_, v: > 2] in pairs] };
         Total: { xs: [Int32; _], total: [x * 2 for x: > 0 in xs].sum };
         Twice: { xs: [Int32; _], ys: [y + 1 for y in [x * 2 for x in xs]] };
         Big.build.visible: true; Total.build.visible: true; Twice.build.visible: true;",
    );
    assert!(!code.contains("Vector"), "{code}");
    assert!(code.contains(". filter (| & x | x . 1 > 2) . map (| x | x . 1)"), "{code}");
    // (codegen loop 4: the widening to the sum's type in the same map)
    assert!(code.contains(". filter (| & x | * x > 0) . map (| x | (* x as i64 * 2) as i128) . sum"), "{code}");
    assert!(code.contains(". map (| x | * x as i64 * 2) . map (| x | x + 1)"), "{code}");
    for s in ["Big", "Total", "Twice"] {
        assert_eq!(fields(&code, s).matches("OnceCell").count(), 1, "{s}: the output's cell only: {code}");
    }
    use graph::graph_std::VecList;
    let pairs = |ps: &[(&str, i32)]| VecList::from_vec(ps.iter().map(|(k, v)| (k.to_string(), *v)).collect());
    let mut g = walked::Big::new(walked::BigInputs { pairs: pairs(&[("a", 1), ("b", 5), ("c", 3)]) });
    assert_eq!(g.big().as_slice(), [5, 3]);
    g.set_pairs(pairs(&[("a", 9)]));
    assert_eq!(g.big().as_slice(), [9]);
    let t = walked::Total::new(walked::TotalInputs { xs: VecList::from_vec(vec![-4, 1, 2]) });
    assert_eq!(t.total(), 6);
    let w = walked::Twice::new(walked::TwiceInputs { xs: VecList::from_vec(vec![1, 2]) });
    assert_eq!(w.ys().as_slice(), [3, 5]);
}

mod field_names {
    graph::graph! {
        items: [[Str, Int32]; _];
        item:  Str;
        menu:  OrderedMap: { pairs: items };
        till: {
            price: match menu.at {
                NotUnique => -2,
                found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
            },
        };
        till.build.visible: true;
    }
}

/// A step is named for the field the program reads it as, a field of one of the library's
/// definitions too (`menu.at` is `at`), unless a field of the program's own names it; a field
/// the library writes (`from` of `get`) names nothing. A map made in one pass with its test
/// looks each name up and copies it only into the map.
#[test]
fn a_step_is_named_for_the_field_it_is() {
    let code = expand(
        r#"items: [[Str, Int32]; _];
        item:  Str;
        menu:  OrderedMap: { pairs: items };
        till: {
            price: match menu.at {
                NotUnique => -2,
                found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
            },
        }; till.build.visible: true;"#,
    );
    let f = fields(&code, "Till");
    assert!(f.contains("at : :: core :: cell :: OnceCell"), "{f}");
    assert!(!code.contains("fn from"), "{code}");
    assert!(!code.contains("Entry"), "{code}");
    let pairs = |ps: &[(&str, i32)]| {
        graph::graph_std::VecList::from_vec(ps.iter().map(|(k, v)| (k.to_string(), *v)).collect())
    };
    let mut g = field_names::Till::new(field_names::TillInputs { menu_pairs: pairs(&[("tea", 3), ("tea", 3)]), item: "tea".into() });
    assert_eq!(g.price(), 3);
    g.set_menu_pairs(pairs(&[("tea", 3), ("tea", 4)]));
    assert_eq!(g.price(), -2);
}

// ---------------------------------------------------------------- codegen loop 4

mod slices {
    graph::graph! {
        items: [[Str, Int32]; _];
        item:  Str;
        menu:  OrderedMap: { pairs: items };
        till: { price: match menu.at {
            NotUnique => -2,
            found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
        } };
        till.build.visible: true;
        Users: { ids: [Int32; _], ids.is_unique: true, count: ids.len };
        Users.build.visible: true;
    }
}

/// (codegen loop 4, README "Conventions") A step's `fn` and a condition take the slice of a
/// list a store keeps, not the store, and a store is walked with its own `iter()`.
#[test]
fn a_step_takes_the_slice_and_a_store_walks_itself() {
    let code = expand(
        r#"items: [[Str, Int32]; _];
        item:  Str;
        menu:  OrderedMap: { pairs: items };
        till: { price: match menu.at {
            NotUnique => -2,
            found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
        } };
        till.build.visible: true;
        Users: { ids: [Int32; _], ids.is_unique: true, count: ids.len }; Users.build.visible: true;"#,
    );
    let squeezed: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(squeezed.contains("fnat(menu_pairs:&[(String,i32"), "{code}");
    assert!(squeezed.contains("at(self.inputs.menu_pairs.as_slice())"), "{code}");
    // (the parameter named as the input every call gives it)
    assert!(squeezed.contains("fncondition(ids:&[i32])"), "{code}");
    assert!(squeezed.contains("condition(inputs.ids.as_slice())"), "{code}");
    assert!(!squeezed.contains("as_slice().iter()"), "{code}");
    assert!(!squeezed.contains("size_hint"), "{code}");
    use graph::graph_std::VecList;
    let pairs = |ps: &[(&str, i32)]| VecList::from_vec(ps.iter().map(|(k, v)| (k.to_string(), *v)).collect());
    let mut g = slices::Till::new(slices::TillInputs { menu_pairs: pairs(&[("tea", 3), ("bun", 2)]), item: "bun".into() });
    assert_eq!(g.price(), 2);
    g.set_menu_pairs(pairs(&[("tea", 3), ("tea", 4)]));
    assert_eq!(g.price(), -2);
    assert!(slices::Users::new(slices::UsersInputs { ids: VecList::from_vec(vec![1, 2]) }).is_ok());
    assert!(slices::Users::new(slices::UsersInputs { ids: VecList::from_vec(vec![1, 1]) }).is_err());
}

mod unnamed {
    graph::graph! {
        Count: 0..=999;
        Inc: id;
        Reset: id;
        step: { was: Count, message: Inc | Reset,
            now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };
        step.build.visible: true;
    }
}

/// (codegen loop 4) A step no field names, with no cell, is written where it is read: no
/// `fn s41`, no `let s152`.
#[test]
fn a_step_no_field_names_is_written_where_it_is_read() {
    let code = expand(
        "Count: 0..=999; Inc: id; Reset: id;
         step: { was: Count, message: Inc | Reset,
             now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };
         step.build.visible: true;",
    );
    let numbered = code
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|w| w.len() > 1 && w.starts_with('s') && w[1..].chars().all(|c| c.is_ascii_digit()));
    assert!(!numbered, "{code}");
    let mut s = unnamed::Step::new(unnamed::StepInputs { was: unnamed::Count::new(998).unwrap(), message: unnamed::StepMessage::Inc });
    assert_eq!(s.now().get(), 999);
    s.update(|i| i.was = unnamed::Count::new(999).unwrap());
    assert_eq!(s.now().get(), 999);
    s.update(|i| i.message = unnamed::StepMessage::Reset);
    assert_eq!(s.now().get(), 0);
}

// ---------------------------------------------------------------- codegen loop 5

fn squeezed(code: &str) -> String {
    code.chars().filter(|c| !c.is_whitespace()).collect()
}

const PORT_PARSER: &str = r#"
    Error: { kind: Str };
    EmptyInput: Error: { kind: "empty", expected: Str };
    NotInteger: Error: { kind: "not_integer", text: Str };
    OutOfRange: Error: { kind: "out_of_range", number: Int64, minimum: 0, maximum: 65535 };
    Timeout:      Error: { kind: "timeout", service: Str };
    AccessDenied: Error: { kind: "denied", resource: Str };
    ErrorSet: EmptyInput | NotInteger | OutOfRange | Timeout | AccessDenied;
    parse_port: {
        text: Str,
        value: match text {
            "" => EmptyInput: { expected: "a port number" },
            written => match written.int {
                port: UInt16 => port,
                NotANumber   => NotInteger: { text: written },
                outside      => OutOfRange: { number: outside },
            },
        },
    };
    port_text: Str;
    PortParser: { port_text, result: (parse_port: { text: port_text }).value };
    PortParser.build.visible: true;
"#;

mod port_parser {
    graph::graph! {
        Error: { kind: Str };
        EmptyInput: Error: { kind: "empty", expected: Str };
        NotInteger: Error: { kind: "not_integer", text: Str };
        OutOfRange: Error: { kind: "out_of_range", number: Int64, minimum: 0, maximum: 65535 };
        Timeout:      Error: { kind: "timeout", service: Str };
        AccessDenied: Error: { kind: "denied", resource: Str };
        ErrorSet: EmptyInput | NotInteger | OutOfRange | Timeout | AccessDenied;
        parse_port: {
            text: Str,
            value: match text {
                "" => EmptyInput: { expected: "a port number" },
                written => match written.int {
                    port: UInt16 => port,
                    NotANumber   => NotInteger: { text: written },
                    outside      => OutOfRange: { number: outside },
                },
            },
        };
        port_text: Str;
        PortParser: { port_text, result: (parse_port: { text: port_text }).value };
        PortParser.build.visible: true;
    }
}

/// (codegen loop 5) Only the types a value can be in are written: no `Timeout`,
/// `AccessDenied` or `ErrorSet` (no value Rust reads is one), no wider `enum` built then
/// converted, and `.int` matched once where it is read (no cell, no `enum` of its own). The
/// result is named for the export's field (`PortParserResult`), and a field every value of
/// an alternative has is its associated `const` (`KIND`, `MINIMUM`, `MAXIMUM`).
#[test]
fn only_the_types_a_value_can_be_in() {
    let code = expand(PORT_PARSER);
    // (the code, not Rust tooling's navigation, which names every name of the program)
    let code = code[..code.find("const _ : () =").unwrap_or(code.len())].to_string();
    for gone in ["Timeout", "AccessDenied", "ErrorSet", "unreachable", "ParsePortValue", "OnceCell < ParsePort"] {
        assert!(!code.contains(gone), "{gone}: {code}");
    }
    let s = squeezed(&code);
    assert!(s.contains("pubenumPortParserResult{"), "{code}");
    assert!(s.contains("pubconstKIND:&'staticstr=\"out_of_range\";"), "{code}");
    assert!(s.contains("pubconstMAXIMUM:"), "{code}");
    assert!(s.contains("cells[result]"), "{code}");
    use port_parser::*;
    let mut g = PortParser::new(PortParserInputs { port_text: "8080".into() });
    assert_eq!(g.result(), &PortParserResult::UInt16(8080));
    g.set_port_text("");
    assert!(matches!(g.result(), PortParserResult::EmptyInput(e) if e.expected == "a port number"));
    g.set_port_text("x");
    assert!(matches!(g.result(), PortParserResult::NotInteger(e) if e.text == "x"));
    g.set_port_text("70000");
    assert_eq!(g.result(), &PortParserResult::OutOfRange(OutOfRange { number: 70000 }));
    assert_eq!((EmptyInput::KIND, OutOfRange::KIND), ("empty", "out_of_range"));
}

const SHOP: &str = r#"
    Small: id;
    Large: id;
    Item:   { name: Str, qty: Int32: >= 1 };
    Circle: { kind: "circle", r: F64 };
    Square: { kind: "square", side: F64 };
    size:  Small | Large;
    shape: Circle | Square;
    rush:  Bool;
    items: [Item; <= 4];
    Shop: {
        pieces: match [one.qty for one in items] { [] => 0, qs => qs.sum },
        area: match shape { c: Circle => c.r * c.r * 3.0, s: Square => s.side * s.side },
        post: match size {
            Large => match rush { true => "freight, express", false => "freight" },
            Small => match rush { true => "post, express", false => "post" },
        },
    };
    Shop.build.visible: true;
"#;

mod shop {
    graph::graph! {
        Small: id;
        Large: id;
        Item:   { name: Str, qty: Int32: >= 1 };
        Circle: { kind: "circle", r: F64 };
        Square: { kind: "square", side: F64 };
        size:  Small | Large;
        shape: Circle | Square;
        rush:  Bool;
        items: [Item; <= 4];
        Shop: {
            pieces: match [one.qty for one in items] { [] => 0, qs => qs.sum },
            area: match shape { c: Circle => c.r * c.r * 3.0, s: Square => s.side * s.side },
            post: match size {
                Large => match rush { true => "freight, express", false => "freight" },
                Small => match rush { true => "post, express", false => "post" },
            },
        };
        Shop.build.visible: true;
    }
}

/// (codegen loop 5) No `struct` for an id that is only an alternative (`Small`, `Large`);
/// no `Default` where the default is not in the set (`qty: >= 1`); a field known per
/// alternative an associated `const` (`Circle::KIND`). `match xs { [] => 0, xs => xs.sum }`
/// is one sum (nothing collected), its width from the list's length (`<= 4`: an `i64`, not
/// an `i128`); an alternative's field read off the arm's binding; one of some known texts
/// chosen on two inputs a `&'static str` from one `match` on the pair, with no cell.
#[test]
fn types_widths_walks_and_reads() {
    let code = expand(SHOP);
    let code = code[..code.find("const _ : () =").unwrap_or(code.len())].to_string();
    let s = squeezed(&code);
    assert!(!s.contains("pubstructSmall;"), "{code}");
    assert!(!s.contains("pubstructLarge;"), "{code}");
    assert!(s.contains("pubconstKIND:&'staticstr=\"circle\";"), "{code}");
    let item = &s[s.find("pubstructItem{").unwrap() - 60..s.find("pubstructItem{").unwrap()];
    assert!(!item.contains("Default"), "{item}");
    assert!(!s.contains("collect"), "{code}");
    assert!(!s.contains("unreachable"), "{code}");
    assert!(s.contains("pubpieces:i64"), "{code}");
    assert!(s.contains("pubpost:&'staticstr"), "{code}");
    assert!(s.contains("(Size::Large,true)=>\"freight,express\"") || s.contains("(Size::Large,true)=>\"freight,express\""), "{code}");
    assert!(!s.contains("post:::core::cell::OnceCell"), "{code}");
    use graph::graph_std::VecList;
    use shop::*;
    let item = |q| Item { name: "tea".into(), qty: q };
    let items = |qs: &[i32]| VecList::from_vec(qs.iter().map(|q| item(*q)).collect());
    let mut g = Shop::new(ShopInputs {
        size: Size::Large,
        shape: Shape::Circle(Circle { r: 2.0 }),
        rush: true,
        items: Items::new(items(&[2, 3])).unwrap(),
    });
    assert_eq!(g.pieces(), 5);
    assert_eq!(g.area(), 12.0);
    assert_eq!(g.post(), "freight, express");
    g.update(|i| {
        i.size = Size::Small;
        i.rush = false;
        i.shape = Shape::Square(Square { side: 3.0 });
        i.items = Items::new(items(&[])).unwrap();
    });
    assert_eq!((g.pieces(), g.area(), g.post()), (0, 9.0, "post"));
    assert!(Items::new(items(&[1, 0])).is_err());
    assert_eq!(Circle::KIND, "circle");
}

mod floats {
    graph::graph! {
        Floats: { a: F64, b: F64, shifted: a * 1.0 + 0.0 - 0.0, below: a - (b * 2.0 + 0.0) / 1.0 < 0.0 };
        Floats.build.visible: true;
    }
}

/// (codegen loop 5) Known numbers in float arithmetic folded as IEEE does: `* 1.0`, `/ 1.0`
/// and `- 0.0` go, `+ 0.0` stays where a `-0.0` reaches an output (it makes it `0.0`), and
/// goes in a comparison; `a - b < 0.0` is `a < b`.
#[test]
fn float_arithmetic_folds_as_ieee_does() {
    let code = expand(
        "Floats: { a: F64, b: F64, shifted: a * 1.0 + 0.0 - 0.0, below: a - (b * 2.0 + 0.0) / 1.0 < 0.0 }; Floats.build.visible: true;",
    );
    let s = squeezed(&code);
    assert!(s.contains("self.inputs.a+0.0"), "{code}");
    assert!(s.contains("self.inputs.a<self.inputs.b*2.0"), "{code}");
    assert!(!s.contains("*1.0") && !s.contains("/1.0") && !s.contains("-0.0"), "{code}");
    let g = floats::Floats::new(floats::FloatsInputs { a: -0.0, b: 1.0 });
    assert!(g.shifted().is_sign_positive());
    assert!(g.below());
    let g = floats::Floats::new(floats::FloatsInputs { a: f64::INFINITY, b: f64::INFINITY });
    assert!(!g.below());
}

// ---------------------------------------------------------------- codegen loop 6

mod priced {
    graph::graph! {
        Prices[k: Str]: Int32;
        Priced: {
            prices: Prices,
            at: Str,
            found: match (get: { from: prices, at }).value { Missing => -1, v => v },
        };
        Priced.build.visible: true;
    }
}

const PRICED: &str = r#"
    Prices[k: Str]: Int32;
    Priced: {
        prices: Prices,
        at: Str,
        found: match (get: { from: prices, at }).value { Missing => -1, v => v },
    };
    Priced.build.visible: true;
"#;

/// (codegen loop 6, README "Conventions" 5 and 6) A map Rust gives that the program only
/// looks up in is Rust's `HashMap`, named as the program names its set, and given to its
/// setter as it is; a choice of tags is `Copy`, given as itself; a choice of structs that is
/// only an input's type has no method for the field every alternative has (`kind`).
#[test]
fn a_map_given_is_a_hashmap_named_for_its_set_and_a_choice_delegates_only_when_exported() {
    let code = expand(PRICED);
    let code = code[..code.find("const _ : () =").unwrap_or(code.len())].to_string();
    let s = squeezed(&code);
    assert!(s.contains("pubtypePrices=HashMap<String,i32>;"), "{code}");
    assert!(s.contains("pubprices:Prices,"), "{code}");
    assert!(s.contains("pubfnset_prices(&mutself,v:Prices)"), "{code}");
    assert!(!s.contains("graph_runtime::Map"), "{code}");
    use priced::*;
    let mut prices = Prices::new();
    prices.insert("tea".to_string(), 3);
    let mut g = Priced::new(PricedInputs { prices, at: "tea".into() });
    assert_eq!(g.found(), 3);
    g.set_at("jam");
    assert_eq!(g.found(), -1);
    // (`SHOP`: `size` a choice of tags, `shape` of structs only an input's type)
    let shop = expand(SHOP);
    let shop = squeezed(&shop[..shop.find("const _ : () =").unwrap_or(shop.len())]);
    assert!(shop.contains("pubfnset_size(&mutself,v:Size)"), "{shop}");
    assert!(!shop.contains("fnkind("), "{shop}");
}

/// (codegen loop 6) A walk of a list its set keeps short (`[Item; <= 4]`, at most eight
/// members), each member a few operations, has no cell: it is worked out at each read, as a
/// sum of a few numbers is.
#[test]
fn a_walk_of_a_short_list_has_no_cell() {
    let code = expand(SHOP);
    let s = squeezed(&code[..code.find("const _ : () =").unwrap_or(code.len())]);
    assert!(!s.contains("pieces:::core::cell::OnceCell"), "{s}");
    assert!(s.contains("pubfnpieces(&self)->i64{self.inputs.items.0.iter().map(|x|x.qtyasi64).sum::<i64>()}"), "{s}");
    // a list nothing bounds keeps its cell
    let long = expand("Long: { xs: [Int32; _], total: xs.sum }; Long.build.visible: true;");
    assert!(squeezed(&long).contains("total:::core::cell::OnceCell"), "{long}");
}

/// (codegen loop 6) A test of a Rust integer type's whole range and the conversion to it is
/// `T::try_from`; a step's `fn` of the inputs called once, its arguments places, is written in
/// its cell however often it reads them (no `fn result(port_text: &String)`); an associated
/// `const`'s literal has no suffix.
#[test]
fn a_range_and_a_conversion_is_try_from() {
    let code = expand(PORT_PARSER);
    let code = code[..code.find("const _ : () =").unwrap_or(code.len())].to_string();
    let s = squeezed(&code);
    assert!(s.contains("matchu16::try_from(x){Ok(i)=>PortParserResult::UInt16(i),Err(_)=>"), "{code}");
    assert!(!s.contains("fnresult(port_text"), "{code}");
    assert!(s.contains("pubconstMAXIMUM:i32=65535;"), "{code}");
}
