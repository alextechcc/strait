//! The Inputs panel: each input's editor is made from the compiler's description of its set
//! (`shape`), and what is typed into it is taken as that kind of value: a text typed raw is
//! that text, quotes and all.

use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn app() -> App {
    App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"))
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn req(app: &App, sid: &mut Option<String>, method: &str, path: &str, body: &str) -> Value {
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (path.to_string(), String::new()),
    };
    let r = app.handle(&Request {
        method: method.into(),
        path,
        query,
        body: body.into(),
        session: sid.clone(),
        client: None,
    });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    assert_eq!(r.status, 200, "{}", r.body);
    serde_json::from_str(&r.body).expect("json")
}

const PROGRAM: &str = r#"Red: id; Green: id; Blue: id;
name:  Str;
mode:  "fast" | "slow" | "off";
color: Red | Green | Blue;
n:     in 0..=9;
ok:    Bool;
scale: F64;
big:   Int32: > 0;
tags:  [Str; <= 3];
maybe: Int32 | None;
auto:  Int32 | "auto";
code:  Str: r"[A-Z]{3}";
p: {
    name, mode, color, n, ok, scale, big, tags, maybe, auto, code,
    greeting: f"hi {name}",
};"#;

fn session(app: &App) -> Option<String> {
    let mut sid = None;
    let cells = json!([{ "id": "a", "code": PROGRAM }]).to_string();
    let r = req(
        app,
        &mut sid,
        "POST",
        "/api/notebook",
        &format!("cells={}", enc(&cells)),
    );
    assert_eq!(r["results"][0]["error"], false, "{r}");
    sid
}

fn tree(app: &App, sid: &mut Option<String>, given: Value) -> Value {
    req(
        app,
        sid,
        "GET",
        &format!("/api/tree?given={}", enc(&given.to_string())),
        "",
    )
}

fn value_of(t: &Value, path: &str) -> String {
    fn find<'a>(t: &'a Value, path: &str) -> Option<&'a Value> {
        if t["path"] == path {
            return Some(t);
        }
        t["children"].as_array()?.iter().find_map(|c| find(c, path))
    }
    t["names"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|n| find(n, path))
        .unwrap_or_else(|| panic!("no {path} in {t}"))["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn each_input_gets_the_editor_its_set_describes() {
    let app = app();
    let mut sid = session(&app);
    let t = tree(&app, &mut sid, json!([]));
    let shape = |p: &str| t["inputs"][p]["shape"].clone();
    // a choice of texts or of tags: one of them, as the language writes each
    assert_eq!(
        shape("mode"),
        json!({ "kind": "values", "values": ["\"fast\"", "\"slow\"", "\"off\""] })
    );
    assert_eq!(
        shape("color"),
        json!({ "kind": "values", "values": ["Red", "Green", "Blue"] })
    );
    // a whole number with a few members: one of them
    let n: Vec<String> = (0..=9).map(|k| k.to_string()).collect();
    assert_eq!(shape("n"), json!({ "kind": "values", "values": n }));
    assert_eq!(shape("ok"), json!({ "kind": "bool" }));
    // a text, typed as itself
    assert_eq!(shape("name")["kind"], "str");
    assert_eq!(shape("code")["kind"], "str", "a regex is a set of texts");
    assert_eq!(shape("code")["set"], "r\"[A-Z]{3}\"");
    // numbers, within their bounds; a float is given as a float
    let scale = shape("scale");
    assert_eq!(scale["kind"], "number");
    assert_eq!(scale["whole"], false);
    assert_eq!(scale["float"], "F64");
    let big = shape("big");
    assert_eq!(big["kind"], "number");
    assert_eq!(big["whole"], true);
    assert_eq!(big["min"], "1", "`> 0` starts at 1");
    assert_eq!(big["max"], "2147483647");
    // a list: rows of the member's editor, at most as many as the set allows
    let tags = shape("tags");
    assert_eq!(tags["kind"], "list");
    assert_eq!(tags["max"], 3);
    assert_eq!(tags["member"]["kind"], "str");
    // `T | None`, and a choice of an open set and a value: the kind, then its editor
    let maybe = shape("maybe");
    assert_eq!(maybe["kind"], "optional");
    assert_eq!(maybe["inner"]["kind"], "number");
    let auto = shape("auto");
    assert_eq!(auto["kind"], "either", "{auto}");
    assert_eq!(auto["alts"][0]["label"], "Int32");
    assert_eq!(auto["alts"][0]["shape"]["kind"], "number");
    assert_eq!(auto["alts"][1]["label"], "\"auto\"");
    assert_eq!(
        auto["alts"][1]["shape"],
        json!({ "kind": "values", "values": ["\"auto\""] })
    );
    // a field of a struct is not an input: it is given the names above
    assert!(t["inputs"].get("p.name").is_none(), "{}", t["inputs"]);
    // nothing is started: an input not given stays its set, and so does what follows
    assert_eq!(value_of(&t, "p.greeting"), "r\"hi (?s:.*)\"");
    assert_eq!(t["inputs"]["name"]["given"], Value::Null);
    assert_eq!(t["inputs"]["name"]["start"], "\"\"", "where it could start");
}

