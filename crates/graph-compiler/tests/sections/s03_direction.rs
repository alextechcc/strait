//! Combining, "The right side only narrows" (OPEN_QUESTIONS 49): in `A: B`, `B` refines `A`.
//! Each rule, its errors, and what stays as it was.

use super::support::*;

const ROOM: &str = "Room: { w: Int32, h: Int32, area: w * h };\n";

/// The error a program that does not build gives: its code, then its whole text.
fn refusal(src: &str) -> (String, String) {
    match source(src).evaluate() {
        Ok(_) => panic!("expected the program not to build\n--- program ---\n{src}"),
        Err(e) => (e.code.to_string(), e.text()),
    }
}

fn line_of(src: &str) -> usize {
    match source(src).evaluate() {
        Ok(_) => panic!("builds:\n{src}"),
        Err(e) => e.line(),
    }
}

// ---------------------------------------------------------------- rule 1: only narrows

#[test]
fn another_kind_of_value_is_refused_at_the_field() {
    let src = format!("{ROOM}hall: Room: {{ w: \"wide\", h: 3 }};");
    let (code, text) = refusal(&src);
    assert_eq!(code, "E-NARROW");
    assert!(text.contains("`Room` says `w` is `Int32`"), "{text}");
    assert!(text.contains("`\"wide\"` is not in it"), "{text}");
    assert_eq!(line_of(&src), 2);
}

#[test]
fn a_wider_set_is_refused_at_the_field() {
    let src = format!("{ROOM}lab: Room: {{ w: Int, h: 3 }};");
    let (code, text) = refusal(&src);
    assert_eq!(code, "E-NARROW");
    assert!(text.contains("`Int` is wider"), "{text}");
    assert!(text.contains("leave `w` out"), "{text}");
}

#[test]
fn a_bound_is_read_inside_the_left_and_narrows() {
    // `> 0` alone holds fractions and numbers too large for an Int32: read inside `Int32`,
    // it is the Int32s above zero
    shows(&format!("{ROOM}k: Room: {{ w: > 0, h: 3 }};\nv: k.w is Int32;"), "v", "true");
    shows(&format!("{ROOM}k: Room: {{ w: > 0 }};\nv: (k: {{ w: 2, h: 3 }}).area;"), "v", "6");
    // a bound that leaves nothing is refused
    assert_eq!(refusal(&format!("Small: {{ n: Int8 }};\nk: Small: {{ n: > 200 }};")).0, "E-NARROW");
}

#[test]
fn restating_the_same_set_is_allowed() {
    builds(&format!("{ROOM}k: Room: {{ w: Int32, h: 3 }};"));
}

#[test]
fn a_value_is_refused_when_the_left_says_another() {
    let src = format!("{ROOM}wide: Room: {{ w: 10 }};\nhall: wide: {{ w: 3 }};");
    let (code, text) = refusal(&src);
    assert_eq!(code, "E-NARROW");
    assert!(text.contains("`wide` says `w` is `10`"), "{text}");
    assert_eq!(line_of(&src), 3);
}

#[test]
fn a_value_in_a_set_is_never_wider() {
    // `u` is some `Unit`; `unit: u` is tested where it is given, not refused as wider
    builds(
        "Unit: { scale: Rational: > 0 };\nm: Unit: { scale: 1 };\nkm: Unit: { scale: 1000 };\n\
         AnyUnit: in [m, km];\nQ: { value: F64, unit: AnyUnit };\n\
         to: { u: Unit, value: Q: { value: 1f64, unit: u } };",
    );
}

#[test]
fn the_definition_written_on_the_right_is_refused() {
    let src = format!("{ROOM}x: {{ w: 3, h: 4 }}: Room;");
    let (code, text) = refusal(&src);
    assert_eq!(code, "E-NARROW");
    assert!(text.contains("the wider set comes first: `Room: { w: 3, h: 4 }`"), "{text}");
    // the right way round
    shows(&format!("{ROOM}x: Room: {{ w: 3, h: 4 }};"), "x.area", "12");
}

#[test]
fn mentioning_a_field_of_the_left_with_underscore_is_wider() {
    // `_` is wider than any set but `_`: the old way of making a field of the other side a
    // name is refused, and is no longer needed
    assert_eq!(refusal("S: { k: Int32 };\nR: S: { k: _, b: k };").0, "E-NARROW");
    shows("S: { k: Int32 };\nR: S: { b: k };\nv: (R: { k: 3 }).b;", "v", "3");
}

