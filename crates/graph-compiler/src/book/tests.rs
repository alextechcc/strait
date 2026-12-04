//! Unit tests of the book's evaluator. The conformance tests of the book's claims are in
//! `crates/graph-compiler/tests/sections/`; these look at how the evaluator does it: the sets it
//! keeps, the residual terms it leaves for run time, and its error codes.

use crate::cx::Term;

fn show(src: &str, path: &str) -> String {
    match crate::Source::text(src).evaluate() {
        Ok(p) => p.show(path).unwrap_or_else(|e| format!("ERR {}", e.code)),
        Err(e) => format!("BUILD {}", e.code),
    }
}

fn ty(src: &str, path: &str) -> String {
    match crate::Source::text(src).evaluate() {
        Ok(p) => p
            .type_of(path)
            .unwrap_or_else(|e| format!("ERR {}", e.code)),
        Err(e) => format!("BUILD {e}"),
    }
}

/// The set of values at `path` once its inputs are given: each field nobody narrows read as
/// one member to choose (`Source::over_inputs`, as the REPL's `:type` and what is left for
/// Rust read it). Read in the program, by `ty`, such a field is its set (OPEN_QUESTIONS 95).
fn ty_given(src: &str, path: &str) -> String {
    match crate::Source::text(src).over_inputs().evaluate() {
        Ok(p) => p
            .type_of(path)
            .unwrap_or_else(|e| format!("ERR {}", e.code)),
        Err(e) => format!("BUILD {e}"),
    }
}

fn build_error(src: &str) -> String {
    match crate::Source::text(src).evaluate() {
        Ok(_) => "builds".into(),
        Err(e) => e.code.to_string(),
    }
}

/// The residual term left for the value at `path`, written out: what is left for run time,
/// each field nobody narrows an input given then (`choosing`, OPEN_QUESTIONS 95).
fn residual(src: &str, path: &str) -> String {
    let p = crate::Source::text(src)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    let mut ev = p.ev.borrow_mut();
    ev.choosing += 1;
    let v = ev.read_path(path).unwrap();
    let t = ev.term_of(&v).expect("a term");
    fn w(cx: &crate::cx::Cx, t: u32) -> String {
        match &cx.terms[t as usize] {
            Term::Const(v) => format!("{v}"),
            Term::Sym(_) => "x".into(),
            Term::Field(b, k) => format!("{}.{}", w(cx, *b), k),
            Term::Cast(x) => format!("cast({})", w(cx, *x)),
            Term::Prim(op, a) => format!(
                "{op:?}({})",
                a.iter().map(|x| w(cx, *x)).collect::<Vec<_>>().join(", ")
            ),
            Term::Select(c, a, b) => format!("select({}, {}, {})", w(cx, *c), w(cx, *a), w(cx, *b)),
            Term::TagIs(x, k) => format!("is({}, {k:?})", w(cx, *x)),
            other => format!("{other:?}"),
        }
    }
    w(&ev.cx, t)
}

#[test]
fn statements_in_pieces_and_any_order() {
    assert_eq!(show("b: a * 2;\na: Int32;\na: > 0;\na: 3;", "b"), "6");
    assert_eq!(build_error("a: Int8;\na: > 200;\nb: 1;"), "E-NEVER");
    assert_eq!(build_error("a: Int8: > 200;\nb: a + 1;"), "E-NEVER");
}

#[test]
fn numbers_are_exact_and_floats_apart() {
    assert_eq!(show("x: 1 / 3;", "x"), "1 / 3");
    assert_eq!(show("x: 1609.344;", "x"), "1609.344");
    assert_eq!(show("x: -1 / 8;", "x"), "-0.125");
    assert_eq!(show("x: 2.5f64;", "x"), "2.5f64");
    assert_eq!(show("x: 1f32 + 1;", "x"), "2f32");
    assert_eq!(build_error("x: F64: 1.5;"), "E-NEVER");
    assert_eq!(show("x: 1f64 + 1f32;", "x"), "2f64");
    assert_eq!(show("x: 0.1f64 == 0.1;", "x"), "false");
    assert_eq!(build_error("x: 1 / 0;"), "E-NEVER");
}

#[test]
fn sets_print_as_written() {
    assert_eq!(ty("x: Int32;", "x"), "Int32");
    assert_eq!(ty("x: Int: >= 0;", "x"), "Nat");
    assert_eq!(ty("x: Int: > 2: < 10;", "x"), "Int: >= 3: <= 9");
    assert_eq!(ty("x: 1 | 2;", "x"), "1 | 2");
    assert_eq!(ty("x: F64: >= 0;", "x"), "F64: >= 0");
}

#[test]
fn a_field_means_what_it_holds_in_the_same_value() {
    // inside braces, `a` is one value; outside every struct, a name is its whole set
    assert_eq!(show("T: { a: Int32, b: a, c: a - b };\nz: T.c;", "z"), "0");
    assert_eq!(
        ty("w: Int32;\nd: w - w;", "d"),
        "Int: >= -4294967295: <= 4294967295"
    );
    assert_eq!(build_error("x: { n: n - 1 };"), "E-NEVER");
}

