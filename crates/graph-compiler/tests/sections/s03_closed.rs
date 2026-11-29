//! Saying a struct has no other fields (chapter "Structs", page "Saying a struct has no
//! other fields"; OPEN_QUESTIONS 49, option R): structs stay open, and the prelude's `Closed`
//! narrows by a rule over every name that is not one of the struct's own.

use crate::support::*;

const POINT: &str = "Point: (Closed: { of: { x: Int32, y: Int32 } }).value;\n";

/// The error of a program that does not build.
#[track_caller]
fn refusal(src: &str) -> graph_syntax::Error {
    match source(src).evaluate() {
        Ok(_) => panic!("expected the program not to build\n--- program ---\n{src}"),
        Err(e) => e,
    }
}

// ---------------------------------------------------------------- a rule over every name but these

#[test]
fn a_rule_over_every_name_but_these() {
    // `Str` narrowed by `!=` is a set of names that cannot be listed: a rule, not a walk
    let n = "N: { k: never for k in Str: != \"x\": != \"y\" };\n";
    shows(&format!("{n}p: N: {{ x: 1, y: 2 }};"), "p", "{ x: 1, y: 2 }");
    does_not_build(&format!("{n}p: N: {{ x: 1, yy: 2 }};"));
    holds(&format!("{n}t: ({{ x: 1 }}) is N;"), "t");
    shows(&format!("{n}t: ({{ x: 1, z: 2 }}) is N;"), "t", "false");
    // what the rule says may be any set, as over `Str`
    let s = "S: { k: Int for k in Str: != \"name\" };\n";
    shows(&format!("{s}v: S: {{ name: \"a\", n: 3 }};"), "v", "{ n: 3, name: \"a\" }");
    does_not_build(&format!("{s}v: S: {{ name: \"a\", n: \"3\" }};"));
    // and with a regex, a narrower set of names
    let r = "R: { k: Int for k in r\"[a-z]+\": != \"label\" };\n";
    shows(&format!("{r}v: R: {{ label: \"x\", n: 3 }};"), "v", "{ label: \"x\", n: 3 }");
    does_not_build(&format!("{r}v: R: {{ label: \"x\", n: \"3\" }};"));
}

#[test]
fn a_rule_that_says_never_is_no_field_when_read() {
    // a name nobody gave, under a rule that says it is `never`, is not a field: reading it
    // is the usual error, not an empty value
    let n = "N: { k: never for k in Str: != \"x\" };\np: N: { x: 1 };\nz: p.zz;";
    let e = refusal(n);
    assert_eq!(e.code, "E-NO-FIELD", "{}", e.text());
}

// -------------------------------------------------------------- Closed on structs

#[test]
fn closed_keeps_the_fields_of_its_struct() {
    shows(&format!("{POINT}p: Point: {{ x: 1, y: 2 }};"), "p", "{ x: 1, y: 2 }");
    // given a few at a time
    shows(&format!("{POINT}a: Point: {{ x: 1 }};\nb: a: {{ y: 2 }};"), "b", "{ x: 1, y: 2 }");
    // computed fields are its own fields
    let room = "Room: (Closed: { of: { w: Int32, h: Int32, area: w * h } }).value;\n";
    shows(&format!("{room}r: Room: {{ w: 3, h: 4 }};\na: r.area;"), "a", "12");
    // `is` asks of the fields that are there
    holds(&format!("{POINT}t: ({{ x: 1, y: 2 }}) is Point;"), "t");
    shows(&format!("{POINT}t: ({{ x: 1, y: 2, z: 3 }}) is Point;"), "t", "false");
    // a name that is not a field is not read
    let e = refusal(&format!("{POINT}p: Point: {{ x: 1, y: 2 }};\nz: p.zz;"));
    assert_eq!(e.code, "E-NO-FIELD", "{}", e.text());
}

#[test]
fn a_field_closed_does_not_allow_is_refused_where_it_is_given() {
    let src = format!("{POINT}p: Point: {{ x: 1, yy: 2 }};");
    let e = refusal(&src);
    assert_eq!(e.code, "E-NEVER");
    assert_eq!(
        e.message, "`p` is given a field `yy`, and `Point` has no field of that name",
        "{}",
        e.text()
    );
    assert!(e.because.iter().any(|b| b == "`Closed` (prelude) says there is no member named `yy`"), "{}", e.text());
    assert!(e.because.iter().any(|b| b == "its fields are `x`, `y`"), "{}", e.text());
    assert_eq!(e.help.as_deref(), Some("did you mean `y`?"));
    // at the field, not at the name
    assert_eq!((e.line(), e.column()), (2, 19), "{}", e.text());
}

