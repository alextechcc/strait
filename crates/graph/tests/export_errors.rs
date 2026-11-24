//! Section 12: a name the program exports by its own `export` line asks for its Rust item.
//! When it can get none, that is a compile error at the field or statement that is the
//! reason; what the program does not export may be left out, with a note.

/// The error the program is, with where it points (line, column from 0), or `None` when it
/// builds.
fn refused(src: &str) -> Option<(&'static str, String, (usize, usize))> {
    let mut c = graph_compiler::Source::tokens(src.parse().unwrap())
        .relative_to(None)
        .lower()
        .unwrap_or_else(|e| panic!("does not even lower: {e}\n{src}"));
    match graph_codegen::generate(&mut c, graph_codegen::Tooling::With) {
        Ok(_) => None,
        Err(e) => {
            let at = e.at.start();
            Some((e.code, e.message, (at.line, at.column)))
        }
    }
}

fn expect(src: &str, code: &str, at: (usize, usize), says: &[&str]) {
    let (c, message, where_) = refused(src).unwrap_or_else(|| panic!("builds:\n{src}"));
    assert_eq!(c, code, "{message}");
    assert_eq!(where_, at, "{message}");
    for s in says {
        assert!(message.contains(s), "`{s}` not in: {message}");
    }
}

#[test]
fn an_input_with_no_size() {
    // the struct Rust runs: `x` is an `Int`, which has no Rust form (section 12)
    expect(
        "s: {\n  x: Int, y: x + 1 };\nexport s;",
        "E-UNBOUNDED",
        (2, 2),
        &["`s` is exported, but has no Rust form: ", "the input `x`", "`Int"],
    );
}

#[test]
fn a_stored_field_with_no_rust_form() {
    // a struct of given fields is a store; a field in `Int32 | Str` cannot be one of its
    // fields yet (section 16)
    expect(
        "S: { b: Int32,\n  a: Int32 | Str };\nexport S;",
        "E-UNSUPPORTED",
        (2, 2),
        &["`S` is exported, but has no Rust form yet: ", "its field `a`", "Str | Int"],
    );
    expect(
        "S: { b: Int32,\n  x: Int };\nexport S;",
        "E-UNSUPPORTED",
        (2, 2),
        &["its field `x` is in `Int", "no Rust form"],
    );
}

#[test]
fn a_field_that_is_a_struct_or_a_value() {
    expect(
        "Inc: { kind: \"inc\", n: Int32 };\ns: { b: Int32, c: b + 1,\n  a: Inc | Str };\nexport s;",
        "E-UNSUPPORTED",
        (3, 2),
        &[
            "`s` is exported, but has no Rust form yet: ",
            "the field `a: (Inc | Str)`",
            "a run-time choice of structs and other values",
        ],
    );
}

#[test]
fn an_exact_number_beyond_128_bits_that_is_not_whole() {
    // `1 / 3` is a `const` `Ratio<i32>` (`rationals_rust.rs`); a `BigRational` cannot be made
    // in `const` code
    expect(
        "r: 1 / 340282366920938463463374607431768211457;\nexport r;",
        "E-EXPORT",
        (1, 0),
        &["more than 128 bits", "no `const` Rust form"],
    );
}

#[test]
fn a_tag() {
    expect(
        "tag Fast;\nexport Fast;",
        "E-UNSUPPORTED",
        (1, 4),
        &["`Fast` is exported", "a tag has no Rust item of its own yet"],
    );
}

#[test]
fn a_choice_of_structs_that_are_not_named() {
    expect(
        "C: { a: Int32 } | { b: Str };\nexport C;",
        "E-UNSUPPORTED",
        (1, 0),
        &["`C` is exported", "not each a named definition"],
    );
}

#[test]
fn a_set_of_numbers_that_are_not_whole() {
    expect(
        "h: in [1 / 2, 1 / 3];\nexport h;",
        "E-UNSUPPORTED",
        (1, 0),
        &["`h` is exported", "not whole numbers or texts"],
    );
}

#[test]
fn a_set_of_many_values() {
    expect(
        "Big: Int & > 0;\nexport Big;",
        "E-UNSUPPORTED",
        (1, 0),
        &["`Big` is exported", "a set of many values has a Rust item only when its members have one sized Rust type"],
    );
}

#[test]
fn what_is_not_exported_is_left_out_and_the_rest_builds() {
    // none of these is exported, and nothing exported needs them: no error
    let src = "Inc: { kind: \"inc\", n: Int32 };
        S: { b: Int32, a: Int32 | Str };
        T: { b: Int32, x: Int };
        u: { b: Int32, c: b + 1, a: Inc | Str };
        s: { x: Int, y: x + 1 };
        r: 1 / 3;
        Small: Int32 & > 0;
        k: 3;
        export k;";
    assert_eq!(refused(src), None);
}

mod left_out {
    // the same, built by Rust: `k` is made, the others are not
    graph::graph! {
        S: { b: Int32, a: Int32 | Str };
        s: { x: Int, y: x + 1 };
        T: { b: Int32, x: Int };
        // `T`'s `x` is never needed, so `run` builds without a store for `T`
        run: { p: T, q: p.b + 1 };
        k: 3;
        export k;
        export run;
    }
}

#[test]
fn what_is_not_exported_builds_in_rust() {
    assert_eq!(left_out::k, 3);
    let mut g = left_out::Run::new(left_out::RunInputs { p_b: 4 });
    assert_eq!(g.settle().q(), 5);
}

#[test]
fn a_known_struct_whose_type_name_is_taken() {
    // `b` is a `P` by its fields, and `P` is the store of the struct `P`
    expect(
        "P: { x: Int32 };\na: P & { x: 1 };\nb: { x: 2, y: 3 };\nexport b;",
        "E-UNSUPPORTED",
        (3, 0),
        &["`b` is exported, but has no Rust form yet: ", "`P`, which is another item's name"],
    );
}