#[test]
fn structs_pieces_copies_and_ampersand() {
    let room = "Room: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3, h: 4 };\n";
    assert_eq!(
        show(&format!("{room}r: {{ ..kitchen, w: 5 }};"), "r.area"),
        "20"
    );
    assert_eq!(
        build_error(&format!("{room}r: Room: {{ w: \"wide\" }};")),
        "E-NARROW"
    );
    assert_eq!(
        ty(&format!("{room}r: Room: {{ w: 10 }};"), "r.area"),
        "Int: >= -21474836480: <= 21474836470"
    );
    assert_eq!(
        build_error("A: { x: 1 };\nB: { ..A };\nB: { x: 2 };"),
        "E-NEVER"
    );
    // `..` copies conditions too (OPEN_QUESTIONS 5, decided)
    assert_eq!(
        build_error("S: { lo: Int32, lo < 3: true };\nT: { ..S };\nt: T: { lo: 1 };\nv: t.lo;"),
        "builds"
    );
    assert_eq!(
        build_error("S: { lo: Int32, lo < 3: true };\nT: { ..S };\nt: T: { lo: 5 };\nv: t.lo;"),
        "E-NEVER"
    );
}

#[test]
fn match_on_an_int32_nobody_narrows_leaves_a_choice() {
    let clamp = "clamp: { n: Int32, value: Int8: match n {\n m: Int8 => m,\n > 127 => 127,\n _ => -128,\n} };";
    // read in the program, `n` nobody narrows is its set, `Int32`, which flows through the
    // arms: `Int8` to the first, what is above it to the second, the rest to the last
    // (OPEN_QUESTIONS 95, 123); the value is the union, not one value
    assert_eq!(ty(clamp, "clamp.value"), "Int8");
    assert_eq!(show(clamp, "clamp.value"), "ERR E-MANY-VALUES");
    // for Rust `n` is an input, one value given as the program runs: each arm may be taken,
    // and the test is left for run time; the same set
    assert_eq!(ty_given(clamp, "clamp.value"), "Int8");
    assert_eq!(
        residual(clamp, "clamp.value"),
        "select(select(Le(-128, x..n), Le(x..n, 127), false), cast(x..n), select(Lt(127, x..n), 127, -128))"
    );
    // without the match, `value` may be empty
    // (the definition builds: it is the structs whose `n` is an `Int8`, section 3)
    assert_eq!(
        show("clamp: { n: Int32, value: Int8: n };", "clamp.value"),
        "ERR E-NEVER"
    );
}

#[test]
fn one_of_several_is_a_choice_of_which() {
    let step = "Inc: { kind: \"inc\", x: Int32, result: x + 1 };\nDbl: { kind: \"dbl\", x: Int32, result: x * 2 };\n\
                Step: Inc | Dbl;\nrun: { step: Step, out: step.result };\n";
    assert_eq!(ty(step, "run.out"), "Int: >= -4294967296: <= 4294967294");
    assert_eq!(
        residual(step, "run.out"),
        "select(is(x..step, Alt(0)), Add(x..step..x, 1), Mul(x..step..x, 2))"
    );
    assert_eq!(
        show(
            &format!("{step}v: (run: {{ step: Dbl: {{ x: 4 }} }}).out;"),
            "v"
        ),
        "8"
    );
}

#[test]
fn a_struct_that_combines_with_itself() {
    let fact = "fact: { n: Nat, value: Int: match n {\n 0 | 1 => 1,\n m: > 1 => m * (fact: { n: m - 1 }).value,\n} };\n";
    assert_eq!(
        show(&format!("{fact}f: (fact: {{ n: 5 }}).value;"), "f"),
        "120"
    );
    assert_eq!(
        show(&format!("{fact}f: (fact: {{ n: 30 }}).value;"), "f"),
        "265252859812191058636308480000000"
    );
    // `n` nobody narrows is its set, `Nat`: each arm takes its part, and the struct that
    // combines with itself on a set stops (OPEN_QUESTIONS 95, 123); given as the program
    // runs, the same
    assert_eq!(ty(fact, "fact.value"), "Int");
    assert_eq!(ty_given(fact, "fact.value"), "Int");
}

