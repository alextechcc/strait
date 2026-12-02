//! The Runner panel's back end: `/api/flow` (each input with its whole set, the editor that
//! set gives, its current choices and the refusal of a value at its exact place; each struct
//! Rust runs with what it takes, gives and reads) and `/api/runner`'s kinds (`kind=`,
//! `cells`, a Custom cell whose generated base changed).

use graph_web::{App, Limits, Request, RunnerLimits};
use serde_json::{json, Value};
use std::time::Duration;

fn app() -> App {
    App::with_worker(Limits { timeout: Duration::from_secs(60), ..Limits::default() }, env!("CARGO_BIN_EXE_graph-web")).with_runner_dir(
        concat!(env!("CARGO_TARGET_TMPDIR"), "/runner"),
        RunnerLimits { run: Duration::from_secs(2), ..Default::default() },
    )
}


fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn req(app: &App, sid: &mut Option<String>, method: &str, path: &str, body: &str) -> Value {
    let r = app.handle(&Request { method: method.into(), path: path.into(), query: String::new(), body: body.into(), session: sid.clone(), client: None });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    assert_eq!(r.status, 200, "{}", r.body);
    serde_json::from_str(&r.body).expect("json")
}

fn notebook(app: &App, program: &str) -> Option<String> {
    let mut sid = None;
    let cells = json!([{ "id": "a", "code": program }]).to_string();
    let r = req(app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
    assert_eq!(r["results"][0]["error"], false, "{r}");
    sid
}

fn post(app: &App, sid: &mut Option<String>, path: &str, fields: &[(&str, &str)]) -> Value {
    let body: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
    req(app, sid, "POST", path, &body.join("&"))
}

fn flow(app: &App, sid: &mut Option<String>, given: Value) -> Value {
    let f = post(app, sid, "/api/flow", &[("given", &given.to_string())]);
    assert!(f["error"].is_null(), "{f}");
    f
}

fn input<'a>(f: &'a Value, name: &str) -> &'a Value {
    f["inputs"].as_array().unwrap().iter().find(|i| i["path"] == name).unwrap_or_else(|| panic!("no input {name}: {f}"))
}

/// The field of a struct editor by name.
fn field<'a>(ui: &'a Value, name: &str) -> &'a Value {
    &ui["fields"].as_array().unwrap().iter().find(|f| f[0] == name).unwrap_or_else(|| panic!("no field {name}: {ui}"))[1]
}

/// A choice said with another input (`author: in users`) is a pick of that input's members
/// as they are now; a value not among them is refused at its place, `comments[1].author`.
#[test]
fn a_choice_said_with_another_input_lists_its_members_now() {
    let app = app();
    let program = "users: [Str; _];\ncomments: [{ author: in users, words: Str }; _];\ncount: comments.len;\n";
    let mut sid = notebook(&app, program);
    // before the users are given, the author is a text (a member of a list of texts)
    let f = flow(&app, &mut sid, json!([]));
    let author = field(&input(&f, "comments")["ui"]["item"], "author").clone();
    assert_eq!((author["from"].clone(), author["kind"].as_str()), (json!(["users"]), Some("str")), "{author}");
    let f = flow(&app, &mut sid, json!([["users", ["ann", "bo"], "ui"], ["comments", [{ "author": "ann", "words": "hi" }, { "author": "cy", "words": "yo" }], "ui"]]));
    let c = input(&f, "comments");
    assert_eq!(c["set"], "[{ author: in users, words: Str }; _]", "the set as written: {c}");
    assert_eq!(c["from"], json!(["users"]));
    assert_eq!(c["options"]["[].author"], json!(["ann", "bo"]));
    let author = field(&c["ui"]["item"], "author");
    assert_eq!(author["kind"], "oneof", "{author}");
    assert_eq!(author["values"], json!(["ann", "bo"]));
    assert_eq!(author["from"], json!(["users"]));
    assert!(c["ui"]["checked"].is_null(), "a list of plain structs is all shown: {c}");
    assert_eq!(c["refusal"]["path"], "comments[1].author", "{c}");
    assert!(c["refusal"]["why"].as_str().unwrap().contains("\"cy\""), "{c}");
    // the value taken stays the last one in the set (none yet)
    assert!(c["value"].is_null(), "{c}");
    // with the users changed, the choices follow
    let f = flow(&app, &mut sid, json!([["users", ["ann", "bo", "cy"], "ui"], ["comments", [{ "author": "cy", "words": "yo" }], "ui"]]));
    let c = input(&f, "comments");
    assert_eq!(c["options"]["[].author"], json!(["ann", "bo", "cy"]));
    assert!(c["refusal"].is_null(), "{c}");
    assert_eq!(c["value"], json!([[{ "author": "cy", "words": "yo" }]]));
}

