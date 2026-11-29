//! Programs on events (`examples/state/*.graph`), each run by `graph_html::run` as a browser
//! would click it: the first page, then for each click the event handed in and the commands
//! the browser is sent. Two counters (each an `EventHandler`), a to-do list whose rows are things
//! (a row added is one `Insertion` by key, a row deleted fades out), and a file viewer (a `Read`
//! for `files`, answered by the host).
//!
//!     cargo run -p graph --example state
//!
//! What it prints is in `state.out`.

use graph_html::patch::{CommandsJson, Step};
use graph_html::run::{BrowserEvent, Out, Running};
use std::fmt::Write;
use std::path::PathBuf;

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/state").join(format!("{name}.graph"))
}

fn at(steps: &[Step]) -> Vec<Step> {
    steps.to_vec()
}

/// What was sent outside, written out: a page's commands as JSON, anything else as the
/// language writes it.
fn written(out: &mut String, sent: &[Out]) {
    for o in sent {
        match o {
            Out::Patch { page, commands } => writeln!(out, "    {page} → browser: {}", CommandsJson(commands)).unwrap(),
            Out::Other(s) => {
                let from = s.from.as_ref().and_then(|f| f.id_name()).unwrap_or_else(|| "host".into());
                writeln!(out, "    {from} → {s}").unwrap()
            }
        }
    }
}

/// Hands in what a browser reports, and writes it all down.
fn click(out: &mut String, run: &mut Running, e: BrowserEvent) -> Vec<Out> {
    let (handed, sent) = run.interact("page", &e).unwrap_or_else(|err| panic!("{e:?}: {err}"));
    writeln!(out, "  {} {}", e.name, handed).unwrap();
    written(out, &sent);
    sent
}

/// What `main` prints (`tests/examples.rs` compares it with `state.out`).
pub fn run() -> String {
    let mut out = String::new();

    writeln!(out, "== counter").unwrap();
    let (mut run, first) = Running::from_file(example("counter")).unwrap_or_else(|e| panic!("counter: {e}"));
    written(&mut out, &first);
    // apples: +1, +1, reset, +1; pears: +1
    let apples = |n: u32| BrowserEvent::click(at(&[Step::Key("app".into()), Step::Place(0), Step::Place(n)]));
    for n in [1, 1, 2, 1] {
        click(&mut out, &mut run, apples(n));
    }
    click(&mut out, &mut run, BrowserEvent::click(at(&[Step::Key("app".into()), Step::Place(1), Step::Place(1)])));
    writeln!(out, "  apples.count = {}, pears.count = {}", run.show("apples.count").unwrap(), run.show("pears.count").unwrap()).unwrap();

    writeln!(out, "== todos").unwrap();
    let (mut run, first) = Running::from_file(example("todos")).unwrap_or_else(|e| panic!("todos: {e}"));
    written(&mut out, &first);
    let submit = |v: &str| BrowserEvent { at: at(&[Step::Place(0), Step::Place(0)]), name: "submit".into(), value: Some(v.into()), time_ms: None };
    for title in ["milk", "eggs", "tea"] {
        click(&mut out, &mut run, submit(title));
    }
    // the second row toggled, then the first deleted: it fades out (a row's key is the place
    // of its `Add` in the whole run)
    let keys = run.show("todos.rows.keys").unwrap();
    let keys: Vec<String> = keys.trim_matches(['[', ']']).split(',').map(|k| k.trim().to_string()).collect();
    writeln!(out, "  todos.rows.keys = [{}]", keys.join(", ")).unwrap();
    click(&mut out, &mut run, BrowserEvent::click(at(&[Step::Place(0), Step::Place(1), Step::Key(keys[1].clone()), Step::Place(0)])));
    click(&mut out, &mut run, BrowserEvent::click(at(&[Step::Place(0), Step::Place(1), Step::Key(keys[0].clone()), Step::Place(2)])));
    writeln!(out, "  page: {}", run.page_html("page").unwrap()).unwrap();

    writeln!(out, "== viewer").unwrap();
    let (mut run, first) = Running::from_file(example("viewer")).unwrap_or_else(|e| panic!("viewer: {e}"));
    written(&mut out, &first);
    let open = BrowserEvent { at: at(&[Step::Place(0), Step::Place(0)]), name: "submit".into(), value: Some("note.txt".into()), time_ms: None };
    let sent = click(&mut out, &mut run, open);
    // the host reads the file and answers whoever sent the `Read`
    for o in &sent {
        if let Out::Other(s) = o {
            if s.kind() == "Read" {
                let back = run.reply(s, "ReadCompleted: { request, contents: \"hello\" }").unwrap();
                writeln!(out, "  answered: ReadCompleted").unwrap();
                written(&mut out, &back);
            }
        }
    }
    writeln!(out, "  log:").unwrap();
    for line in run.log() {
        // (a page's commands are long: their kind is enough here)
        let line = match line.find("changes:") {
            Some(at) => format!("{}changes: … }}", &line[..at]),
            None => line,
        };
        writeln!(out, "    {line}").unwrap();
    }
    out
}

fn main() {
    print!("{}", run());
}
