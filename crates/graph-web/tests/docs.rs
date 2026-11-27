//! The libraries a notebook can include (`/api/libraries`), their books from doc comments
//! (`/api/docs`), and what "show definition" adds for the editor: every use of the same
//! name or field (by the compiler's resolution, not by spelling), the doc comment, and what
//! a name is worked out to (`/api/definition`); and the vendored files a cell's page loads
//! (`/assets/…`).

use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn app() -> App {
    App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"))
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn req(app: &App, method: &str, path: &str, query: &str, body: &[(&str, &str)]) -> (String, &'static str) {
    let body = body.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
    let r = app.handle(&Request {
        method: method.into(),
        path: path.into(),
        query: query.into(),
        body,
        session: None,
        client: None,
    });
    (r.body, r.content_type)
}

fn get(app: &App, path: &str, query: &str) -> Value {
    serde_json::from_str(&req(app, "GET", path, query, &[]).0).unwrap()
}

#[test]
fn the_libraries_each_with_one_line_from_its_doc_comment() {
    let v = get(&app(), "/api/libraries", "");
    let libs = v["libraries"].as_array().unwrap();
    let by = |n: &str| libs.iter().find(|l| l["name"] == n).unwrap_or_else(|| panic!("no {n} in {v:#}"));
    assert_eq!(libs[0]["name"], "library");
    assert_eq!(libs[0]["built_in"], true);
    assert!(libs[0]["about"].as_str().unwrap().starts_with("The library: what every program has"), "{v:#}");
    let units = by("units.graph");
    assert_eq!(units["include"], "include \"units.graph\";");
    assert!(units["about"].as_str().unwrap().starts_with("Units of measure"), "{units:#}");
    assert!(!libs.iter().any(|l| l["name"] == "pace.graph"), "a part of an example is no library");
    for n in ["html.graph", "notebook.graph"] {
        let l = by(n);
        assert!(!l["about"].as_str().unwrap().is_empty(), "{n} has a //! line: {l:#}");
    }
}

#[test]
fn a_librarys_book() {
    let app = app();
    let v = get(&app, "/api/docs", "file=units.graph");
    assert!(v["overview"].as_str().unwrap().contains("```"), "{v:#}");
    let q = v["entries"].as_array().unwrap().iter().find(|e| e["name"] == "Quantity").unwrap();
    assert!(q["doc"].as_str().unwrap().starts_with("An amount in a unit."), "{q:#}");
    assert_eq!(q["summary"], "An amount in a unit. Two quantities add, subtract and compare only when their dimensions are the same; they multiply and divide into a quantity of new dimensions.");
    assert!(q["definition"].as_str().unwrap().contains("Quantity: { unit: Unit"), "{q:#}");
    // the built-in library: a field's doc too
    let v = get(&app, "/api/docs", "file=library");
    let cons = v["entries"].as_array().unwrap().iter().find(|e| e["name"] == "Cons").unwrap();
    assert!(cons["fields"].as_array().unwrap().iter().any(|f| f["name"] == "sum" && f["doc"].as_str().unwrap().contains("[4, 9, 1].sum")), "{cons:#}");
    assert!(get(&app, "/api/docs", "file=nothing.graph")["error"].is_string());
    // a tab's book, from its text
    let (body, _) = req(&app, "POST", "/api/docs", "", &[("file", "mine.graph"), ("text", "//! Mine.\n/// One.\none: 1;\ntwo: 2;\n")]);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["overview"], "Mine.");
    assert_eq!(v["entries"][0]["doc"], "One.");
    assert_eq!(v["entries"][1]["doc"], Value::Null);
}

fn definition(cells: &[&str], cell: usize, offset: usize) -> Value {
    let cs: Vec<Value> = cells.iter().enumerate().map(|(i, c)| json!({ "id": format!("c{i}"), "code": c })).collect();
    let (body, _) = req(&app(), "POST", "/api/definition", "", &[
        ("cells", &Value::Array(cs).to_string()),
        ("cell", &cell.to_string()),
        ("offset", &offset.to_string()),
    ]);
    serde_json::from_str(&body).unwrap()
}