#[test]
fn a_chain_refines_left_to_right() {
    shows("a: Int32: > 0: 3;", "a", "3");
    shows(&format!("{ROOM}w2: Room: {{ w: 2 }}: {{ h: 5 }};\nv: w2.area;"), "v", "10");
    assert_eq!(refusal(&format!("{ROOM}w2: Room: {{ w: 2 }}: {{ w: 5 }};")).0, "E-NARROW");
}

#[test]
fn the_check_holds_in_a_field_and_in_a_list_member() {
    assert_eq!(refusal(&format!("{ROOM}house: {{ rooms: [Room: {{ w: \"x\", h: 1 }}] }};")).0, "E-NARROW");
    assert_eq!(refusal(&format!("{ROOM}f: {{ n: Int32, r: Room: {{ w: Str, h: n }} }};")).0, "E-NARROW");
}

#[test]
fn the_evaluator_and_the_compiler_agree() {
    // a struct read only where its value is asked: the same error as when it is checked
    let src = format!("{ROOM}f: {{ n: Int32, area: (Room: {{ w: n, h: \"x\" }}).area }};");
    assert_eq!(refusal(&src).0, "E-NARROW");
    // the narrowing a computed field gives is the same as the value it is given
    shows(&format!("{ROOM}f: {{ n: Int32, area: (Room: {{ w: n, h: 2 }}).area }};\nv: (f: {{ n: 4 }}).area;"), "v", "8");
}

// ---------------------------------------------------------------- rule 2: open, unless closed

#[test]
fn the_right_may_add_fields_to_an_open_struct() {
    shows(&format!("{ROOM}loft: Room: {{ depth: 2, w: 1, h: 2 }};\nv: loft.depth;"), "v", "2");
}

#[test]
fn a_closed_struct_refuses_an_added_field_with_did_you_mean() {
    let src = "Point: (Closed: { fields: { x: Int32, y: Int32 } }).value;\np: Point: { x: 1, yy: 2 };";
    let (code, text) = refusal(src);
    assert_eq!(code, "E-NEVER");
    assert!(text.contains("did you mean `y`?"), "{text}");
    shows("Point: (Closed: { fields: { x: Int32, y: Int32 } }).value;\np: Point: { x: 1, y: 2 };", "p.y", "2");
}

// ---------------------------------------------------------------- rule 3: names in the braces

#[test]
fn the_fields_of_the_left_are_names_in_the_braces() {
    let base = "Base: { n: Int32, twice: n * 2 };\nCounter: Base: { next: twice + 1 };\n";
    shows(&format!("{base}c: Counter: {{ n: 4 }};\nv: c.next;"), "v", "9");
    // in a struct written inside the braces too
    shows(
        &format!("{base}D: Base: {{ inner: {{ t: twice }} }};\nv: (D: {{ n: 5 }}).inner.t;"),
        "v",
        "10",
    );
}

#[test]
fn a_field_of_the_left_hides_a_name_outside_and_hat_reaches_it() {
    shows("n: 100;\nBase: { n: Int32 };\nC: Base: { m: n + 1 };\nv: (C: { n: 1 }).m;", "v", "2");
    shows("n: 100;\nBase: { n: Int32 };\nC: Base: { m: ^n + 1 };\nv: (C: { n: 1 }).m;", "v", "101");
    // inside the braces of a computation, its own field hides the outer one
    shows(
        "A: { value: Int32, shown: (format: { text: \"{}\", with: [^value] }).value };\n\
         v: (A: { value: 7 }).shown;",
        "v",
        "\"7\"",
    );
}

#[test]
fn a_field_brought_by_another_statement_is_not_a_name() {
    does_not_build("Base: { n: Int32, twice: n * 2 };\nC: Base: { a: 1 };\nC: { next: twice + 1 };");
    does_not_build("A: { y: x + 1 };\nB: A: { x: 1 };");
}

// ---------------------------------------------------------------- rule 4: pieces stay symmetric

#[test]
fn pieces_have_no_direction() {
    // a set after a value, in pieces: no refusal, the same set
    shows("a: 3;\na: Int32;", "a", "3");
    shows(&format!("{ROOM}k: {{ w: 3, h: 4 }};\nk: Room;\nv: k.area;"), "v", "12");
    // a contradiction in pieces is an empty value, told as one
    let (code, _) = refusal(&format!("{ROOM}k: Room;\nk: {{ w: \"wide\", h: 4 }};"));
    assert_eq!(code, "E-NEVER");
}

// ---------------------------------------------------------------- rule 5: `..` with `:`

const BUTTON: &str = "Size: \"sm\" | \"md\" | \"lg\";\n\
    Button: { size: Size, label: Str, class: f\"btn btn-{size}\" };\n\
    button_defaults: { size: \"md\" };\n";

