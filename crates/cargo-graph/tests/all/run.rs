//! `cargo graph run`: a program on events in a terminal, each line read an event handed in.
//! The programs are the tests' own, written on the events design (`EventHandler`s, `send`, topics),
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

/// Two counters, each a thing that handles its clicks, and a page that shows them.
fn counters() -> String {
    let html = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../graph-html/html.graph");
    format!(
        r#"include "{}";
Inc: {{ id }};
Counter: EventHandler: Button: {{ event: Init | Inc, count: events.len, inner: f"{{count}}" }};
apples: Counter: {{ id }};
pears:  Counter: {{ id }};
page: BrowserPage: {{ id, inner: Div: {{ inner: [apples, pears] }} }};
"#,
        html.display()
    )
}

#[test]
fn each_line_is_an_event_and_what_it_sends_is_printed() {
    let dir = folder("counters", &[("counter.graph", &counters())]);
    let out = run(&dir.join("counter.graph"), "Inc: { to: apples }\nInc: { to: apples }\n:show apples.count\n:show pears.count\nnot an event\n:log\n");
    // the first page at the start, then one `TextChange` for each click
    assert!(out.starts_with("page → Patch: { to: browser, changes: [{ id: Insertion"), "{out}");
    let before_log = &out[..out.find("host → Inc").expect("the log")];
    assert_eq!(before_log.matches("id: TextChange").count(), 2, "{out}");
    assert!(out.contains("\n2\n0\n"), "{out}");
    // a line that is no event says why, and the program goes on
    assert!(out.contains("E-"), "{out}");
    assert!(out.contains("host → Inc: { to: apples }"), "the log: {out}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A viewer that reads a file when it is told to (case 7 of the design, on the outside world
/// of OPEN_QUESTIONS 140): it asks `files` with `files.read`, which the host carries out, and
/// the file's answers come back to it: `Opened`, its `Chunk`s, `Ended`, or `Failed`.
const VIEWER: &str = r#"
Show: { id, value: Str };
Viewer: EventHandler: {
    event: Init | Show | Opened | Chunk | Ended | Failed,
    send:  match event { s: Show => files.read[{ path: s.value }], _ => None },
    shown: match event {
        s: Show   => f"loading {s.value}",
        Opened    => "",
        c: Chunk  => c.text,
        f: Failed => f"could not read: {f.message}",
        Init      => "",
        _         => state.shown,
    },
};
viewer: Viewer: { id };
"#;

#[test]
fn a_read_for_files_is_answered_with_the_file_beside_the_program() {
    let dir = folder("viewer", &[("viewer.graph", VIEWER), ("note.txt", "Hello from a file beside the program.\n")]);
    let out = run(&dir.join("viewer.graph"), "Show: { to: viewer, value: \"note.txt\" }\n:show viewer.shown\nShow: { to: viewer, value: \"no-such-file\" }\n:show viewer.shown\n:log\n");
    assert!(out.contains("viewer → ReadFile: { to: files, path: \"note.txt\" }"), "{out}");
    assert!(out.contains("\n\"Hello from a file beside the program.\\n\"\n"), "{out}");
    assert!(out.contains("could not read"), "{out}");
    // the answers went to the viewer, in order
    assert!(out.contains("host → Opened: { to: viewer, size: 38 }"), "{out}");
    assert!(out.contains("host → Failed: { to: viewer, reason: NotFound"), "{out}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The library's values that ask the world (OPEN_QUESTIONS 140, 141): a file's whole text and
/// its lines asked for as the values are made, a file held open and written to, an environment
/// variable watched while its value exists, and the arguments after the program's file.
const WORLD: &str = r#"
settings: FileText: { id, path: "settings.toml" };
lines:    FileLines: { id, path: "settings.toml" };
missing:  FileText: { id, path: "nope.toml" };
out:      OpenFile: { id, path: "out.log", mode: Append };
Note:     { id, text: Str };
writer:   EventHandler: { id, send: match event { n: Note => Write: { to: out, text: n.text }, _ => None } };
Toggle:   { id };
switch:   EventHandler: { id, event: Init | Toggle, on: [t for t: Toggle in events].len % 2 == 1 };
panel:    match switch.on { true => { home: EnvWatch: { id: id[switch.events.len], name: "GRAPH_RUN_TEST" } }, false => None };
asker:    EventHandler: {
    id,
    event: Init | Arguments | Found | Failed,
    send:  match event { Init => [args.get, env.get[{ name: "GRAPH_RUN_TEST" }]], _ => None },
    given: match event { a: Arguments => a.list, Init => [], _ => state.given },
};
"#;

#[test]
fn the_world_is_asked_and_answers() {
    let dir = folder("world", &[("world.graph", WORLD), ("settings.toml", "a = 1\nb = 2\n")]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .args(["run".as_ref(), dir.join("world.graph").as_os_str(), "--".as_ref(), "x".as_ref(), "y".as_ref()])
        .env_remove("GRAPH_RUN_TEST")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cargo-graph runs");
    let input = ":show settings.status\n:show settings.text\n:show lines.count\n:show missing.status\n:show missing.reason\n\
                 :show out.open\nNote: { to: writer, text: \"one\\n\" }\n:show out.written\n:show asker.given\n\
                 Toggle: { to: switch }\n:env GRAPH_RUN_TEST=hi\n:show panel.home.value\nToggle: { to: switch }\n";
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    let out = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    // each asks at its first look
    for asked in ["settings → ReadFile", "lines → ReadLines", "out → OpenRequest", "asker → ArgsGet", "asker → EnvGet"] {
        assert!(out.contains(asked), "{asked}: {out}");
    }
    let shown: Vec<&str> = out.lines().filter(|l| !l.contains(" → ")).collect();
    assert_eq!(shown[0], "Loaded", "{out}");
    assert!(shown[1].contains("a = 1\\nb = 2\\n"), "{out}");
    assert_eq!(&shown[2..5], ["2", "Missing", "NotFound"], "{out}");
    assert_eq!(shown[5], "true", "{out}");
    assert_eq!(shown[6], "1", "{out}");
    assert_eq!(shown[7], "[\"x\", \"y\"]", "{out}");
    assert_eq!(shown[8], "\"hi\"", "{out}");
    assert_eq!(std::fs::read_to_string(dir.join("out.log")).unwrap(), "one\n");
    // the watch: asked as its value appears, closed as it goes
    assert!(out.contains("panel → 1 → WatchEnv: { to: env, name: \"GRAPH_RUN_TEST\" }"), "{out}");
    assert!(out.contains("panel → 1 → Close: { to: env }"), "{out}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A timer started by a thing (case 10): `:tick` answers it with a `Tick`, which goes back
/// to whoever started it.
const TIMER: &str = r#"
Tick:       { id };
Go:         { id };
StartTimer: { id, every_ms: Int64 };
Watcher: EventHandler: {
    ticks:   [t for t: Tick in events].len,
    send:    match event { _: Go => StartTimer: { to: clock, every_ms: 1000 }, Tick | Init => None },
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