/// "Every comment has the same user", said with another input: each row's user is decided
/// by `author`, shown and not edited, and what the page sends for it is not used. Rows sent
/// without it get it from the program: `:` narrows each member of the list (book: "`:`
/// works position by position"), so nothing is written back into them.
#[test]
fn a_part_another_input_decides_is_shown_not_edited() {
    let app = app();
    let program = "author: Int;\ncomments: [{ user: author, text: Str }; _];\ncount: comments.len;\nusers: [c.user for c in comments];\n";
    let mut sid = notebook(&app, program);
    let rows = json!([["author", 3, "ui"], ["comments", [{ "text": "a" }, { "text": "b" }], "ui"]]);
    let sent = json!([["author", 3, "ui"], ["comments", [{ "user": 3, "text": "a" }, { "user": 4, "text": "b" }], "ui"]]);
    for given in [json!([]), rows.clone(), sent] {
        let f = flow(&app, &mut sid, given.clone());
        assert_eq!(input(&f, "author")["ui"]["kind"], "int");
        let c = input(&f, "comments");
        let user = field(&c["ui"]["item"], "user");
        assert_eq!(user["decided_by"], "author", "{given}: {c}");
        assert!(c["refusal"].is_null(), "{given}: {c}");
    }
    // the rows sent without `user` are taken as they are: the program gives each its `user`
    // (`users` reads it), nothing is written back into them
    let f = flow(&app, &mut sid, rows);
    let c = input(&f, "comments");
    assert!(c["refusal"].is_null(), "{c}");
    assert_eq!(c["value"], json!([[{ "text": "a" }, { "text": "b" }]]), "{c}");
}

/// A condition no widget shows (`% 2 == 0`) is kept: the editor is marked `checked` with the
/// set, and a value outside it is refused with the language's reason. A set the widget shows
/// all of (`> 0`, a regex, a list of at most four of a struct) is not marked.
#[test]
fn what_a_widget_cannot_show_is_checked_live() {
    let app = app();
    let program = "even: Int32: % 2 == 0;\nnum: Int32: > 0;\ncode: Str: r\"[A-Z]{3}\";\nItem: { name: Str, qty: Int32: >= 1 };\nitems: [Item; <= 4];\nhalf: even / 2;\nwho: { num, code, items, n: items.len };\n";
    let mut sid = notebook(&app, program);
    let f = flow(&app, &mut sid, json!([["even", 3, "ui"]]));
    let even = input(&f, "even");
    assert!(even["ui"]["checked"].as_str().unwrap().contains("% 2 == 0"), "{even}");
    assert_eq!(even["refusal"]["path"], "even", "{even}");
    assert!(even["value"].is_null());
    let num = input(&f, "num");
    assert!(num["ui"]["checked"].is_null(), "{num}");
    assert_eq!(num["ui"]["min"], "1");
    let code = input(&f, "code");
    assert!(code["ui"]["checked"].is_null(), "{code}");
    assert_eq!(code["ui"]["pattern"], "[A-Z]{3}");
    let items = input(&f, "items");
    assert_eq!(items["ui"]["max"], 4);
    assert!(items["ui"]["checked"].is_null() && items["ui"]["item"]["checked"].is_null(), "{items}");
    // an item with no `qty` of at least one is refused at that place
    let f = flow(&app, &mut sid, json!([["items", [{ "name": "a", "qty": 2 }, { "name": "b", "qty": 0 }], "ui"]]));
    let items = input(&f, "items");
    assert_eq!(items["refusal"]["path"], "items[1].qty", "{items}");
}