/// A set flows through the arms of a `match` in order: each arm takes the part of what is
/// still left that its pattern holds, a name it makes is that part, an arm left nothing gives
/// nothing, and the value is the union of what the arms give (OPEN_QUESTIONS 123).
#[test]
fn a_set_flows_through_the_arms() {
    // clamp: `Int8` to the first arm, `> 127` of the rest to the second, the rest to `_`
    let clamp = "clamp: { n: Int32, value: Int8: match n { m: Int8 => m, > 127 => 127, _ => -128 } };";
    assert_eq!(ty(clamp, "clamp.value"), "Int8");
    // the book's `sign` (Match): each arm its part of `Int32`
    let sign = "sign: { n: Int32, word: match n { 0 => \"zero\", > 0 => \"positive\", _ => \"negative\" } };";
    assert_eq!(ty(sign, "sign.word"), "\"zero\" | \"positive\" | \"negative\"");
    // the book's `Note` (Given and computed fields)
    let note = "Note: { body: Str | None, out: match body { b: Str => b, _ => \"\" } };\nempty: Note: {};";
    assert_eq!(ty(note, "empty.out"), "Str | \"\"");
    assert_eq!(build_error("Note: { body: Str | None, out: match body { b: Str => b } };\nx: (Note: {}).out;"), "E-MATCH");
    // a set held as a set, with no field of its own, the same
    assert_eq!(ty("v: match Int32 { m: Int8 => m, > 127 => 127, _ => -128 };", "v"), "Int8");
    // a struct that combines with itself, over all of `Int`: asked again inside an arm, the
    // field is the set its statements say (section 8), as for a value given later
    let fact = "fact: { n: Int, value: Int: match n { <= 1 => 1, m => m * (fact: { n: m - 1 }).value } };";
    assert_eq!(ty(fact, "fact.value"), "Int");
    assert_eq!(ty_given(fact, "fact.value"), "Int");
    let bare = "fact: { n: Int, value: match n { <= 1 => 1, m => m * (fact: { n: m - 1 }).value } };";
    assert_eq!(ty(bare, "fact.value"), ty_given(bare, "fact.value"));
    assert_eq!(show(&format!("{fact}f: (fact: {{ n: 6 }}).value;"), "f"), "720");
    // overlapping arms: the part in both (3 to 5) goes to the first, so `b` is 6 to 10
    let both = "t: { n: Int: >= 0: <= 10, v: match n { <= 5 => \"low\", b: >= 3 => b < 6 } };";
    assert_eq!(ty(both, "t.v"), "\"low\" | false");
    assert_eq!(ty("v: match (Int: >= 0: <= 10) { <= 5 => \"low\", b: >= 3 => b < 6 };", "v"), "\"low\" | false");
    // an arm left nothing gives nothing: `3` is taken by `<= 5` above it
    let middle = "t: { n: Int: >= 0: <= 10, w: match n { <= 5 => \"low\", 3 => \"three\", _ => \"high\" } };";
    assert_eq!(ty(middle, "t.w"), "\"low\" | \"high\"");
    // a name the arm makes is its part, read in its result: `m` is an `Int8`, all below 200
    let part = "t: { n: Int32, v: match n { m: Int8 => m < 200, _ => \"big\" } };";
    assert_eq!(ty(part, "t.v"), "true | \"big\"");
    assert_eq!(ty("v: match Int32 { m: Int8 => m < 200, _ => \"big\" };", "v"), "true | \"big\"");
    // `is` is a `match`: a set partly in the pattern gives both
    assert_eq!(ty("t: { n: Int32, b: n is Int8 };", "t.b"), "true | false");
    assert_eq!(ty("t: { n: Int8, b: n is Int32 };", "t.b"), "true");
    // what no arm takes is still an error (section 5)
    for src in ["t: { n: Int32, v: match n { m: Int8 => m, > 127 => 127 } };", "v: match Int32 { m: Int8 => m, > 127 => 127 };"] {
        let e = build_error(src);
        assert_eq!(e, "E-MATCH", "{src}");
        assert!(ty(src, "v").contains("no arm fits the values `< -128`"), "{src}");
    }
    // a single value takes the first arm that holds it, as before
    assert_eq!(show("v: match 4 { <= 5 => \"low\", b: >= 3 => b < 6 };", "v"), "\"low\"");
}

#[test]
fn match_rules() {
    // the arms are tried top to bottom: the first that fits is taken
    assert_eq!(show("x: match 5 { > 0 => 1, > 3 => 2, _ => 0 };", "x"), "1");
    assert_eq!(
        build_error("s: { n: Int32, w: match n { > 0 => 1, < 0 => 2 } };"),
        "E-MATCH"
    );
    // a gap said so, or a condition of the struct, covers it (section 5)
    assert_eq!(
        build_error("s: { n: Int32, w: match n { > 0 => 1, < 0 => 2, _ => never } };"),
        "builds"
    );
    assert_eq!(
        build_error("s: { n: Int32, n != 0: true, w: match n { > 0 => 1, < 0 => 2 } };"),
        "builds"
    );
    assert_eq!(
        build_error("s: { n: Int32, w: match n { > 0 => 1, <= 0 => 2 } };"),
        "builds"
    );
    assert_eq!(show("x: match 1 { a => 1, b => 2 };", "x"), "1");
    // `true` and `false` in an arm are values, not names
    assert_eq!(show("x: match 3 > 2 { true => 1, false => 0 };", "x"), "1");
    // an arm does not narrow the value matched
    assert_eq!(
        build_error(
            "s: { n: Int32, v: match n { m: Int8 => Int8: n, _ => 0 } };\nx: (s: { n: 3 }).v;"
        ),
        "builds"
    );
}

#[test]
fn taking_apart() {
    assert_eq!(show("[a, ..b]: [1, 2, 3];", "b"), "[2, 3]");
    assert_eq!(show("{ x: a }: { x: 1, y: 2 };", "a"), "1");
    assert_eq!(build_error("[a, b]: [1];"), "E-NEVER");
    assert_eq!(build_error("limit: 10;\n[limit, x]: [11, 2];"), "E-NEVER");
}

#[test]
fn ids() {
    assert_eq!(show("metres: id;", "metres"), "metres");
    assert_eq!(show("Odd: id;\nx: Odd;", "x"), "Odd");
    assert_eq!(show("a: id;\nb: id;\nx: a == b;", "x"), "false");
    assert_eq!(show("a: id;\nx: a == a;", "x"), "true");
}

