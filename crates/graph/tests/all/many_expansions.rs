//! Many `graph!` expansions in one crate, each with `extern` items (book section 12).
//!
//! rustc expands every `graph!` of a crate in the same process, often on the same thread.
//! What the compiler keeps while a program is compiled holds the program's tokens, which are
//! valid only during that one expansion; so it is kept by that compile alone (its evaluator),
//! never on the thread, and is gone when the expansion ends. These programs only build and run
//! if each expansion starts clean and leaves nothing behind. `an_error_leaves_nothing_behind`
//! builds a small crate whose first `graph!` is refused, which once crashed rustc.

pub fn hypot(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}

pub fn twice(x: i32) -> i32 {
    x * 2
}

/// A Rust type the programs carry without looking inside.
#[derive(Clone, Debug, PartialEq)]
pub struct Token(pub u32);

pub fn token_id(t: &Token) -> i32 {
    t.0 as i32
}

mod one {
    graph::graph! {
        extern hypot: fn (F64, F64) => F64 = crate::many_expansions::hypot;
        tri: { a: F64, b: F64, c: (hypot: { inputs: [a, b] }).value };
        tri.build.visible: true;
    }
}

mod two {
    graph::graph! {
        extern Token = crate::many_expansions::Token;
        extern token_id: fn (Token) => Int32 = crate::many_expansions::token_id;
        held: { t: Token, id: (token_id: { inputs: [t] }).value };
        held.build.visible: true;
    }
}

mod three {
    // the same Rust function under another name, beside one of its own
    graph::graph! {
        extern length: fn (F64, F64) => F64 = crate::many_expansions::hypot;
        extern twice: fn (Int32) => Int32 = crate::many_expansions::twice;
        both: { x: Int32, f: F64, y: (twice: { inputs: [x] }).value, d: (length: { inputs: [f, f] }).value };
        both.build.visible: true;
    }
}

mod four {
    graph::graph! {
        extern Token = crate::many_expansions::Token;
        extern twice: fn (Int32) => Int32 = crate::many_expansions::twice;
        extern token_id: fn (Token) => Int32 = crate::many_expansions::token_id;
        pair: { t: Token, n: (twice: { inputs: [(token_id: { inputs: [t] }).value] }).value };
        pair.build.visible: true;
    }
}

mod five {
    // no `extern` at all, after programs that had some
    graph::graph! {
        plain: { x: Int32, y: x + 1 };
        plain.build.visible: true;
    }
}

mod six {
    graph::graph! {
        extern hypot: fn (F64, F64) => F64 = crate::many_expansions::hypot;
        extern Token = crate::many_expansions::Token;
        tri: { a: F64, b: F64, c: (hypot: { inputs: [a, b] }).value };
        kept: { t: Token, same: t };
        tri.build.visible: true;
        kept.build.visible: true;
    }
}