/// The names of the program that have inputs (`/api/tree`'s inputs, by the name they are in).
fn names_with_inputs(cells: &[(&str, &str)]) -> Vec<String> {
    let app = app();
    let mut sid = None;
    let cells: Vec<Value> = cells
        .iter()
        .map(|(id, code)| json!({ "id": id, "code": code }))
        .collect();
    req(
        &app,
        &mut sid,
        "POST",
        "/api/notebook",
        &format!("cells={}", enc(&Value::Array(cells).to_string())),
    );
    let t = tree(&app, &mut sid, json!([]));
    let mut out: Vec<String> = t["inputs"]
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.split('.').next().unwrap().to_string())
        .collect();
    out.dedup();
    out
}

#[test]
fn an_input_is_a_name_that_is_a_set_and_that_the_program_takes() {
    let names = names_with_inputs(&[
        // used only as sets: as a field's set, with `:`, in `|`, as a list's members, in a
        // pattern; these are definitions
        ("1", "Mode: \"fast\" | \"slow\";\nItem: { name: Str };\nRoom: { w: Int32, h: Int32, area: w * h };"),
        ("2", "Circle: { r: F64 };\nSquare: { side: F64 };\nTeen: in 13..=19;"),
        // taken: given whole to a field of a value of the program, or read by a computation
        ("3", "qty: in 1..=9;\nlabel: Str;\nunused: Str;"),
        ("4", "p: { items: [Item; <= 3], shape: Circle | Square, kid: 15 is Teen, qty, label, twice: qty * 2 };"),
        // a field of a definition (`Order`, used with `:`) does not take what it is given
        ("4b", "Order: { mode: Mode, n: Int32 };\norder: Order: { n: 2 };"),
        ("5", "kitchen: Room: { w: 3 };\nsize: kitchen.area;"),
        // read by a question; a question that only names a set shows it as written
        ("6", "age: Int32: >= 18;"),
        ("7", "age + 1"),
        ("8", "Teen"),
    ]);
    // not `p.*` (fields), not `kitchen` (a struct), not `size` (computed), not the
    // definitions; `unused`, which nothing uses yet, is an input (designer, 2026-12-02: "for
    // a repl/ipython notebook, unbound values should be inputs")
    assert_eq!(names, ["age", "label", "qty", "unused"]);
}

#[test]
fn a_refusal_names_the_member_and_no_hidden_line() {
    let app = app();
    let mut sid = session(&app);
    let t = tree(&app, &mut sid, json!([["tags", "[\"a\", 3]", "value"]]));
    let why = t["refused"].as_str().expect("refused");
    assert!(why.contains("member 2 of `tags` (`tags[1]`)"), "{why}");
    let t = tree(&app, &mut sid, json!([["code", "abc", "Str"]]));
    let why = t["refused"].as_str().expect("refused");
    assert!(!why.contains("(line"), "the lines given are not the user's: {why}");
    assert!(why.contains("`\"abc\"` (the value given)"), "{why}");
}