#[test]
fn every_use_of_a_field_and_no_use_of_another_of_its_spelling() {
    let cells = [
        "/// What is counted.\nTally: { count: Int32, double: count * 2 };\nOther: { count: Str };",
        "t: Tally: { count: 3 };\nx: t.count + 1;\no: (Other: { count: \"a\" }).count;",
    ];
    // `count` in `double: count * 2`
    let at = cells[0].find("count * 2").unwrap();
    let v = definition(&cells, 0, at + 1);
    let uses: Vec<(String, u64, bool)> = v["uses"].as_array().unwrap().iter()
        .map(|u| (u["cell"].as_str().unwrap().to_string(), u["from"].as_u64().unwrap(), u["defines"].as_bool().unwrap()))
        .collect();
    let c0 = cells[0].find("count:").unwrap() as u64;
    let c1 = cells[1].find("count:").unwrap() as u64;
    let c1_read = cells[1].find("t.count").unwrap() as u64 + 2;
    assert!(uses.contains(&("c0".into(), c0, true)), "its definition: {uses:?}");
    assert!(uses.contains(&("c0".into(), at as u64, false)), "the use clicked: {uses:?}");
    assert!(uses.contains(&("c1".into(), c1_read, false)), "read with `.`: {uses:?}");
    assert!(uses.contains(&("c1".into(), c1, true)), "given with `:`: {uses:?}");
    // `Other`'s `count` is another field
    let other0 = cells[0].rfind("count").unwrap() as u64;
    let other1 = cells[1].rfind("count").unwrap() as u64;
    assert!(!uses.iter().any(|u| u.1 == other0 && u.0 == "c0"), "{uses:?}");
    assert!(!uses.iter().any(|u| u.1 == other1 && u.0 == "c1"), "{uses:?}");
}

#[test]
fn a_names_doc_and_what_it_is_worked_out_to() {
    let cells = ["/// What is counted.\n/// Twice, too.\nTally: { count: Int32, double: count * 2 };\nt: Tally: { count: 3 };", "t.double"];
    let v = definition(&cells, 1, 0);
    assert_eq!(v["name"], "t");
    assert_eq!(v["tree"]["kind"], "struct", "{v:#}");
    assert!(v["tree"]["children"].as_array().unwrap().iter().any(|c| c["label"] == "double" && c["text"] == "6"), "{v:#}");
    let at = cells[0].find("t: Tally").unwrap() + 3;
    let v = definition(&cells, 0, at + 1);
    assert_eq!(v["doc"], "What is counted.\nTwice, too.", "{v:#}");
    assert_eq!(v["uses"].as_array().unwrap().len(), 2, "{v:#}");
    // a library name's doc comes from prelude.graph
    let v = definition(&["[3, 1].sorted"], 0, 8);
    assert!(v["doc"].as_str().unwrap().starts_with("The members in the order"), "{v:#}");
}

#[test]
fn the_vendored_files_are_served() {
    let app = app();
    let (body, ct) = req(&app, "GET", "/assets/daisyui.css", "", &[]);
    assert!(ct.starts_with("text/css") && body.len() > 10_000);
    let (_, ct) = req(&app, "GET", "/assets/vega-embed.min.js", "", &[]);
    assert!(ct.starts_with("text/javascript"));
    let (body, _) = req(&app, "GET", "/assets/nothing.js", "", &[]);
    assert!(!body.contains("function"));
}

#[test]
fn a_library_opens_its_tabs() {
    let v = get(&app(), "/api/library_tabs", "name=html.graph");
    assert_eq!(v["tabs"][0]["name"], "html.graph");
    assert!(v["tabs"][0]["cells"].as_array().unwrap().len() > 3);
    assert!(get(&app(), "/api/library_tabs", "name=nothing.graph")["error"].is_string());
}

