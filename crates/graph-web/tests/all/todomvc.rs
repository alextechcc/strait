//! The TodoMVC example (`examples/todomvc.graph`), run as the notebook runs it: the program on
//! events (`graph_html::run`), handed the events a browser reports (an element's path, the
//! event's name and what it sends), and the page and its commands read back.

use graph_html::patch::{Command, Value};
use graph_html::run::{path_of, BrowserEvent, Out, Running};
use std::path::PathBuf;

fn start() -> Running {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/todomvc.graph");
    Running::from_file(&file).unwrap_or_else(|e| panic!("{e}")).0
}

/// Runs `f` as it is: on the test's own thread, whose stack is Rust's usual 2 MB for a test
/// (the compiler's deep steps grow their stack as they need, `stacker`).
fn run(f: impl FnOnce()) {
    f()
}

fn html(app: &mut Running) -> String {
    app.page_html("page").unwrap_or_else(|e| panic!("{e}"))
}

/// What a browser reports for the element known by `names` (each inside the one before), and
/// the commands the page is sent.
fn send(app: &mut Running, names: &[&str], name: &str, value: Option<&str>) -> Vec<Command> {
    let page = html(app);
    let at = path_of(&page, names).unwrap_or_else(|| panic!("no {names:?} in {page}"));
    let e = BrowserEvent { at, name: name.into(), value: value.map(str::to_string), time_ms: None };
    let (_, out) = app.interact("page", &e).unwrap_or_else(|err| panic!("{names:?} {name}: {err}"));
    out.into_iter()
        .flat_map(|o| match o {
            Out::Patch { commands, .. } => commands,
            Out::Other(s) => panic!("the page sends only to the browser: {s}"),
        })
        .collect()
}
fn click(app: &mut Running, names: &[&str]) -> Vec<Command> {
    send(app, names, "click", None)
}
fn add(app: &mut Running, words: &str) -> Vec<Command> {
    send(app, &["new"], "submit", Some(words))
}