/// `{ id }` is `{ id: id }`: a struct with an id of its own (book, "Identity").
#[test]
fn structs_with_an_id() {
    let ev = "OnClick: { id, target: Str };\nOnFocus: { id, target: Str };\n\
              OnKey: { id, target: Str, key: Str };\nEv: OnClick | OnFocus | OnKey;\n\
              word: { e: Ev, value: match e {\n\
                  OnClick => \"click\",\n\
                  k: OnKey => f\"key {k.key}\",\n\
                  _ => \"other\",\n\
              } };\nclicked: OnClick: { target: \"panel\" };\n";
    let run = |x: &str| show(&format!("{ev}x: {x};"), "x");
    // the id comes from narrowing by the set, shown by the set's name
    assert_eq!(run("clicked"), "{ id: OnClick, target: \"panel\" }");
    assert_eq!(run("clicked.id"), "OnClick");
    // `match` picks the arm, and the arm `k: OnKey` reads `k`'s own field
    assert_eq!(run("(word: { e: clicked }).value"), "\"click\"");
    assert_eq!(run("(word: { e: OnKey: { target: \"a\", key: \"x\" } }).value"), "\"key x\"");
    assert_eq!(run("(word: { e: OnFocus: { target: \"a\" } }).value"), "\"other\"");
    // same-shaped alternatives stay apart: a focus is not a click, and nothing is both
    assert_eq!(run("(OnFocus: { target: \"a\" }) is OnClick"), "false");
    assert_eq!(run("clicked is OnFocus"), "false");
    assert_eq!(build_error(&format!("{ev}both: OnClick: OnFocus: {{ target: \"a\" }};")), "E-NARROW");
    // a plain struct is not one with an id; one that says the id is
    assert_eq!(run("{ target: \"panel\" } is OnClick"), "false");
    assert_eq!(run("{ id: OnClick.id, target: \"panel\" } is OnClick"), "true");
    // two values of one set with an id have `==` ids; two sets' ids are not `==`
    assert_eq!(run("clicked.id == (OnClick: { target: \"b\" }).id"), "true");
    assert_eq!(run("clicked.id == (OnFocus: { target: \"panel\" }).id"), "false");
    assert_eq!(run("clicked.id != OnFocus.id"), "true");
    // the union keeps three alternatives
    assert_eq!(
        ty(ev, "Ev"),
        "{ id: OnClick, target: Str } | { id: OnFocus, target: Str } | { id: OnKey, key: Str, target: Str }"
    );
    // any set narrowed by `{ id }`
    assert_eq!(
        show("User: { name: Str };\nAdmin: User: { id };\na: Admin: { name: \"x\" };\nok: a is User;", "ok"),
        "true"
    );
    // the set's own field `id` that the id does not fit: the usual narrowing error
    assert_eq!(build_error("T: { id: Str }: { id };\nt: T: {};"), "E-NARROW");
}

/// `Id`: every value the expression `id` makes, of any definition (book, "Identity").
/// `{ id }` is a struct's own id; `{ id: Id }` is any struct with an id.
#[test]
fn the_set_of_every_id() {
    let src = "Name: { id, name: Str };\nOther: { id, name: Str };\n";
    let run = |x: &str| show(&format!("{src}x: {x};"), "x");
    assert_eq!(run("({ id: Name.id, name: \"x\" }) is { id: Id }"), "true");
    assert_eq!(run("{ name: \"x\" } is { id: Id }"), "false");
    assert_eq!(run("3 is Id"), "false");
    assert_eq!(run("\"a\" is Id"), "false");
    assert_eq!(run("None is Id"), "true");
    // a Bool is not made by `id`
    assert_eq!(run("true is Id"), "false");
    assert_eq!(run("(Name: { name: \"a\" }).id is Id"), "true");
    // an arm `{ id: Id }`
    let arm = |v: &str| run(&format!("match {v} {{ {{ id: Id }} => \"kind\", _ => \"plain\" }}"));
    assert_eq!(arm("(Other: { name: \"b\" })"), "\"kind\"");
    assert_eq!(arm("({ name: \"b\" })"), "\"plain\"");
    // the kinds of a list of values
    assert_eq!(
        run("[e.id for e: { id: Id } in [Name: { name: \"a\" }, { name: \"c\" }, Other: { name: \"b\" }]]"),
        "[Name, Other]"
    );
    // an id's `==`, and the member of `operators.eq` at a pair of ids (the prelude's `IdPair`)
    assert_eq!(run("Name.id == Name.id"), "true");
    assert_eq!(run("Name.id == Other.id"), "false");
    assert_eq!(run("Name.id == 3"), "false");
    assert_eq!(run("operators.eq[{ left: None, right: None }]"), "true");
    assert_eq!(run("None is Equatable"), "true");
}

/// `id[k]`: one id per key and per place (book, "Identity"). Two lists made by one definition
/// have different rows; a copy keeps its ids; a bare `id` in a `for` does not build.
#[test]
fn ids_by_key_and_place() {
    let src = "Row: { id: Id, text: Str };\n\
               Todos: { adds: [Str; _], rows: [Row: { id: id[n], text: adds[n] } for n in 0..adds.len] };\n\
               shopping: Todos: { id, adds: [\"milk\", \"eggs\"] };\n\
               chores: Todos: { id, adds: [\"sweep\", \"dust\"] };\n\
               more: { ..shopping, adds: [\"milk\", \"eggs\", \"tea\"] };\n";
    let run = |x: &str| show(&format!("{src}x: {x};"), "x");
    // two lists made by one definition: different rows, though `id[n]` is written once
    assert_eq!(run("shopping.rows[0].id == chores.rows[0].id"), "false");
    // one list: a row per key
    assert_eq!(run("shopping.rows[0].id == shopping.rows[1].id"), "false");
    assert_eq!(run("shopping.rows[1].id == shopping.rows[1].id"), "true");
    // shown by its path: the place, the field it is written in, the key
    assert_eq!(run("shopping.rows[0].id"), "shopping → rows → 0");
    assert_eq!(run("chores.rows[1].id"), "chores → rows → 1");
    // a copy keeps its ids, its own and the ones its fields make
    assert_eq!(run("more.id == shopping.id"), "true");
    assert_eq!(run("more.rows[1].id == shopping.rows[1].id"), "true");
    assert_eq!(run("more.rows[2].id == chores.rows[0].id"), "false");
    // an id is in `Id`, and a struct with one is an `Entity`
    assert_eq!(run("shopping.rows[0].id is Id"), "true");
    assert_eq!(run("shopping.rows[0] is Entity"), "true");
    // a key is a value: a text, a number, a Bool or an id
    assert_eq!(
        show("k: [{ id: id[w] } for w in [\"a\", \"b\"]];\nx: k[0].id == k[1].id;", "x"),
        "false"
    );
    assert_eq!(show("k: [{ id: id[w] } for w in [\"a\", \"b\"]];\nx: k[1].id;", "x"), "k → \"b\"");
    // two members with one key are one thing
    assert_eq!(show("k: [{ id: id[0] } for w in [\"a\", \"b\"]];\nx: k[0].id == k[1].id;", "x"), "true");
    // a bare `id` inside a `for` does not build
    assert_eq!(build_error("Row: { id: Id, n: Int32 };\nrows: [Row: { id, n } for n in 0..3];"), "E-ID-KEY");
    assert_eq!(build_error("k: [{ id: id[[1, 2]] } for w in [\"a\"]];"), "E-ID-KEY");
}

