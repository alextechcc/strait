//! The TodoMVC example (`examples/todomvc.graph`), driven as the notebook drives it: a
//! `graph_html::App` mounted at `todomvc`, given the events a browser sends (an element's
//! address, the event's name and what it sends), and the page and its ops read back.

use graph_html::app::{App, Event, State};
use graph_html::patch::Op;
use std::path::PathBuf;

fn mount() -> App {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/todomvc.graph");
    App::from_file(&file, "todomvc").unwrap_or_else(|e| panic!("{e}"))
}

/// Runs `f` on a thread with a large stack, as the notebook's worker does (the compiler goes
/// deep on a page this size).
fn big(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap_or_else(|e| std::panic::resume_unwind(e));
}

fn send(app: &mut App, target: &str, name: &str, value: Option<&str>) -> Vec<Op> {
    app.handle(&Event::new(target, name, value.map(str::to_string)))
        .unwrap_or_else(|e| panic!("{target} {name}: {e}"))
}
fn click(app: &mut App, target: &str) -> Vec<Op> {
    send(app, target, "click", None)
}
fn add(app: &mut App, words: &str) -> Vec<Op> {
    send(app, "new", "submit", Some(words))
}

/// The model the page keeps, as the language writes it.
fn model(app: &App) -> String {
    match app.state("") {
        Some(State::Reducer { model, .. }) => model.clone(),
        other => panic!("no reducer at the page: {other:?}"),
    }
}

/// The words of the rows shown, in order, each marked `[x]` when done.
fn rows(app: &App) -> Vec<String> {
    let html = app.html();
    let mut out = Vec::new();
    for row in html.split("<li ").skip(1) {
        let done = row.split('>').next().unwrap().contains("tm-done");
        let words = match row.find("tm-title") {
            Some(at) => row[at..].split('>').nth(1).unwrap().split('<').next().unwrap().to_string(),
            None => "(editing)".to_string(),
        };
        out.push(format!("{}{words}", if done { "[x] " } else { "" }));
    }
    out
}

fn count(app: &App) -> String {
    let html = app.html();
    let at = html.find("id=\"todo-count\"").expect("a counter");
    html[at..].split('>').nth(1).unwrap().split('<').next().unwrap().to_string()
}

#[test]
fn starts_empty_with_the_daisyui_parts() {
    big(|| {
        let app = mount();
        let html = app.html();
        assert_eq!(model(&app), "{ editing: Nobody, filter: \"all\", next: 1, theme: \"light\", todos: [] }");
        assert!(html.contains("data-theme=\"light\""), "{html}");
        assert!(html.contains("class=\"card "), "a daisyUI card: {html}");
        assert!(html.contains("class=\"btn btn-primary join-item\""), "{html}");
        assert!(html.contains("class=\"toggle toggle-sm\""), "{html}");
        assert!(html.contains("Nothing to do yet."));
        // no list, no footer, no "toggle all" while there is nothing
        assert!(!html.contains("todo-list") && !html.contains("todo-count") && !html.contains("new/toggle-all"), "{html}");
    })
}

#[test]
fn add_toggle_and_count() {
    big(|| {
        let mut app = mount();
        let ops = add(&mut app, "  Buy milk ");
        assert!(!ops.is_empty());
        add(&mut app, "Walk the dog");
        // empty words add nothing, and change nothing on the page
        assert!(add(&mut app, "   ").is_empty());
        assert_eq!(rows(&app), ["Buy milk", "Walk the dog"]);
        assert_eq!(count(&app), "2 items left");
        click(&mut app, "1/done");
        assert_eq!(rows(&app), ["[x] Buy milk", "Walk the dog"]);
        assert_eq!(count(&app), "1 item left");
        assert!(app.html().contains("Clear completed (1)"));
        // the box of a row that is done is drawn ticked
        let html = app.html();
        let row = &html[html.find("id=\"todo-1\"").unwrap()..];
        assert!(row[..row.find("</li>").unwrap()].contains("<input aria-label=\"Done\" checked"), "{row}");
        click(&mut app, "1/done");
        assert_eq!(rows(&app), ["Buy milk", "Walk the dog"]);
    })
}

