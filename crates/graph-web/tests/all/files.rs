//! The notebooks folder (`files.rs`, `/api/files…`): listed, a notebook opened as cells and
//! saved as `.notebook` text that reads back to the same cells; names outside the folder,
//! links, a file changed on disk and one too large refused. Each test has a folder of its own
//! in the temporary directory, never `~/notebooks`.

use graph_syntax::notebook::{self, Cell};
use graph_web::files::{Notebooks, MAX_NOTEBOOK};
use graph_web::{App, Limits, Request, Response};
use serde_json::{json, Value};
use std::path::PathBuf;

/// A folder of its own for one test, emptied first.
fn folder(test: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("graph-web-files-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn app(dir: &PathBuf) -> App {
    App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web")).with_notebooks(Notebooks::open(dir).unwrap())
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn call(app: &App, sid: &Option<String>, method: &str, path: &str, body: &[(&str, &str)]) -> Response {
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (path.to_string(), String::new()),
    };
    let body = body.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
    app.handle(&Request { method: method.into(), path, query, body, session: sid.clone(), client: None })
}

fn json_of(r: &Response) -> Value {
    serde_json::from_str(&r.body).expect("json")
}

/// A session of the app (made by `/api/reset`, which compiles nothing): a save names one.
fn session(app: &App) -> Option<String> {
    let r = call(app, &None, "POST", "/api/reset", &[]);
    assert!(r.set_session.is_some());
    r.set_session
}

fn cells_json(cells: &[Cell]) -> String {
    json!(cells
        .iter()
        .map(|c| if c.markdown { json!({ "code": c.text, "type": "markdown" }) } else { json!({ "code": c.text }) })
        .collect::<Vec<_>>())
    .to_string()
}

fn save(app: &App, sid: &Option<String>, name: &str, cells: &[Cell], modified: &str, overwrite: bool) -> Response {
    let cells = cells_json(cells);
    let mut body = vec![("name", name), ("cells", cells.as_str()), ("modified", modified)];
    if overwrite {
        body.push(("overwrite", "1"));
    }
    call(app, sid, "POST", "/api/files/save", &body)
}

fn open(app: &App, name: &str) -> Response {
    call(app, &None, "GET", &format!("/api/files/open?name={}", enc(name)), &[])
}

/// The cells `/api/files/open` gives, as `Cell`s.
fn opened_cells(v: &Value) -> Vec<Cell> {
    v["notebook"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Cell { markdown: c["type"] == "markdown", text: c["code"].as_str().unwrap().to_string() })
        .collect()
}

fn code(t: &str) -> Cell {
    Cell { markdown: false, text: t.into() }
}
fn md(t: &str) -> Cell {
    Cell { markdown: true, text: t.into() }
}

#[test]
fn the_folder_is_made_and_lists_only_its_notebooks() {
    let d = folder("list");
    let app = app(&d);
    assert!(d.is_dir(), "the folder is made when it is missing");
    std::fs::write(d.join("a.notebook"), "a: 1\n").unwrap();
    std::fs::write(d.join("b c.notebook"), "//! # B\n").unwrap();
    // none of these is listed: another kind of file, a hidden one, a folder, a link
    std::fs::write(d.join("notes.txt"), "x").unwrap();
    std::fs::write(d.join(".hidden.notebook"), "x").unwrap();
    std::fs::create_dir(d.join("sub.notebook")).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", d.join("link.notebook")).unwrap();
    let r = call(&app, &None, "GET", "/api/files", &[]);
    assert_eq!(r.status, 200, "{}", r.body);
    let v = json_of(&r);
    let mut names: Vec<&str> = v["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["a.notebook", "b c.notebook"]);
    let a = v["files"].as_array().unwrap().iter().find(|f| f["name"] == "a.notebook").unwrap();
    assert_eq!(a["size"], 5);
    assert!(a["modified_ms"].as_u64().unwrap() > 0 && a["modified"].as_str().is_some_and(|m| !m.is_empty()));
    assert_eq!(v["dir"].as_str().unwrap(), d.canonicalize().unwrap().to_str().unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_notebook_opens_as_its_cells_with_the_libraries_it_includes() {
    let d = folder("open");
    let app = app(&d);
    let text = "//! # A trip\n//! How far.\n\ninclude \"units.graph\";\n\n// the legs\nlegs: [3, 4]\n\n:type legs\n";
    std::fs::write(d.join("trip.notebook"), text).unwrap();
    let r = open(&app, "trip.notebook");
    assert_eq!(r.status, 200, "{}", r.body);
    let v = json_of(&r);
    assert_eq!(v["name"], "trip.notebook");
    assert_eq!(opened_cells(&v), notebook::cells(text));
    assert_eq!(v["cells"][0], "//! # A trip\n//! How far.");
    assert!(v["modified"].as_str().is_some_and(|m| !m.is_empty()));
    // the library it includes by name opens as a tab, as an example's does
    let tabs: Vec<&str> = v["tabs"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(tabs.first(), Some(&"units.graph"), "{tabs:?}");
    // one not there
    let r = open(&app, "gone.notebook");
    assert_eq!(r.status, 404);
    assert_eq!(json_of(&r)["code"], "E-FILE-NOT-FOUND");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_saved_notebook_reads_back_to_the_same_cells() {
    let d = folder("roundtrip");
    let app = app(&d);
    let sid = session(&app);
    let cells = vec![
        md("# Rooms\n\nA room has an area.\n\n- w\n- h"),
        code("// a room\nRoom: {\n  w: Int,\n\n  h: Int,\n  area: w * h,\n};"),
        code("kitchen: Room: { w: 3, h: 4 }"),
        md("Then the *hall*."),
        code("hall: Room: { w: 1, h: 9 };\nhall.area"),
        code(":type kitchen.area"),
        code("s: \"a // not a comment\""),
    ];
    // what the page sends may have empty cells and empty lines at a cell's ends: left out
    let mut sent = cells.clone();
    sent.insert(2, code("   "));
    sent[2 + 1].text = format!("\n{}\n\n", sent[3].text);
    let r = save(&app, &sid, "rooms.notebook", &sent, "", false);
    assert_eq!(r.status, 200, "{}", r.body);
    let v = json_of(&r);
    assert_eq!(v["ok"], true);
    let on_disk = std::fs::read_to_string(d.join("rooms.notebook")).unwrap();
    // the file is the examples' writer's, and reads back to the cells
    assert_eq!(on_disk, notebook::text(&cells));
    assert_eq!(notebook::cells(&on_disk), cells);
    let back = json_of(&open(&app, "rooms.notebook"));
    assert_eq!(opened_cells(&back), cells);
    assert_eq!(back["modified"], v["modified"], "the version saved is the version opened");
    // saved again over the version it has: no question
    let r = save(&app, &sid, "rooms.notebook", &cells[..2], v["modified"].as_str().unwrap(), false);
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(opened_cells(&json_of(&open(&app, "rooms.notebook"))), cells[..2]);
    // no temporary file is left
    let left: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(left, ["rooms.notebook"]);
    // the example notebooks are read by the same reader: each reads back from what it writes
    for ex in graph_web::examples::EXAMPLES {
        let cs = notebook::cells(ex.source);
        assert_eq!(notebook::cells(&notebook::text(&cs)), cs, "{}", ex.id);
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn names_outside_the_folder_are_refused() {
    let d = folder("names");
    let app = app(&d);
    let sid = session(&app);
    std::fs::write(d.join("x.notebook"), "x: 1\n").unwrap();
    for bad in ["../x.notebook", "a/b.notebook", "x.txt", ".x.notebook", "..", "", "/etc/passwd", "a\\b.notebook", "x.notebook/"] {
        let r = save(&app, &sid, bad, &[code("a: 1")], "", true);
        assert_eq!(r.status, 400, "{bad:?}: {}", r.body);
        let v = json_of(&r);
        assert_eq!(v["code"], "E-FILE-REFUSED", "{bad:?}");
        assert!(v["error"].as_str().unwrap().contains(".notebook"), "{v}");
        let r = open(&app, bad);
        assert_eq!(r.status, 400, "{bad:?}: {}", r.body);
    }
    assert!(!d.parent().unwrap().join("x.notebook").exists(), "nothing is written outside the folder");
    // a link in the folder is neither read nor written through
    let outside = folder("names-outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("t.notebook"), "secret: 1\n").unwrap();
    std::os::unix::fs::symlink(outside.join("t.notebook"), d.join("l.notebook")).unwrap();
    let r = open(&app, "l.notebook");
    assert_eq!(r.status, 400, "{}", r.body);
    assert!(!r.body.contains("secret"));
    let r = save(&app, &sid, "l.notebook", &[code("a: 1")], "", true);
    assert_eq!(r.status, 400, "{}", r.body);
    assert_eq!(std::fs::read_to_string(outside.join("t.notebook")).unwrap(), "secret: 1\n");
    // a save names a session the server keeps (a page of another site sends no cookie)
    let r = save(&app, &None, "new.notebook", &[code("a: 1")], "", false);
    assert_eq!(r.status, 403, "{}", r.body);
    assert_eq!(json_of(&r)["code"], "E-NO-SESSION");
    let r = save(&app, &Some("made-up".into()), "new.notebook", &[code("a: 1")], "", false);
    assert_eq!(r.status, 403, "{}", r.body);
    assert!(!d.join("new.notebook").exists());
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn a_file_changed_on_disk_is_not_overwritten_unless_asked() {
    let d = folder("changed");
    let app = app(&d);
    let sid = session(&app);
    let r = save(&app, &sid, "n.notebook", &[code("a: 1")], "", false);
    assert_eq!(r.status, 200, "{}", r.body);
    let opened = json_of(&r)["modified"].as_str().unwrap().to_string();
    // another editor writes it
    std::fs::write(d.join("n.notebook"), "a: 2\nb: 3\n").unwrap();
    let r = save(&app, &sid, "n.notebook", &[code("a: 10")], &opened, false);
    assert_eq!(r.status, 409, "{}", r.body);
    let v = json_of(&r);
    assert_eq!(v["error"], "changed on disk since it was opened");
    assert_eq!(v["conflict"], "changed");
    assert_ne!(v["modified"], json!(opened));
    assert_eq!(std::fs::read_to_string(d.join("n.notebook")).unwrap(), "a: 2\nb: 3\n", "left as the other editor wrote it");
    // overwrite, when asked
    let r = save(&app, &sid, "n.notebook", &[code("a: 10")], &opened, true);
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(std::fs::read_to_string(d.join("n.notebook")).unwrap(), "a: 10\n");
    // a new name that is taken asks too (Save as… over a file not opened)
    let r = save(&app, &sid, "n.notebook", &[code("z: 0")], "", false);
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(json_of(&r)["conflict"], "exists");
    assert_eq!(std::fs::read_to_string(d.join("n.notebook")).unwrap(), "a: 10\n");
    // a file opened and then deleted on disk is written again
    std::fs::remove_file(d.join("n.notebook")).unwrap();
    let r = save(&app, &sid, "n.notebook", &[code("a: 11")], &opened, false);
    assert_eq!(r.status, 200, "{}", r.body);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_notebook_too_large_is_neither_saved_nor_opened() {
    let d = folder("large");
    let app = app(&d);
    let sid = session(&app);
    let big = format!("s: \"{}\"", "x".repeat(MAX_NOTEBOOK));
    let r = save(&app, &sid, "big.notebook", &[code(&big)], "", false);
    assert_eq!(r.status, 413, "{}", &r.body[..r.body.len().min(300)]);
    assert_eq!(json_of(&r)["code"], "E-FILE-TOO-LARGE");
    assert!(!d.join("big.notebook").exists());
    std::fs::write(d.join("big.notebook"), &big).unwrap();
    let r = open(&app, "big.notebook");
    assert_eq!(r.status, 413, "{}", &r.body[..r.body.len().min(300)]);
    // (one just under the limit is fine)
    let fits = format!("s: \"{}\"", "x".repeat(MAX_NOTEBOOK - 100));
    let r = save(&app, &sid, "fits.notebook", &[code(&fits)], "", false);
    assert_eq!(r.status, 200, "{}", &r.body[..r.body.len().min(300)]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn without_a_folder_the_routes_say_so() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let r = call(&app, &None, "GET", "/api/files", &[]);
    assert_eq!(r.status, 404);
    assert_eq!(json_of(&r)["code"], "E-NO-FOLDER");
}
