//! `cargo graph run`: a program on events in a terminal, each line read an event handed in.
//! The programs are the tests' own, written on the new events design (inputs, `EventMapping`, topics),
//! each in a folder of its own with the files it reads.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A folder of the test's own, holding `files` (name, text).
fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cargo-graph-run-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (f, text) in files {
        std::fs::write(dir.join(f), text).unwrap();
    }
    dir
}

/// What `cargo graph run` prints for the program at `file` given `input`.
fn run(file: &PathBuf, input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("run")
        .arg(file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cargo-graph runs");
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

/// Two counters, each a thing whose input is its clicks, and a page that shows them.
fn counters() -> String {
    let html = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../graph-html/html.graph");
    format!(
        r#"include "{}";
Inc: {{ id }};
Counter: Component: {{ steps: [Inc; _], count: steps.len, view: button: {{ onclick: Inc, body: f"{{count}}" }} }};
apples: Counter: {{ id }};
pears:  Counter: {{ id }};
page: BrowserPage: {{ id, view: div: {{ body: [apples, pears] }} }};
"#,
        html.display()
    )
}

#[test]
fn each_line_is_an_event_and_what_it_sends_is_printed() {
    let dir = folder("counters", &[("counter.graph", &counters())]);
    let out = run(&dir.join("counter.graph"), "Inc: { to: apples }\nInc: { to: apples }\n:show apples.count\n:show pears.count\nnot an event\n:log\n");
    // the first page at the start, then one `SetText` for each click
    assert!(out.starts_with("page → Patch: { to: browser, changes: [{ id: Insert"), "{out}");
    let before_log = &out[..out.find("host → Start").expect("the log")];
    assert_eq!(before_log.matches("id: SetText").count(), 2, "{out}");
    assert!(out.contains("\n2\n0\n"), "{out}");
    // a line that is no event says why, and the program goes on
    assert!(out.contains("E-"), "{out}");
    assert!(out.contains("host → Inc: { to: apples }"), "the log: {out}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A viewer that reads a file when it is told to (case 7 of the design): its `EventMapping` sends a
/// `Read` to `files`, which the host carries out, and the answer comes back into its input.
const VIEWER: &str = r#"
Open:          { id, value: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };
Viewer: {
    steps: [Event; _],
    read:  EventMapping: { each: steps, send: match event { o: Open => Read: { to: files, path: o.value }, _ => None } },
    shown: match steps {
        [o: Open, ..]          => f"loading {o.value}",
        [r: ReadCompleted, ..] => r.contents,
        [f: ReadFailed, ..]    => f"could not read: {f.error}",
        _                      => "",
    },
};
viewer: Viewer: { id };
"#;

#[test]
fn a_read_for_files_is_answered_with_the_file_beside_the_program() {
    let dir = folder("viewer", &[("viewer.graph", VIEWER), ("note.txt", "Hello from a file beside the program.\n")]);
    let out = run(&dir.join("viewer.graph"), "Open: { to: viewer, value: \"note.txt\" }\n:show viewer.shown\nOpen: { to: viewer, value: \"no-such-file\" }\n:show viewer.shown\n");
    assert!(out.contains("viewer → Read: { to: files, path: \"note.txt\" }"), "{out}");
    assert!(out.contains("\n\"Hello from a file beside the program.\\n\"\n"), "{out}");
    assert!(out.contains("could not read"), "{out}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A timer started by a thing (case 10): `:tick` answers it with a `Tick`, which goes back
/// into the input of whoever started it.
const TIMER: &str = r#"
Tick:       { id };
Go:         { id };
StartTimer: { id, every_ms: Int64 };
Watcher: {
    steps: [Go | Tick; _],
    ticks: [t for t: Tick in steps].len,
    start: EventMapping: { each: steps, send: match event { _: Go => StartTimer: { to: clock, every_ms: 1000 }, _ => None } },
};
watcher: Watcher: { id };
"#;

#[test]
fn a_timer_started_is_ticked_by_the_host() {
    let dir = folder("timer", &[("timer.graph", TIMER)]);
    let out = run(&dir.join("timer.graph"), "Go: { to: watcher }\n:tick\n:tick\n:show watcher.ticks\n");
    assert!(out.contains("watcher → StartTimer: { to: clock, every_ms: 1000 }"), "{out}");
    assert!(out.contains("\n2\n"), "{out}");
    let _ = std::fs::remove_dir_all(dir);
}