#[test]
fn toggle_all_then_back() {
    big(|| {
        let mut app = mount();
        add(&mut app, "a1");
        add(&mut app, "a2");
        click(&mut app, "2/done");
        // one is not done: all are done
        click(&mut app, "new/toggle-all");
        assert_eq!(rows(&app), ["[x] a1", "[x] a2"]);
        assert_eq!(count(&app), "0 items left");
        assert!(app.html().contains("tm-all btn-success"));
        // all are done: none are
        click(&mut app, "new/toggle-all");
        assert_eq!(rows(&app), ["a1", "a2"]);
    })
}

#[test]
fn edit_keep_cancel_and_empty_deletes() {
    big(|| {
        let mut app = mount();
        add(&mut app, "Walk the dog");
        add(&mut app, "Read");
        // double-click: the row is a box with the words, which takes the focus
        send(&mut app, "1/title", "dblclick", None);
        assert_eq!(rows(&app), ["(editing)", "Read"]);
        let html = app.html();
        assert!(html.contains("value=\"Walk the dog\""), "{html}");
        assert!(html.contains("autofocus") && html.contains("data-graph-key=\"1/edit/box\""), "{html}");
        // a key that is not Escape changes nothing
        assert!(send(&mut app, "1/edit/box", "keydown", Some("a")).is_empty());
        // Enter sends the form: the words are kept, trimmed
        send(&mut app, "1/edit", "submit", Some("  Walk the cat "));
        assert_eq!(rows(&app), ["Walk the cat", "Read"]);
        // the box is gone, so a late "focus left" has nowhere to go
        assert!(app.handle(&Event::new("1/edit/box", "focusout", Some("lost".into()))).is_err());
        // Escape forgets what was typed
        send(&mut app, "2/title", "dblclick", None);
        send(&mut app, "2/edit/box", "keydown", Some("Escape"));
        assert_eq!(rows(&app), ["Walk the cat", "Read"]);
        // leaving the box keeps its words
        send(&mut app, "2/title", "dblclick", None);
        send(&mut app, "2/edit/box", "focusout", Some("Read a book"));
        assert_eq!(rows(&app), ["Walk the cat", "Read a book"]);
        // empty words delete the todo
        send(&mut app, "1/title", "dblclick", None);
        send(&mut app, "1/edit", "submit", Some("   "));
        assert_eq!(rows(&app), ["Read a book"]);
        assert!(model(&app).contains("editing: Nobody"));
    })
}

#[test]
fn filters_delete_and_clear_completed() {
    big(|| {
        let mut app = mount();
        for w in ["one", "two", "three"] {
            add(&mut app, w);
        }
        click(&mut app, "2/done");
        click(&mut app, "filters/active");
        assert_eq!(rows(&app), ["one", "three"]);
        assert!(app.html().contains("class=\"tab tab-active\" data-graph-key=\"filters/active\""), "{}", app.html());
        click(&mut app, "filters/completed");
        assert_eq!(rows(&app), ["[x] two"]);
        // ticking a row off in "completed" takes it out of the list shown
        click(&mut app, "2/done");
        assert_eq!(rows(&app), Vec::<String>::new());
        click(&mut app, "filters/all");
        assert_eq!(rows(&app), ["one", "two", "three"]);
        click(&mut app, "1/destroy");
        assert_eq!(rows(&app), ["two", "three"]);
        click(&mut app, "3/done");
        click(&mut app, "clear");
        assert_eq!(rows(&app), ["two"]);
        assert!(!app.html().contains("Clear completed"));
        assert_eq!(count(&app), "1 item left");
    })
}

#[test]
fn a_row_that_changes_is_patched_in_place() {
    big(|| {
        let mut app = mount();
        add(&mut app, "one");
        add(&mut app, "two");
        // ticking a row changes its class, its box and the counter: no row is written again
        let ops = click(&mut app, "2/done");
        assert!(ops.iter().all(|op| !matches!(op, Op::Html { .. })), "{ops:?}");
        assert!(
            ops.iter().any(|op| matches!(op, Op::SetAttr { name, value, .. } if name == "class" && value.contains("tm-done"))),
            "{ops:?}"
        );
    })
}

