//! `include`: refused when asked, capped in size, and never quoting what a file holds.

use graph_compiler::book::include::{Files, MAX_INCLUDE};
use graph_compiler::book::{BookProgram, Error};

fn compile(src: &str, files: Files) -> Result<BookProgram, Error> {
    graph_compiler::Source::text(src).files(files).evaluate()
}

fn err(src: &str, files: Files) -> String {
    match compile(src, files) {
        Ok(_) => panic!("builds: {src}"),
        Err(e) => format!("{}: {}", e.code, e.message),
    }
}

fn dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("graph-include-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn refused_reads_nothing() {
    let d = dir();
    std::fs::write(d.join("ok.graph"), "secret: 7;").unwrap();
    let src = format!(
        "include {:?};\nx: secret;",
        d.join("ok.graph").display().to_string()
    );
    let e = err(&src, Files::Refused);
    assert!(e.contains("include is not allowed here"), "{e}");
    // allowed, it reads
    assert!(compile(&src, Files::Read).is_ok());
}

#[test]
fn only_regular_files_of_bounded_size() {
    let e = err("include \"/dev/zero\";", Files::Read);
    assert!(e.contains("not a file"), "{e}");
    let d = dir();
    let big = d.join("big.graph");
    std::fs::write(&big, vec![b' '; MAX_INCLUDE as usize + 1]).unwrap();
    let e = err(
        &format!("include {:?};", big.display().to_string()),
        Files::Read,
    );
    assert!(e.contains("over"), "{e}");
}

#[test]
fn errors_never_quote_the_file() {
    let d = dir();
    let f = d.join("bad.graph");
    std::fs::write(&f, "root:x:0:0:hidden_word:/root:/bin/bash\n").unwrap();
    let e = err(
        &format!("include {:?};", f.display().to_string()),
        Files::Read,
    );
    assert!(!e.contains("hidden_word") && !e.contains("bash"), "{e}");
    let f = d.join("lex.graph");
    std::fs::write(&f, "a: \"unclosed hidden_word").unwrap();
    let e = err(
        &format!("include {:?};", f.display().to_string()),
        Files::Read,
    );
    assert!(!e.contains("hidden_word"), "{e}");
    let f = d.join("bin.graph");
    std::fs::write(&f, [0xffu8, 0xfe, 0x00]).unwrap();
    let e = err(
        &format!("include {:?};", f.display().to_string()),
        Files::Read,
    );
    assert!(e.contains("not text"), "{e}");
}

/// An included file checked clean is not checked again in the same thread (`CHECKED`), but a
/// statement of another file can narrow what it holds: `weights.b: "x";` gives `lib.graph`'s
/// `weights` a member that its `info.total` cannot add 1 to. That program is refused whether or
/// not `lib.graph` was checked alone first in the same thread, and whether the narrowing is
/// written in the program or in a file it includes (strict checks, OPEN_QUESTIONS 151 and 160).
#[test]
fn a_file_narrowed_from_outside_is_checked_again() {
    let d = dir().join("narrowed");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("lib.graph"), "weights: { a: 1 };\ninfo: { total: [v + 1 for [_, v] in weights.fields] };\n").unwrap();
    std::fs::write(d.join("narrows.graph"), "include \"lib.graph\";\nweights.b: \"x\";\n").unwrap();
    let evaluate = |src: &str| {
        graph_compiler::Source::text(src)
            .relative_to(Some(d.clone()))
            .evaluate()
            .map(|_| ())
            .map_err(|e| format!("{}: {}", e.code, e.message))
    };
    for src in ["include \"lib.graph\";\nweights.b: \"x\";\n", "include \"narrows.graph\";\ny: 1;\n"] {
        // each in a thread of its own, so that nothing was checked in it before
        let alone = std::thread::scope(|s| s.spawn(|| evaluate(src)).join().unwrap());
        let after = std::thread::scope(|s| {
            s.spawn(|| {
                evaluate("include \"lib.graph\";\nx: 1 + 2;\n").unwrap_or_else(|e| panic!("{e}"));
                evaluate(src)
            })
            .join()
            .unwrap()
        });
        let e = alone.clone().expect_err(src);
        assert!(e.contains("`+` cannot work on `\"x\"`"), "{e}");
        assert_eq!(after, alone, "lib.graph checked alone first changes the answer: {src}");
    }
}
