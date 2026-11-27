//! Structs with a tag of their own, `Name: { tag, … }` (book: Structs, "Sameness and brands"),
//! in the Rust `graph!`: a choice of tagged structs is an `enum` with a variant per tagged
//! struct, two with the same fields stay two, a `match` picks its arm, and a tagged struct
//! alone is a plain struct. The same scenarios run on the hand-written target (`graph-codegen/tests/targets/tagged.rs`).

mod tagged {
    graph::graph! {
        OnClick: { tag, target: Str };
        OnFocus: { tag, target: Str };
        OnKey:   { tag, target: Str, key: Str };
        Ev: OnClick | OnFocus | OnKey;
        export word: { e: Ev, value: match e {
            OnClick  => "click",
            // `f"key {k.key}"`, written long: Rust's tokens have no `f"…"`
            k: OnKey => (format: { text: "key {}", with: [k.key] }).value,
            _        => "other",
        } };
        export Ev;
        export aim: { c: OnClick, target: c.target };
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
