//! The hover card (`POST /api/inspect`): a value laid out by the compiler at each level and
//! depth, who wrote each field, and the program now (its inputs given, its events handed in)
//! or while compiling.

use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn app() -> App {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    // (the language's tools answer first: `tools.rs`; the library's outline made once)
    app.make_tools_ready().expect("the library's outline");
    app
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn post(app: &App, sid: &mut Option<String>, path: &str, body: &[(&str, &str)]) -> Value {
    let body = body.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
    let r = app.handle(&Request { method: "POST".into(), path: path.into(), query: String::new(), body, session: sid.clone(), client: None });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    serde_json::from_str(&r.body).unwrap_or_else(|_| panic!("{}", r.body))
}

/// A notebook run on the page's server.
struct Book {
    app: App,
    sid: Option<String>,
    cells: Vec<String>,
}

impl Book {
    fn new(cells: &[&str]) -> Book {
        Book::of(cells.iter().map(|c| c.to_string()).collect())
    }
    fn of(cells: Vec<String>) -> Book {
        let mut b = Book { app: app(), sid: None, cells };
        let cs = b.cells_json();
        post(&b.app, &mut b.sid, "/api/notebook", &[("cells", &cs)]);
        // (what the page asks after each run: the tools' file of the text, `tools.rs`)
        post(&b.app, &mut b.sid, "/api/diagnostics", &[("cells", &cs)]);
        b
    }
    fn cells_json(&self) -> String {
        Value::Array(self.cells.iter().enumerate().map(|(i, c)| json!({ "id": format!("c{i}"), "code": c })).collect()).to_string()
    }
    /// The card of the `nth` `word` of the first cell that has it.
    fn card(&mut self, word: &str, nth: usize, more: &[(&str, &str)]) -> Value {
        let (cell, byte) = self
            .cells
            .iter()
            .enumerate()
            .find_map(|(i, c)| c.match_indices(word).filter(|(at, _)| {
                let before = c[..*at].chars().last();
                let after = c[at + word.len()..].chars().next();
                !before.is_some_and(|b| b.is_alphanumeric() || b == '_') && !after.is_some_and(|a| a.is_alphanumeric() || a == '_')
            }).nth(nth).map(|(at, _)| (i, at)))
            .unwrap_or_else(|| panic!("no {word}"));
        let code = &self.cells[cell];
        let offset = code[..byte].chars().count() + word.chars().count() / 2;
        let cs = self.cells_json();
        let (c, o) = (cell.to_string(), offset.to_string());
        let mut body: Vec<(&str, &str)> = vec![("cells", &cs), ("cell", &c), ("offset", &o)];
        body.extend_from_slice(more);
        let v = post(&self.app, &mut self.sid, "/api/inspect", &body);
        if std::env::var_os("CARD").is_some() {
            eprintln!("{word} {more:?}: {v:#}");
        }
        v
    }
}

/// The card's rows as text: `key: text` indented.
fn lines(v: &Value) -> Vec<String> {
    v["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("{v:#}"))
        .iter()
        .map(|r| {
            let k = r["k"].as_str().map(|k| format!("{k}: ")).unwrap_or_default();
            let t = if let Some(f) = r.get("fold") { f.to_string() } else { r["t"].as_str().unwrap_or("").to_string() };
            format!("{}{k}{t}", "  ".repeat(r["i"].as_u64().unwrap_or(0) as usize))
        })
        .collect()
}

fn row<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["rows"].as_array().unwrap().iter().find(|r| r["k"] == key).unwrap_or_else(|| panic!("no {key} in {:#?} {}", lines(v), v["history"]))
}

const ROOM: &str = "/// A room: its width and height, and the area they make.\nRoom: { w: Int32, h: Int32, area: w * h }";

#[test]
fn a_struct_at_each_level() {
    let mut b = Book::new(&["px: 3", ROOM, "kitchen: Room: { w: 3, h: 4 }"]);
    let one = b.card("kitchen", 0, &[("level", "1")]);
    assert_eq!(lines(&one), ["{", "  h: 4", "  w: 3", "}"], "{one:#}");
    assert_eq!(one["counts"], json!({ "given": 2, "computed": 1, "library": 0, "all": 4 }));
    assert_eq!(one["state"]["kind"], "known");
    assert_eq!(one["sets"], json!(["Room"]));
    let two = b.card("kitchen", 0, &[("level", "2")]);
    assert_eq!(lines(&two), ["{", "  h: 4", "  w: 3", "  area: 12", "}"]);
    let area = row(&two, "area");
    assert_eq!(area["div"], "computed");
    assert_eq!(area["f"]["role"], "computed");
    assert_eq!(area["f"]["formula"], "w * h");
    // written in Room, in its cell (the compiler's statement, not a guess by name)
    assert_eq!(area["f"]["at"]["struct"], "Room");
    assert_eq!(area["f"]["at"]["index"], 1);
    assert_eq!(row(&two, "w")["f"]["role"], "given");
    // a field the library writes is grouped by the library struct that writes it, with its
    // own file and line
    let mut t = Book::new(&["t: Template: { text: \"{}\", with: [1] }"]);
    let lib = t.card("t", 0, &[("level", "3")]);
    let g = lib["library"].as_array().unwrap().iter().find(|g| g["by"]["struct"] == "Template").unwrap_or_else(|| panic!("{lib:#}"));
    assert_eq!(g["by"]["file"], "graphlang.graph");
    assert!(g["by"]["line"].as_u64().unwrap() > 1 && g["rows"].as_array().unwrap().iter().any(|r| r["k"] == "value"), "{lib:#}");
    let four = b.card("kitchen", 0, &[("level", "4")]);
    let about: Vec<String> = four["about"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap().to_string()).collect();
    assert_eq!(about, ["set (:type)", "what is left (:left)", "graph", "rules"]);
    // the doc comment of where it is defined
    let room = b.card("Room", 0, &[]);
    assert!(room["doc"].as_str().unwrap().starts_with("A room"), "{room:#}");
    assert_eq!(room["state"]["kind"], "set");
    assert_eq!(row(&room, "h")["f"]["role"], "input");
    let narrowed: Vec<&str> = room["narrowed_by"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert_eq!(narrowed, ["kitchen"], "{room:#}");
}

#[test]
fn a_value_that_waits() {
    let mut b = Book::new(&[
        "Calibration: { offset: Int, gain: Rational }",
        "/// One channel: a calibration and a count in, a volt out.\nchannel: { cal: Calibration, count: Int32, volts: (count - cal.offset) * cal.gain };\nchannel.volts + 1",
    ]);
    let v = b.card("channel", 1, &[]);
    assert_eq!(v["state"]["kind"], "waits", "{v:#}");
    assert_eq!(v["state"]["waits_for"], json!(["cal", "count"]));
    let cal = row(&v, "cal");
    assert_eq!((cal["t"].as_str(), cal["f"]["role"].as_str()), (Some("Calibration"), Some("input")));
    assert_eq!(cal["f"]["sets"][0]["definition"], "{ offset: Int, gain: Rational }");
    assert_eq!(row(&v, "volts")["f"]["waits"], json!(["cal", "count"]));
}

#[test]
fn lists_long_and_endless() {
    let mut b = Book::new(&["squares: [n * n for n in 0..];\nfirst100: squares[..100];"]);
    let v = b.card("first100", 0, &[("budget", r#"{"lines":40,"width":60,"members":1000}"#)]);
    let rows = v["rows"].as_array().unwrap();
    // packed into lines of plain values, each with the position of its first
    assert!(rows.len() < 20 && rows[1]["pos"] == 0 && rows[2]["pos"].as_u64().unwrap() > 1, "{v:#}");
    let all: Vec<String> = rows.iter().flat_map(|r| r["m"].as_array().cloned().unwrap_or_default()).map(|m| m.as_str().unwrap().trim().to_string()).collect();
    assert_eq!(all.len(), 100);
    assert_eq!(all[99], "9801");
    assert_eq!(v["counts"]["given"], 100);
    let e = b.card("squares", 1, &[]);
    let last = &e["rows"].as_array().unwrap()[e["rows"].as_array().unwrap().len() - 2];
    assert_eq!(last["more"], "no end", "{e:#}");
    let members: usize = e["rows"].as_array().unwrap().iter().map(|r| r["m"].as_array().map_or(0, Vec::len)).sum();
    assert_eq!(members, 1000);
    // the library's fields of a list, by the library struct that writes them
    let l3 = b.card("first100", 0, &[("level", "3")]);
    let by: Vec<String> = l3["library"].as_array().unwrap().iter().map(|g| format!("{} {}", g["by"]["struct"].as_str().unwrap_or(""), g["by"]["file"].as_str().unwrap_or(""))).collect();
    assert!(by.contains(&"Cons graphlang.graph".to_string()), "{by:?}");
    assert!(l3["prelude_sets"].as_array().unwrap().contains(&json!("List")), "{l3:#}");
}

#[test]
fn depth_and_folds() {
    let mut b = Book::new(&["deep: { a: { b: { c: { d: 1, e: 2 } } }, xs: [1, 2] }"]);
    let one = b.card("deep", 0, &[("depth", "1")]);
    let a = row(&one, "a");
    assert_eq!(a["fold"]["fold"]["fields"], 1, "{one:#}");
    assert_eq!(one["depth"]["shown"], 1);
    let fit = b.card("deep", 0, &[]);
    assert_eq!(fit["depth"]["max"], 4, "{fit:#}");
    assert!(lines(&fit).iter().any(|l| l.trim() == "a: { b: { c: { d: 1, e: 2 } } }"), "{:?}", lines(&fit));
    // a fold opened alone
    let open = b.card("deep", 0, &[("depth", "1"), ("open", r#"["a"]"#)]);
    assert!(row(&open, "b").get("fold").is_some(), "{open:#}");
    // a path from the name: the value one level in is the card's subject
    let sub = b.card("deep", 0, &[("path", "deep.a.b")]);
    assert_eq!(sub["crumbs"], json!(["deep", "a", "b"]));
    assert_eq!(lines(&sub), ["{", "  c: { d: 1, e: 2 }", "}"]);
    let copy = b.card("deep", 0, &[("copy", "true")]);
    assert_eq!(copy["copy"], "{\n    a: { b: { c: { d: 1, e: 2 } } },\n    xs: [1, 2],\n}", "{copy:#}");
}

#[test]
fn a_number_set_and_its_library() {
    let mut b = Book::new(&["n: Int32;\nm: n + 1;"]);
    let v = b.card("Int32", 0, &[("level", "3")]);
    assert_eq!(v["state"]["kind"], "set", "{v:#}");
    let groups = v["library"].as_array().unwrap();
    let not_yet = groups.iter().find(|g| g["by"]["struct"] == "not written in the library yet").unwrap_or_else(|| panic!("{v:#}"));
    let names: Vec<&str> = not_yet["no_value"].as_array().unwrap().iter().map(|n| n["names"][0].as_str().unwrap()).collect();
    assert!(names.contains(&"abs") && names.contains(&"floor"), "{names:?}");
    assert!(groups.iter().any(|g| g["by"]["struct"] == "number_operators" && g["by"]["line"].as_u64().unwrap() > 1));
    assert!(v["prelude_sets"].as_array().unwrap().contains(&json!("Addable")), "{v:#}");
    let syms: Vec<&str> = v["works_with"].as_array().unwrap().iter().map(|w| w["symbol"].as_str().unwrap()).collect();
    assert!(syms.contains(&"+") && syms.contains(&"=="), "{syms:?}");
    let p = b.card("m", 0, &[("level", "3")]);
    assert_eq!(p["state"]["kind"], "waits", "{p:#}");
    assert_eq!(p["state"]["waits_for"], json!(["n"]));
}

#[test]
fn an_operator_field_and_its_uses() {
    let mut b = Book::new(&[
        "/// A point, or a step, in the plane.\nVec2: { x: Rational, y: Rational, add: { left: Vec2, right: Vec2, value: Vec2: { x: left.x + right.x, y: left.y + right.y } } }",
        "p: Vec2: { x: 1, y: 2 };\nq: Vec2: { x: 10, y: 20 };\nr: p + q",
    ]);
    let p = b.card("p", 0, &[]);
    let plus = p["works_with"].as_array().unwrap().iter().find(|w| w["symbol"] == "+").unwrap_or_else(|| panic!("{p:#}"));
    assert_eq!(plus["yours"], true);
    let add = b.card("add", 0, &[]);
    assert_eq!(add["reads"], "+", "{add:#}");
    let uses = add["used_by"].as_array().unwrap();
    assert_eq!(uses.len(), 1, "{add:#}");
    assert_eq!(uses[0]["text"], "r: p + q");
    assert_eq!(uses[0]["value"], "{ x: 11, y: 22 }");
}

fn thermostat() -> Book {
    Book::of(graph_web::examples::example_cells("ev-thermostat").expect("Events 7"))
}

/// Events 7 after "want 22°" and "reads 23°": the card agrees with the page.
#[test]
fn a_running_event_program_now() {
    let mut b = thermostat();
    let cells = b.cells_json();
    let ran = post(&b.app, &mut b.sid, "/api/notebook", &[("cells", &cells)]);
    let page = ran["results"].as_array().unwrap().iter().find(|r| r["live"] == true).unwrap_or_else(|| panic!("no page: {ran:#}"))["id"].as_str().unwrap().to_string();
    for e in ["SetTarget: { to: hall, celsius: 22f64 }", "Reading: { to: hall, celsius: 23f64 }"] {
        let a = post(&b.app, &mut b.sid, "/api/page_event", &[("cell", &page), ("handle", e)]);
        assert!(a.get("error").is_none(), "{e}: {a:#}");
        if e.starts_with("Reading") {
            let html = a["html"].as_str().unwrap();
            assert!(html.contains("wanted 22°, reads 23°") && html.contains("off"), "{html}");
        }
    }
    let now = b.card("hall", 0, &[("history", "true")]);
    assert_eq!(now["state"]["kind"], "now", "{now:#}");
    assert_eq!(now["state"]["after_events"], 2);
    assert_eq!(row(&now, "target")["t"], "22f64", "{now:#}");
    assert_eq!(row(&now, "reading")["t"], "23f64");
    assert_eq!(row(&now, "heating")["t"], "false");
    // what the newest event changed, and what it was
    assert_eq!((row(&now, "reading")["changed"].clone(), row(&now, "reading")["was"].clone()), (json!(true), json!("20f64")));
    assert_eq!(row(&now, "target").get("changed"), None);
    // the history, newest first, each step with only what it changed
    let h = now["history"].as_array().unwrap();
    assert_eq!(h.len(), 3, "{now:#}");
    assert_eq!(h[0]["step"], "now");
    let changed = |k: usize| -> Vec<String> { h[k]["changed"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect() };
    // (`heating` changed at every step: said once, in `always`)
    assert_eq!(changed(0), ["reading"], "{h:#?}");
    assert_eq!(changed(1), ["target"]);
    assert_eq!(now["always"], json!(["heating", "receive", "view"]));
    assert_eq!(h[2]["step"], "start");
    // while compiling: the set each field is in, waiting for the events, and the value it
    // starts at (its `None` arm)
    let t = b.card("hall", 0, &[("time", "compile")]);
    assert_eq!(t["state"]["kind"], "waits", "{t:#}");
    assert_eq!(t["state"]["waits_for"], json!(["reading", "target"]));
    assert_eq!(row(&t, "target")["t"], "F64 | 20f64", "{t:#}");
    assert_eq!(row(&t, "target")["start"], "20f64");
    assert_eq!(t["time"]["asked"], "compile");
    // one step back
    let back = b.card("hall", 0, &[("time", r#"{"step":1}"#)]);
    assert_eq!(row(&back, "reading")["t"], "20f64", "{back:#}");
    assert_eq!(back["state"]["step"], 1);
}