#[test]
fn the_theme_switches() {
    big(|| {
        let mut app = mount();
        click(&mut app, "theme");
        assert!(app.html().contains("data-theme=\"dark\""));
        assert!(app.html().contains("<input aria-label=\"Dark theme\" checked"));
        click(&mut app, "theme");
        assert!(app.html().contains("data-theme=\"light\""));
    })
}

/// The run of messages at the end of the file's "What each message does" holds: `check` is
/// the run's result and the model stated, so it has a value only when they are the same.
#[test]
fn the_run_in_the_file_holds() {
    big(|| {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/todomvc.graph");
        let text = std::fs::read_to_string(&file).unwrap();
        let program = graph_compiler::Source::text(&text)
            .relative_to(file.parent().map(PathBuf::from))
            .evaluate()
            .unwrap_or_else(|e| panic!("{e}"));
        let check = program.view("check").unwrap_or_else(|e| panic!("{e}"));
        assert!(check.contains("title: \"Read\"") && check.contains("next: 4"), "{check}");
        // a run stated wrongly has no value
        let wrong = text.replace("    next:    4,", "    next:    5,");
        assert_ne!(wrong, text);
        let program = graph_compiler::Source::text(&wrong)
            .relative_to(file.parent().map(PathBuf::from))
            .evaluate();
        match program {
            Err(_) => {}
            Ok(p) => assert!(p.view("check").is_err(), "a wrong run is refused"),
        }
    })
}

// ---------------------------------------------------------------- in the notebook

mod notebook {
    use graph_web::{App, Limits, Request};
    use serde_json::{json, Value};
    use std::time::Instant;

