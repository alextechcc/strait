//! The editor's questions answered by the language's own tools (`tooling.graph`, `tools.rs`):
//! where a word is defined and read, the card's name, doc, sets and definition, what is wrong
//! with the names of the cells and its fixes, the names the cells define, completion; the
//! compiler's answer where the tools have none; and the tools' answers agreeing with the
//! compiler's on the examples.

use graph_web::examples::{example_notebook, EXAMPLES};
use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn app() -> App {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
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

fn cells_json(cells: &[&str]) -> String {
    Value::Array(cells.iter().enumerate().map(|(i, c)| json!({ "id": format!("c{i}"), "code": c })).collect()).to_string()
}

/// The char offset of the middle of the `nth` `word` of `code`.
fn offset(code: &str, word: &str, nth: usize) -> usize {
    let byte = code.match_indices(word).nth(nth).unwrap_or_else(|| panic!("no {word}")).0;
    code[..byte].chars().count() + word.chars().count() / 2
}

/// The notebook run (which makes the session, whose worker keeps the tools' program), then
/// what the page asks after each run.
fn run(app: &App, sid: &mut Option<String>, cells: &[&str]) {
    post(app, sid, "/api/notebook", &[("cells", &cells_json(cells))]);
    post(app, sid, "/api/diagnostics", &[("cells", &cells_json(cells))]);
}

/// Asks a question about a word, after what the page asks after each run (the diagnostics
/// make the tools' file of the text: before, a definition takes the Rust path).
fn ask(app: &App, sid: &mut Option<String>, path: &str, cells: &[&str], cell: usize, word: &str, nth: usize) -> Value {
    run(app, sid, cells);
    let (c, o) = (cell.to_string(), offset(cells[cell], word, nth).to_string());
    post(app, sid, path, &[("cells", &cells_json(cells)), ("cell", &c), ("offset", &o)])
}

#[test]
fn a_definition_and_its_uses_from_the_tools() {
    let app = app();
    let mut sid = None;
    let cells = ["/// A room.\nRoom: { w: Int32, h: Int32, area: w * h };", "kitchen: Room: { w: 3, h: 4 };\nkitchen.area", "big: kitchen.area > 10;"];
    let v = ask(&app, &mut sid, "/api/definition", &cells, 1, "Room", 0);
    assert_eq!(v["answered_by"], "tooling.graph", "{v:#}");
    assert_eq!((v["name"].as_str(), v["kind"].as_str()), (Some("Room"), Some("name")));
    assert_eq!(v["places"][0]["where"], "cell");
    assert_eq!((v["places"][0]["index"].as_u64(), v["places"][0]["line"].as_u64()), (Some(0), Some(1)));
    assert_eq!(v["doc"], "A room.");
    // its uses: where it is written, and where cell 1 reads it
    let uses: Vec<(u64, u64, bool)> = v["uses"].as_array().unwrap().iter().map(|u| (u["index"].as_u64().unwrap(), u["from"].as_u64().unwrap(), u["defines"] == true)).collect();
    assert_eq!(uses, vec![(0, 12, true), (1, 9, false)]);
    // a field read after a name: the field its value has (the question of cell 1 too)
    let f = ask(&app, &mut sid, "/api/definition", &cells, 2, "area", 0);
    assert_eq!(f["answered_by"], "tooling.graph", "{f:#}");
    assert_eq!((f["kind"].as_str(), f["places"][0]["index"].as_u64()), (Some("field"), Some(0)));
    let reads: Vec<u64> = f["uses"].as_array().unwrap().iter().map(|u| u["index"].as_u64().unwrap()).collect();
    assert_eq!(reads, vec![0, 1, 2], "{f:#}");
    // a field of a kind: the compiler's (the Rust path)
    let cells2 = ["xs: [1, 2, 3];", "n: xs.len;"];
    let l = ask(&app, &mut sid, "/api/definition", &cells2, 1, "len", 0);
    assert_eq!(l["answered_by"], "compiler", "{l:#}");
    assert_eq!(l["why"], "no answer");
}

#[test]
fn the_card_says_what_the_tools_card_says() {
    let app = app();
    let mut sid = None;
    let cells = ["Room: { w: Int32, h: Int32, area: w * h };", "/// The kitchen.\nkitchen: Room: { w: 3, h: 4 };"];
    post(&app, &mut sid, "/api/notebook", &[("cells", &cells_json(&cells))]);
    let v = ask(&app, &mut sid, "/api/inspect", &cells, 1, "kitchen", 1);
    assert_eq!(v["answered_by"], "tooling.graph", "{v:#}");
    assert_eq!(v["doc"], "The kitchen.");
    assert_eq!(v["narrows"], json!(["Room"]));
    assert_eq!(v["definition"], "Room: { w: 3, h: 4 }");
    // the value is still the compiler's; its flow the tools' steps, each field as written
    assert!(v["value"]["struct"].as_array().is_some_and(|r| r.len() == 3), "{v:#}");
    let flow: Vec<(&str, &str)> = v["flow"].as_array().unwrap().iter().map(|s| (s["name"].as_str().unwrap(), s["by"].as_str().unwrap())).collect();
    assert_eq!(flow, [("Room", "tooling.graph"), ("kitchen", "tooling.graph")], "{v:#}");
    assert_eq!(v["flow"][0]["said"][2], json!({ "name": "area", "said": "w * h" }));
}

#[test]
fn a_definition_before_the_text_is_read_takes_the_rust_path() {
    let app = app();
    let mut sid = None;
    let cells = ["total: 3;", "twice: total * 2;"];
    let (c, o) = ("1".to_string(), offset(cells[1], "total", 0).to_string());
    let body = [("cells", cells_json(&cells)), ("cell", c), ("offset", o)];
    let body: Vec<(&str, &str)> = body.iter().map(|(k, v)| (*k, v.as_str())).collect();
    post(&app, &mut sid, "/api/notebook", &[("cells", &cells_json(&cells))]);
    let v = post(&app, &mut sid, "/api/definition", &body);
    assert_eq!((v["answered_by"].as_str(), v["why"].as_str()), (Some("compiler"), Some("E-NOT-MADE")), "{v:#}");
    post(&app, &mut sid, "/api/diagnostics", &[("cells", &cells_json(&cells))]);
    let v = post(&app, &mut sid, "/api/definition", &body);
    assert_eq!(v["answered_by"], "tooling.graph", "{v:#}");
    assert_eq!(v["places"][0]["cell"], "c0");
}

#[test]
fn diagnostics_with_their_fixes() {
    let app = app();
    let mut sid = None;
    let cells = ["total: 3;", "twice: totl * 2;\ntotl + 1"];
    let v = post(&app, &mut sid, "/api/diagnostics", &[("cells", &cells_json(&cells))]);
    let ds = v["diagnostics"].as_array().unwrap_or_else(|| panic!("{v:#}"));
    assert_eq!(ds.len(), 2, "{v:#}");
    for (d, line) in ds.iter().zip([0, 1]) {
        assert_eq!((d["code"].as_str(), d["cell"].as_str(), d["line"].as_u64()), (Some("E-NAME"), Some("c1"), Some(line)), "{d:#}");
        assert_eq!(d["fixes"][0]["text"], "total");
    }
    // the first is at `totl` of `twice`
    assert_eq!((ds[0]["from"].as_u64(), ds[0]["to"].as_u64()), (Some(7), Some(11)));
    assert_eq!((ds[0]["fixes"][0]["from"].as_u64(), ds[0]["fixes"][0]["to"].as_u64()), (Some(7), Some(11)));
}

#[test]
fn the_names_of_the_cells_and_completion() {
    let app = app();
    let mut sid = None;
    let cells = ["Room: { w: Int32, h: Int32 };\nkitchen: Room: { w: 3, h: 4 };", "Rooms: [Room; _];\nkit"];
    let v = post(&app, &mut sid, "/api/symbols", &[("cells", &cells_json(&cells))]);
    let names: Vec<(&str, &str)> = v["symbols"].as_array().unwrap().iter().map(|y| (y["name"].as_str().unwrap(), y["cell"].as_str().unwrap())).collect();
    assert_eq!(names, vec![("Room", "c0"), ("kitchen", "c0"), ("Rooms", "c1")], "{v:#}");
    let room = &v["symbols"][0];
    let fields: Vec<&str> = room["fields"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(fields, vec!["w", "h"]);
    // after `kit`: `kitchen`; after `kitchen.`: its fields
    let c = post(&app, &mut sid, "/api/complete_at", &[("cells", &cells_json(&cells)), ("cell", "1"), ("offset", &cells[1].chars().count().to_string())]);
    let offered: Vec<&str> = c["candidates"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(offered, vec!["kitchen"], "{c:#}");
    assert_eq!(c["start"].as_u64(), Some(18));
    let cells2 = ["Room: { w: Int32, h: Int32 };\nkitchen: Room: { w: 3, h: 4 };", "kitchen."];
    let c = post(&app, &mut sid, "/api/complete_at", &[("cells", &cells_json(&cells2)), ("cell", "1"), ("offset", "8")]);
    let offered: Vec<&str> = c["candidates"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(offered, vec!["w", "h"], "{c:#}");
}

/// The words of a cell (not in a comment or a text), each at its middle.
fn words(code: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut before = 0;
    for line in code.split('\n') {
        let cs: Vec<char> = line.chars().collect();
        let (mut i, mut quoted) = (0, false);
        while i < cs.len() {
            if !quoted && cs[i] == '/' && cs.get(i + 1) == Some(&'/') {
                break;
            }
            if cs[i] == '"' {
                quoted = !quoted;
            }
            if !quoted && (cs[i].is_alphabetic() || cs[i] == '_') && (i == 0 || !(cs[i - 1].is_alphanumeric() || cs[i - 1] == '_')) {
                let mut e = i;
                while e < cs.len() && (cs[e].is_alphanumeric() || cs[e] == '_') {
                    e += 1;
                }
                out.push(before + (i + e) / 2);
                i = e;
                continue;
            }
            i += 1;
        }
        before += cs.len() + 1;
    }
    out
}

/// Where the tools answer a word of the tour's examples, they say what the compiler says: its
/// name, its kind, the cell and line of its first place, and (for a name of a cell) every use
/// in the cells.
#[test]
fn the_tools_agree_with_the_compiler_on_the_tour() {
    let app = app();
    let (mut asked, mut by_tools, mut differ) = (0, 0, Vec::new());
    for ex in EXAMPLES.iter().filter(|e| ["hello", "narrowing", "room", "lists", "for", "match", "self", "vec2"].contains(&e.id)) {
        let cells = example_notebook(ex.id).unwrap();
        let codes: Vec<String> = cells.iter().map(|c| if c.markdown { String::new() } else { c.code.clone() }).collect();
        let sent = Value::Array(codes.iter().enumerate().map(|(i, c)| json!({ "id": format!("c{i}"), "code": c })).collect()).to_string();
        let mut sid = None;
        post(&app, &mut sid, "/api/notebook", &[("cells", &sent)]);
        post(&app, &mut sid, "/api/diagnostics", &[("cells", &sent)]);
        for (k, code) in codes.iter().enumerate() {
            for o in words(code) {
                let v = post(&app, &mut sid, "/api/definition", &[("cells", &sent), ("cell", &k.to_string()), ("offset", &o.to_string())]);
                if v["answered_by"] != "tooling.graph" {
                    continue;
                }
                asked += 1;
                by_tools += 1;
                let c = graph_web::definition::definition("", &codes.iter().enumerate().map(|(i, c)| graph_web::notebook::Cell { id: format!("c{i}"), code: c.clone() }).collect::<Vec<_>>(), k, o, &[]);
                let first = |x: &Value| (x["places"][0]["where"].clone(), x["places"][0]["index"].clone(), x["places"][0]["line"].clone());
                let uses = |x: &Value| {
                    let mut u: Vec<(u64, u64)> = x["uses"].as_array().into_iter().flatten().map(|u| (u["index"].as_u64().unwrap_or(0), u["from"].as_u64().unwrap_or(0))).collect();
                    u.sort();
                    u
                };
                // (the compiler's finder takes the set read after `is`, `30 is Adult`, for a
                // name the pattern makes; the evaluator reads it, as the tools do: TODO)
                let after_is = |cell: usize, from: u64| {
                    let cs: Vec<char> = codes[cell].chars().collect();
                    let k = from as usize;
                    k >= 3 && cs[k - 3..k].iter().collect::<String>() == "is "
                };
                let at_word = v["at"]["from"].as_u64().unwrap_or(0);
                if after_is(k, at_word) {
                    continue;
                }
                let uses = |x: &Value| {
                    let mut u = uses(x);
                    u.retain(|(c, f)| !after_is(*c as usize, *f));
                    u
                };
                let same = v["name"] == c["name"] && v["kind"] == c["kind"] && first(&v) == first(&c) && (v["kind"] != "name" || uses(&v) == uses(&c));
                if !same {
                    differ.push(format!("{} cell {k} at {o}: tools {} {} {:?} {:?}; compiler {} {} {:?} {:?}", ex.id, v["name"], v["kind"], first(&v), uses(&v), c["name"], c["kind"], first(&c), uses(&c)));
                }
            }
        }
    }
    eprintln!("{by_tools} answered by the tools; {} differ", differ.len());
    for d in &differ {
        eprintln!("  {d}");
    }
    assert!(asked > 100, "{asked}");
    assert!(differ.is_empty(), "{differ:#?}");
}
