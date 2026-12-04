//! The hover card (`POST /api/inspect`): a value as a tree (every field, a value that holds
//! itself `Self`), the steps it is narrowed through (its flow) and who says what of each
//! field, and the program now (its inputs given, its events handed in) or while compiling.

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

/// A value of the card (its tree) on one line.
fn line(v: &Value) -> String {
    if let Some(t) = v["scalar"].as_str() {
        return format!("{t}{}", v["suffix"].as_str().unwrap_or(""));
    }
    if let Some(t) = v["text"].as_str().or(v["set"].as_str()).or(v["named"].as_str()) {
        return t.to_string();
    }
    if v.get("self").is_some() {
        return "Self".into();
    }
    if let Some(fs) = v["struct"].as_array() {
        return format!("{{ {} }}", fs.iter().map(|f| format!("{}: {}", f["name"].as_str().unwrap(), line(&f["value"]))).collect::<Vec<_>>().join(", "));
    }
    if let Some(xs) = v["list"].as_array() {
        return format!("[{}]", xs.iter().map(line).collect::<Vec<_>>().join(", "));
    }
    v.to_string()
}

/// The card's fields as `name: value`, in its order.
fn lines(v: &Value) -> Vec<String> {
    v["value"]["struct"].as_array().unwrap_or_else(|| panic!("{v:#}")).iter().map(|f| format!("{}: {}", f["name"].as_str().unwrap(), line(&f["value"]))).collect()
}

/// The field `key` of the card's value.
fn row<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["value"]["struct"].as_array().unwrap().iter().find(|f| f["name"] == key).unwrap_or_else(|| panic!("no {key} in {:#?} {}", lines(v), v["history"]))
}

/// The value of the field `key`, on one line.
fn val(v: &Value, key: &str) -> String {
    line(&row(v, key)["value"])
}

/// The flow's steps by name, the most general first.
fn steps(v: &Value) -> Vec<String> {
    v["flow"].as_array().unwrap_or_else(|| panic!("{v:#}")).iter().map(|s| s["name"].as_str().unwrap().to_string()).collect()
}

/// What the step `step` of the flow says of `field`.
fn said(v: &Value, step: &str, field: &str) -> Option<String> {
    let st = v["flow"].as_array()?.iter().find(|s| s["name"] == step)?;
    st["said"].as_array()?.iter().find(|x| x["name"] == field).map(|x| x["said"].as_str().unwrap_or("").to_string())
}

const ROOM: &str = "/// A room: its width and height, and the area they make.\nRoom: { w: Int32, h: Int32, area: w * h }";

#[test]
fn every_field_and_its_flow() {
    let mut b = Book::new(&["px: 3", ROOM, "kitchen: Room: { w: 3, h: 4 }"]);
    let k = b.card("kitchen", 0, &[]);
    // every field, flat, in the order a `for` walks them
    assert_eq!(lines(&k), ["area: 12", "h: 4", "w: 3"], "{k:#}");
    assert_eq!(k["state"]["kind"], "known");
    assert_eq!(k["sets"], json!(["Room"]));
    let area = row(&k, "area");
    assert_eq!(area["role"], "computed");
    assert_eq!(area["formula"], "w * h");
    // written in Room, in its cell (the compiler's statement, not a guess by name)
    assert_eq!(area["at"]["struct"], "Room");
    assert_eq!(area["at"]["index"], 1);
    // the flow: Room, then kitchen's own braces; what each says, and which say each field
    assert_eq!(steps(&k), ["Room", "kitchen"], "{k:#}");
    assert_eq!(k["answered_by"], "tooling.graph", "{k:#}");
    assert_eq!(k["flow"][0]["by"], "tooling.graph");
    assert_eq!(said(&k, "Room", "area").as_deref(), Some("w * h"));
    assert_eq!(said(&k, "Room", "w").as_deref(), Some("Int32"));
    assert_eq!(said(&k, "kitchen", "w").as_deref(), Some("3"));
    assert_eq!(row(&k, "w")["said"], json!([0, 1]));
    assert_eq!(row(&k, "area")["said"], json!([0]));
    assert_eq!(k["flow"][1]["place"]["index"], 2, "{k:#}");
    // a field the library writes is among the others, with its own file and line
    let mut t = Book::new(&["t: Html: { template: \"{}\", values: [1] }"]);
    let lib = t.card("t", 0, &[]);
    let html = row(&lib, "html");
    assert_eq!(html["at"]["file"], "prelude/text.graph", "{lib:#}");
    assert_eq!(html["at"]["struct"], "Html");
    assert!(steps(&lib).contains(&"Html".to_string()), "{lib:#}");
    // the doc comment of where it is defined; a definition's fields are their sets
    let room = b.card("Room", 0, &[]);
    assert!(room["doc"].as_str().unwrap().starts_with("A room"), "{room:#}");
    assert_eq!(room["state"]["kind"], "set");
    assert_eq!(val(&room, "h"), "Int32");
    assert_eq!(row(&room, "h")["role"], "input");
    assert_eq!(room["narrowed_by"], json!(["kitchen"]), "{room:#}");
}