/// A struct that keeps its earlier values as copies of itself (as an `EventHandler` keeps
/// `states`) is the same thing at every step, its rows the same rows.
#[test]
fn a_copy_of_itself_keeps_its_ids() {
    let src = "R: { id: Id, k: Int32 };\n\
               Counter: { n: Int32, rows: [R: { id: id[k], k } for k in 0..n], states: [{ ..self, n: j } for j in 0..n + 1] };\n\
               c: Counter: { id, n: 2 };\n\
               d: Counter: { id, n: 2 };\n";
    let run = |x: &str| show(&format!("{src}x: {x};"), "x");
    assert_eq!(run("c.states[1].id == c.id"), "true");
    assert_eq!(run("c.states[1].rows[0].id == c.rows[0].id"), "true");
    assert_eq!(run("c.states[2].rows[1].id == c.rows[1].id"), "true");
    assert_eq!(run("d.states[2].rows[1].id == c.rows[1].id"), "false");
}

/// A key outside a `for` names one of several ids written in one place: each value of the
/// definition has its own (book, "Identity").
#[test]
fn a_key_outside_a_for() {
    let src = "Pair: { w: Int32, left: { id: id[\"left\"] }, right: { id: id[\"right\"] } };\n\
               p: Pair: { w: 1 };\nq: Pair: { w: 2 };\n";
    let run = |x: &str| show(&format!("{src}x: {x};"), "x");
    assert_eq!(run("p.left.id == q.left.id"), "false");
    assert_eq!(run("p.left.id == p.right.id"), "false");
    assert_eq!(run("p.left.id"), "p → left → \"left\"");
}

#[test]
fn unused_empty_set_does_not_build() {
    // section 3 (total): an empty name does not build, used or not (it was a warning)
    assert_eq!(build_error("odd: Int8: > 200;\nc: 1;"), "E-NEVER");
}

#[test]
fn lists_are_seen_as_first_rest_len() {
    assert_eq!(
        show("x: match [1, 2] { { first: a, rest: r } => a };", "x"),
        "1"
    );
    assert_eq!(show("x: match [] { { len: 0 } => 1, _ => 2 };", "x"), "1");
    assert_eq!(show("xs: [1, 2, 3];\nx: xs.rest.rest.rest.len;", "x"), "0");
    assert_eq!(show("x: [Str, Int32];", "x"), "ERR E-MANY-VALUES");
    assert_eq!(ty("x: [Str, Int32];", "x"), "[Str, Int32]");
    assert_eq!(show("x: [1, 2] == [1, 2];", "x"), "true");
}

#[test]
fn sets_that_mention_themselves() {
    let ints = "Ints: [] | [Int32, ..Ints];\n";
    assert_eq!(
        show(
            &format!("{ints}ok: match [1, \"a\"] {{ _: Ints => true, _ => false }};"),
            "ok"
        ),
        "false"
    );
    let tree = "Leaf: id;\nTree: Leaf | { left: Tree, right: Tree };\n";
    let t = |v: &str| {
        show(
            &format!("{tree}t: {v};\nok: match t {{ _: Tree => true, _ => false }};"),
            "ok",
        )
    };
    assert_eq!(
        t("{ left: Leaf, right: { left: Leaf, right: Leaf } }"),
        "true"
    );
    assert_eq!(t("{ left: Leaf, right: 3 }"), "false");
}

#[test]
fn fields_whose_sets_mention_each_other() {
    let s = "S: { lo: Int32: <= hi, hi: Int32: >= lo };\n";
    assert_eq!(
        show(&format!("{s}s: S: {{ lo: 1, hi: 2 }};"), "s"),
        "{ hi: 2, lo: 1 }"
    );
    assert_eq!(
        build_error(&format!("{s}s: S: {{ lo: 2, hi: 1 }};")),
        "E-NARROW"
    );
}

#[test]
fn values_of_kinds_that_do_not_compare() {
    // neither side has a value for the pair, so the result is empty (section 9)
    assert_eq!(build_error("x: 3 == \"a\";"), "E-NEVER");
    // no rule of `operators.eq` is about a struct until a program writes one (section 9)
    assert_eq!(build_error("p: { x: 1 };\nq: p == p;"), "E-NO-FIELD");
    assert_eq!(build_error("x: _;\ny: x + 1;"), "E-NO-FIELD");
    // `%` is defined on every exact number: `7 % 2.5` is 2 (section 2)
    assert_eq!(show("x: 7 % 2.5;", "x"), "2");
}