#[test]
fn every_expansion_builds_and_runs() {
    assert_eq!(
        one::Tri::new(one::TriInputs { a: 3.0, b: 4.0 })
            .c(),
        5.0
    );
    let h = two::Held::new(two::HeldInputs { t: Token(7) });
    assert_eq!(h.id(), 7);
    let b = three::Both::new(three::BothInputs { x: 21, f: 1.0 });
    assert_eq!(b.y(), 42);
    assert_eq!(b.d(), 2f64.sqrt());
    let p = four::Pair::new(four::PairInputs { t: Token(5) });
    assert_eq!(p.n(), 10);
    assert_eq!(five::Plain::new(five::PlainInputs { x: 1 }).y(), 2);
    assert_eq!(
        six::Tri::new(six::TriInputs { a: 6.0, b: 8.0 })
            .c(),
        10.0
    );
    let k = six::Kept::new(six::KeptInputs { t: Token(3) });
    assert_eq!(*k.same(), Token(3));
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    /// A crate whose first `graph!` is refused (with `extern` items), followed by more: rustc
    /// must report the refusal and the other expansions' outcome, and not crash; and each
    /// refusal points at the tokens of the program it is about. Before the
    /// thread was cleaned when an expansion ended, the second expansion dropped the first one's
    /// tokens and rustc stopped with "use-after-free in `proc_macro` handle".
    #[test]
    #[ignore = "slow: the full tier"]
    fn an_error_leaves_nothing_behind() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
        let krate = tmp.join("graph_error_then_more");
        std::fs::create_dir_all(krate.join("src")).unwrap();
        let path = |c: &str| here.join("..").join(c).display().to_string();
        std::fs::write(
            krate.join("Cargo.toml"),
            format!(
                "[package]\nname = \"graph_error_then_more\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\
             [workspace]\n[dependencies]\ngraph = {{ path = {:?} }}\n\
             graph-runtime = {{ path = {:?} }}\ngraph-std = {{ path = {:?} }}\n",
                path("graph"),
                path("graph-runtime"),
                path("graph-std"),
            ),
        )
        .unwrap();
        // the workspace's versions of the other crates, so no index is needed
        std::fs::copy(here.join("../../Cargo.lock"), krate.join("Cargo.lock")).unwrap();
        let program = |body: &str| {
            format!(
                "graph::graph! {{\n extern hypot: fn (F64, F64) => F64 = crate::hypot;\n \
             extern Token = crate::Token;\n {body}\n}}"
            )
        };
        let src = format!(
            "pub fn hypot(a: f64, b: f64) -> f64 {{ (a * a + b * b).sqrt() }}\n\
         #[derive(Clone, Debug, PartialEq)]\n\
         pub struct Token;\n\
         mod a {{ {} }}\nmod b {{ {} }}\nmod c {{ {} }}\nmod d {{ {} }}\nmod e {{ {} }}\n",
            program("odd: Int8: > 200; odd.build.visible: true;"),
            program("tri: { a: F64, b: F64, c: (hypot: { inputs: [a, b] }).value }; tri.build.visible: true;"),
            program("kept: { t: Token, same: t }; kept.build.visible: true;"),
            // an error of another code, at a token inside a statement
            program("box: { w: 1, h: w.z }; box.build.visible: true;"),
            // an error in an included file: Rust points at the `include` statement
            program("include \"bad.graph\";\n y: 1; y.build.visible: true;"),
        );
        std::fs::write(krate.join("src/lib.rs"), &src).unwrap();
        std::fs::write(
            krate.join("bad.graph"),
            "// nothing is in it\nnone: Int8: > 200;\n",
        )
        .unwrap();
        // the line of `src/lib.rs` (1-based) that starts with `text`, and the column after the
        // space it is written with
        let line_of = |text: &str| {
            src.lines()
                .position(|l| l.trim_start().starts_with(text))
                .map(|i| i + 1)
                .unwrap_or_else(|| panic!("{text}"))
        };
        let out = std::process::Command::new(env!("CARGO"))
            .args(["build", "--offline", "--quiet"])
            .current_dir(&krate)
            .env("CARGO_TARGET_DIR", tmp.join("graph_error_then_more_target"))
            .env_remove("RUSTC_WRAPPER")
            .output()
            .expect("cargo runs");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success(),
            "the refused program must not build:\n{err}"
        );
        assert!(err.contains("E-NEVER"), "the refusal is reported:\n{err}");
        for crash in ["use-after-free", "internal compiler error", "panicked"] {
            assert!(!err.contains(crash), "rustc crashed ({crash}):\n{err}");
        }
        // the other two expansions built: the three refusals are the only errors rustc reports
        let errors: Vec<&str> = err
            .lines()
            .filter(|l| l.starts_with("error") && !l.contains("could not compile"))
            .collect();
        assert_eq!(errors.len(), 3, "{err}");
        // each points at the tokens it is about, not at the whole `graph!`: the statement whose
        // set is empty, the field read of a value with no such field, and the `include` of the file with
        // the error
        for (code, at) in [
            (
                "E-NEVER: `odd` has no value",
                format!("src/lib.rs:{}:2", line_of("odd:")),
            ),
            ("E-NO-FIELD", format!("src/lib.rs:{}:20", line_of("box:"))),
            (
                "E-NEVER: `none` has no value",
                format!("src/lib.rs:{}:2", line_of("include")),
            ),
        ] {
            let i = err.find(code).unwrap_or_else(|| panic!("{code}:\n{err}"));
            let next = err[i..].lines().find(|l| l.trim_start().starts_with("-->"));
            assert!(
                next.is_some_and(|l| l.trim_end().ends_with(&at)),
                "{code} at {at}:\n{err}"
            );
        }
    }
}