#[test]
fn a_cards_fields_each_with_where_it_comes_from() {
    let cells = ["Room: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3, h: 4 };\nt: Template: { text: \"{}\", with: [1] };"];
    let at = cells[0].find("kitchen").unwrap();
    let v = definition(&cells, 0, at + 1);
    let fields = v["fields"].as_array().unwrap_or_else(|| panic!("{v:#}"));
    let origin = |n: &str| fields.iter().find(|f| f["name"] == n).map(|f| (f["origin"].clone(), f["at"]["of"].clone(), f["value"].clone()));
    assert_eq!(origin("w").unwrap().0, "written");
    assert_eq!(origin("area").unwrap(), (json!("program"), json!("Room"), json!("12")));
    let at = cells[0].find("t: Template").unwrap();
    let v = definition(&cells, 0, at);
    let fields = v["fields"].as_array().unwrap();
    let value = fields.iter().find(|f| f["name"] == "value").unwrap();
    assert_eq!((value["origin"].clone(), value["at"]["of"].clone()), (json!("prelude"), json!("Template")), "{v:#}");
    assert!(value["at"]["line"].as_u64().unwrap() > 1);
}

// ---------------------------------------------------------------- the outline: groups and backlinks

fn outline(cells: &[&str], file: Option<&str>) -> Value {
    let cs: Vec<Value> = cells.iter().enumerate().map(|(i, c)| json!({ "id": format!("c{i}"), "code": c })).collect();
    let cells = Value::Array(cs).to_string();
    let mut body = vec![("cells", cells.as_str())];
    if let Some(f) = file {
        body.push(("file", f));
    }
    let (b, _) = req(&app(), "POST", "/api/outline", "", &body);
    serde_json::from_str(&b).unwrap()
}

fn item<'a>(o: &'a Value, name: &str, file: &str) -> &'a Value {
    o["items"].as_array().unwrap().iter().find(|i| i["name"] == name && i["file"] == file).unwrap_or_else(|| panic!("no {name} in {file}"))
}