#[test]
fn copies_and_arms_inside_structs() {
    assert_eq!(
        show(
            "P: { x: Int32 };\nm: { p: P, q: { ..p, x: 10 } };\nv: (m: { p: { x: 1 } }).q.x;",
            "v"
        ),
        "10"
    );
    assert_eq!(
        show(
            "v: (match 3 { n: > 2 => { k: n }, _ => { k: 0 } }).k;",
            "v"
        ),
        "3"
    );
    assert_eq!(
        show("x: { a: 1, b: { c: a + 1 } };", "x"),
        "{ a: 1, b: { c: 2 } }"
    );
}

#[test]
fn an_f_text_leaves_what_its_format_leaves() {
    let s = |e: &str| format!("s: {{ k: Int32, x: F64, r: {e} }};");
    for (short, long) in [
        ("f\"k is {k:>5}!\"", "(format: { text: \"k is {:>5}!\", with: [k] }).value"),
        (
            "f\"k={k:?} {k:x} {k * 2:+e} {(2):>3} {x:.2e}\"",
            "(format: { text: \"k={:?} {:x} {:+e} {:>3} {:.2e}\", with: [k, k, k * 2, 2, x] }).value",
        ),
    ] {
        assert_eq!(residual(&s(short), "s.r"), residual(&s(long), "s.r"), "{short}");
    }
    // a known value is written in when compiling, whatever its spec; an `f"…"` inside a hole
    // is one `format!` with the outer one
    assert_eq!(
        residual(&s("f\"{k:x} {(2):>3} <{f\\\"{k}\\\"}>\""), "s.r"),
        "Format(\"{:x}   2 <{}>\", x..k, x..k)"
    );
    // a width that arrives while the program runs is not built
    assert_eq!(build_error(&s("f\"{1.5:k$}\"")), "builds");
    assert_eq!(show(&s("f\"{1.5:k$}\""), "s.r"), "ERR E-UNSUPPORTED");
}

#[test]
fn a_set_of_texts_compares_as_a_text_does() {
    // `==` reads `eq` of its sides (section 9): a value of a set of texts is a text, so it
    // has the texts' `eq` and `cmp`, as a value of `Str` has
    for set in ["\"a\" | \"b\"", "in [\"a\", \"b\"]", "Str: \"a\" | \"b\""] {
        let src = format!("t: {{ x: {set}, eq: x == \"a\", ne: x != \"b\", lt: x < \"b\" }};");
        for f in ["eq", "ne", "lt"] {
            assert_eq!(ty(&src, &format!("t.{f}")), "true | false", "{set}: {f}");
        }
        assert_eq!(show(&format!("{src}\nv: (t: {{ x: \"a\" }}).eq;"), "v"), "true", "{set}");
    }
    // and a value of a set of tags as a tag does
    assert_eq!(ty("N: id; M: id;\nt: { x: in [N, M], v: x == N };", "t.v"), "true | false");
}

#[test]
fn a_list_chosen_as_the_program_runs_is_a_list_that_arrives() {
    // spread among other members, walked, and walked by a later `in` part (section 4, 7)
    let s = "t: { n: Int32, x: Int32, y: Int32, on: Bool,\n\
             spread: [..match n { 0 => [], _ => [x] }, y],\n\
             walked: [m * 2 for m in match on { true => [x], false => [x, y] }],\n\
             later: [a + b for a in [1, 2] for b in match on { true => [], false => [x] }],\n\
             joined: (join: { parts: match on { true => [\"a\"], false => [] }, by: \",\" }).text };";
    // read in the program, a field nobody narrows is its set, and each arm takes its part
    // (OPEN_QUESTIONS 95, 123); chosen as the program runs, its inputs given, the same
    let m = "Int: >= -4294967296: <= 4294967294";
    for ty in [ty, ty_given] {
        assert_eq!(ty(s, "t.spread"), "[Int32; _]");
        // (a walk of a list chosen is the walk of the one chosen, each of its own length)
        assert_eq!(ty(s, "t.walked"), format!("[{m}] | [{m}, {m}]"));
        assert_eq!(ty(s, "t.later"), "[] | [Int: >= -2147483647: <= 2147483648, Int: >= -2147483646: <= 2147483649]");
        assert_eq!(ty(s, "t.joined"), "Str");
    }
    // known, it is the list chosen
    assert_eq!(show(&format!("{s}\nv: (t: {{ n: 0, x: 5, y: 7, on: true }}).spread;"), "v"), "[7]");
}

#[test]
fn a_list_in_a_set_is_in_a_union_the_set_lies_in() {
    // `List` is every list: a list that arrives is in it, and so is a list chosen as the
    // program runs between an empty one and one that is not
    // (read in the program, `on` nobody narrows is its set, and each arm of a `match` on it
    // takes its part, OPEN_QUESTIONS 95, 123; given as the program runs, the same)
    for xs in ["[Str; _]", "match on { true => [\"a\"], false => [] }"] {
        let src = format!("t: {{ on: Bool, xs: {xs}, b: xs is List, v: match xs {{ l: List => 1, _ => 2 }} }};");
        for ty in [ty, ty_given] {
            assert_eq!(ty(&src, "t.b"), "true", "{xs}");
            assert_eq!(ty(&src, "t.v"), "1", "{xs}");
        }
    }
}