#[test]
fn copied_usual_values_are_checked_by_the_left() {
    shows(&format!("{BUTTON}save: Button: {{ ..button_defaults, label: \"Save\" }};"), "save.class", "\"btn btn-md\"");
    shows(&format!("{BUTTON}big: Button: {{ ..button_defaults, size: \"lg\", label: \"Go\" }};"), "big.class", "\"btn btn-lg\"");
    let src = format!("{BUTTON}huge: Button: {{ ..button_defaults, size: \"huge\", label: \"Go\" }};");
    let (code, text) = refusal(&src);
    assert_eq!(code, "E-NARROW");
    assert!(text.contains("`Button` says `size` is `Size`"), "{text}");
    assert_eq!(line_of(&src), 4);
    // a copied value the left refuses is refused too
    let bad = "Size: \"sm\" | \"md\";\nButton: { size: Size };\nd: { size: \"xl\" };\nb: Button: { ..d };";
    assert_eq!(refusal(bad).0, "E-NARROW");
}

// ---------------------------------------------------------------- the warning

fn warnings(src: &str) -> Vec<String> {
    program(src).warnings().iter().map(|w| format!("{}: {}", w.code, w.text())).collect()
}

#[test]
fn an_added_field_nothing_reads_is_warned_about_with_the_nearest_field() {
    let w = warnings(&format!("{ROOM}k: Room: {{ widht: 3, h: 4 }};\nSize: {{ x: Int32, t: k.h + x }}; Size.build.visible: true;"));
    assert!(w.iter().any(|w| w.contains("`widht` is added to `Room`, and nothing reads it") && w.contains("did you mean `w`?")), "{w:?}");
}

#[test]
fn an_added_field_that_is_read_is_not_warned_about() {
    let w = warnings(&format!("{ROOM}k: Room: {{ depth: 3, w: 1, h: 4 }};\nSize: {{ x: Int32, t: k.depth + x }}; Size.build.visible: true;"));
    assert!(!w.iter().any(|w| w.contains("W-UNUSED")), "{w:?}");
    // read by a walk
    let w = warnings(&format!("{ROOM}k: Room: {{ depth: 3, w: 1, h: 4 }};\nSize: {{ x: Int32, t: [n for [n, _] in k].len + x }}; Size.build.visible: true;"));
    assert!(!w.iter().any(|w| w.contains("W-UNUSED")), "{w:?}");
    // held by a struct Rust sees: Rust reads it
    let w = warnings(&format!("{ROOM}Size: {{ x: Int32, r: Room: {{ depth: x, w: 1, h: 4 }} }}; Size.build.visible: true;"));
    assert!(!w.iter().any(|w| w.contains("W-UNUSED")), "{w:?}");
}

#[test]
fn what_is_not_measured() {
    // a file Rust sees nothing of is a set of names to ask about: nothing is measured
    assert!(warnings(&format!("{ROOM}k: Room: {{ widht: 3, h: 4 }};\nrate: 20;")).iter().all(|w| !w.contains("W-UNUSED")));
    // a top-level name is shown or asked about in the notebook, where the compiler does not
    // see it
    assert!(warnings("rate: 20;\nPrice: { net: Int32, gross: net * 2 }; Price.build.visible: true;").iter().all(|w| !w.contains("W-UNUSED")));
    // a field of a plain struct may be read by Rust or the page's runtime
    assert!(warnings("rows: [{ a: 1, b: 2 }];\nP: { n: Int32, x: rows.len + n }; P.build.visible: true;").iter().all(|w| !w.contains("W-UNUSED")));
}

#[test]
fn a_field_added_to_a_library_struct_is_not_measured() {
    // what a library struct does with a field added to it is seen where it runs
    let w = warnings("j: join: { parts: [\"a\"], by: \",\", note: 1 };\nP: { x: Int32, t: j.text }; P.build.visible: true;");
    assert!(!w.iter().any(|w| w.contains("`note`")), "{w:?}");
}

#[test]
fn the_warning_says_nothing_from_how_a_name_is_spelt() {
    // the same program with other spellings warns the same way
    for (f, g) in [("widht", "w"), ("_w", "w"), ("Wq", "w")] {
        let w = warnings(&format!("{ROOM}k: Room: {{ {f}: 3, h: 4 }};\nS: {{ x: Int32, t: k.h + x }}; S.build.visible: true;"));
        assert!(w.iter().any(|w| w.contains(&format!("`{f}` is added to `Room`"))), "{f}: {w:?}");
        let _ = g;
    }
}
