//! `cargo graph run`: a program on events in a terminal, each line read an event handed in.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../graph/examples/state").join(name)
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

#[test]
#[ignore = "waits for the hosts and examples to move to the new events design (inputs, On, Series): an earlier-design program"]
fn each_line_is_an_event_and_what_it_sends_is_printed() {
    let out = run(&example("counter.graph"), "Inc: { to: apples }\nInc: { to: apples }\n:show apples.count\n:show pears.count\nnot an event\n:log\n");
    // the first page at the start, then one `SetText` for each click
    assert!(out.starts_with("page → Patch: { to: browser, changes: [{ id: Insert"), "{out}");
    let before_log = &out[..out.find("host → Start").expect("the log")];
    assert_eq!(before_log.matches("id: SetText").count(), 2, "{out}");
    assert!(out.contains("\n2\n0\n"), "{out}");
    // a line that is no event says why, and the program goes on
    assert!(out.contains("E-"), "{out}");
    assert!(out.contains("host → Inc: { to: apples }"), "the log: {out}");
}

#[test]
#[ignore = "waits for the hosts and examples to move to the new events design (inputs, On, Series): an earlier-design program"]
fn a_read_for_files_is_answered_with_the_file_beside_the_program() {
    let out = run(&example("viewer.graph"), "Open: { to: viewer, value: \"note.txt\" }\n:show viewer.shown\nOpen: { to: viewer, value: \"no-such-file\" }\n:show viewer.shown\n");
    assert!(out.contains("viewer → Read: { to: files, path: \"note.txt\" }"), "{out}");
    // the page is sent the file's text
    assert!(out.contains("text: \"Hello from a file beside the program.\\n\""), "{out}");
    assert!(out.contains("\n\"Hello from a file beside the program.\\n\"\n"), "{out}");
    assert!(out.contains("could not read"), "{out}");
}
