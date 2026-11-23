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

const PROGRAM: &str = r#"Mode: "fast" | "slow" | "off";
tag Red; tag Green; tag Blue;
Color: Red | Green | Blue;
p: {
    name: Str,
    mode: Mode,
    color: Color,
    n: in 0..=9,
    ok: Bool,
    scale: Float64,
    big: Int32 & > 0,
    tags: [Str; <= 3],
    maybe: Int32 | None,
    auto: Int32 | "auto",
    code: Str & r"[A-Z]{3}",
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
        shape("p.mode"),
        json!({ "kind": "values", "values": ["\"fast\"", "\"slow\"", "\"off\""] })
    );
    assert_eq!(
        shape("p.color"),
        json!({ "kind": "values", "values": ["Red", "Green", "Blue"] })
    );
    // a whole number with a few members: one of them
    let n: Vec<String> = (0..=9).map(|k| k.to_string()).collect();
    assert_eq!(shape("p.n"), json!({ "kind": "values", "values": n }));
    assert_eq!(shape("p.ok"), json!({ "kind": "bool" }));
    // a text, typed as itself
    assert_eq!(shape("p.name")["kind"], "str");
    assert_eq!(shape("p.code")["kind"], "str", "a regex is a set of texts");
    assert_eq!(shape("p.code")["set"], "r\"[A-Z]{3}\"");
    // numbers, within their bounds; a float is given as a float
    let scale = shape("p.scale");
    assert_eq!(scale["kind"], "number");
    assert_eq!(scale["whole"], false);
    assert_eq!(scale["float"], "Float64");
    let big = shape("p.big");
    assert_eq!(big["kind"], "number");
    assert_eq!(big["whole"], true);
    assert_eq!(big["min"], "1", "`> 0` starts at 1");
    assert_eq!(big["max"], "2147483647");
    // a list: rows of the member's editor, at most as many as the set allows
    let tags = shape("p.tags");
    assert_eq!(tags["kind"], "list");
    assert_eq!(tags["max"], 3);
    assert_eq!(tags["member"]["kind"], "str");
    // `T | None`, and a choice of an open set and a value: the kind, then its editor
    let maybe = shape("p.maybe");
    assert_eq!(maybe["kind"], "optional");
    assert_eq!(maybe["inner"]["kind"], "number");
    let auto = shape("p.auto");
    assert_eq!(auto["kind"], "either", "{auto}");
    assert_eq!(auto["alts"][0]["label"], "Int32");
    assert_eq!(auto["alts"][0]["shape"]["kind"], "number");
    assert_eq!(auto["alts"][1]["label"], "\"auto\"");
    assert_eq!(
        auto["alts"][1]["shape"],
        json!({ "kind": "values", "values": ["\"auto\""] })
    );
    // a name that is still a set is an input too, with its editor
    assert_eq!(shape("Mode")["kind"], "values");
    assert_eq!(shape("Color")["kind"], "values");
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
        let t = tree(&app, &mut sid, json!([["p.name", typed, "Str"]]));
        assert!(t["refused"].is_null(), "{typed:?}: {}", t["refused"]);
        assert_eq!(value_of(&t, "p.greeting"), greeting, "{typed:?}");
    }
    // a text in a set of texts with a regex: taken when it matches, refused with the
    // compiler's reason when it does not, the last value taken kept
    let t = tree(&app, &mut sid, json!([["p.code", "ABC", "Str"]]));
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(t["inputs"]["p.code"]["given"], "\"ABC\"");
    let t = tree(
        &app,
        &mut sid,
        json!([["p.code", "ABC", "Str"], ["p.code", "abc", "Str"]]),
    );
    let why = t["refused"].as_str().expect("refused");
    assert!(why.starts_with("E-"), "the compiler's words: {why}");
    assert_eq!(t["given"], json!([["p.code", "\"ABC\""]]));
    // a float typed as a number is given as a float
    let t = tree(&app, &mut sid, json!([["p.scale", "2.5", "Float64"]]));
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(value_of(&t, "p.scale"), "2.5.float");
}

#[test]
fn the_values_given_back_are_only_those_given() {
    let app = app();
    let mut sid = session(&app);
    let t = tree(
        &app,
        &mut sid,
        json!([["p.mode", "\"slow\"", "value"], ["p.n", "12", "value"]]),
    );
    // `12` is not in `0..=9`: not taken; the inputs that started at their defaults are not
    // counted as given
    assert!(t["refused"].is_string(), "{t}");
    assert_eq!(t["given"], json!([["p.mode", "\"slow\""]]));
    assert_eq!(t["inputs"]["p.n"]["given"], Value::Null);
    assert_eq!(t["inputs"]["p.n"]["start"], "0");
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
        json!([["p.n", "3", "value"], ["p.n", "4", "value"]]),
    );
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(t["inputs"]["p.n"]["given"], "4");
    assert_eq!(t["given"], json!([["p.n", "4"]]));
    let t = tree(
        &app,
        &mut sid,
        json!([
            ["p.tags", "[\"a\", \"b\"]", "value"],
            ["p.n", "4", "value"],
            ["p.tags", "[\"a\", \"b\", \"c\", \"d\"]", "value"]
        ]),
    );
    assert!(t["refused"].is_string(), "four members where at most three: {t}");
    assert_eq!(t["inputs"]["p.tags"]["given"], "[\"a\", \"b\"]");
    assert_eq!(t["inputs"]["p.n"]["given"], "4");
}
