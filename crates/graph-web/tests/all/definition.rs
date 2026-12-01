//! "Show definition" (`POST /api/definition`): the word at a place of a cell, resolved by the
//! compiler in a worker: names of cells, `^name`, fields of the program's structs by the
//! value they are read from, the library's structs and fields, provided fields, words of the
//! language, and nothing.

use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn app() -> App {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    // (the language's tools answer first: `tools.rs`; the library's outline made once)
    app.make_tools_ready().expect("the library's outline");
    app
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

fn post(app: &App, sid: &mut Option<String>, path: &str, body: &[(&str, &str)]) -> Value {
    let body = body
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&");
    let r = app.handle(&Request {
        method: "POST".into(),
        path: path.into(),
        query: String::new(),
        body,
        session: sid.clone(),
        client: None,
    });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    serde_json::from_str(&r.body).unwrap()
}

/// The definition of the `nth` (0-based) `word` of cell `cell`, with the cells given.
fn at(cells: &[&str], cell: usize, word: &str, nth: usize) -> Value {
    let app = app();
    let mut sid = None;
    let cs: Vec<Value> = cells
        .iter()
        .enumerate()
        .map(|(i, c)| json!({ "id": format!("c{i}"), "code": c }))
        .collect();
    // the notebook runs first, as on the page: the cells in error are known
    let cs_text = Value::Array(cs.clone()).to_string();
    let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cs_text)]);
    // (and, as the page does after each run, the diagnostics: the tools' file of the text)
    post(&app, &mut sid, "/api/diagnostics", &[("cells", &cs_text)]);
    let bad: Vec<String> = run["results"].as_array().into_iter().flatten().filter(|r| r["error"] == true).filter_map(|r| r["id"].as_str().map(str::to_string)).collect();
    let code = cells[cell];
    let byte = code
        .match_indices(word)
        .nth(nth)
        .unwrap_or_else(|| panic!("no {word} in {code}"))
        .0;
    // the middle of the word, in characters
    let offset = code[..byte].chars().count() + word.chars().count() / 2;
    let v = post(
        &app,
        &mut sid,
        "/api/definition",
        &[
            ("cells", &Value::Array(cs).to_string()),
            ("cell", &cell.to_string()),
            ("offset", &offset.to_string()),
        ],
    );
    eprintln!("{word}: {v:#}");
    // what a name is worked out to, and whether the program built, are the compiler's (the
    // tools read the text: `tools.rs`); its answer is kept beside the page's
    let cells: Vec<graph_web::notebook::Cell> = cells.iter().enumerate().map(|(i, c)| graph_web::notebook::Cell { id: format!("c{i}"), code: c.to_string() }).collect();
    let mut v = v;
    v["compiler"] = graph_web::definition::definition("", &cells, cell, offset, &bad);
    v
}

#[test]
fn a_name_of_another_cell() {
    let v = at(
        &["width: 3;\nheight: 4;", "area: width * height;", "area"],
        1,
        "width",
        0,
    );
    assert_eq!(v["kind"], "name");
    assert_eq!(v["compiler"]["value"], "3");
    let p = &v["places"][0];
    assert_eq!(
        (p["where"].as_str(), p["cell"].as_str()),
        (Some("cell"), Some("c0"))
    );
    assert_eq!(
        (p["line"].as_u64(), p["from"].as_u64(), p["to"].as_u64()),
        (Some(0), Some(0), Some(5))
    );
    // a question's names too, and its own value
    let v = at(
        &["width: 3;\nheight: 4;", "area: width * height;", "area + 1"],
        2,
        "area",
        0,
    );
    assert_eq!(v["places"][0]["cell"], "c1");
    assert_eq!(v["compiler"]["value"], "12");
    // at the place it is defined: every statement about it
    let v = at(&["n: Int;", "n: 5;", "n"], 1, "n", 0);
    assert_eq!(v["here"], true);
    assert_eq!(v["places"].as_array().unwrap().len(), 2);
    assert_eq!(v["compiler"]["value"], "5");
}

#[test]
fn shadowing_and_caret() {
    // in braces, `x` is the struct's own field; `^x` is the file's
    let cells = ["x: 10;", "s: { x: 2, y: x + 1, z: ^x + 1 };"];
    let own = at(&cells, 1, "x", 1);
    assert_eq!(own["kind"], "field");
    assert_eq!(own["places"][0]["cell"], "c1");
    assert_eq!(own["places"][0]["from"], 5);
    let outer = at(&cells, 1, "x", 2);
    assert_eq!(outer["kind"], "name");
    assert_eq!(outer["places"][0]["cell"], "c0");
    assert_eq!(outer["compiler"]["value"], "10");
    // a `match` arm's new name: one nothing in scope says something about
    let v = at(&["n: 4;", "m: match 7 { k => k * 2 };"], 1, "k", 1);
    assert_eq!(v["kind"], "local");
    assert_eq!(v["places"][0]["from"], 13);
    // a name of the file in a pattern is read, not made (the book's "Taking apart",
    // `W-PATTERN-READS`), as the tools say; the compiler's finder takes it for a new name
    // (TODO, "The web REPL on tooling.graph")
    let v = at(&["n: 4;", "m: match 7 { n => n * 2 };"], 1, "n", 1);
    assert_eq!(v["kind"], "name");
    assert_eq!(v["places"][0]["cell"], "c0");
    assert_eq!(v["compiler"]["kind"], "local");
}