#[test]
fn a_text_with_holes_of_a_name_that_is_a_set() {
    // a name said to be a set and used as a value (an input of the notebook) is one value
    // of it: `[name]` is a list of one text, and is in `List`
    // the texts its written pieces say: "hi " and then any text
    assert_eq!(ty("name: Str;\ngreeting: f\"hi {name}\";", "greeting"), "r\"hi (?s:.*)\"");
    assert_eq!(ty("n: Int32;\nw: [n, \"x\"];\ng: f\"{n}{w[1]}\";", "g"), "r\"(?s:.*)x\"");
    assert_eq!(show("name: \"Ada\";\ngreeting: f\"hi {name}\";", "greeting"), "\"hi Ada\"");
}

#[test]
fn a_list_whose_rest_is_chosen_as_the_program_runs() {
    // `[a, ..match …]`: its rest is the list chosen; it is in `List`, and what is left of a
    // struct that holds it can be written out step by step (the graph view)
    let src = "t: { on: Bool, xs: [\"a\", ..match on { true => [\"b\"], false => [] }],\n\
               v: match xs { l: List => l.len, _ => 0 } };";
    // (read in the program, each arm of the `match` on `on` takes its part of `Bool`,
    // OPEN_QUESTIONS 95, 123; chosen as the program runs, its input given, the same)
    for ty in [ty, ty_given] {
        assert_eq!(ty(src, "t.xs"), "[\"a\", ..[\"b\"] | []]");
        assert_eq!(ty(src, "t.v"), "2 | 1");
    }
    let p = crate::Source::text(src).evaluate().unwrap();
    assert!(p.steps("t").is_ok());
    assert_eq!(show(&format!("{src}\nw: (t: {{ on: true }}).xs;"), "w"), "[\"a\", \"b\"]");
}

