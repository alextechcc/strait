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

fn build_error(src: &str) -> String {
    match crate::Source::text(src).evaluate() {
        Ok(_) => "builds".into(),
        Err(e) => e.code.to_string(),
    }
}

/// The residual term left for the value at `path`, written out.
fn residual(src: &str, path: &str) -> String {
    let p = crate::Source::text(src)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    let mut ev = p.ev.borrow_mut();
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
    assert_eq!(show("x: 2.5.float;", "x"), "2.5.float");
    assert_eq!(show("x: 1.float32 + 1;", "x"), "2.float32");
    assert_eq!(build_error("x: Float64: 1.5;"), "E-NEVER");
    assert_eq!(build_error("x: 1.float + 1.float32;"), "E-NEVER");
    assert_eq!(show("x: 0.1.float == 0.1;", "x"), "false");
    assert_eq!(build_error("x: 1 / 0;"), "E-NEVER");
}

#[test]
fn sets_print_as_written() {
    assert_eq!(ty("x: Int32;", "x"), "Int32");
    assert_eq!(ty("x: Int: >= 0;", "x"), "Nat");
    assert_eq!(ty("x: Int: > 2: < 10;", "x"), "Int: >= 3: <= 9");
    assert_eq!(ty("x: 1 | 2;", "x"), "1 | 2");
    assert_eq!(ty("x: Float64: >= 0;", "x"), "Float64: >= 0");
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
fn match_on_a_value_not_known_leaves_a_choice() {
    let clamp = "clamp: { n: Int32, value: Int8: match n {\n m: Int8 => m,\n > 127 => 127,\n _ => -128,\n} };";
    assert_eq!(ty(clamp, "clamp.value"), "Int8");
    assert_eq!(
        residual(clamp, "clamp.value"),
        "select(select(Le(-128, x..n), Le(x..n, 127), false), cast(x..n), select(Lt(127, x..n), 127, -128))"
    );
    assert_eq!(show(clamp, "clamp.value"), "ERR E-NOT-KNOWN");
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
    assert_eq!(ty(fact, "fact.value"), "Int");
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
fn tags() {
    assert_eq!(show("metres: tag;", "metres"), "metres");
    assert_eq!(show("Odd: tag;\nx: Odd;", "x"), "Odd");
    assert_eq!(show("a: tag;\nb: tag;\nx: a == b;", "x"), "false");
    assert_eq!(show("a: tag;\nx: a == a;", "x"), "true");
}

/// `{ tag }` is `{ tag: tag }`: a struct with a tag of its own (book, "Sameness and brands").
#[test]
fn tagged_structs() {
    let ev = "OnClick: { tag, target: Str };\nOnFocus: { tag, target: Str };\n\
              OnKey: { tag, target: Str, key: Str };\nEv: OnClick | OnFocus | OnKey;\n\
              word: { e: Ev, value: match e {\n\
                  OnClick => \"click\",\n\
                  k: OnKey => f\"key {k.key}\",\n\
                  _ => \"other\",\n\
              } };\nclicked: OnClick: { target: \"panel\" };\n";
    let run = |x: &str| show(&format!("{ev}x: {x};"), "x");
    // the tag comes from narrowing by the set, shown by the set's name
    assert_eq!(run("clicked"), "{ tag: OnClick, target: \"panel\" }");
    assert_eq!(run("clicked.tag"), "OnClick");
    // `match` picks the arm, and the arm `k: OnKey` reads `k`'s own field
    assert_eq!(run("(word: { e: clicked }).value"), "\"click\"");
    assert_eq!(run("(word: { e: OnKey: { target: \"a\", key: \"x\" } }).value"), "\"key x\"");
    assert_eq!(run("(word: { e: OnFocus: { target: \"a\" } }).value"), "\"other\"");
    // same-shaped alternatives stay apart: a focus is not a click, and nothing is both
    assert_eq!(run("(OnFocus: { target: \"a\" }) is OnClick"), "false");
    assert_eq!(run("clicked is OnFocus"), "false");
    assert_eq!(build_error(&format!("{ev}both: OnClick: OnFocus: {{ target: \"a\" }};")), "E-NARROW");
    // a plain struct is not a tagged one; one that says the tag is
    assert_eq!(run("{ target: \"panel\" } is OnClick"), "false");
    assert_eq!(run("{ tag: OnClick.tag, target: \"panel\" } is OnClick"), "true");
    // two values of one tagged set have `==` tags; two sets' tags are not `==`
    assert_eq!(run("clicked.tag == (OnClick: { target: \"b\" }).tag"), "true");
    assert_eq!(run("clicked.tag == (OnFocus: { target: \"panel\" }).tag"), "false");
    assert_eq!(run("clicked.tag != OnFocus.tag"), "true");
    // the union keeps three alternatives
    assert_eq!(
        ty(ev, "Ev"),
        "{ tag: OnClick, target: Str } | { tag: OnFocus, target: Str } | { key: Str, tag: OnKey, target: Str }"
    );
    // any set narrowed by `{ tag }`
    assert_eq!(
        show("User: { name: Str };\nAdmin: User: { tag };\na: Admin: { name: \"x\" };\nok: a is User;", "ok"),
        "true"
    );
    // the set's own field `tag` that the tag does not fit: the usual narrowing error
    assert_eq!(build_error("T: { tag: Str }: { tag };\nt: T: {};"), "E-NARROW");
}

/// `Tag`: every value the expression `tag` makes, of any definition (book, "Sameness and
/// brands"). `{ tag }` is a struct's own tag; `{ tag: Tag }` is any struct with a tag.
#[test]
fn the_set_of_every_tag() {
    let src = "Name: { tag, name: Str };\nOther: { tag, name: Str };\n";
    let run = |x: &str| show(&format!("{src}x: {x};"), "x");
    assert_eq!(run("({ tag: Name.tag, name: \"x\" }) is { tag: Tag }"), "true");
    assert_eq!(run("{ name: \"x\" } is { tag: Tag }"), "false");
    assert_eq!(run("3 is Tag"), "false");
    assert_eq!(run("\"a\" is Tag"), "false");
    assert_eq!(run("None is Tag"), "true");
    // a Bool is not made by `tag`
    assert_eq!(run("true is Tag"), "false");
    assert_eq!(run("(Name: { name: \"a\" }).tag is Tag"), "true");
    // an arm `{ tag: Tag }`
    let arm = |v: &str| run(&format!("match {v} {{ {{ tag: Tag }} => \"tagged\", _ => \"plain\" }}"));
    assert_eq!(arm("(Other: { name: \"b\" })"), "\"tagged\"");
    assert_eq!(arm("({ name: \"b\" })"), "\"plain\"");
    // the kinds of a list of values
    assert_eq!(
        run("[e.tag for e: { tag: Tag } in [Name: { name: \"a\" }, { name: \"c\" }, Other: { name: \"b\" }]]"),
        "[Name, Other]"
    );
    // a tag's `==`, and its `eq` read by name (`tag_operators` in the prelude)
    assert_eq!(run("Name.tag == Name.tag"), "true");
    assert_eq!(run("Name.tag == Other.tag"), "false");
    assert_eq!(run("Name.tag == 3"), "false");
    assert_eq!(run("(None.eq: { left: None, right: None }).value"), "true");
    assert_eq!(run("None is PartialEq"), "true");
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
    assert_eq!(show("x: [Str, Int32];", "x"), "ERR E-NOT-KNOWN");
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
    let tree = "Leaf: tag;\nTree: Leaf | { left: Tree, right: Tree };\n";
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
    // a struct has no `eq` until it gives one, so it cannot be a side of `==` (section 9)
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
    let s = |e: &str| format!("s: {{ k: Int32, x: Float64, r: {e} }};");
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
    assert_eq!(ty("N: tag; M: tag;\nt: { x: in [N, M], v: x == N };", "t.v"), "true | false");
}

#[test]
fn a_list_chosen_as_the_program_runs_is_a_list_that_arrives() {
    // spread among other members, walked, and walked by a later `in` part (section 4, 7)
    let s = "t: { n: Int32, x: Int32, y: Int32, on: Bool,\n\
             spread: [..match n { 0 => [], _ => [x] }, y],\n\
             walked: [m * 2 for m in match on { true => [x], false => [x, y] }],\n\
             later: [a + b for a in [1, 2], b in match on { true => [], false => [x] }],\n\
             joined: (join: { parts: match on { true => [\"a\"], false => [] }, by: \",\" }).text };";
    assert_eq!(ty(s, "t.spread"), "[Int32; _]");
    // (a walk of a list chosen is the walk of the one chosen, each of its own length)
    let m = "Int: >= -4294967296: <= 4294967294";
    assert_eq!(ty(s, "t.walked"), format!("[{m}] | [{m}, {m}]"));
    assert_eq!(ty(s, "t.later"), "[] | [Int: >= -2147483647: <= 2147483648, Int: >= -2147483646: <= 2147483649]");
    assert_eq!(ty(s, "t.joined"), "Str");
    // known, it is the list chosen
    assert_eq!(show(&format!("{s}\nv: (t: {{ n: 0, x: 5, y: 7, on: true }}).spread;"), "v"), "[7]");
}

#[test]
fn a_value_not_known_is_in_a_union_its_set_lies_in() {
    // `List` is `Empty | Cons`: a list that arrives is in it though in neither alone, and so
    // is a list chosen as the program runs between an empty one and one that is not
    for xs in ["[Str; _]", "match on { true => [\"a\"], false => [] }"] {
        let src = format!("t: {{ on: Bool, xs: {xs}, b: xs is List, v: match xs {{ l: List => 1, _ => 2 }} }};");
        assert_eq!(ty(&src, "t.b"), "true", "{xs}");
        assert_eq!(ty(&src, "t.v"), "1", "{xs}");
    }
}

#[test]
fn a_text_with_holes_of_a_name_that_is_a_set() {
    // a name said to be a set and used as a value (an input of the notebook) is one value
    // of it: `[name]` is a list of one text, and is in `List`
    assert_eq!(ty("name: Str;\ngreeting: f\"hi {name}\";", "greeting"), "Str");
    assert_eq!(ty("n: Int32;\nw: [n, \"x\"];\ng: f\"{n}{w[1]}\";", "g"), "Str");
    assert_eq!(show("name: \"Ada\";\ngreeting: f\"hi {name}\";", "greeting"), "\"hi Ada\"");
}

#[test]
fn a_list_whose_rest_is_chosen_as_the_program_runs() {
    // `[a, ..match …]`: its rest is the list chosen; it is in `List`, and what is left of a
    // struct that holds it can be written out step by step (the graph view)
    let src = "t: { on: Bool, xs: [\"a\", ..match on { true => [\"b\"], false => [] }],\n\
               v: match xs { l: List => l.len, _ => 0 } };";
    assert_eq!(ty(src, "t.xs"), "[\"a\", ..[\"b\"] | []]");
    assert_eq!(ty(src, "t.v"), "2 | 1");
    let p = crate::Source::text(src).evaluate().unwrap();
    assert!(p.steps("t").is_ok());
    assert_eq!(show(&format!("{src}\nw: (t: {{ on: true }}).xs;"), "w"), "[\"a\", \"b\"]");
}