#[test]
fn the_misspelt_room_of_question_49() {
    let src = "Room: (Closed: { of: { width: Int32, h: Int32, area: width * h } }).value;\n\
               kitchen: Room: { widht: 3, h: 4 };";
    let e = refusal(src);
    assert!(e.message.contains("`kitchen` is given a field `widht`, and `Room` has no field"), "{}", e.text());
    assert_eq!(e.help.as_deref(), Some("did you mean `width`?"));
}

#[test]
fn adding_a_field_is_refused_and_copying_copies_the_rule() {
    does_not_build(&format!("{POINT}named: Point: {{ name: Str }};"));
    does_not_build(&format!("{POINT}Named: {{ ..Point, name: Str }};\nn: Named: {{ x: 1, y: 2, name: \"a\" }};"));
    // a wider struct is `Closed` of a wider struct
    let src = "Shape: { x: Int32, y: Int32 };\n\
               Point: (Closed: { of: Shape }).value;\n\
               Named: (Closed: { of: { ..Shape, name: Str } }).value;\n\
               n: Named: { x: 1, y: 2, name: \"a\" };";
    shows(src, "n", "{ name: \"a\", x: 1, y: 2 }");
}

// ---------------------------------------------------------------- in lists, and in match

#[test]
fn closed_in_list_members() {
    let ok = format!("{POINT}ps: [Point; _];\nps: [{{ x: 1, y: 2 }}, {{ x: 3, y: 4 }}];\nn: ps[1].x;");
    shows(&ok, "n", "3");
    let e = refusal(&format!("{POINT}ps: [Point; _];\nps: [{{ x: 1, y: 2 }}, {{ x: 3, z: 4 }}];"));
    assert!(e.message.starts_with("`ps[1]` is given a field `z`, and `Point` has no field"), "{}", e.text());
    let e = refusal(&format!("{POINT}ps: [(Closed: {{ of: {{ a: Int32 }} }}).value; _];\nps: [{{ a: 1 }}, {{ b: 2 }}];"));
    assert_eq!(e.code, "E-NEVER", "{}", e.text());
}

#[test]
fn match_on_closed_structs_needs_no_field_that_differs() {
    let shapes = "Circle: (Closed: { of: { r: Int32 } }).value;\n\
                  Square: (Closed: { of: { side: Int32 } }).value;\n\
                  kind: { v: Circle | Square, k: match v { Circle => \"circle\", Square => \"square\" } };\n";
    shows(&format!("{shapes}a: (kind: {{ v: {{ r: 1 }} }}).k;"), "a", "\"circle\"");
    shows(&format!("{shapes}a: (kind: {{ v: {{ side: 1 }} }}).k;"), "a", "\"square\"");
    // the same structs, open, overlap: a value that is both takes the first arm
    let open = "Circle: { r: Int32 };\nSquare: { side: Int32 };\n\
                kind: { v: Circle | Square, k: match v { Circle => \"circle\", Square => \"square\" } };\n";
    shows(&format!("{open}a: (kind: {{ v: {{ r: 1 }} }}).k;"), "a", "\"circle\"");
    // (`{ side: 1 }` given here is a `Circle` whose `r` is not known yet, or a `Square`: which
    // one is not known while compiling, and the first arm asks for `r`)
    shows(&format!("{open}a: (kind: {{ v: {{ r: 1, side: 2 }} }}).k;"), "a", "\"circle\"");
    // one closed is enough: no value of the open one is in the closed one when it has a
    // field the closed one refuses
    let one = "Circle: (Closed: { of: { r: Int32 } }).value;\nSquare: { side: Int32 };\n\
               kind: { v: Circle | Square, k: match v { Circle => \"circle\", Square => \"square\" } };\n\
               a: (kind: { v: { side: 2 } }).k;";
    shows(one, "a", "\"square\"");
}

// ---------------------------------------------------------------- a component

#[test]
fn closed_on_a_component() {
    let html = concat!(env!("CARGO_MANIFEST_DIR"), "/../graph-html/html.graph");
    let badge = format!(
        "include {html:?};\n\
         Badge: (Closed: {{ of: Component: {{ label: Str, view: span: {{ class: \"badge\", body: label }} }} }}).value;\n"
    );
    shows(&format!("{badge}b: (Badge: {{ label: \"new\" }}).html;"), "b", "\"<span class=\\\"badge\\\">new</span>\"");
    shows(
        &format!("{badge}b: (div: {{ body: [Badge: {{ label: \"a\" }}] }}).html;"),
        "b",
        "\"<div><span class=\\\"badge\\\">a</span></div>\"",
    );
    let e = refusal(&format!("{badge}b: Badge: {{ lable: \"x\" }};"));
    assert!(e.message.contains("`b` is given a field `lable`, and `Badge` has no field"), "{}", e.text());
    assert_eq!(e.help.as_deref(), Some("did you mean `label`?"));
}
