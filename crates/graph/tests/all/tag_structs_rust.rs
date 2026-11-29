//! Structs with an id of their own, `Name: { id, … }` (book: Structs, "Sameness and brands"),
//! in the Rust `graph!`: a choice of such structs is an `enum` with a variant per struct, two
//! with the same fields stay two, a `match` picks its arm, and such a struct alone is a plain
//! struct. Ids by key, `id[k]` (book: Structs, "Identity"), known when compiling: the
//! generated Rust and the evaluator agree. The same scenarios run on the hand-written target (`graph-codegen/tests/targets/tagged.rs`).

mod tagged {
    graph::graph! {
        OnClick: { id, target: Str };
        OnFocus: { id, target: Str };
        OnKey:   { id, target: Str, key: Str };
        Ev: OnClick | OnFocus | OnKey;
        word: { e: Ev, value: match e {
            OnClick  => "click",
            // `f"key {k.key}"`, written long: Rust's tokens have no `f"…"`
            k: OnKey => (format: { text: "key {}", with: [k.key] }).value,
            _        => "other",
        } };
        word.build.visible: true;
        Ev.build.visible: true;
        aim: { c: OnClick, target: c.target };
        aim.build.visible: true;
    }
}
use tagged::*;

#[test]
fn same_shaped_alternatives_stay_two_variants() {
    let click = Ev::OnClick(OnClick { target: "panel".into() });
    let focus = Ev::OnFocus(OnFocus { target: "panel".into() });
    assert_ne!(click, focus);
}

#[test]
fn the_match_picks_the_arm() {
    let mut w = Word::new(WordInputs { e: Ev::OnClick(OnClick { target: "panel".into() }) });
    assert_eq!(w.value(), "click");
    w.set_e(Ev::OnKey(OnKey { target: "panel".into(), key: "x".into() }));
    assert_eq!(w.value(), "key x");
    w.set_e(Ev::OnFocus(OnFocus { target: "panel".into() }));
    assert_eq!(w.value(), "other");
}

#[test]
fn a_tagged_struct_alone_is_a_struct() {
    let a = Aim::new(AimInputs { c: OnClick { target: "panel".into() } });
    assert_eq!(a.target(), "panel");
}

// ---------------------------------------------------------------- ids by key

const KEYED: &str = r#"
Row: { id: Id, text: Str };
rows: [Row: { id: id[n], text: "r" } for n in 0..3];
Pick: { i: Int32: in 0..=2, j: Int32: in 0..=2, same: rows[i].id == rows[j].id, which: rows[i].id };
"#;

mod keyed {
    graph::graph! {
        Row: { id: Id, text: Str };
        rows: [Row: { id: id[n], text: "r" } for n in 0..3];
        Pick: { i: Int32: in 0..=2, j: Int32: in 0..=2, same: rows[i].id == rows[j].id, which: rows[i].id };
        Pick.build.visible: true;
    }
}

fn evaluated(src: &str, path: &str) -> String {
    let p = graph_compiler::Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    p.show(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn ids_by_key_agree_with_the_evaluator() {
    use keyed::*;
    for i in 0..3 {
        for j in 0..3 {
            let src = format!("{KEYED}p: Pick: {{ i: {i}, j: {j} }};");
            let p = Pick::new(PickInputs { i: I::new(i).unwrap(), j: I::new(j).unwrap() });
            assert_eq!(p.same().to_string(), evaluated(&src, "p.same"), "{i} {j}");
            // the id is a variant named for its path: `rows → 1` is `Rows1`
            let shown = evaluated(&src, "p.which");
            let named: String = shown.split(" → ").map(|w| {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
            }).collect();
            assert_eq!(format!("{:?}", p.which()), named, "{i}");
        }
    }
}
