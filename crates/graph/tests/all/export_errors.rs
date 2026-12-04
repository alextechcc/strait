//! Section 12: a name the program makes visible to Rust (`name.build.visible: true;`) asks
//! for its Rust item. When it can get none, that is a compile error at the field or
//! statement that is the reason; what Rust does not see may be left out, with a note.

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
            Some((e.code, e.message.clone(), (at.line, at.column)))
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
        "s: {\n  x: Int, y: x + 1 };\ns.build.visible: true;",
        "E-UNBOUNDED",
        (2, 2),
        &["`s` is visible to Rust (`s.build.visible: true`), but has no Rust form: ", "the input `x`", "`Int"],
    );
}

#[test]
fn a_stored_field_with_no_rust_form() {
    // a struct of given fields is a store; a field in `Int32 | Str` cannot be one of its
    // fields yet (section 16)
    expect(
        "S: { b: Int32,\n  a: Int32 | Str };\nS.build.visible: true;",
        "E-UNSUPPORTED",
        (2, 2),
        &["`S` is visible to Rust (`S.build.visible: true`), but has no Rust form yet: ", "its field `a`", "Str | Int"],
    );
    expect(
        "S: { b: Int32,\n  x: Int };\nS.build.visible: true;",
        "E-UNSUPPORTED",
        (2, 2),
        &["its field `x` is in `Int", "no Rust form"],
    );
}

#[test]
fn a_field_that_is_a_struct_or_a_value() {
    expect(
        "Inc: { kind: \"inc\", n: Int32 };\ns: { b: Int32, c: b + 1,\n  a: Inc | Str };\ns.build.visible: true;",
        "E-UNSUPPORTED",
        (3, 2),
        &[
            "`s` is visible to Rust (`s.build.visible: true`), but has no Rust form yet: ",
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
        "r: 1 / 340282366920938463463374607431768211457;\nr.build.visible: true;",
        "E-VISIBLE",
        (1, 0),
        &["more than 128 bits", "no `const` Rust form"],
    );
}

#[test]
fn a_tag() {
    expect(
        "Fast: id;\nFast.build.visible: true;",
        "E-UNSUPPORTED",
        (1, 0),
        &["`Fast` is visible to Rust", "an id has no Rust item of its own yet"],
    );
}

#[test]
fn a_choice_of_structs_that_are_not_named() {
    expect(
        "C: { a: Int32 } | { b: Str };\nC.build.visible: true;",
        "E-UNSUPPORTED",
        (1, 0),
        &["`C` is visible to Rust", "not each a named definition"],
    );
}

#[test]
fn a_set_of_numbers_that_are_not_whole() {
    expect(
        "h: in [1 / 2, 1 / 3];\nh.build.visible: true;",
        "E-UNSUPPORTED",
        (1, 0),
        &["`h` is visible to Rust", "not whole numbers or texts"],
    );
}

#[test]
fn a_set_of_many_values() {
    expect(
        "Big: Int: > 0;\nBig.build.visible: true;",
        "E-UNSUPPORTED",
        (1, 0),
        &["`Big` is visible to Rust", "a set of many values has a Rust item only when its members have one sized Rust type"],
    );
}

#[test]
fn what_rust_does_not_see_is_left_out_and_the_rest_builds() {
    // Rust sees none of these, and nothing it sees needs them: no error
    let src = "Inc: { kind: \"inc\", n: Int32 };
        S: { b: Int32, a: Int32 | Str };
        T: { b: Int32, x: Int };
        u: { b: Int32, c: b + 1, a: Inc | Str };
        s: { x: Int, y: x + 1 };
        r: 1 / 3;
        Small: Int32: > 0;
        k: 3;
        k.build.visible: true;";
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
        k.build.visible: true;
        run.build.visible: true;
    }
}

#[test]
fn what_rust_does_not_see_builds_in_rust() {
    assert_eq!(left_out::k, 3);
    let g = left_out::Run::new(left_out::RunInputs { p_b: 4 });
    assert_eq!(g.q(), 5);
}

