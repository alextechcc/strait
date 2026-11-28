//! Scratch experiments (removed before committing).
use graph_compiler::Source;

fn try_(src: &str, expr: &str) {
    let r = Source::text(&format!("{src}\nasked: {expr};")).evaluate();
    match r {
        Ok(p) => eprintln!("{expr} => {:?}", p.show("asked").map_err(|e| e.to_string())),
        Err(e) => eprintln!("{expr} => BUILD {e}"),
    }
}

#[test]
fn scratch() {
    let src = std::fs::read_to_string("/tmp/claude-1000/-home-alex-src-newlang/8d19ff31-6d03-4daf-b93b-78812b78ffcf/scratchpad/s.graph").unwrap();
    let asks = std::fs::read_to_string("/tmp/claude-1000/-home-alex-src-newlang/8d19ff31-6d03-4daf-b93b-78812b78ffcf/scratchpad/asks.txt").unwrap();
    for a in asks.lines().filter(|l| !l.trim().is_empty()) {
        try_(&src, a);
    }
}

#[test]
fn scratch_app() {
    use graph_compiler::book::events::App;
    let dir = "/tmp/claude-1000/-home-alex-src-newlang/8d19ff31-6d03-4daf-b93b-78812b78ffcf/scratchpad";
    let src = std::fs::read_to_string(format!("{dir}/app.graph")).unwrap();
    let steps = std::fs::read_to_string(format!("{dir}/app.txt")).unwrap();
    let recompile = std::env::var("RECOMPILE").is_ok();
    let made = if recompile {
        App::recompiling(&src, Some(dir.into()), graph_compiler::book::include::Files::Read)
    } else {
        App::with_files(&src, Some(dir.into()), graph_compiler::book::include::Files::Read)
    };
    let (mut app, first) = match made {
        Ok(x) => x,
        Err(e) => {
            eprintln!("start => ERR {e}");
            return;
        }
    };
    eprintln!("start => {:?}", first.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    for l in steps.lines().filter(|l| !l.trim().is_empty()) {
        if l == "?log" {
            for x in app.log() {
                eprintln!("log => {}", &x[..x.len().min(200)]);
            }
            continue;
        }
        if let Some(e) = l.strip_prefix('!') {
            match app.handle(e) {
                Ok(out) => eprintln!("{e} => {:?}", out.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
                Err(err) => eprintln!("{e} => ERR {err}"),
            }
        } else {
            eprintln!("{l} => {:?}", app.show(l).map_err(|e| e.to_string()));
        }
    }
}
