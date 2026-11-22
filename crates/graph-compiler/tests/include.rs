//! `include`: refused when asked, capped in size, and never quoting what a file holds.

use graph_compiler::book::include::{Files, MAX_INCLUDE};
use graph_compiler::book::{BookError, BookProgram};

fn compile(src: &str, files: Files) -> Result<BookProgram, BookError> {
    graph_compiler::Source::text(src)
        .files(files)
        .with_externs()
        .evaluate()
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