/// A named set used in the set of lists a map is made from (`[[UserId, UserName]; _]`) is a
/// set, not an input: the users are a map from it, and `selected: UserId` is a `UserId`.
/// (The name looked up is not called `name`: a name of the file is read in the walk's
/// pattern `[id, name]`, book/src/data/taking-apart.md.)
#[test]
fn a_set_a_map_is_made_from_is_no_input() {
    let app = app();
    let program = "UserId: Str: r\"u[0-9]+\";\nUserName: Str: != \"\";\nusers: { who: name for [who, name] in [[UserId, UserName]; _] }: {};\nselected: UserId;\ncomments: [{ author: UserId, words: Str }; _];\nshown: (get: { from: users, at: selected }).value;\nk: comments.len;\n";
    let mut sid = notebook(&app, program);
    let f = flow(&app, &mut sid, json!([]));
    let paths: Vec<&str> = f["inputs"].as_array().unwrap().iter().filter_map(|i| i["path"].as_str()).collect();
    assert!(!paths.contains(&"UserId") && !paths.contains(&"UserName"), "{paths:?}");
    assert_eq!(input(&f, "users")["ui"]["kind"], "map");
    assert_eq!(input(&f, "users")["ui"]["key"]["pattern"], "u[0-9]+");
    assert_eq!(input(&f, "selected")["ui"]["pattern"], "u[0-9]+");
    assert_eq!(field(&input(&f, "comments")["ui"]["item"], "author")["pattern"], "u[0-9]+");
}

/// A pick of one of the ids a map has now (`selected: in [who for who: _ in users]`, the
/// reactive page's): before the users are given it is typed as an id; once they are, a
/// dropdown of their ids that follows them; an id no longer among them is refused, not changed.
#[test]
fn a_pick_of_the_names_a_map_has_now_follows_the_map() {
    let app = app();
    let program = "UserId: Str: r\"u[0-9]+\";\nusers: { who: name for [who, name] in [[UserId, Str]; _] }: {};\n\
                   selected: in [who for who: _ in users];\ncomments: [{ author: in [who for who: _ in users], words: Str }; _];\n\
                   shown: (get: { from: users, at: selected }).value;\ncount: comments.len;\n";
    let mut sid = notebook(&app, program);
    let f = flow(&app, &mut sid, json!([]));
    let sel = input(&f, "selected");
    assert_eq!(sel["from"], json!(["users"]), "{sel}");
    // until the users are given: a text box of the ids' pattern, no choices yet
    assert_eq!((sel["ui"]["kind"].as_str(), sel["ui"]["pattern"].as_str()), (Some("str"), Some("u[0-9]+")), "{sel}");
    assert!(sel["options"][""].is_null(), "{sel}");
    let users = |names: &[(&str, &str)]| json!(names.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>());
    let given = |us: Value, selected: &str| json!([["users", us, "ui"], ["selected", selected, "ui"], ["comments", [{ "author": "u1", "words": "hi" }], "ui"]]);
    let f = flow(&app, &mut sid, given(users(&[("u1", "Ann"), ("u2", "Bo")]), "u2"));
    let sel = input(&f, "selected");
    assert_eq!(sel["options"][""], json!(["u1", "u2"]), "{sel}");
    assert!(sel["refusal"].is_null(), "{sel}");
    assert_eq!(sel["value"], json!(["u2"]), "{sel}");
    let c = input(&f, "comments");
    assert_eq!(c["options"]["[].author"], json!(["u1", "u2"]), "{c}");
    // a user added: the choices follow
    let f = flow(&app, &mut sid, given(users(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]), "u3"));
    let sel = input(&f, "selected");
    assert_eq!(sel["options"][""], json!(["u1", "u2", "u3"]), "{sel}");
    assert_eq!(sel["value"], json!(["u3"]), "{sel}");
    // the user taken away: `u3` is refused where it is, naming the id and the ids there are
    let f = flow(&app, &mut sid, given(users(&[("u1", "Ann"), ("u2", "Bo")]), "u3"));
    let sel = input(&f, "selected");
    assert_eq!(sel["options"][""], json!(["u1", "u2"]), "{sel}");
    let why = sel["refusal"]["why"].as_str().unwrap_or_else(|| panic!("refused: {sel}"));
    // (the set as it is now: the ids there are)
    assert!(why.contains("`\"u3\"` is not in `\"u1\" | \"u2\"`"), "{why}");
}