/// The value at `path` of `src`, and the steps the evaluator took to work it out (`Budget`).
fn show_and_steps(src: &str, path: &str) -> (String, u64) {
    let program = graph_syntax::book::parse_program_str(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    let mut ev = super::eval::Ev::new(&program).unwrap();
    let sp = proc_macro2::Span::call_site();
    let i = ev.by_name[path];
    let shown = match ev.name_value(i).and_then(|v| ev.show_value(&v, sp)) {
        Ok(s) => s,
        Err(e) => format!("error {}: {}", e.code, e.message),
    };
    (shown, ev.budget.steps)
}

/// A count down written `value: S: match …` (`S` empty for none).
fn count_down(set: &str, n: u64) -> String {
    format!("C: {{ n: Nat, value: {set}match n {{ 0 => 0, _ => (C: {{ n: ^n - 1 }}).value }} }};\nx: (C: {{ n: {n} }}).value;")
}

#[test]
fn a_count_down_in_tail_steps_takes_steps_as_long_as_it() {
    // each step a read in the tail of the field before it: worked out in a loop
    // (`tail_chain`), at the same depth, the same work each step; `value: Nat: match …` too,
    // `Nat` met with each step's value (`TailSet`; it was a Rust frame a step, and a count
    // down from 4,000 went past 20,000,000 steps)
    for set in ["", "Nat: ", "Int: Nat: "] {
        let (v, short) = show_and_steps(&count_down(set, 50_000), "x");
        assert_eq!(v, "0", "{set:?}");
        let (v, long) = show_and_steps(&count_down(set, 100_000), "x");
        assert_eq!(v, "0", "{set:?}");
        assert!(long < 2 * short + 1000, "{set:?}: 50,000 in {short} steps, 100,000 in {long}");
        assert!(long < 40 * 100_000, "{set:?}: 100,000 in {long} steps");
    }
}

#[test]
fn a_set_in_tail_steps_refuses_where_it_would_as_written() {
    // `(<= 100 - n)` holds the 0 the count ends in up to `n: 100` and no further: the step
    // `n: 101` is empty, and so is every step that reads it, as when each step is a read
    // one level deeper (`+ 0` keeps the read out of the tail)
    let src = |k: u64, after: &str| {
        format!("C: {{ n: Nat, value: (<= 100 - n): match n {{ 0 => 0, _ => (C: {{ n: ^n - 1 }}).value{after} }} }};\nx: (C: {{ n: {k} }}).value;")
    };
    assert_eq!(show_and_steps(&src(100, ""), "x").0, "0");
    let (tail, _) = show_and_steps(&src(103, ""), "x");
    let (deeper, _) = show_and_steps(&src(103, " + 0"), "x");
    assert!(tail.starts_with("error E-NEVER: "), "{tail}");
    assert_eq!(tail, deeper);
    // and a long count, refused at its last steps
    let (long, _) = show_and_steps(&src(100_000, ""), "x");
    assert_eq!(long, tail);
}

#[test]
fn a_tail_step_whose_struct_fails_fails_at_once() {
    // `n: n + 1` reads the `n` being written, which needs itself: the struct of the first
    // step is empty where it is needed, as a read one level deeper finds it, not after a
    // chain that goes on without end until the budget is spent (with or without a set
    // narrowing the tail; without one it went on so before too)
    for set in ["", "Int: "] {
        let src = format!("up: {{ n: Int, value: {set}(up: {{ n: n + 1 }}).value }};\nv: (up: {{ n: 1 }}).value;");
        let (v, steps) = show_and_steps(&src, "v");
        assert!(v.starts_with("error E-NEVER: "), "{set:?}: {v}");
        // (and the program's error says why, as it did when the step was read one level deeper)
        let e = crate::Source::text(&src).evaluate().err().expect("an error");
        assert!(e.message.contains("is worked out from itself"), "{set:?}: {}", e.message);
        assert!(steps < 100_000, "{set:?}: {steps} steps");
    }
}

#[test]
fn or_pays_nothing_for_a_right_side_it_does_not_read() {
    // `x or d` works out `d` only where `x` is a `Failure` (OPEN_QUESTIONS 151, reversed):
    // a count down of 2,000 steps on the right of a value that is no failure costs nothing
    let down = count_down("", 2000);
    let (v, alone) = show_and_steps(&format!("{down}\ny: 2 or 3;"), "y");
    assert_eq!(v, "2");
    let (v, with) = show_and_steps(&format!("{down}\ny: 2 or x;"), "y");
    assert_eq!(v, "2");
    let (v, down_steps) = show_and_steps(&down, "x");
    assert_eq!(v, "0");
    assert!(with < alone + 200, "2 or x: {with} steps; 2 or 3: {alone}; x: {down_steps}");
    // a `Failure` on the left: the right, and its steps
    let (v, failed) = show_and_steps(&format!("{down}\ny: None or x;"), "y");
    assert_eq!(v, "0");
    assert!(failed > down_steps / 2, "None or x: {failed} steps; x: {down_steps}");
}

mod slow {
    /// What a statement costs `parse.graph` does not grow with what is before it in the file:
    /// read after the whole of `prelude/lists.graph`, the rules `inserted` and `inserted_by`
    /// cost about what they cost alone. (A collection that forgot a lexer's `cs` made each read
    /// of a forgotten step work its `cs` out again from the start of the text: 0.23 M steps
    /// alone, 18 M more after the file, `collect.rs`, `plain_data`.)
    #[test]
    #[ignore = "slow: the full tier"]
    fn a_statements_cost_does_not_grow_with_what_is_before_it() {
        let lists = crate::book::library::LIBRARY_FILES
            .iter()
            .find(|(p, _)| *p == "prelude/lists.graph")
            .map(|(_, t)| *t)
            .expect("prelude/lists.graph");
        let from = lists.find("/// The sorted list `into` with `x` put in").expect("`inserted`");
        let to = lists.find("// The store of every list").expect("after `inserted_by`");
        let rules = &lists[from..to];
        let steps = |text: &str| {
            let src = format!("n_: (parse: {{ text: {text:?}, path: \"x.graph\" }}).statements.len;\n");
            let (shown, steps) = super::show_and_steps(&src, "n_");
            assert!(!shown.starts_with("error"), "{shown}");
            steps
        };
        let alone = steps(rules);
        let file = steps(lists);
        let after = steps(&format!("{lists}\n{rules}"));
        let added = after.saturating_sub(file);
        assert!(
            added < 3 * alone,
            "after the file the rules cost {added} steps more, alone {alone}: a statement's cost grows with what is before it"
        );
    }
}

/// A name the key's pattern makes is new in the rule's scope and hides one outside it,
/// a library rule's included (OPEN_QUESTIONS 145; book, "Where a name is looked for"): a key
/// field named as the prelude's `order` is the key's field.
#[test]
fn a_rules_key_names_hide_the_librarys() {
    let rule = |name: &str| {
        format!(
            "r[{{ {name}: [Int; _] }}]: Int: match {name} {{ [first, ..] => first, [] => 0 }};\nx: r[{{ {name}: [5, 6] }}];"
        )
    };
    assert_eq!(show(&rule("keys"), "x"), "5");
    assert_eq!(show(&rule("order"), "x"), "5");
    // `{ order: _ }`, and a struct inside the key
    assert_eq!(show("r[{ order: _ }]: Int: order.len;\nx: r[{ order: [5, 6] }];", "x"), "2");
    assert_eq!(show("r[[{ order: Int }, ..]]: Int: order + 1;\nx: r[[{ order: 4 }]];", "x"), "5");
    // a name of the program, too; in an arm a name said around is still read
    assert_eq!(show("limit: 10;\nr[{ limit: Int }]: Int: limit + 1;\nx: r[{ limit: 3 }];", "x"), "4");
    assert_eq!(show("limit: 10;\np: { limit: 3 };\nx: match p { { limit: Int } => limit, _ => 0 };", "x"), "10");
}

/// A rule over lists that reads itself at its key's rest, a struct each step, read at a list
/// not given yet (a topic): checked, it is a member of the set it says, read once, and a walk
/// of what it gives (whose members cannot be laid out when compiling) is that one list, taken
/// apart where a pattern reads it. Worked out again at each tail, the check had no end
/// (`E-TOO-BIG`, the htmx demo's board).
#[test]
fn a_rule_over_lists_read_at_a_topic_is_checked_in_few_steps() {
    let src = "Add: { id, value: Str };\nUp: { id, which: Nat };\nmoves: [Add | Up; _];\n\
               Board: { order: [Nat; _], said: [Str; _] };\n\
               after[steps: [Add | Up; _]]: Board: match steps {\n\
                   [] => { order: [0, 1], said: [\"a\", \"b\"] },\n\
                   [move, ..rest] => {\n\
                       before: after[rest],\n\
                       order: match move { adding: Add => [..before.order, before.said.len], _ => before.order },\n\
                       said: match move { adding: Add => [..before.said, adding.value], _ => before.said },\n\
                   },\n\
               };\n\
               now: after[moves];\n\
               words: [now.said[k] or \"\" for k in now.order];\n\
               parts: [w for ws in [words, [\"!\"]] for w in ws];\n\
               first: match parts { [a, ..] => a, [] => \"\" };\n";
    let p = crate::Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    // (a text: the words come with the moves)
    assert_eq!(p.type_of("first").unwrap_or_else(|e| format!("ERR {}", e.code)), "\"\" | Str | \"!\"");
    let steps = p.ev.borrow().budget.steps;
    assert!(steps < 2_000_000, "{steps} steps");
}