#[test]
fn a_text_typed_into_a_str_input_is_that_text() {
    let app = app();
    let mut sid = session(&app);
    // plain words, a text that starts with a quote, quotes and backslashes inside, a
    // newline, letters beyond ASCII, and nothing at all: each is the text typed
    for (typed, greeting) in [
        ("Ann", r#""hi Ann""#),
        ("Ann Lee", r#""hi Ann Lee""#),
        (r#""Ann"#, r#""hi \"Ann""#),
        (r#""Ann""#, r#""hi \"Ann\"""#),
        (r#"say "hi" \ to me"#, r#""hi say \"hi\" \\ to me""#),
        ("two\nlines", r#""hi two\nlines""#),
        ("Zoë", r#""hi Zoë""#),
        ("", r#""hi ""#),
        ("{name}", r#""hi {name}""#),
    ] {
        let t = tree(&app, &mut sid, json!([["name", typed, "Str"]]));
        assert!(t["refused"].is_null(), "{typed:?}: {}", t["refused"]);
        assert_eq!(value_of(&t, "p.greeting"), greeting, "{typed:?}");
    }
    // a text in a set of texts with a regex: taken when it matches, refused with the
    // compiler's reason when it does not, the last value taken kept
    let t = tree(&app, &mut sid, json!([["code", "ABC", "Str"]]));
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(t["inputs"]["code"]["given"], "\"ABC\"");
    let t = tree(
        &app,
        &mut sid,
        json!([["code", "ABC", "Str"], ["code", "abc", "Str"]]),
    );
    let why = t["refused"].as_str().expect("refused");
    assert!(why.starts_with("E-"), "the compiler's words: {why}");
    assert_eq!(t["given"], json!([["code", "\"ABC\""]]));
    // a float typed as a number is given as a float
    let t = tree(&app, &mut sid, json!([["scale", "2.5", "F64"]]));
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(value_of(&t, "scale"), "2.5f64");
}

/// A text with new lines in it (the Inputs pane's text box takes Enter as a new line) is given
/// as typed: `"a\nb"` is three characters, two lines.
#[test]
fn a_text_given_with_new_lines_is_that_text() {
    let app = app();
    let mut sid = None;
    let program = r#"input: Str;
n: input.len;
lines: (split: { text: input, by: "\n" }).parts.len;"#;
    let cells = json!([{ "id": "a", "code": program }]).to_string();
    let r = req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
    assert_eq!(r["results"][0]["error"], false, "{r}");
    let t = tree(&app, &mut sid, json!([["input", "a\nb", "Str"]]));
    assert!(t["refused"].is_null(), "{}", t["refused"]);
    assert_eq!(t["inputs"]["input"]["given"], "\"a\\nb\"");
    assert_eq!(value_of(&t, "n"), "3");
    assert_eq!(value_of(&t, "lines"), "2");
}

#[test]
fn the_values_given_back_are_only_those_given() {
    let app = app();
    let mut sid = session(&app);
    let t = tree(
        &app,
        &mut sid,
        json!([["mode", "\"slow\"", "value"], ["n", "12", "value"]]),
    );
    // `12` is not in `0..=9`: not taken; the inputs that started at their defaults are not
    // counted as given
    assert!(t["refused"].is_string(), "{t}");
    assert_eq!(t["given"], json!([["mode", "\"slow\""]]));
    assert_eq!(t["inputs"]["n"]["given"], Value::Null);
    assert_eq!(t["inputs"]["n"]["start"], "0");
}

#[test]
fn a_value_refused_leaves_the_one_before_it() {
    let app = app();
    let mut sid = session(&app);
    // the page sends the value an input has before the one just typed: the last that can
    // be taken is taken
    let t = tree(
        &app,
        &mut sid,
        json!([["n", "3", "value"], ["n", "4", "value"]]),
    );
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(t["inputs"]["n"]["given"], "4");
    assert_eq!(t["given"], json!([["n", "4"]]));
    let t = tree(
        &app,
        &mut sid,
        json!([
            ["tags", "[\"a\", \"b\"]", "value"],
            ["n", "4", "value"],
            ["tags", "[\"a\", \"b\", \"c\", \"d\"]", "value"]
        ]),
    );
    assert!(t["refused"].is_string(), "four members where at most three: {t}");
    assert_eq!(t["inputs"]["tags"]["given"], "[\"a\", \"b\"]");
    assert_eq!(t["inputs"]["n"]["given"], "4");
}

#[test]
fn a_value_given_is_one_value_and_never_a_statement_more() {
    let app = app();
    let mut sid = session(&app);
    // what is typed into an input written in the language is one value: a `;` and a
    // statement after it would be a line more of the program
    for typed in ["3; mode: \"off\"", "3 // three", "3; ", "3)"] {
        let t = tree(&app, &mut sid, json!([["n", "4", "value"], ["n", typed, "value"]]));
        let why = t["refused"].as_str().unwrap_or_else(|| panic!("{typed:?} is taken: {t}"));
        assert!(why.starts_with("E-SYNTAX"), "{typed:?}: {why}");
        assert_eq!(t["given"], json!([["n", "4"]]), "{typed:?}: the value before it stands");
        assert_eq!(t["inputs"]["mode"]["given"], Value::Null, "{typed:?}");
    }
    // a value for a name that is no input (gone since it was given, or computed) is not
    // one more statement of the program
    let t = tree(&app, &mut sid, json!([["gone", "1", "value"], ["p", "{ n: 1 }", "value"], ["n", "5", "value"]]));
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(t["given"], json!([["n", "5"]]));
    assert!(t["names"].as_array().unwrap().iter().all(|n| n["label"] != "gone"), "{t}");
    // one that is not the last given is left out without a word (the last is the one edited)
    let t = tree(&app, &mut sid, json!([["n", "3; x: 1", "value"], ["ok", "true", "value"]]));
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(t["given"], json!([["ok", "true"]]));
}

#[test]
fn a_number_typed_as_a_number_box_takes_it_is_written_as_the_language_writes_it() {
    let app = app();
    let mut sid = session(&app);
    for (typed, value) in [
        ("1e3", "1000f64"),
        (".5", "0.5f64"),
        ("-.5", "-0.5f64"),
        ("5.", "5f64"),
        ("2.50", "2.5f64"),
        ("1.5e-3", "0.0015f64"),
    ] {
        let t = tree(&app, &mut sid, json!([["scale", typed, "F64"]]));
        assert!(t["refused"].is_null(), "{typed}: {}", t["refused"]);
        assert_eq!(value_of(&t, "scale"), value, "{typed}");
    }
    for typed in ["NaN", "inf", "1e999", "abc"] {
        let t = tree(&app, &mut sid, json!([["scale", typed, "F64"]]));
        assert!(t["refused"].is_string(), "{typed} is no number: {t}");
    }
}

#[test]
fn a_cell_that_shows_a_set_does_not_wait_for_inputs() {
    let app = app();
    let mut sid = None;
    // `Item` is a definition (used only as a set), `n` a set nothing reads and `age` an
    // input: each cell shows its set, as written. `next` and `age + 1` follow from `age`.
    let cells = json!([
        { "id": "item", "code": "Item: { name: Str, qty: Int32 }" },
        { "id": "items", "code": "items: [Item; <= 4];\nitems.len;" },
        { "id": "n", "code": "n: Int32: >= 0" },
        { "id": "age", "code": "age: Int32: >= 18" },
        { "id": "next", "code": "next: age + 1" },
        { "id": "question", "code": "age + 1" },
    ])
    .to_string();
    let r = req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
    let result = |t: &Value, id: &str| {
        t["results"].as_array().unwrap().iter().find(|x| x["id"] == id).cloned().unwrap_or(Value::Null)
    };
    assert!(result(&r, "item")["output"].as_str().unwrap().contains("name: Str"), "{r}");
    assert_eq!(result(&r, "n")["output"], "Int32: >= 0", "{r}");
    // the tree's answers (which the page shows over the notebook's): the sets stay, and
    // only what follows from a value waits for it
    for given in [json!([]), json!([["age", "40", "value"]])] {
        let t = tree(&app, &mut sid, given.clone());
        for id in ["item", "n"] {
            assert_eq!(result(&t, id)["output"], result(&r, id)["output"], "{id}, given {given}: {t}");
            assert_eq!(result(&t, id)["error"], false, "{id}, given {given}");
        }
    }
    let waits = |t: &Value, id: &str| {
        result(t, id)["output"].as_str().is_some_and(|o| o.starts_with("error E-MANY-VALUES"))
    };
    let t = tree(&app, &mut sid, json!([]));
    assert_eq!(result(&t, "age")["output"], result(&r, "age")["output"], "an input shows its set: {t}");
    assert!(waits(&t, "next") && waits(&t, "question"), "{t}");
    let t = tree(&app, &mut sid, json!([["age", "40", "value"]]));
    assert_eq!(result(&t, "age")["output"], "40", "{t}");
    assert_eq!(result(&t, "next")["output"], "41", "{t}");
    assert_eq!(result(&t, "question")["output"], "41", "{t}");
}

#[test]
fn a_refusal_is_about_the_value_given_also_when_a_struct_takes_the_input() {
    let app = app();
    let mut sid = None;
    // the Inputs example: `order` takes every input, and the compiler's first word on a
    // value outside its set is about `order` (`this struct has no value: its field …`)
    let ex = req(&app, &mut sid, "GET", "/api/example?id=inputs", "");
    let cells: Vec<Value> = ex["notebook"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["type"] != "markdown")
        .enumerate()
        .map(|(i, c)| json!({ "id": format!("c{i}"), "code": c["code"] }))
        .collect();
    req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&json!(cells).to_string())));
    for (path, text, kind, set, value) in [
        ("code", "abc", "Str", "r\"[A-Z]{3}\"", "\"abc\""),
        ("number", "0", "value", "Int32: > 0", "`0`"),
        ("size", "\"big\"", "value", "Small | Large", "\"big\""),
    ] {
        let t = tree(&app, &mut sid, json!([[path, text, kind]]));
        let why = t["refused"].as_str().unwrap_or_else(|| panic!("{path}: taken: {t}"));
        assert!(why.contains(&format!("`{path}` has no value")), "{path}: {why}");
        assert!(why.contains(set) && why.contains(value), "{path}: {why}");
        assert!(!why.contains("this struct"), "{path}: {why}");
    }
}

#[test]
fn showing_a_value_does_not_take_its_inputs_away() {
    // `order` takes `qty` and `label`: they are inputs whether `order` is kept quiet, shown
    // by leaving its `;` off, or asked for in another cell
    let program = "qty: in 1..=9;\nlabel: Str;\norder: { qty, label }";
    let quiet = names_with_inputs(&[("1", &format!("{program};"))]);
    assert_eq!(quiet, ["label", "qty"]);
    assert_eq!(names_with_inputs(&[("1", program)]), quiet);
    assert_eq!(names_with_inputs(&[("1", &format!("{program};")), ("2", "order")]), quiet);
    // a definition shown is a definition still: its fields take nothing
    let def = "Mode: \"fast\" | \"slow\";\nOrder: { mode: Mode, n: Int32 };\norder: Order: { n: 2 };";
    assert!(names_with_inputs(&[("1", def), ("2", "Order")]).is_empty());
    assert!(names_with_inputs(&[("1", def), ("2", "order")]).is_empty());
}

// ---- the editors as graph-ui schemas (`ui`), and values given in their JSON form

#[test]
fn each_input_has_its_editor_as_a_ui_schema() {
    let app = app();
    let mut sid = session(&app);
    let t = tree(&app, &mut sid, json!([]));
    let ui = |p: &str| t["inputs"][p]["ui"].clone();
    // a text is a text wherever it is: at the top, in a list, as one of a few values
    assert_eq!(ui("name"), json!({ "kind": "str", "pattern": null }));
    assert_eq!(ui("code"), json!({ "kind": "str", "pattern": "[A-Z]{3}" }));
    assert_eq!(ui("tags"), json!({ "kind": "list", "item": { "kind": "str", "pattern": null }, "min": null, "max": 3 }));
    assert_eq!(
        ui("mode"),
        json!({ "kind": "oneof", "of": { "kind": "str", "pattern": null }, "values": ["fast", "slow", "off"] })
    );
    // tags are an enum's variants
    assert_eq!(
        ui("color"),
        json!({ "kind": "enum", "name": "", "variants": [["Red", { "kind": "unit" }], ["Green", { "kind": "unit" }], ["Blue", { "kind": "unit" }]] })
    );
    // numbers with their bounds
    assert_eq!(ui("n"), json!({ "kind": "int", "type": "", "min": "0", "max": "9" }));
    assert_eq!(ui("big")["kind"], "int");
    assert_eq!(ui("big")["min"], "1");
    assert_eq!(ui("big")["max"], "2147483647");
    assert_eq!(ui("scale"), json!({ "kind": "float", "type": "F64" }));
    assert_eq!(ui("ok"), json!({ "kind": "bool" }));
    assert_eq!(ui("maybe")["kind"], "option");
    assert_eq!(ui("maybe")["some"]["kind"], "int");
    let auto = ui("auto");
    assert_eq!(auto["kind"], "enum");
    assert_eq!(auto["variants"][0][0], "Int32");
    assert_eq!(auto["variants"][0][1]["kind"], "int");
    assert_eq!(auto["variants"][1], json!(["\"auto\"", { "kind": "unit" }]));
    // where an editor could start, in its own form
    assert_eq!(t["inputs"]["name"]["start_value"], json!([""]));
}

#[test]
fn a_value_from_an_editor_is_written_in_the_language() {
    let app = app();
    let mut sid = session(&app);
    let given = json!([
        ["name", "say \"hi\"\\", "ui"],
        ["mode", "slow", "ui"],
        ["color", "Green", "ui"],
        ["n", 4, "ui"],
        ["ok", true, "ui"],
        ["scale", 2.5, "ui"],
        ["big", "12", "ui"],
        ["tags", ["a", "b \"c\""], "ui"],
        ["maybe", { "some": 7 }, "ui"],
        ["auto", "\"auto\"", "ui"],
        ["code", "ABC", "ui"],
    ]);
    let t = tree(&app, &mut sid, given);
    assert_eq!(t["refused"], Value::Null, "{}", t["refused"]);
    let g = |p: &str| t["inputs"][p]["given"].clone();
    assert_eq!(g("name"), "\"say \\\"hi\\\"\\\\\"");
    assert_eq!(g("mode"), "\"slow\"");
    assert_eq!(g("color"), "Green");
    assert_eq!(g("n"), "4");
    assert_eq!(g("ok"), "true");
    assert_eq!(g("scale"), "2.5f64");
    assert_eq!(g("big"), "12");
    assert_eq!(g("tags"), "[\"a\", \"b \\\"c\\\"\"]");
    assert_eq!(g("maybe"), "7");
    assert_eq!(g("auto"), "\"auto\"");
    assert_eq!(value_of(&t, "p.greeting"), "\"hi say \\\"hi\\\"\\\\\"");
    // the page gets back what its editors hold, and gives that again
    assert_eq!(t["inputs"]["tags"]["value"], json!([["a", "b \"c\""]]));
    assert_eq!(t["inputs"]["maybe"]["value"], json!([{ "some": 7 }]));
    let again: Vec<Value> = t["given"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| json!([g[0], g[2]["ui"], "ui"]))
        .collect();
    let t2 = tree(&app, &mut sid, Value::Array(again));
    assert_eq!(t2["inputs"], t["inputs"]);
    // the other alternatives
    let t = tree(&app, &mut sid, json!([["maybe", null, "ui"], ["auto", { "Int32": 3 }, "ui"]]));
    assert_eq!(t["inputs"]["maybe"]["given"], "None");
    assert_eq!(t["inputs"]["maybe"]["value"], json!([null]));
    assert_eq!(t["inputs"]["auto"]["given"], "3");
}

#[test]
fn a_value_an_editor_cannot_write_or_the_program_refuses_is_not_taken() {
    let app = app();
    let mut sid = session(&app);
    // the language writes no infinity: the value before it stands
    let t = tree(&app, &mut sid, json!([["scale", 1.5, "ui"], ["scale", "inf", "ui"]]));
    assert_eq!(t["inputs"]["scale"]["given"], "1.5f64");
    assert!(t["refused"].as_str().unwrap().contains("no NaN and no infinity"), "{}", t["refused"]);
    // not one of the values
    let t = tree(&app, &mut sid, json!([["mode", "warp", "ui"]]));
    assert_eq!(t["inputs"]["mode"]["given"], Value::Null);
    assert!(t["refused"].as_str().unwrap().contains("is not one of \"fast\", \"slow\", \"off\""), "{}", t["refused"]);
    // in the editor's form, but not in the set: the compiler says why
    let t = tree(&app, &mut sid, json!([["big", 0, "ui"]]));
    assert_eq!(t["inputs"]["big"]["given"], Value::Null);
    assert!(t["refused"].is_string(), "{t}");
    let t = tree(&app, &mut sid, json!([["code", "abc", "ui"]]));
    assert_eq!(t["inputs"]["code"]["given"], Value::Null);
    assert!(t["refused"].is_string());
    // a value given another way (a page's form, written in the language) is shown by the editor
    let t = tree(&app, &mut sid, json!([["name", "a\"b", "Str"], ["scale", "2.5", "F64"], ["n", "3", "value"], ["mode", "\"off\"", "value"]]));
    assert_eq!(t["inputs"]["name"]["value"], json!(["a\"b"]));
    assert_eq!(t["inputs"]["scale"]["value"], json!([2.5]));
    assert_eq!(t["inputs"]["n"]["value"], json!([3]));
    assert_eq!(t["inputs"]["mode"]["value"], json!(["off"]));
}

#[test]
fn structs_choices_maps_and_lists_of_structs_from_their_editors() {
    let app = app();
    let mut sid = None;
    let src = include_str!("../../examples/inputs.graph");
    let cells = json!([{ "id": "a", "code": src }]).to_string();
    let r = req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
    assert_eq!(r["results"][0]["error"], false, "{r}");
    let t = tree(&app, &mut sid, json!([]));
    let ui = |p: &str| t["inputs"][p]["ui"].clone();
    // a choice of structs: an enum whose variants are the structs
    assert_eq!(ui("shape")["kind"], "enum");
    assert_eq!(ui("shape")["variants"][0][0], "Circle");
    assert_eq!(ui("shape")["variants"][0][1]["kind"], "struct");
    assert_eq!(ui("items")["item"]["kind"], "struct");
    assert_eq!(ui("items")["item"]["fields"][0], json!(["name", { "kind": "str", "pattern": null }]));
    assert_eq!(ui("prices")["kind"], "map");
    assert_eq!(ui("note")["kind"], "option");
    let t = tree(
        &app,
        &mut sid,
        json!([
            ["id", 7, "ui"],
            ["code", "ABC", "ui"],
            ["note", { "some": "fragile" }, "ui"],
            ["size", "Large", "ui"],
            ["shape", { "Square": { "side": 2 } }, "ui"],
            ["prices", [["pen", 3], ["ink", 12]], "ui"],
            ["rush", false, "ui"],
            ["items", [{ "name": "pen", "qty": 2 }, { "name": "ink", "qty": 1 }], "ui"],
        ]),
    );
    assert_eq!(t["refused"], Value::Null, "{}", t["refused"]);
    assert_eq!(t["inputs"]["shape"]["given"], "Square: { kind: \"square\", side: 2f64 }");
    assert_eq!(t["inputs"]["note"]["given"], "\"fragile\"");
    assert_eq!(
        t["inputs"]["items"]["given"],
        "[Item: { name: \"pen\", qty: 2 }, Item: { name: \"ink\", qty: 1 }]"
    );
    assert_eq!(value_of(&t, "label"), "\"ABC x2\"");
    // a member that is not in its set is named
    let t = tree(&app, &mut sid, json!([["items", [{ "name": "pen", "qty": 0 }], "ui"]]));
    assert!(t["refused"].as_str().unwrap().contains("member 1 of `items`"), "{}", t["refused"]);
    // a name twice in a map is refused before the program is asked
    let t = tree(&app, &mut sid, json!([["prices", [["pen", 3], ["pen", 4]], "ui"]]));
    assert!(t["refused"].as_str().unwrap().contains("there twice"), "{}", t["refused"]);
}

/// In a notebook a name written as a set that nothing uses yet is an input: `input: Str;`
/// gets its editor before anything reads it. A name used only as a set (`Shape`, a pattern
/// of `s`) stays a definition.
#[test]
fn a_name_nothing_uses_yet_is_an_input() {
    let app = app();
    let mut sid = None;
    let code = "dist: UInt32;\npos: dist % 6;\ninput: Str;\nShape: \"a\" | \"b\";\ns: Shape;\nt: f\"{s}\";";
    let cells = json!([{ "id": "a", "code": code }]).to_string();
    let r = req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
    assert_eq!(r["results"][0]["error"], false, "{r}");
    let t = tree(&app, &mut sid, json!([]));
    let ins = t["inputs"].as_object().unwrap();
    assert!(ins.contains_key("dist") && ins.contains_key("input") && ins.contains_key("s"), "{t:#}");
    assert!(!ins.contains_key("Shape") && !ins.contains_key("pos"), "{t:#}");
    let given = tree(&app, &mut sid, json!([["input", "\"hello\"", "value"]]));
    assert_eq!(value_of(&given, "input"), "\"hello\"", "{given:#}");
}