/// A name in a hole of `f"…"` is read: it is an input (the holes are the values given to
/// `format`), at the top and in an export's field.
#[test]
fn a_name_in_a_texts_hole_is_read() {
    let app = app();
    let mut sid = notebook(&app, "code: Str;\nnum: Int32;\nl: f\"{code}!\";\nO: { s: f\"#{num}\" }; O.build.visible: true;\n");
    let f = flow(&app, &mut sid, json!([]));
    assert_eq!(input(&f, "code")["ui"]["kind"], "str");
    assert_eq!(f["exports"][0]["inputs"], json!(["num"]), "{}", f["exports"]);
}

/// An export reading a window and a number: each output says which inputs it reads.
#[test]
fn what_each_output_reads() {
    let app = app();
    let program = "samples: [UInt16; <= 8];\navg: F64;\nlast: F64;\nSmooth: {\n    avg,\n    last,\n    p: samples.sum.f64 / samples.len.f64,\n    smooth: avg + (p - avg) * 0.25,\n    rate: p - last,\n}; Smooth.build.visible: true;\n";
    let mut sid = notebook(&app, program);
    let f = flow(&app, &mut sid, json!([]));
    assert_eq!(input(&f, "samples")["ui"]["max"], 8);
    let m = f["structs"].as_array().unwrap().iter().find(|s| s["name"] == "Smooth").expect("Smooth");
    let reads = &m["reads"];
    let smooth: Vec<&str> = reads["smooth"].as_array().unwrap_or_else(|| panic!("{m}")).iter().filter_map(Value::as_str).collect();
    assert!(smooth.contains(&"samples") && smooth.contains(&"avg"), "{reads}");
    let rate: Vec<&str> = reads["rate"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(rate.contains(&"last") && !rate.contains(&"avg"), "{reads}");
    let outs: Vec<&str> = m["outputs"].as_array().unwrap().iter().filter_map(|o| o["path"].as_str()).collect();
    for o in ["p", "smooth", "rate"] {
        assert!(outs.contains(&o), "{o}: {outs:?}");
    }
}

/// What the program exports (the Application tab): each export by its own `export` line, in
/// the program's order, with the fields it lists and the inputs it reads; a struct the runner exports for itself,
/// or one a library exports, is none of them.
#[test]
fn the_flow_names_what_the_program_exports() {
    let app = app();
    let mut sid = notebook(&app, "n: Int32;\nm: Int32;\nk: Int32;\nfoo: { a: n * 2 };\nOut: { m, a: foo.a, b: m - 1 }; Out.build.visible: true;\nq: { k, twice: k * 2 };\n");
    let f = flow(&app, &mut sid, json!([]));
    // its inputs: those it lists (`m`), and those its fields read (`n`, through `foo.a`)
    assert_eq!(f["exports"], json!([{ "name": "Out", "fields": ["a", "b", "m"], "inputs": ["n", "m"] }]), "{}", f["exports"]);
    // a program with no `export` line exports nothing
    let mut sid = notebook(&app, "n: Int32;\nq: { n, twice: n * 2 };\n");
    let f = flow(&app, &mut sid, json!([]));
    assert_eq!(f["exports"], json!([]), "{}", f["exports"]);
}

/// The Application tab's questions (`asks`, each output of an export) are answered with the
/// notebook and with `/api/tree`, as results of their own, and are no cells of the notebook.
#[test]
fn the_application_tabs_questions_are_answered_apart_from_the_cells() {
    let app = app();
    let mut sid = None;
    let cells = json!([{ "id": "a", "code": "n: Int32;\nOut: { n, twice: n * 2, hi: \"hi\" }; Out.build.visible: true;\n" }]).to_string();
    let asks = json!([["app:Out.twice", "Out.twice"], ["app:Out.hi", "Out.hi"], ["cell", "Out.twice"], ["app:bad", "Out.twice + 1"]]).to_string();
    let r = req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}&asks={}", enc(&cells), enc(&asks)));
    assert_eq!(r["cells"].as_array().unwrap().len(), 1, "{r}");
    let ids: Vec<&str> = r["results"].as_array().unwrap().iter().filter_map(|x| x["id"].as_str()).collect();
    assert_eq!(ids, ["a", "app:Out.twice", "app:Out.hi"], "only questions with an `app:` id, each a path of names");
    let hi = r["results"].as_array().unwrap().iter().find(|x| x["id"] == "app:Out.hi").unwrap();
    assert_eq!(hi["output"], "\"hi\"", "{hi}");
    let given = json!([["n", "21", "value"]]).to_string();
    let t = req(&app, &mut sid, "GET", "/api/tree", "");
    assert!(t["results"].as_array().is_none_or(|a| a.iter().all(|x| !x["id"].as_str().unwrap_or("").starts_with("app:"))), "asked nothing, nothing answered");
    let r = app.handle(&Request { method: "GET".into(), path: "/api/tree".into(), query: format!("given={}&asks={}", enc(&given), enc(&asks)), body: String::new(), session: sid.clone(), client: None });
    let t: Value = serde_json::from_str(&r.body).unwrap();
    let twice = t["results"].as_array().unwrap().iter().find(|x| x["id"] == "app:Out.twice").unwrap_or_else(|| panic!("{t}"));
    assert_eq!(twice["output"], "42", "{twice}");
}

