//! `cargo graph --tuning <file>`: the program's tuning file, read as more statements of the
//! program (book, "A tuning file"): it changes the Rust `expand` prints, and `lint` tells a
//! contradiction at the program's line, naming the tuning file.

use std::process::Command;

fn graph(args: &[&str], dir: &std::path::Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph")).args(args).current_dir(dir).output().expect("cargo-graph runs");
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[test]
fn the_tuning_file_named_on_the_command_line_is_read() {
    let dir = std::env::temp_dir().join(format!("graph-tuning-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("app.graph"), "App: { n: Int32, xs: [Int32; _], label: f\"{n} items\", all: xs.sum };\nApp.build.visible: true;\n").unwrap();
    std::fs::write(dir.join("fast.graph"), "App.build.memoize: Recomputed;\n").unwrap();
    let cells = |t: &str| t.matches("OnceCell").count();
    let (ok, plain) = graph(&["expand", "app.graph"], &dir);
    assert!(ok, "{plain}");
    let (ok, tuned) = graph(&["expand", "--tuning", "fast.graph", "app.graph"], &dir);
    assert!(ok, "{tuned}");
    assert!(cells(&tuned) < cells(&plain), "{tuned}");
    // the same file named nowhere: nothing read
    let (ok, again) = graph(&["expand", "app.graph"], &dir);
    assert!(ok && cells(&again) == cells(&plain), "{again}");
    // a tuning file the program's `App` contradicts
    std::fs::write(dir.join("app.graph"), "App: { n: Int32, build: { memoize: Memoized } };\nApp.build.visible: true;\n").unwrap();
    let (ok, text) = graph(&["lint", "--tuning", "fast.graph", "app.graph"], &dir);
    assert!(!ok, "{text}");
    assert!(text.contains("E-NEVER") && text.contains("app.graph:1") && text.contains("`fast.graph`"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