/// The list now, as the language writes it: each todo's words and whether it is done, the
/// words of the one being edited, which are shown and the theme.
fn model(app: &mut Running) -> String {
    app.show(
        "{ todos: [[t.words, t.done] for t in todomvc.todos.values], \
         editing: [t.words for t: { editing: true } in todomvc.todos.values], \
         filter: todomvc.filter, theme: todomvc.theme }",
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

/// The key of the `n`-th row shown (from 1): where the event that added its todo is among the
/// events the list heard.
fn row(app: &mut Running, n: usize) -> String {
    key_of_row(&html(app), n)
}

/// The key of the `n`-th row (from 1) of the list on the page `html`.
fn key_of_row(html: &str, n: usize) -> String {
    let list = &html[html.find("id=\"todo-list\"").unwrap_or_else(|| panic!("no list in {html}"))..];
    let li = list.split("<li ").nth(n).unwrap_or_else(|| panic!("no row {n} in {list}"));
    li.split("data-key=\"").nth(1).and_then(|k| k.split('"').next()).unwrap_or_else(|| panic!("row {n} has no key: {li}")).to_string()
}

/// What a browser reports for the element known by `names` inside the `n`-th row shown.
fn on_row(app: &mut Running, n: usize, names: &[&str], name: &str, value: Option<&str>) -> Vec<Command> {
    let key = row(app, n);
    let mut path = vec![key.as_str()];
    path.extend_from_slice(names);
    send(app, &path, name, value)
}

/// The words of the rows shown, in order, each marked `[x]` when done.
fn rows(app: &mut Running) -> Vec<String> {
    let html = html(app);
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

fn count(app: &mut Running) -> String {
    let html = html(app);
    let at = html.find("id=\"todo-count\"").expect("a counter");
    html[at..].split('>').nth(1).unwrap().split('<').next().unwrap().to_string()
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn starts_empty_with_the_daisyui_parts() {
        run(|| {
            let mut app = start();
            let html = html(&mut app);
            assert_eq!(model(&mut app), "{ editing: [], filter: \"all\", theme: \"light\", todos: [] }");
            assert!(html.contains("data-theme=\"light\""), "{html}");
            assert!(html.contains("class=\"card "), "a daisyUI card: {html}");
            assert!(html.contains("class=\"btn btn-primary join-item\""), "{html}");
            assert!(html.contains("class=\"toggle toggle-sm\""), "{html}");
            assert!(html.contains("Nothing to do yet."));
            // no handler in the HTML: the list around the form takes its `Submit`, and is
            // written with its address, so the browser knows it listens
            assert!(html.contains("<form data-key=\"new\" class=\"join tm-entry\">"), "{html}");
            assert!(html.contains("data-at=\"todomvc\""), "{html}");
            assert!(!html.contains("onclick") && !html.contains("onsubmit"), "{html}");
            // no list, no footer, no "toggle all" while there is nothing
            assert!(!html.contains("todo-list") && !html.contains("todo-count") && !html.contains("toggle-all"), "{html}");
        })
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn add_toggle_and_count() {
        run(|| {
            let mut app = start();
            let ops = add(&mut app, "  Buy milk ");
            assert!(!ops.is_empty());
            add(&mut app, "Walk the dog");
            // empty words add nothing, and change nothing on the page
            assert!(add(&mut app, "   ").is_empty());
            assert_eq!(rows(&mut app), ["Buy milk", "Walk the dog"]);
            assert_eq!(count(&mut app), "2 items left");
            on_row(&mut app, 1, &["done"], "click", None);
            assert_eq!(rows(&mut app), ["[x] Buy milk", "Walk the dog"]);
            assert_eq!(count(&mut app), "1 item left");
            assert!(html(&mut app).contains("Clear completed (1)"));
            // the box of a row that is done is drawn ticked
            let html = html(&mut app);
            let first = &html[html.find("<li ").unwrap()..];
            assert!(first[..first.find("</li>").unwrap()].contains("<input data-key=\"done\" aria-label=\"Done\" checked"), "{first}");
            on_row(&mut app, 1, &["done"], "click", None);
            assert_eq!(rows(&mut app), ["Buy milk", "Walk the dog"]);
            assert_eq!(model(&mut app), "{ editing: [], filter: \"all\", theme: \"light\", todos: [[\"Buy milk\", false], [\"Walk the dog\", false]] }");
        })
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn toggle_all_then_back() {
        run(|| {
            let mut app = start();
            add(&mut app, "a1");
            add(&mut app, "a2");
            on_row(&mut app, 2, &["done"], "click", None);
            // one is not done: all are done
            click(&mut app, &["toggle-all"]);
            assert_eq!(rows(&mut app), ["[x] a1", "[x] a2"]);
            assert_eq!(count(&mut app), "0 items left");
            assert!(html(&mut app).contains("tm-all btn-success"));
            // all are done: none are
            click(&mut app, &["toggle-all"]);
            assert_eq!(rows(&mut app), ["a1", "a2"]);
            // a tick after "toggle all" flips the todo from there
            on_row(&mut app, 1, &["done"], "click", None);
            assert_eq!(rows(&mut app), ["[x] a1", "a2"]);
        })
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn edit_keep_cancel_and_empty_deletes() {
        run(|| {
            let mut app = start();
            add(&mut app, "Walk the dog");
            add(&mut app, "Read");
            // double-click: the row is a box with the words, which takes the focus
            on_row(&mut app, 1, &["title"], "dblclick", None);
            assert_eq!(rows(&mut app), ["(editing)", "Read"]);
            assert!(model(&mut app).contains("editing: [\"Walk the dog\"]"));
            let html = html(&mut app);
            assert!(html.contains("value=\"Walk the dog\""), "{html}");
            assert!(html.contains("autofocus") && html.contains("tm-edit-box"), "{html}");
            // a key that is not Escape changes nothing
            assert!(on_row(&mut app, 1, &["edit", "box"], "keydown", Some("a")).is_empty());
            // Enter sends the form: the words are kept, trimmed
            let first = row(&mut app, 1);
            on_row(&mut app, 1, &["edit"], "submit", Some("  Walk the cat "));
            assert_eq!(rows(&mut app), ["Walk the cat", "Read"]);
            // the box is gone, so a late "focus left" has nowhere to go
            let page = graph_html::run::path_of(&html, &[first.as_str(), "edit", "box"]).unwrap();
            let late = BrowserEvent { at: page, name: "focusout".into(), value: Some("lost".into()), time_ms: None };
            assert!(app.interact("page", &late).is_err());
            // Escape forgets what was typed
            on_row(&mut app, 2, &["title"], "dblclick", None);
            on_row(&mut app, 2, &["edit", "box"], "keydown", Some("Escape"));
            assert_eq!(rows(&mut app), ["Walk the cat", "Read"]);
            // leaving the box keeps its words
            on_row(&mut app, 2, &["title"], "dblclick", None);
            on_row(&mut app, 2, &["edit", "box"], "focusout", Some("Read a book"));
            assert_eq!(rows(&mut app), ["Walk the cat", "Read a book"]);
            // empty words delete the todo
            on_row(&mut app, 1, &["title"], "dblclick", None);
            on_row(&mut app, 1, &["edit"], "submit", Some("   "));
            assert_eq!(rows(&mut app), ["Read a book"]);
            assert!(model(&mut app).contains("editing: []"));
        })
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn filters_delete_and_clear_completed() {
        run(|| {
            let mut app = start();
            for w in ["one", "two", "three"] {
                add(&mut app, w);
            }
            on_row(&mut app, 2, &["done"], "click", None);
            click(&mut app, &["filters", "active"]);
            assert_eq!(rows(&mut app), ["one", "three"]);
            assert!(html(&mut app).contains("data-key=\"active\" class=\"tab tab-active\""), "{}", html(&mut app));
            click(&mut app, &["filters", "completed"]);
            assert_eq!(rows(&mut app), ["[x] two"]);
            // ticking a row off in "completed" takes it out of the list shown
            on_row(&mut app, 1, &["done"], "click", None);
            assert_eq!(rows(&mut app), Vec::<String>::new());
            click(&mut app, &["filters", "all"]);
            assert_eq!(rows(&mut app), ["one", "two", "three"]);
            on_row(&mut app, 1, &["destroy"], "click", None);
            assert_eq!(rows(&mut app), ["two", "three"]);
            on_row(&mut app, 2, &["done"], "click", None);
            click(&mut app, &["clear"]);
            assert_eq!(rows(&mut app), ["two"]);
            assert!(!html(&mut app).contains("Clear completed"));
            assert_eq!(count(&mut app), "1 item left");
        })
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_row_that_changes_is_patched_in_place() {
        run(|| {
            let mut app = start();
            add(&mut app, "one");
            add(&mut app, "two");
            // ticking a row changes its class, its box and the counter: no row is written again
            let ops = on_row(&mut app, 2, &["done"], "click", None);
            assert!(ops.iter().all(|c| !matches!(c, Command::Insertion { html, .. } if html.contains("tm-row"))), "{ops:?}");
            assert!(
                ops.iter().any(|c| matches!(c, Command::AttributeChange { name, value: Value::Text(value), .. } if name == "class" && value.contains("tm-done"))),
                "{ops:?}"
            );
        })
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_theme_switches() {
        run(|| {
            let mut app = start();
            click(&mut app, &["theme"]);
            assert!(html(&mut app).contains("data-theme=\"dark\""));
            assert!(html(&mut app).contains("aria-label=\"Dark theme\" checked"));
            click(&mut app, &["theme"]);
            assert!(html(&mut app).contains("data-theme=\"light\""));
        })
    }

    /// The history in the file holds: `check` is a todo's words and state after the history
    /// written by hand and the ones stated, so it has a value only when they are the same.
    #[test]
    #[ignore = "slow: the full tier"]
    fn the_history_in_the_file_holds() {
        run(|| {
            let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/todomvc.graph");
            let text = std::fs::read_to_string(&file).unwrap();
            let program = graph_compiler::Source::text(&text)
                .relative_to(file.parent().map(PathBuf::from))
                .evaluate()
                .unwrap_or_else(|e| panic!("{e}"));
            let check = program.view("check").unwrap_or_else(|e| panic!("{e}"));
            assert!(check.contains("\"Walk the cat\", false, false"), "{check}");
            // a history stated wrongly has no value
            let wrong = text.replace("check: [[\"Walk the cat\", false,", "check: [[\"Walk the cat\", true,");
            assert_ne!(wrong, text);
            let program = graph_compiler::Source::text(&wrong)
                .relative_to(file.parent().map(PathBuf::from))
                .evaluate();
            match program {
                Err(_) => {}
                Ok(p) => assert!(p.view("check").is_err(), "a wrong history is refused"),
            }
        })
    }
}

// ---------------------------------------------------------------- in the notebook

mod notebook {
    use super::key_of_row;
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

    /// What a browser reports for the element known by `names` on the page `html`: the
    /// answer (the commands, the page's HTML now, the log).
    fn event(app: &App, sid: &mut Option<String>, cell: &str, html: &str, names: &[&str], name: &str, value: Option<&str>) -> Value {
        let at = graph_html::run::path_of(html, names).unwrap_or_else(|| panic!("no {names:?} in {html}"));
        let at: Vec<String> = at.iter().map(|s| s.to_string()).collect();
        let at = format!("[{}]", at.join(","));
        let mut body = vec![("cell", cell), ("at", at.as_str()), ("name", name)];
        if let Some(v) = value {
            body.push(("value", v));
        }
        let t = Instant::now();
        let a = post(app, sid, "/api/page_event", &body);
        eprintln!("{names:?} {name}: {:?}", t.elapsed());
        a
    }
    fn page(a: &Value) -> String {
        a["html"].as_str().unwrap_or_else(|| panic!("{a}")).to_string()
    }

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        #[test]
        #[ignore = "slow: the full tier"]
        fn the_example_is_clicked_in_the_notebook_and_keeps_its_todos_when_run_again() {
            // (a debug build takes about 20 s to run this notebook; a release build, a few)
            let limits = Limits { timeout: std::time::Duration::from_secs(180), ..Limits::default() };
            let app = App::with_worker(limits, env!("CARGO_BIN_EXE_graph-web"));
            let mut sid = None;
            let cells = cells();
            let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
            let (cell, html) = page_of(&run);
            assert!(html.contains("data-key=\"new\"") && html.contains("Nothing to do yet."), "{html}");
            // the history in the file holds: its cell shows the model, no error
            assert!(run["results"].as_array().unwrap().iter().any(|r| r["output"].as_str().is_some_and(|o| o.contains("\"Walk the cat\", false, false"))));

            let a = event(&app, &mut sid, &cell, &html, &["new"], "submit", Some("Buy milk"));
            let html = page(&a);
            assert!(html.contains(">Buy milk<") && html.contains("1 item left"), "{html}");
            // the answer is the commands that change the page, and the event handed in
            assert!(a["changes"].as_array().is_some_and(|c| !c.is_empty()), "{a}");
            // (to the list, found where the page shows it: the page's `inner`)
            assert!(a["event"].as_str().is_some_and(|e| e.starts_with("Submit: { to: page.inner,") && e.contains("Buy milk")), "{a}");
            let html = page(&event(&app, &mut sid, &cell, &html, &["new"], "submit", Some("Walk the dog")));
            let html = page(&event(&app, &mut sid, &cell, &html, &[&key_of_row(&html, 1), "done"], "click", None));
            assert!(html.contains("1 item left") && html.contains("tm-done"), "{html}");
            let html = page(&event(&app, &mut sid, &cell, &html, &[&key_of_row(&html, 2), "title"], "dblclick", None));
            assert!(html.contains("value=\"Walk the dog\""), "{html}");
            let editing = html.clone();
            let html = page(&event(&app, &mut sid, &cell, &html, &[&key_of_row(&html, 2), "edit"], "submit", Some("Walk the cat")));
            assert!(html.contains(">Walk the cat<"), "{html}");
            let html = page(&event(&app, &mut sid, &cell, &html, &["filters", "completed"], "click", None));
            assert!(html.contains(">Buy milk<") && !html.contains(">Walk the cat<"), "{html}");
            // an element no longer there: refused, and nothing is handed in
            let refused = event(&app, &mut sid, &cell, &editing, &[&key_of_row(&editing, 2), "edit", "box"], "focusout", Some("x"));
            assert!(refused["error"].is_string(), "{refused}");

            // the notebook run again (as after an edit): the page is started again with the
            // events handed in
            let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
            let (_, html) = page_of(&run);
            assert!(html.contains(">Buy milk<") && html.contains("data-key=\"completed\" class=\"tab tab-active\""), "{html}");
            // and is clicked on from there
            let html = page(&event(&app, &mut sid, &cell, &html, &["clear"], "click", None));
            assert!(!html.contains(">Buy milk<") && !html.contains("Nothing to do yet."), "{html}");
            let html = page(&event(&app, &mut sid, &cell, &html, &["filters", "all"], "click", None));
            assert!(html.contains(">Walk the cat<") && html.contains("1 item left"), "{html}");
            // the log comes with each answer (the output's Graph view): every event so far
            let a = event(&app, &mut sid, &cell, &html, &["theme"], "click", None);
            let state = a["state"].as_str().unwrap_or_else(|| panic!("{a}"));
            assert!(state.contains("theme_box") && state.contains("Walk the cat"), "{state}");
            let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
            let shown = run["results"].as_array().unwrap().iter().find(|r| r["live"] == true).unwrap();
            // (handing the events in again may take longer than a run may: those left out are
            // counted in the cell's output; a debug build hands in about four a second)
            let state = shown["state"].as_str().unwrap_or("");
            let output = shown["output"].as_str().unwrap_or("");
            assert!(state.contains("Submit") && (state.contains("theme_box") || output.contains("were left out")), "{shown}");

            // a new notebook, and the example again: its page is clicked as before (the pages the
            // session's clicks reach are the ones its runs start)
            post(&app, &mut sid, "/api/reset", &[]);
            let run = post(&app, &mut sid, "/api/notebook", &[("cells", &cells)]);
            let (cell, html) = page_of(&run);
            assert!(html.contains("Nothing to do yet."), "{html}");
            let html = page(&event(&app, &mut sid, &cell, &html, &["new"], "submit", Some("After a reset")));
            assert!(html.contains(">After a reset<"), "{html}");
        }
    }
}

/// How the memory of a running page grows with its events, and how long each takes
/// (printed; run by hand).
#[test]
#[ignore]
fn memory_per_event() {
    run(|| {
        let hwm = || {
            std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmRSS")).unwrap().to_string()
        };
        let mut app = start();
        eprintln!("started: {}", hwm());
        for i in 1..=5 {
            add(&mut app, &format!("t{i}"));
        }
        eprintln!("5 added: {}", hwm());
        for k in 1..=40 {
            let t = std::time::Instant::now();
            on_row(&mut app, 1, &["done"], "click", None);
            if k % 10 == 0 {
                eprintln!("{k} clicks more: {} ({:?} the last)", hwm(), t.elapsed());
            }
        }
    })
}