const COUNTER: &str = "Count: 0..=999;\nInc: id;\nReset: id;\nstep: { was: Count, message: Inc | Reset,\n    now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };\nstep.build.visible: true;\n";

/// A program on events (DESIGN_EVENTS.md): a thing that handles its `Add`s, a topic Rust
/// hands readings into, a thing that watches a value (`Changed`) and sends to a topic of the
/// program's own.
const ON_EVENTS: &str = "Add: { id, n: Int32 };\nAcc: EventHandler: { events: [Add; _], total: events.len };\nacc: Acc: { id };\nReading: { id, value: Int32 };\nkitchen: [Reading; _];\nMoved: { id, old: _, new: _ };\nmoves: [Moved; _];\nlook: EventHandler: { id, send: match event { c: Changed: { of: acc.total } => Moved: { to: moves, old: c.old, new: c.new }, _ => None } };\n";

/// The Events pane's kinds come from the runtime's inputs: each kind with the input it goes
/// into first (its `to`), and the kinds only the program sends to itself told apart.
#[test]
fn the_events_pane_lists_each_input_with_the_kinds_it_takes() {
    let app = app();
    let mut sid = notebook(&app, ON_EVENTS);
    let f = flow(&app, &mut sid, json!([]));
    let kinds = f["events"]["kinds"].as_array().unwrap_or_else(|| panic!("{f}"));
    let kind = |n: &str| kinds.iter().find(|k| k["name"] == n).unwrap_or_else(|| panic!("no kind {n}: {f}"));
    assert_eq!(kind("Add")["start"]["to"], "acc", "{f}");
    assert_eq!(kind("Reading")["start"]["to"], "kitchen", "{f}");
    assert_eq!(kind("Moved")["start"]["to"], "moves", "{f}");
    assert_eq!((kind("Add")["inside"].as_bool(), kind("Reading")["inside"].as_bool(), kind("Moved")["inside"].as_bool()), (Some(false), Some(false), Some(true)), "{f}");
    let to: Vec<&str> = f["events"]["to"]["variants"].as_array().unwrap().iter().filter_map(|v| v[0].as_str()).collect();
    for i in ["acc", "kitchen", "moves"] {
        assert!(to.contains(&i), "{to:?}");
    }
    // a plain program takes no event
    let mut sid = notebook(&app, COUNTER);
    let f = flow(&app, &mut sid, json!([]));
    assert_eq!(f["events"]["kinds"], json!([]), "{f}");
}