fn names_of(o: &Value, ids: &Value) -> Vec<String> {
    ids.as_array().unwrap().iter().map(|i| o["items"][i.as_u64().unwrap() as usize]["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_library_grouped_as_types_and_operations() {
    let o = outline(&[], None);
    let group = |n: &str| item(&o, n, "library")["group"].as_str().unwrap().to_string();
    for t in ["Int32", "Nat", "Numeric", "Str", "Bool", "List", "Template", "Html"] {
        assert_eq!(group(t), "type", "{t}");
    }
    for t in ["text_operators", "Equatable", "EqualByFields", "OrderedByFields", "Add", "PartialOrd", "Ring"] {
        assert_eq!(group(t), "interface", "{t}");
    }
    for t in ["format", "join", "split", "same", "get", "insert", "order"] {
        assert_eq!(group(t), "operation", "{t}");
    }
    assert_eq!(group("None"), "tag");
}

#[test]
fn a_number_type_its_operations_and_operators() {
    let o = outline(&[], None);
    let int = item(&o, "Int", "library");
    assert_eq!(int["kind"], "number");
    assert_eq!(names_of(&o, &int["narrows"]), ["Rational"]);
    let by = names_of(&o, &int["narrowed_by"]);
    for n in ["Nat", "Int8", "Int32", "UInt64"] {
        assert!(by.contains(&n.to_string()), "{by:?}");
    }
    let ops: Vec<&str> = int["operations"].as_array().unwrap().iter().map(|x| x["field"].as_str().unwrap()).collect();
    for f in ["abs", "floor", "round", "float", "repr"] {
        assert!(ops.contains(&f), "{ops:?}");
    }
    let abs = int["operations"].as_array().unwrap().iter().find(|x| x["field"] == "abs").unwrap();
    assert_eq!(abs["example"], "(2 - 5).abs");
    let ops: Vec<&Value> = int["operators"].as_array().unwrap().iter().collect();
    let add = ops.iter().find(|x| x["field"] == "add").unwrap();
    assert_eq!(add["forms"][0], "a + b");
    assert_eq!(o["items"][add["from"].as_u64().unwrap() as usize]["name"], "number_operators");
    assert_eq!(o["items"][add["family"].as_u64().unwrap() as usize]["name"], "Add");
    let cmp = ops.iter().find(|x| x["field"] == "cmp").unwrap();
    assert!(cmp["forms"].as_array().unwrap().iter().any(|f| f == "a < b"));
    // a list's fields are written in the library, each with its doc
    let list = item(&o, "List", "library");
    let sorted = list["operations"].as_array().unwrap().iter().find(|x| x["field"] == "sorted").unwrap();
    assert_eq!(o["items"][sorted["from"].as_u64().unwrap() as usize]["name"], "Cons");
    assert_eq!(sorted["example"], "[3, 1, 2].sorted");
}

#[test]
fn text_operators_lists_what_has_it_and_what_narrows_by_it() {
    let o = outline(&["P: { x: Int32, ..text_operators };", "Q: text_operators: { };"], None);
    let t = item(&o, "text_operators", "library");
    assert_eq!(t["group"], "interface");
    assert!(names_of(&o, &t["has_it"]).contains(&"Str".to_string()), "{t:#}");
    assert_eq!(names_of(&o, &t["copied_into"]), ["P"]);
    assert_eq!(names_of(&o, &t["narrowed_by"]), ["Q"]);
    let p = item(&o, "P", "notebook");
    assert_eq!(p["cell"], "c0");
    // a text's `<` is text_operators' `cmp`
    let s = item(&o, "Str", "library");
    let cmp = s["operators"].as_array().unwrap().iter().find(|x| x["field"] == "cmp").unwrap();
    assert_eq!(o["items"][cmp["from"].as_u64().unwrap() as usize]["name"], "text_operators");
    let ops: Vec<&str> = s["operations"].as_array().unwrap().iter().map(|x| x["field"].as_str().unwrap()).collect();
    for f in ["len", "upper", "chars", "trim"] {
        assert!(ops.contains(&f), "{ops:?}");
    }
}

#[test]
fn format_is_behind_fields_and_used_in_others() {
    let o = outline(&["t: Template: { text: \"{}\", with: [1] };"], None);
    let f = item(&o, "format", "library");
    assert_eq!(f["group"], "operation");
    let behind: Vec<String> = f["behind"].as_array().unwrap().iter()
        .map(|b| format!("{}.{}", o["items"][b["item"].as_u64().unwrap() as usize]["name"].as_str().unwrap(), b["field"].as_str().unwrap()))
        .collect();
    for b in ["Template.value", "Html.html", "Cons.repr"] {
        assert!(behind.contains(&b.to_string()), "{behind:?}");
    }
    let used = names_of(&o, &f["used_in"]);
    assert!(used.contains(&"Template".to_string()) && used.contains(&"html_part".to_string()) || used.contains(&"Html".to_string()), "{used:?}");
    let t = item(&o, "Template", "library");
    assert!(names_of(&o, &t["narrowed_by"]).contains(&"t".to_string()));
    // its own fields are in its definition, not listed again
    assert!(t["operations"].as_array().unwrap().is_empty(), "{t:#}");
    // an element's `html`, from `Html`, is format's answer
    let o = outline(&[], Some("html.graph"));
    let el = item(&o, "Element", "html.graph");
    let h = el["operations"].as_array().unwrap().iter().find(|x| x["field"] == "html").unwrap();
    assert_eq!(names_of(&o, &h["by"]), ["format"]);
    // `join` has no field form
    assert!(item(&o, "join", "library")["behind"].as_array().unwrap().is_empty());
    // a tag's `repr` is about any value, not a number
    let none = item(&o, "None", "library");
    let repr = none["operations"].as_array().unwrap().iter().find(|x| x["field"] == "repr").unwrap();
    assert!(!repr["about"].as_str().unwrap().contains("number"), "{repr:#}");
}

#[test]
fn an_included_librarys_names() {
    let o = outline(&[], Some("html.graph"));
    let el = item(&o, "Element", "html.graph");
    assert_eq!(el["group"], "type");
    assert!(names_of(&o, &el["narrowed_by"]).contains(&"div".to_string()));
    assert_eq!(names_of(&o, &item(&o, "Html", "library")["narrowed_by"]).contains(&"Element".to_string()), true);
}

#[test]
fn a_definition_laid_out_once() {
    let v = get(&app(), "/api/docs", "file=library");
    let t = v["entries"].as_array().unwrap().iter().find(|e| e["name"] == "Template").unwrap();
    assert_eq!(t["pretty"], "Template: {\n    text:    Str,\n    with:    List,\n    value:   (format: { text, with }).value,\n    display: value,\n};");
}