/// A value that holds itself (an `EventHandler`'s `states`) is `Self`, not written again; a
/// field nobody narrowed is its set, never `?`; the flow runs from the library's
/// `EventHandler` to the value's own braces.
#[test]
fn a_handler_and_its_history() {
    let mut b = Book::new(&["Push: { id };\nDoor: EventHandler: { event: Init | Push, pushes: events.len };\nfront: Door: { id };"]);
    let v = b.card("front", 0, &[]);
    assert_eq!(val(&v, "states"), "[Self; _]", "{v:#}");
    assert!(!v["value"].to_string().contains("?"), "{v:#}");
    assert!(lines(&v).iter().any(|l| l.starts_with("events: [{ id: Push")), "{:?}", lines(&v));
    assert_eq!(steps(&v), ["EventHandler", "Door", "front"]);
    // a length is the set it is in, by name (below 2^63: `Int64: >= 0`)
    assert_eq!(val(&v, "pushes"), "Int64: >= 0", "{v:#}");
    // the library's step: the compiler's text where the outline has none
    assert!(said(&v, "EventHandler", "states").unwrap().starts_with("[{ ..self"), "{v:#}");
    assert_eq!(said(&v, "Door", "pushes").as_deref(), Some("events.len"));
    // (`events` is the library's alone; the value says what it takes by narrowing `event`)
    assert_eq!(row(&v, "events")["said"], json!([0]));
    assert_eq!(row(&v, "event")["said"], json!([0, 1]));
    // the steps are a merged tree: each with the steps it narrows (the Flow view's edges)
    let narrows = |n: &str| v["flow"].as_array().unwrap().iter().find(|s| s["name"] == n).map(|s| s["narrows"].clone());
    assert_eq!(narrows("front"), Some(json!(["Door"])), "{v:#}");
    assert_eq!(narrows("Door"), Some(json!(["EventHandler"])), "{v:#}");
    assert_eq!(narrows("EventHandler"), Some(json!([])), "{v:#}");
    // given what it took, `states` are the value before each step, each `Self`, opened on demand
    let mut g = Book::new(&["Push: { id };\nDoor: EventHandler: { event: Init | Push, pushes: events.len };\nfront: Door: { events: [Push, Push] };"]);
    let v = g.card("front", 0, &[]);
    assert_eq!(val(&v, "states"), "[Self, Self]", "{v:#}");
    assert_eq!(val(&v, "pushes"), "2");
    let open = g.card("front", 0, &[("open", r#"["states", "states[0]"]"#)]);
    let h1 = &row(&open, "states")["value"]["list"][0];
    let pushes = h1["struct"].as_array().unwrap().iter().find(|f| f["name"] == "pushes").unwrap();
    assert_eq!(line(&pushes["value"]), "1", "{open:#}");
    assert_eq!(line(&h1["struct"].as_array().unwrap().iter().find(|f| f["name"] == "states").unwrap()["value"]), "[Self]");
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
    assert_eq!((val(&v, "cal").as_str(), cal["role"].as_str()), ("Calibration", Some("input")));
    assert_eq!(cal["sets"][0]["definition"], "{ offset: Int, gain: Rational }");
    assert_eq!(row(&v, "volts")["value"]["waits_for"], json!(["cal", "count"]));
}

#[test]
fn lists_long_and_endless() {
    let mut b = Book::new(&["squares: [n * n for n in 0..];\nfirst100: squares[..100];"]);
    let v = b.card("first100", 0, &[("budget", r#"{"lines":300,"width":60,"members":1000}"#)]);
    let all = v["value"]["list"].as_array().unwrap_or_else(|| panic!("{v:#}"));
    assert_eq!(all.len(), 100);
    assert_eq!(line(&all[99]), "9801");
    let e = b.card("squares", 1, &[]);
    assert_eq!(e["value"]["more"], "no end", "{e:#}");
    assert_eq!(e["value"]["list"].as_array().unwrap().len(), 1000);
}

#[test]
fn nested_values_and_opening() {
    let mut b = Book::new(&["deep: { a: { b: { c: { d: 1, e: 2 } } }, xs: [1, 2] }"]);
    let one = b.card("deep", 0, &[("depth", "1")]);
    assert_eq!(row(&one, "a")["value"]["fold"]["fields"], 1, "{one:#}");
    assert_eq!(one["depth"]["shown"], 1);
    let fit = b.card("deep", 0, &[]);
    assert_eq!(fit["depth"]["max"], 4, "{fit:#}");
    assert_eq!(val(&fit, "a"), "{ b: { c: { d: 1, e: 2 } } }");
    // a fold opened alone
    let open = b.card("deep", 0, &[("depth", "1"), ("open", r#"["a"]"#)]);
    assert!(row(&open, "a")["value"]["struct"][0]["value"].get("fold").is_some(), "{open:#}");
    // a path from the name: the value one level in is the card's subject
    let sub = b.card("deep", 0, &[("path", "deep.a.b")]);
    assert_eq!(sub["crumbs"], json!(["deep", "a", "b"]));
    assert_eq!(lines(&sub), ["c: { d: 1, e: 2 }"]);
    let copy = b.card("deep", 0, &[("copy", "true")]);
    assert_eq!(copy["copy"], "{\n    a: { b: { c: { d: 1, e: 2 } } },\n    xs: [1, 2],\n}", "{copy:#}");
}

#[test]
fn a_number_set() {
    let mut b = Book::new(&["n: Int32;\nm: n + 1;"]);
    let v = b.card("Int32", 0, &[]);
    assert_eq!(v["state"]["kind"], "set", "{v:#}");
    assert!(v["flow"].as_array().unwrap().is_empty(), "{v:#}");
    let p = b.card("m", 0, &[]);
    assert_eq!(p["state"]["kind"], "waits", "{p:#}");
    assert_eq!(p["state"]["waits_for"], json!(["n"]));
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
    assert_eq!(val(&now, "target"), "22f64", "{now:#}");
    assert_eq!(val(&now, "reading"), "23f64");
    assert_eq!(val(&now, "heating"), "false");
    // its history: the value itself at each step, not written again (opened: it is deep)
    let opened = b.card("hall", 0, &[("open", r#"["states"]"#)]);
    assert_eq!(val(&opened, "states"), "[Self, Self]", "{opened:#}");
    assert_eq!(steps(&now).first().map(String::as_str), Some("EventHandler"), "{now:#}");
    assert_eq!(steps(&now).last().map(String::as_str), Some("hall"));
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
    assert_eq!(now["always"], json!(["heating", "inner"]));
    assert_eq!(h[2]["step"], "start");
    // while compiling: the set each field is in, waiting for the events, and the value it
    // starts at (its `Init` arm)
    let t = b.card("hall", 0, &[("time", "compile")]);
    assert_eq!(t["state"]["kind"], "waits", "{t:#}");
    // (every field is the card's: what it waits for is its own input, the events it took)
    assert_eq!(t["state"]["waits_for"], json!(["events"]));
    assert_eq!(val(&t, "target"), "F64 | 20f64", "{t:#}");
    assert_eq!(row(&t, "target")["start"], "20f64");
    assert_eq!(t["time"]["asked"], "compile");
    // one step back
    let back = b.card("hall", 0, &[("time", r#"{"step":1}"#)]);
    assert_eq!(val(&back, "reading"), "20f64", "{back:#}");
    assert_eq!(back["state"]["step"], 1);
}

/// The card of a running page once the Inputs pane has given values (`/api/tree`): the page
/// runs on the program as typed, so its events are handed in again to that program, not to
/// one where the topic `alarms` is given a list (which would be no address for `watch_hot`'s
/// alarms: `E-EVENTS`).
#[test]
fn a_running_page_with_inputs_given() {
    let mut b = thermostat();
    let cells = b.cells_json();
    let ran = post(&b.app, &mut b.sid, "/api/notebook", &[("cells", &cells)]);
    let page = ran["results"].as_array().unwrap().iter().find(|r| r["live"] == true).unwrap_or_else(|| panic!("no page: {ran:#}"))["id"].as_str().unwrap().to_string();
    let a = post(&b.app, &mut b.sid, "/api/page_event", &[("cell", &page), ("handle", "SetTarget: { to: hall, celsius: 22f64 }")]);
    assert!(a.get("error").is_none(), "{a:#}");
    let given = json!([["alarms", "[]", "value"], ["limit", "25f64", "value"]]).to_string();
    let started = std::time::Instant::now();
    let r = b.app.handle(&Request { method: "GET".into(), path: "/api/tree".into(), query: format!("given={}", enc(&given)), body: String::new(), session: b.sid.clone(), client: None });
    let took = started.elapsed();
    let t: Value = serde_json::from_str(&r.body).unwrap_or_else(|_| panic!("{}", r.body));
    // well within the worker's 15 s, in the warm worker that ran the notebook: a worker that ran
    // out of its 1 GB and was answered by a second (as before `the_tree_of_an_element_handler…`,
    // graph-compiler `sections`) took twice as long (7.7 s, debug)
    let budget = std::time::Duration::from_secs(if cfg!(debug_assertions) { 12 } else { 4 });
    assert!(t.get("error").is_none() && took < budget, "the Inputs pane's tree job took {took:?}: {t:#}");
    assert!(t["given_src"].as_str().is_some_and(|g| g.contains("alarms")), "the Inputs pane gave alarms a value: {t:#}");
    let now = b.card("hall", 0, &[]);
    assert!(now.get("error").is_none() && now["state"]["kind"] == "now", "{now:#}");
    assert_eq!(val(&now, "target"), "22f64", "{now:#}");
    // the steps, nearest first read back: the program's (`hall`, `Thermostat`), then the
    // library's, the most general (`EventHandler`) last
    // (the rules over an element's field names are steps too: each says what its fields are,
    // `GlobalAttributes: { fields[k: …]: … }`, OPEN_QUESTIONS 159)
    assert_eq!(steps(&now), ["EventHandler", "Html", "PatternAttributes", "GlobalAttributes", "AddedAttributes", "Element", "Div", "Thermostat", "hall"], "{now:#}");
    // while compiling: a set of texts a template writes is the texts it is, never a regex
    let t = b.card("hall", 0, &[("time", "compile")]);
    for f in ["html", "display"] {
        let v = val(&t, f);
        assert!(!v.starts_with("r\"") && (v.starts_with("f\"") || v.starts_with('"') || v == "Str"), "{f}: {v}");
    }
}