/// `/api/runner` names every kind with whether it fits, picks the first that fits, and
/// gives the plain cell and each fitting kind's; a kind that does not fit says why. A page is
/// a program on events like any other: there is no Page kind.
#[test]
fn the_runner_says_which_kinds_fit() {
    let app = app();
    // (a thing that handles its `Add`s)
    let mut sid = notebook(&app, "Add: { id, n: Int32 };\nTotal: EventHandler: { events: [Add; _], count: events.len };\ntotal: Total: { id };\n");
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0")]);
    assert_eq!(r["choice"], "auto");
    assert_eq!(r["kind"], "Events", "{r}");
    let fits: Vec<(&str, bool)> = r["kinds"].as_array().unwrap().iter().map(|k| (k["kind"].as_str().unwrap(), k["fits"] == true)).collect();
    assert_eq!(fits, [("Events", true), ("Sources", false)]);
    assert!(r["cell"].as_str().unwrap().contains("program.handle(event, &mut |o| sent.push(o))"), "{r}");
}

/// A struct with no input or topic: no kind fits, the plain cell runs it.
#[test]
fn a_plain_struct_fits_no_kind_of_runner() {
    let app = app();
    let mut sid = notebook(&app, COUNTER);
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0")]);
    assert!(r["kind"].is_null(), "{r}");
    let fits: Vec<(&str, bool)> = r["kinds"].as_array().unwrap().iter().map(|k| (k["kind"].as_str().unwrap(), k["fits"] == true)).collect();
    assert_eq!(fits, [("Events", false), ("Sources", false)]);
    let plain = r["plain"].as_str().unwrap();
    assert!(plain.contains("pub struct App {") && plain.contains("g.update(|i| {"), "{r}");
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0"), ("kind", "Events")]);
    assert!(r["note"].as_str().unwrap().contains("Events does not fit"), "{r}");
    assert!(r["kind"].is_null(), "a kind that does not fit runs the plain cell: {r}");
}

/// A Custom cell is never touched when the program changes; the answer says the generated
/// cell it was made from changed, with the change. Picking a kind puts it aside, and
/// `kind=custom` brings it back.
#[test]
fn a_custom_cell_says_when_its_generated_base_changed() {
    let app = app();
    let mut sid = notebook(&app, COUNTER);
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0")]);
    let mine = format!("{}\n// mine\n", r["cell"].as_str().unwrap());
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0"), ("cell", &mine)]);
    assert_eq!((r["kind"].as_str(), r["default"].as_bool(), r["base_changed"].as_bool()), (Some("custom"), Some(false), Some(false)));
    // the program exports one more struct, which the generated cell runs too
    let more = format!("{COUNTER}twice: {{ n: Int32, m: n * 2 }};\ntwice.build.visible: true;\n");
    let cells = json!([{ "id": "a", "code": more }]).to_string();
    req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells)));
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0")]);
    assert_eq!(r["cell"], mine.as_str(), "the Custom text is kept");
    assert_eq!(r["base_changed"], true, "{r}");
    let diff: Vec<&str> = r["diff"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(diff.iter().any(|l| l.starts_with('+') && l.contains("n: i32")), "{diff:?}");
    // picking a kind puts the Custom cell aside; `custom` brings it back
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0"), ("kind", "auto")]);
    assert_eq!((r["default"].as_bool(), r["custom_saved"].as_bool()), (Some(true), Some(true)));
    let r = post(&app, &mut sid, "/api/runner", &[("build", "0"), ("kind", "custom")]);
    assert_eq!(r["cell"], mine.as_str());
}