    fn enc(s: &str) -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    }

    fn post(app: &App, sid: &mut Option<String>, path: &str, body: &[(&str, &str)]) -> Value {
        let body = body.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
        let r = app.handle(&Request {
            method: "POST".into(),
            path: path.into(),
            query: String::new(),
            body,
            session: sid.clone(),
            client: None,
        });
        if let Some(s) = r.set_session {
            *sid = Some(s);
        }
        assert_eq!(r.status, 200, "{}", r.body);
        serde_json::from_str(&r.body).expect("json")
    }

    /// The example's cells as the Examples menu puts them in the notebook.
    fn cells() -> String {
        let cells: Vec<Value> = graph_web::examples::example_notebook("todomvc")
            .expect("the example is in the menu")
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                if c.markdown {
                    json!({ "id": format!("c{i}"), "code": c.code, "type": "markdown" })
                } else {
                    json!({ "id": format!("c{i}"), "code": c.code })
                }
            })
            .collect();
        Value::Array(cells).to_string()
    }

    fn page_of(run: &Value) -> (String, String) {
        for r in run["results"].as_array().unwrap_or_else(|| panic!("{run}")) {
            assert_ne!(r["error"], true, "cell {}: {}", r["id"], r["output"]);
        }
        let live: Vec<&Value> = run["results"].as_array().unwrap().iter().filter(|r| r["live"] == true).collect();
        assert_eq!(live.len(), 1, "one cell shows the page: {run}");
        assert!(live[0].get("src").is_none() && live[0]["live"] == true, "the program stays on the server");
        (live[0]["id"].as_str().unwrap().to_string(), live[0]["html"].as_str().unwrap().to_string())
    }

    fn event(app: &App, sid: &mut Option<String>, cell: &str, target: &str, name: &str, value: Option<&str>) -> String {
        let mut body = vec![("cell", cell), ("target", target), ("name", name)];
        if let Some(v) = value {
            body.push(("value", v));
        }
        let t = Instant::now();
        let a = post(app, sid, "/api/page_event", &body);
        eprintln!("{target} {name}: {:?}", t.elapsed());
        a["html"].as_str().unwrap_or_else(|| panic!("{target} {name}: {a}")).to_string()
    }

    #[test]
    fn the_example_is_clicked_in_the_notebook_and_keeps_its_todos_when_run_again() {
        // (a debug build takes about 20 s to run this notebook; a release build, a few)
        let limits = Limits { timeout: std::time::Duration::from_secs(180), ..Limits::default() };
        let app = App::with_worker(limits, env!("CARGO_BIN_EXE_graph-web"));
        let mut sid = None;
        let cells = cells();
        let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
        let (cell, html) = page_of(&run);
        assert!(html.contains("data-graph-key=\"new\"") && html.contains("Nothing to do yet."), "{html}");
        // the run of messages in the file holds: its cell shows the model, no error
        assert!(run["results"].as_array().unwrap().iter().any(|r| r["output"].as_str().is_some_and(|o| o.contains("title: \"Read\""))));

        let html = event(&app, &mut sid, &cell, "new", "submit", Some("Buy milk"));
        assert!(html.contains(">Buy milk<") && html.contains("1 item left"), "{html}");
        event(&app, &mut sid, &cell, "new", "submit", Some("Walk the dog"));
        let html = event(&app, &mut sid, &cell, "1/done", "click", None);
        assert!(html.contains("1 item left") && html.contains("tm-done"), "{html}");
        let html = event(&app, &mut sid, &cell, "2/title", "dblclick", None);
        assert!(html.contains("value=\"Walk the dog\""), "{html}");
        let html = event(&app, &mut sid, &cell, "2/edit", "submit", Some("Walk the cat"));
        assert!(html.contains(">Walk the cat<"), "{html}");
        let html = event(&app, &mut sid, &cell, "filters/completed", "click", None);
        assert!(html.contains(">Buy milk<") && !html.contains(">Walk the cat<"), "{html}");
        // an element no longer drawn: refused, and the page is as it was
        let refused = post(&app, &mut sid, "/api/page_event", &[("cell", &cell), ("target", "2/edit/box"), ("name", "focusout"), ("value", "x")]);
        assert!(refused["error"].is_string(), "{refused}");

        // the notebook run again (as after an edit): the page is drawn with what it kept
        let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
        let (_, html) = page_of(&run);
        assert!(html.contains(">Buy milk<") && html.contains("tab tab-active\" data-graph-key=\"filters/completed\""), "{html}");
        // and is clicked on from there
        let html = event(&app, &mut sid, &cell, "clear", "click", None);
        assert!(!html.contains(">Buy milk<") && !html.contains("Nothing to do yet."), "{html}");
        let html = event(&app, &mut sid, &cell, "filters/all", "click", None);
        assert!(html.contains(">Walk the cat<") && html.contains("1 item left"), "{html}");
        // what the page keeps comes with each answer, written in the language (the output's
        // Graph view)
        let a = post(&app, &mut sid, "/api/page_event", &[("cell", &cell), ("target", "theme"), ("name", "click")]);
        let state = a["state"].as_str().unwrap_or_else(|| panic!("{a}"));
        assert!(state.contains("title: \"Walk the cat\"") && state.contains("theme: \"dark\""), "{state}");
        let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
        let shown = run["results"].as_array().unwrap().iter().find(|r| r["live"] == true).unwrap();
        assert!(shown["state"].as_str().is_some_and(|s| s.contains("Walk the cat")), "{shown}");

        // a new notebook, and the example again: its page is clicked as before (the pages the
        // session's clicks reach are the ones its runs draw)
        post(&app, &mut sid, "/api/reset", &[]);
        let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
        let (cell, html) = page_of(&run);
        assert!(html.contains("Nothing to do yet."), "{html}");
        let html = event(&app, &mut sid, &cell, "new", "submit", Some("After a reset"));
        assert!(html.contains(">After a reset<"), "{html}");
    }
}

/// How the memory of a page kept warm grows with its events (printed; run by hand).
#[test]
#[ignore]
fn memory_per_event() {
    big(|| {
        let hwm = || {
            std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmRSS")).unwrap().to_string()
        };
        let mut app = mount();
        eprintln!("mounted: {}", hwm());
        for i in 1..=5 {
            add(&mut app, &format!("t{i}"));
        }
        eprintln!("5 added: {}", hwm());
        for k in 1..=40 {
            click(&mut app, "1/done");
            if k % 10 == 0 {
                eprintln!("{k} clicks more: {}", hwm());
            }
        }
    })
}