#[test]
fn a_known_struct_whose_type_name_is_taken() {
    // `b` is a `P` by its fields, and `P` is the store of the struct `P`
    expect(
        "P: { x: Int32 };\na: P: { x: 1 };\nb: { x: 2, y: 3 };\nb.build.visible: true;",
        "E-UNSUPPORTED",
        (3, 0),
        &["`b` is visible to Rust (`b.build.visible: true`), but has no Rust form yet: ", "`P`, which is another item's name"],
    );
}

// ---------------------------------------------------------------- rust-gaps G0 and G1

/// The message of the error the program is (any place), or `None` when it builds.
fn refusal(src: &str) -> Option<(&'static str, String)> {
    refused(src).map(|(c, m, _)| (c, m))
}

#[test]
fn a_field_that_needs_itself_in_an_arm_is_refused_not_built_as_a_door() {
    // inside `fact: { n: n - 1 }` the `n` is the new struct's own, so that arm is empty: the
    // Rust made from it refused every `n` but 0 at the door. It is refused, naming the field.
    for src in [
        "fact: { n: UInt8, out: match n { 0 => 1, _ => n * (fact: { n: n - 1 }).out } };\nfact.build.visible: true;",
        "fact: { n: UInt8, out: match n { 0 => 1, _ => n * (fact: { n: n - 1 }).out } };\n\
         P: { k: UInt8: <= 10, f: (fact: { n: k }).out };\nP.build.visible: true;",
    ] {
        let (code, message) = refusal(src).unwrap_or_else(|| panic!("builds:\n{src}"));
        assert_eq!(code, "E-UNSUPPORTED", "{message}");
        assert!(message.contains("is visible to Rust (`") && message.contains("`), but has no Rust form yet"), "{message}");
        assert!(message.contains("the field `n` of a struct") && message.contains("needs itself"), "{message}");
    }
}

#[test]
fn a_visible_struct_whose_only_output_fails_names_the_field() {
    // the page is the only output; it has no Rust form, and saying nothing is not an answer.
    // The `Ul`: each `Li` made from a name Rust gives keeps its parts (`with`: its name, its
    // attributes `[]`, its inner `[n]`) as a list of different kinds, which has no Rust type
    // yet (once it panicked naming the variant of `[]`, now `Empty`). The switch: its
    // `checked: false` narrowed with `done` leaves its text made from a list not known when
    // compiling (`{ ..Checkbox, checked: done }.html` builds: `components.rs`). A program's
    // `P` hides html.graph's `<p>` (book, "Where a name is looked for"): the field named is the
    // program's, never the hidden `P`'s `values` (once it was)
    for (name, src, says) in [
        (
            "Listing",
            "include \"html.graph\";\nListing: { names: [Str; _], page: Ul: { inner: [Li: { inner: n } for n in names] } };\nListing.build.visible: true;",
            "the field `page`",
        ),
        (
            "Listing",
            "include \"html.graph\";\nListing: { done: Bool, page: Switch: { checked: done } };\nListing.build.visible: true;",
            "the field `page`",
        ),
        (
            "P",
            "include \"html.graph\";\nP: { done: Bool, page: Switch: { checked: done } };\nP.build.visible: true;",
            "the field `page`",
        ),
    ] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph-html");
        let c = graph_compiler::Source::tokens(src.parse().unwrap())
            .relative_to(Some(dir))
            .lower();
        let e = match c {
            Err(e) => e,
            Ok(mut c) => graph_codegen::generate(&mut c, graph_codegen::Tooling::With)
                .err()
                .unwrap_or_else(|| panic!("builds:\n{src}")),
        };
        assert_eq!(e.code, "E-UNSUPPORTED", "{}", e.message);
        assert!(e.message.contains(&format!("`{name}` is visible to Rust (`{name}.build.visible: true`), but has no Rust form yet")), "{}", e.message);
        assert!(e.message.contains(says), "{}", e.message);
    }
}

mod known_output {
    graph::graph! {
        Thread: { ids: [Int32; _], c: { user: in ids, text: Str }, ok: true };
        Thread.build.visible: true;
    }
}