/// A name the program narrows something with is a set, not an input, though a field is
/// given it whole: `Count` of the counter narrows `now`, so `was: Count` narrows `was` (any
/// `Count`), and `Count` has no control (giving it a value would narrow the set itself). A
/// name that narrows a field of a value the program reads, and is used as no set, is an
/// input (`{ qty: amount }`, with `order.twice` read).
#[test]
fn a_set_given_to_a_field_is_no_input() {
    let app = app();
    let mut sid = notebook(&app, COUNTER);
    let f = flow(&app, &mut sid, json!([]));
    assert!(f["inputs"].as_array().unwrap().iter().all(|i| i["path"] != "Count"), "{f}");
    let mut sid = notebook(&app, "amount: Int32;\norder: { qty: amount, twice: qty * 2 };\ntotal: order.twice;\n");
    let f = flow(&app, &mut sid, json!([]));
    assert_eq!(input(&f, "amount")["ui"]["kind"], "int", "{f}");
}

/// A struct's own field that `run` takes (the Messages runner's `was`) has its set as the
/// program says it, and that set's editor (a number from 0 to 999), not its Rust type's.
#[test]
fn a_structs_own_field_has_its_sets_editor() {
    let app = app();
    let mut sid = notebook(&app, COUNTER);
    let f = flow(&app, &mut sid, json!([]));
    let step = f["structs"].as_array().unwrap().iter().find(|s| s["name"] == "step").unwrap_or_else(|| panic!("{f}"));
    let was = step["inputs"].as_array().unwrap().iter().find(|x| x["path"] == "was").unwrap_or_else(|| panic!("{step}"));
    assert!(was["input"].is_null(), "{was}");
    assert_eq!(was["set"], "Count", "{was}");
    assert_eq!((was["ui"]["kind"].as_str(), was["ui"]["min"].as_str(), was["ui"]["max"].as_str()), (Some("int"), Some("0"), Some("999")), "{was}");
    assert!(was["ui"]["checked"].is_null(), "the widget keeps all of it: {was}");
    assert_eq!(was["start"], json!([0]), "{was}");
}

