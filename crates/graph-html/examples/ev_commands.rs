//! The commands a page program sends the browser, on the evaluator, from a script:
//! `ev_commands <program> [script]`. Each line of the script is `input <- event` (handed into
//! the input named `input`, as `App::handle_into`), an event alone (handed in where its `to`
//! says), or `? expression` (the value now). Prints each command of each `Patch` sent, and
//! anything else sent as the evaluator writes it. For writing a page's target by hand: what
//! the evaluator answers is what the Rust must send.

use graph_compiler::book::events::{App, Sent};
use graph_compiler::book::include::Files;

fn print(app: &mut App, sent: &[Sent]) {
    for s in sent {
        if s.kind() != "Patch" {
            println!("    {s}");
            continue;
        }
        let changes = s.field("changes").expect("a patch's changes").clone();
        let h = app.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
        let p = app.program().unwrap();
        for c in graph_html::commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")) {
            println!("    {c:?}");
        }
    }
}

fn main() {
    graph_compiler::guard::start();
    let args: Vec<String> = std::env::args().collect();
    let path = std::path::PathBuf::from(args.get(1).expect("ev_commands <program> [script]"));
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let script = args.get(2).map(|s| std::fs::read_to_string(s).unwrap_or_else(|e| panic!("{s}: {e}"))).unwrap_or_default();
    let (mut app, first) = App::with_files(&source, path.parent().map(|p| p.to_path_buf()), Files::Read).unwrap_or_else(|e| {
        eprintln!("the start: {e}");
        std::process::exit(1);
    });
    println!("start:");
    print(&mut app, &first);
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
        if let Some(e) = line.strip_prefix('?') {
            match app.show(e.trim()) {
                Ok(v) => println!("{} = {v}", e.trim()),
                Err(err) => println!("{} : {err}", e.trim()),
            }
            continue;
        }
        let r = match line.split_once(" <- ") {
            Some((input, e)) => app.handle_into(input.trim(), e.trim()),
            None => app.handle(line),
        };
        match r {
            Ok(out) => {
                println!("{line}:");
                print(&mut app, &out);
            }
            Err(e) => {
                println!("{line}: {e}");
                std::process::exit(1);
            }
        }
    }
}