#[test]
fn a_struct_whose_only_output_is_known_still_takes_its_inputs() {
    // `c` is a set of structs (not an output) and `ok` is known: nothing reads `ids`, a field
    // nothing decides, which is an input all the same (inputs are implied, OPEN_QUESTIONS
    // 78; once `E-UNUSED-INPUT`)
    let src = "Thread: { ids: [Int32; _], c: { user: in ids, text: Str }, ok: true };\nThread.build.visible: true;";
    assert_eq!(refusal(src), None);
    let g = known_output::Thread::new(known_output::ThreadInputs { ids: vec![1, 2].into() });
    assert_eq!(g.inputs().ids.as_slice(), [1, 2]);
}

#[test]
fn a_field_in_a_list_another_input_gives_is_a_condition_rust_tests() {
    // the list's members, the map's names, a range's ends (`door_checks.rs` runs the first two)
    for src in [
        "Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 };\nPick.build.visible: true;",
        "V: { users[who: Str]: Str, selected: in [k for [k, _] in users], shown: selected };\nV.build.visible: true;",
        "B: { n: UInt8, i: in 0..n, j: i + 1 };\nB.build.visible: true;",
    ] {
        assert_eq!(refusal(src), None, "{src}");
    }
    // seen through the members anywhere else, nothing would test it: refused
    let (code, message) = refusal("P: { ids: [Int32; _], x: (in ids) + 1 };\nP.build.visible: true;").expect("builds");
    assert_eq!(code, "E-UNSUPPORTED", "{message}");
    assert!(message.contains("other than a field Rust gives"), "{message}");
}

/// What a field is to Rust is told by what it holds, never by its name: an input called
/// `add`, the name `+` reads, is an input like any other; a field that holds a computation
/// waiting for anything (`left: _`), as an operator does, is neither input nor output.
#[test]
fn an_input_named_like_an_operator_is_an_input() {
    assert_eq!(refused("S: { add: Int32, b: add + 1 };\nS.build.visible: true;"), None);
    assert_eq!(refused("S: { neg: Int32, cmp: Str, b: neg * 2 };\nS.build.visible: true;"), None);
    // the same struct with an operator: the operator is left out, the input kept
    assert_eq!(
        refused(
            "S: { x: Int32, b: x + 1,\n  plus: { left: _, right: _, value: 1 },\n  add: { left: _, right: _, value: 2 } };\nS.build.visible: true;"
        ),
        None
    );
}

mod operator_named_input {
    graph::graph! {
        S: { add: Int32, b: add + 1 };
        S.build.visible: true;
    }
}

#[test]
fn an_input_named_add_runs() {
    use operator_named_input::*;
    let s = S::new(SInputs { add: 41 });
    assert_eq!(s.b(), 42);
}

/// `Id` (book, "Identity"): an id known when compiling leaves nothing behind; a value known
/// only as the program runs to be some id, and no more, has no Rust form yet.
#[test]
fn a_value_of_id() {
    let known = "Name: { id, name: Str };\n\
                 f: { n: Str, v: Name: { name: n }, k: v.id is Id, same: v.id == Name.id }; f.build.visible: true;";
    assert_eq!(refused(known), None, "{known}");
    let (code, message, _) = refused("f: { t: Id, ok: t == t }; f.build.visible: true;").expect("refused");
    assert_eq!(code, "E-UNSUPPORTED", "{message}");
    assert!(message.contains("`Id`"), "{message}");
}

#[test]
fn a_rule_that_reads_itself_and_says_no_set_is_refused_with_help() {
    // read at a key from Rust, a rule that reads its own members is a `fn` that recurses,
    // whose answer's set is needed before the answer is worked out (OPEN_QUESTIONS 139)
    let src = "fib[n: Nat]: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] };\n\
               nth: { n: UInt8, number: fib[n] };\nnth.build.visible: true;";
    // (refused where the program is lowered, before any Rust is written)
    let e = graph_compiler::Source::tokens(src.parse().unwrap()).relative_to(None).lower().err().expect("refused");
    assert_eq!(e.code, "E-RULE", "{e}");
    assert!(e.message.contains("`fib` reads its own members at keys not known when compiling"), "{e}");
    assert!(e.to_string().contains("UInt64: …"), "{e}");
    // with the set said, it builds
    let said = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 } };\n\
                nth: { n: UInt8, number: fib[n] };\nnth.build.visible: true;";
    assert_eq!(refusal(said), None);
}
