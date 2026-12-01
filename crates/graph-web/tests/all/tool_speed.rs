//! How long the editor's questions take on every example of the Examples menu: where a word
//! is defined and read (`/api/definition`), the hover card (`/api/inspect`), the Docs pane's
//! outline (`/api/outline`), the names of the notebook (`/api/symbols`), what is wrong with
//! its names (`/api/diagnostics`) and completion (`/api/complete_at`), each asked at words
//! spread over the cells, after a run of the notebook (`/api/notebook`) and the questions the
//! page asks after each run (the diagnostics and the names, which make the text's file for
//! the questions after them); then an edit, and a definition and a card asked again. A request the server
//! does not answer (404) is left out. `TOOL_SPEED=1` prints every time; the table is what
//! IMPLEMENTATION_LOG, "repl-tooling", reports. Run in a release build:
//! `cargo test --release -p graph-web --test all tool_speed -- --ignored --nocapture`.

use graph_web::examples::{example_notebook, EXAMPLES};
use graph_web::{App, Limits, Request};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn ask(app: &App, sid: &mut Option<String>, method: &str, path: &str, body: &[(&str, &str)]) -> Option<(Value, Duration)> {
    let body = body.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
    let (query, body) = if method == "GET" { (body, String::new()) } else { (String::new(), body) };
    let t = Instant::now();
    let r = app.handle(&Request { method: method.into(), path: path.into(), query, body, session: sid.clone(), client: None });
    let took = t.elapsed();
    if let Some(s) = r.set_session {
        *sid = Some(s);
    }
    if r.status == 404 {
        return None;
    }
    Some((serde_json::from_str(&r.body).unwrap_or(Value::Null), took))
}