/// A struct's field Rust is given that is an input of the program is that input: written as
/// the program's name (`{ n }`, which is `n: ^n`; `{ other: m }`), in a struct the export reads
/// (`page.n` of `Out: { t: page.twice }` is `n`). It is no input of its own: the struct names
/// the program's input it is, and the program's input is given to it. A field the struct says
/// a set for (`was: Int32`) is its own.
#[test]
fn a_field_written_as_a_name_of_the_program_is_that_input() {
    let app = app();
    let mut sid = notebook(&app, "n: Int32;\nm: Int32;\npage: { n, other: m, twice: n * 2 + other };\nOut: { t: page.twice }; Out.build.visible: true;\nstep: { was: Int32, now: was + 1 };\nstep.build.visible: true;\n");
    let f = flow(&app, &mut sid, json!([]));
    let s = |name: &str| f["structs"].as_array().unwrap().iter().find(|s| s["name"] == name).unwrap_or_else(|| panic!("no struct {name}: {}", f["structs"])).clone();
    let out = s("Out");
    let ins: Vec<(String, Value)> = out["inputs"].as_array().unwrap().iter().map(|x| (x["path"].as_str().unwrap().to_string(), x["input"].clone())).collect();
    assert!(!ins.is_empty(), "{out}");
    for (path, input) in &ins {
        let want = match path.as_str() {
            "page.n" | "n" => "n",
            "page.other" | "m" => "m",
            other => panic!("Out takes {other}: {out}"),
        };
        assert_eq!(*input, json!(want), "{path}: {out}");
    }
    // no field of a struct is an input of its own beside the program's
    assert!(out["inputs"].as_array().unwrap().iter().all(|x| x["ui"].is_null()), "{out}");
    let step = s("step");
    let was = step["inputs"].as_array().unwrap().iter().find(|x| x["path"] == "was").unwrap_or_else(|| panic!("{step}"));
    assert!(was["input"].is_null() && !was["ui"].is_null(), "was is the struct's own: {step}");
    // the program's inputs are n and m, each once
    let paths: Vec<&str> = f["inputs"].as_array().unwrap().iter().map(|i| i["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["n", "m"], "{paths:?}");
}

/// A list the program asks to hold no repeat (`ids.is_unique: true`, a condition of the
/// struct that reads it, OPEN_QUESTIONS 88): a list with a repeat is refused at the list,
/// with the condition that fails. (The list's editor does not mark the repeated member:
/// nothing in the list's own set, `[Int32; _]`, says "no repeat", and the page is told that
/// set and the refusal.)
#[test]
fn a_list_with_a_repeat_is_refused_with_its_condition() {
    let app = app();
    let program = "ids: [Int32; _];\nusers: { ids, ids.is_unique: true, count: ids.len };\n";
    let mut sid = notebook(&app, program);
    let f = flow(&app, &mut sid, json!([["ids", [3, 1, 2], "ui"]]));
    let ids = input(&f, "ids");
    assert!(ids["refusal"].is_null(), "{ids}");
    assert_eq!(ids["value"], json!([[3, 1, 2]]), "{ids}");
    assert_eq!(ids["ui"]["kind"], "list", "{ids}");
    let f = flow(&app, &mut sid, json!([["ids", [3, 1, 3], "ui"]]));
    let ids = input(&f, "ids");
    assert_eq!(ids["refusal"]["path"], "ids", "{ids}");
    assert!(ids["refusal"]["why"].as_str().unwrap().contains("is_unique"), "{ids}");
}

/// The notebook of `tests/browser/events.mjs`: a counter and a to-do list on a page, things on
/// `EventHandler`s, no list of events written: the pane offers `Clicked` and `Add`, each into
/// the thing that hears it first.
#[test]
fn a_page_of_things_offers_the_kinds_its_things_hear() {
    let app = app();
    let mut sid = notebook(&app, PAGE_OF_THINGS);
    let f = flow(&app, &mut sid, json!([]));
    let kinds = f["events"]["kinds"].as_array().unwrap_or_else(|| panic!("{f}"));
    let kind = |n: &str| kinds.iter().find(|k| k["name"] == n).unwrap_or_else(|| panic!("no kind {n}: {}", f["events"]));
    assert_eq!((kind("Clicked")["inside"].as_bool(), kind("Add")["inside"].as_bool()), (Some(false), Some(false)), "{}", f["events"]);
    assert_eq!((kind("Clicked")["start"]["to"].as_str(), kind("Add")["start"]["to"].as_str()), (Some("counter"), Some("todos")), "{}", f["events"]);
}

const PAGE_OF_THINGS: &str = r#"include "html.graph";

Clicked: { id };
Counter: EventHandler: Component: {
    count:   match event { Init => 0, Clicked => state.count + 1 },
    view:    button: { id: "count", onclick: Clicked, body: f"{count} clicks" },
};
counter: Counter: { id };

Add:    { id, value: Str };
Delete: { id };
Row: EventHandler: Component: {
    title:   Str,
    deleted: match event { Init => false, Delete => true },
    view:    li: { on_removed: FadeOut: { ms: 400 }, body: [
        span: { body: title },
        input: { class: "note" },
        button: { class: "del", onclick: Delete, body: "x" },
    ] },
};
// (`Todos` names `Add` in an arm: with `events: [Add; _]` in its place, the panel's flow does
// not build, the rows made from its `events` working `steps` out as no list: TODO, "What a
// value takes")
Todos: EventHandler: Component: {
    newest: match event { Init => "", added: Add => added.value },
    rows: OrderedMap: { pairs: [[added.place, Row: { id: id[added.place], title: added.value }] for added in events.reversed] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    view: div: { body: [
        form: { onsubmit: Add, body: input: { name: "title", id: "title" } },
        ul: { id: "rows", body: keyed_rows: { rows: kept } },
    ] },
};
todos: Todos: { id };

page: BrowserPage: { id, view: div: { body: [counter, todos] } };"#;