#[test]
fn a_field_of_the_programs_struct() {
    // `.area` found through the value `room` is known to be (a `Room`), not by its spelling:
    // `other` has an `area` too
    let cells = [
        "Room: { w: Int32, h: Int32, area: w * h };",
        "other: { area: 0 };",
        "room: Room: { w: 3, h: 4 };",
        "room.area",
    ];
    let v = at(&cells, 3, "area", 0);
    assert_eq!(v["kind"], "field");
    assert_eq!(v["compiler"]["value"], "12");
    let ps = v["places"].as_array().unwrap();
    assert_eq!(ps.len(), 1, "{ps:?}");
    assert_eq!(ps[0]["cell"], "c0");
    assert_eq!(ps[0]["from"], 28);
    // `.w`: both statements that write it
    let v = at(&cells, 3, "room", 0);
    assert_eq!(v["places"][0]["cell"], "c2");
}

#[test]
fn a_library_struct_and_its_field() {
    let q = "(replace: { text: \"a-b\", this: \"-\", with: \"+\" }).text_after";
    let v = at(&[q], 0, "text_after", 0);
    assert_eq!(v["kind"], "field");
    assert_eq!(v["compiler"]["value"], "\"a+b\"");
    let p = &v["places"][0];
    assert_eq!(p["where"], "library");
    assert_eq!(p["of"], "replace");
    assert!(
        p["source"].as_str().unwrap().starts_with("replace: r: {"),
        "{p}"
    );
    assert_eq!(v["provided"]["of"], "replace");
    assert_eq!(v["entry"]["name"], "replace");
    let v = at(&[q], 0, "replace", 0);
    assert_eq!(v["kind"], "name");
    assert_eq!(v["places"][0]["where"], "library");
    assert_eq!(v["entry"]["name"], "replace");
    // a list's `sum` is written in the library's `Cons` (and `Empty`'s, `0`)
    let v = at(&["[1, 2].sum"], 0, "sum", 0);
    let ofs: Vec<&str> = v["places"].as_array().unwrap().iter().filter_map(|p| p["of"].as_str()).collect();
    assert!(ofs.contains(&"Cons") && ofs.contains(&"Empty"), "{ofs:?}");
    assert_eq!(v["entry"]["name"], "sum, min, max");
}

#[test]
fn a_provided_field() {
    let v = at(&["name: \"ada\";", "name.upper"], 1, "upper", 0);
    assert_eq!(v["kind"], "field");
    assert_eq!(v["places"], json!([]));
    assert_eq!(v["provided"]["on"], "text");
    assert_eq!(v["entry"]["name"], "trim, upper, lower");
    assert_eq!(v["compiler"]["value"], "\"ADA\"");
    // a text's `len` is the text entry's, not the list's
    let v = at(&["\"abc\".len"], 0, "len", 0);
    assert_eq!(v["provided"]["on"], "text");
    assert_eq!(v["entry"]["give"], "a text");
    // a number's `add` is written in the library
    let v = at(&["2.add"], 0, "add", 0);
    assert_eq!(v["places"][0]["of"], "number_operators");
    // a set of the language: a leaf
    let v = at(&["name: Str;"], 0, "Str", 0);
    assert_eq!(v["kind"], "set");
    assert_eq!(v["entry"]["name"], "Str");
    // `Int32` is written in the prelude, as a pattern
    let v = at(&["age: Int32: >= 18;"], 0, "Int32", 0);
    assert_eq!(v["kind"], "name", "{v}");
}

#[test]
fn a_word_of_the_language() {
    let v = at(&["m: match 3 { _ => 1 };"], 0, "match", 0);
    assert_eq!(v["kind"], "keyword");
    assert!(v["about"].as_str().unwrap().contains("section 5"));
    let v = at(&["xs: [x for x in 0..3];"], 0, "for", 0);
    assert_eq!(v["kind"], "keyword");
}

#[test]
fn nothing_found() {
    let v = at(&["a: 1 + 2;"], 0, "+", 0);
    assert_eq!(v["found"], false);
    let v = at(&["// a comment\na: 1;"], 0, "comment", 0);
    assert_eq!(v["found"], false);
    // a name nothing defines: the cell is in error, the answer says nothing defines it
    let v = at(&["b: nowhere + 1;"], 0, "nowhere", 0);
    assert_eq!(v["kind"], "nothing");
    assert_eq!(v["found"], false);
}

#[test]
fn a_cell_in_error_is_left_out() {
    // the second cell does not build; the first's names are still found from the third
    let v = at(&["k: 2;", "bad: k + missing;", "k * 3"], 2, "k", 0);
    assert_eq!(v["places"][0]["cell"], "c0");
    assert_eq!(v["compiler"]["built"], true);
    assert_eq!(v["compiler"]["value"], "2");
}

#[test]
fn a_field_copied_in() {
    // `..a` copies `a`'s statements: `b.x` is defined where `a` writes it
    let v = at(&["a: { x: 1 };", "b: { ..a, y: 2 };", "b.x"], 2, "x", 0);
    assert_eq!(v["places"][0]["cell"], "c0");
    assert_eq!(v["compiler"]["value"], "1");
}

#[test]
fn a_name_of_the_loaded_units() {
    let app = app();
    let mut sid = None;
    post(&app, &mut sid, "/api/units", &[("on", "1")]);
    let cells = json!([{ "id": "c0", "code": "metre.short_name" }]).to_string();
    let v = post(
        &app,
        &mut sid,
        "/api/definition",
        &[("cells", &cells), ("cell", "0"), ("offset", "2")],
    );
    let p = &v["places"][0];
    assert_eq!(p["where"], "loaded", "{v:#}");
    assert!(p["text"].as_str().unwrap().starts_with("metre:"), "{p}");
}