/// The char offsets of the words of a cell (not in a comment or a text), as a reader puts
/// the caret: in the middle of each.
fn words(code: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for (ln, line) in code.lines().enumerate() {
        let before: usize = code.lines().take(ln).map(|l| l.chars().count() + 1).sum();
        let cs: Vec<char> = line.chars().collect();
        let (mut i, mut quoted) = (0, false);
        while i < cs.len() {
            let c = cs[i];
            if !quoted && c == '/' && cs.get(i + 1) == Some(&'/') {
                break;
            }
            if c == '"' {
                quoted = !quoted;
            }
            if !quoted && (c.is_alphabetic() || c == '_') && (i == 0 || !(cs[i - 1].is_alphanumeric() || cs[i - 1] == '_')) {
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
    }
    out
}

/// At most `n` of `xs`, spread evenly.
fn spread<T: Clone>(xs: &[T], n: usize) -> Vec<T> {
    if xs.len() <= n {
        return xs.to_vec();
    }
    (0..n).map(|k| xs[k * xs.len() / n].clone()).collect()
}

#[derive(Default)]
struct Times {
    kind: &'static str,
    all: Vec<Duration>,
    fell_back: usize,
}

impl Times {
    fn row(&self) -> String {
        if self.all.is_empty() {
            return format!("{:<12} -", self.kind);
        }
        let mut s = self.all.clone();
        s.sort();
        let sum: Duration = s.iter().sum();
        format!(
            "{:<12} n {:>4}  mean {:>6} ms  median {:>6} ms  max {:>6} ms{}",
            self.kind,
            s.len(),
            (sum / s.len() as u32).as_millis(),
            s[s.len() / 2].as_millis(),
            s[s.len() - 1].as_millis(),
            if self.fell_back > 0 { format!("  (Rust path {} times)", self.fell_back) } else { String::new() }
        )
    }
}

mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: measures; run in release"]
    fn the_editors_questions_on_every_example() {
        let app = App::with_worker(Limits { timeout: Duration::from_secs(120), ..Limits::default() }, env!("CARGO_BIN_EXE_graph-web"));
        // (the library's outline, made once and kept: not part of any request's time)
        app.make_tools_ready().expect("the library's outline");
        let show = std::env::var("TOOL_SPEED").is_ok();
        let only = std::env::var("TOOL_SPEED_ONLY").ok();
        let per = std::env::var("TOOL_SPEED_WORDS").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
        let mut total: Vec<Times> = ["notebook", "definition", "inspect", "outline", "symbols", "diagnostics", "complete", "edited def", "edited card", "edited diag"]
            .iter()
            .map(|k| Times { kind: k, ..Default::default() })
            .collect();
        for ex in EXAMPLES {
            if only.as_deref().is_some_and(|o| !o.split(',').any(|x| x == ex.id)) {
                continue;
            }
            let cells = example_notebook(ex.id).expect("its cells");
            let sent: Vec<Value> = cells
                .iter()
                .enumerate()
                .map(|(k, c)| json!({ "id": format!("c{k}"), "code": if c.markdown { "" } else { c.code.as_str() } }))
                .collect();
            let cells_json = Value::Array(sent.clone()).to_string();
            let mut sid = None;
            let mut mine: Vec<Times> = total.iter().map(|t| Times { kind: t.kind, ..Default::default() }).collect();
            let note = |mine: &mut Vec<Times>, k: usize, r: Option<(Value, Duration)>| {
                if let Some((v, t)) = r {
                    if t > Duration::from_millis(500) && std::env::var("TOOL_SPEED_WHY").is_ok() {
                        eprintln!("    slow: {} {} ms {} ({})", mine[k].kind, t.as_millis(), v["name"], v["answered_by"]);
                    }
                    if v["answered_by"] == "compiler" {
                        mine[k].fell_back += 1;
                        if std::env::var("TOOL_SPEED_WHY").is_ok() {
                            eprintln!("    compiler: {} {} ({})", mine[k].kind, v["name"], v["why"]);
                        }
                    }
                    if v["error"].is_string() && std::env::var("TOOL_SPEED_WHY").is_ok() {
                        eprintln!("    error: {} {}", mine[k].kind, v["error"]);
                    }
                    mine[k].all.push(t);
                }
            };
            let r = ask(&app, &mut sid, "POST", "/api/notebook", &[("cells", &cells_json)]);
            note(&mut mine, 0, r);
            // as the page does after each run: what is wrong with the names, and the names
            let r = ask(&app, &mut sid, "POST", "/api/diagnostics", &[("cells", &cells_json)]);
            note(&mut mine, 5, r);
            let r = ask(&app, &mut sid, "POST", "/api/symbols", &[("cells", &cells_json)]);
            note(&mut mine, 4, r);
            let places: Vec<(usize, usize)> = cells
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.markdown)
                .flat_map(|(k, c)| words(&c.code).into_iter().map(move |o| (k, o)))
                .collect();
            for (cell, offset) in spread(&places, per) {
                let (c, o) = (cell.to_string(), offset.to_string());
                let body = [("cells", cells_json.as_str()), ("cell", c.as_str()), ("offset", o.as_str())];
                let r = ask(&app, &mut sid, "POST", "/api/definition", &body);
                note(&mut mine, 1, r);
                let r = ask(&app, &mut sid, "POST", "/api/inspect", &body);
                note(&mut mine, 2, r);
                let r = ask(&app, &mut sid, "POST", "/api/complete_at", &body);
                note(&mut mine, 6, r);
            }
            let r = ask(&app, &mut sid, "POST", "/api/outline", &[("cells", &cells_json)]);
            note(&mut mine, 3, r);
            // an edit (a cell added), then a definition and a card asked again: what the edit
            // did not change is not worked out again
            if let Some(&(cell, offset)) = places.get(places.len() / 2) {
                let mut edited = sent.clone();
                edited.push(json!({ "id": "edited", "code": "edited_name_: 1;" }));
                let edited = Value::Array(edited).to_string();
                let _ = ask(&app, &mut sid, "POST", "/api/notebook", &[("cells", &edited)]);
                let r = ask(&app, &mut sid, "POST", "/api/diagnostics", &[("cells", &edited)]);
                note(&mut mine, 9, r);
                let (c, o) = (cell.to_string(), offset.to_string());
                let body = [("cells", edited.as_str()), ("cell", c.as_str()), ("offset", o.as_str())];
                let r = ask(&app, &mut sid, "POST", "/api/definition", &body);
                note(&mut mine, 7, r);
                let r = ask(&app, &mut sid, "POST", "/api/inspect", &body);
                note(&mut mine, 8, r);
            }
            if show {
                eprintln!("{}:", ex.id);
                for t in &mine {
                    if !t.all.is_empty() {
                        eprintln!("  {}", t.row());
                    }
                }
            }
            for (t, m) in total.iter_mut().zip(mine) {
                t.all.extend(m.all);
                t.fell_back += m.fell_back;
            }
        }
        eprintln!("all-examples:");
        for t in &total {
            eprintln!("  {}", t.row());
        }
    }
}
