//! Edge cases of lists, names that mention themselves, the library and `include` (book
//! sections 7, 8, 10 and 12), each once found wrong: each test names the finding of the first
//! review it comes from (`#4`, `#6`, …).

use crate::support::*;

// #4 (was: an endless list checked against a set): there are no endless lists now (section
// 8, total), so `naturals` and `ones` do not build; a list that ends is checked member by
// member
#[test]
fn an_endless_list_is_not_in_a_set_some_of_its_members_leave() {
    // a list with no end is in no set of lists: asking is refused (every read ends)
    fails("ones: [1, ..ones];\ne: ones is List;", "e");
    fails("naturals: [n for n in 0..];\ne: naturals is [Int; _];", "e");
    let src = "S: [] | [Int8, ..S];\nupto: [n for n in 0..200];\n";
    shows(&format!("{src}e: upto is S;"), "e", "false");
    shows(&format!("{src}e: upto[..128] is S;"), "e", "true");
    shows(&format!("{src}e: upto is List;"), "e", "true");
}

// #6: lists whose rest is themselves, names that are only each other, values that hold
// themselves, sets that mention themselves: no crash, no endless work
#[test]
fn a_list_whose_rest_is_itself() {
    // every read ends (section 8): `xs` has no end, and `xs[5]` is 1; what reads to its end
    // has no answer
    shows("xs: [1, ..xs];\ny: xs[5];", "y", "1");
    fails("xs: [1, ..xs];\ny: xs.len;", "y");
    does_not_build("s: { xs: [1, ..xs] };");
    shows("xs: [1, ..[x * 2 for x in xs]];\nz: xs[3];", "z", "8");
}

#[test]
fn names_that_are_only_each_other_have_no_value() {
    fails("a: b;\nb: a;\nc: a + 1;", "c");
}

#[test]
fn a_value_that_holds_itself_cannot_be_written_out() {
    fails("a: [a];", "a");
    fails("a: { b: a };", "a");
}

#[test]
fn a_set_that_mentions_itself_takes_the_question_as_holding_where_it_comes_back() {
    // (was: the question asked again holds there, so `"s" is X` was true) section 8 (total):
    // only what is built in finitely many steps, so the question asked again of the same
    // value does not hold there: `X: Int32 | X` is `Int32`
    shows("X: Int32 | X;\ne: \"s\" is X;", "e", "false");
    shows("X: Int32 | X;\ne: 3 is X;", "e", "true");
    shows("X: X: Int32;\ne: \"s\" is X;", "e", "false");
}

// #10: compile time and run time read a number from a text the same way
#[test]
fn a_text_spells_a_number_with_a_sign_and_digits_only() {
    shows("a: \"42\".int;", "a", "42");
    shows("a: \"-7\".int;", "a", "-7");
    shows("a: \"1_000\".int;", "a", "NotANumber");
    shows("a: \" 42\".int;", "a", "NotANumber");
    // within 64 bits
    shows("a: \"99999999999999999999\".int;", "a", "NotANumber");
}

#[test]
fn split_with_a_by_that_may_be_empty_does_not_build() {
    does_not_build("S: { t: Str, b: Str, p: (split: { text: t, by: b }).parts };");
    builds("S: { t: Str, b: Str: r\"(?s).+\", p: (split: { text: t, by: b }).parts };");
    builds("S: { t: Str, p: (split: { text: t, by: \",\" }).parts };");
}

#[test]
fn sorting_floats_that_arrive_needs_them_known_to_be_ordered() {
    does_not_build("S: { xs: [F64; _], o: xs.sorted };");
    builds("S: { xs: [Int32; _], o: xs.sorted };");
}

// #11: `fields` and `keys` of a struct with no value; a struct's own fields only
#[test]
fn fields_of_a_struct_with_no_value_do_not_build() {
    fails(
        "Span: { lo: Int32, hi: Int32, lo <= hi: true };\ns: Span: { lo: 9, hi: 2 };\nk: [p for p in s];",
        "k",
    );
    shows(
        "p: { x: 1, y: 2 };\nnames: [k for [k, _] in p.fields];",
        "names",
        "[\"x\", \"y\"]",
    );
}

// #13: a file included under two names is in each
#[test]
fn a_file_included_under_two_names_is_in_both() {
    let dir = std::env::temp_dir().join(format!("graph-review-include-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("geo.graph");
    std::fs::write(&file, "area: 12;\n").unwrap();
    let path = file.display().to_string();
    let src = format!(
        "include \"{path}\" as a;\ninclude \"{path}\" as b;\ninclude \"{path}\";\ninclude \"{path}\";\nx: a.area + b.area + area;\n"
    );
    // the Rust boundary reads the program with its includes: `x` is a known constant
    let c = crate::support::source(&src)
        .lower()
        .unwrap_or_else(|d| panic!("{}", d.message));
    let x = c.exports.iter().find_map(|e| match e {
        graph_compiler::Export::Const {
            rust_name, value, ..
        } if rust_name == "x" => Some(format!("{value}")),
        _ => None,
    });
    assert_eq!(x.as_deref(), Some("36"));
    std::fs::remove_dir_all(&dir).ok();
}

// #15: library fields of long known lists, answered by the store
#[test]
fn library_fields_of_long_lists_are_quick() {
    let t = std::time::Instant::now();
    shows("a: [i for i in 0..1000].reversed.sorted[999];", "a", "999");
    shows("b: [i for i in 0..20000].sum;", "b", "199990000");
    shows("c: [i for i in 0..20000].max;", "c", "19999");
    assert!(t.elapsed().as_secs() < 10, "took {:?}", t.elapsed());
}

// round 2, #2: a width or precision beyond Rust's limit is refused, never a crash
#[test]
fn format_width_and_precision_are_at_most_65535() {
    fails(
        "a: format[{ text: \"{:3000000000}\", with: [1] }];",
        "a",
    );
    fails(
        "a: format[{ text: \"{:.99999}\", with: [1.5f64] }];",
        "a",
    );
    does_not_build("S: { n: Int32, a: format[{ text: \"{:3000000000}\", with: [n] }] };");
}

// round 2, #8: a precision does not change a whole number, as Rust writes an integer
#[test]
fn format_precision_of_a_whole_number() {
    shows(
        "a: format[{ text: \"{:.1}\", with: [-42] }];",
        "a",
        "\"-42\"",
    );
}

// round 2, #11: a text known to match a regex is a text
#[test]
fn text_fields_of_a_text_narrowed_by_a_regex() {
    builds("Word: Str: r\"[a-z]+\";\ns: { name: Word, out: name.len, up: name.upper };");
}

// `List: { … }` (an analyst's finding): a struct written with `first` and `rest`, combined
// with `List`, meets each of `List`'s alternatives (a list is a struct, section 4, so a list
// value may be in an alternative written as a struct). Structs are open (section 3): `{ len: 0
// }` does not rule out `first`, so both alternatives are left and `len` is `0 | 2`
// (OPEN_QUESTIONS 6). Giving `len: 2` leaves the list [10, 20].
#[test]
fn list_and_a_struct_written_out() {
    // a list holds its `len` and its entries (OPEN_QUESTIONS 159): `first` and `rest` are
    // written from them, so a record that gives them and no entries says two things of them
    does_not_build("a: List: { first: 10, rest: [20] };");
    let src = "b: List: { len: 2, self[0]: 10, self[1]: 20 };\n";
    shows(src, "b.len", "2");
    shows(src, "b.sum", "30");
    shows(src, "b.repr", "\"[10, 20]\"");
    // the same with alternatives written by the program
    let src = "w: ({ len: 0 } | { first: _, rest: List }): { first: 10, rest: [20] };\n";
    assert_eq!(
        type_of(src, "w"),
        "{ first: 10, len: 0, rest: [20] } | { first: 10, rest: [20] }"
    );
}

// The same finding: `List: { first: 10 }` and a set that mentions itself written by the
// program overflowed the stack (freeing a long chain of struct values). They are an answer
// or an error now, never a crash.
/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    #[test]
    #[ignore = "slow: the full tier"]
    fn list_and_a_struct_with_first_only_does_not_crash() {
        let _alone = crate::support::alone();
        for src in [
            "c: List: { first: 10 };\n",
            "L: { len: 0 } | { first: _, rest: L, len: rest.len + 1 };\n",
            "xs: List;\n",
        ] {
            let name = &src[..1];
            let r = std::thread::Builder::new()
                .stack_size(8 << 20)
                .spawn({
                    let src = src.to_string();
                    let name = name.to_string();
                    move || match crate::support::source(&src).evaluate() {
                        Ok(p) => p.show(&name).map(|_| ()).map_err(|e| e.code),
                        Err(e) => Err(e.code),
                    }
                })
                .unwrap()
                .join();
            assert!(r.is_ok(), "`{src}` crashed");
        }
    }
}

// What is left writes a test of which kind a value is as the language does
// (`a is Rational`), never as an internal term (`TagIs(…)`).
#[test]
fn what_is_left_writes_kind_tests_as_language() {
    let src = "c: { a: Rational | F64, d: match a { r: Rational => 1, f => 2 } };\n";
    let left = program(src).what_is_left("c").unwrap();
    assert!(left.contains("match (a is Rational) {"), "{left}");
    assert!(!left.contains("TagIs"), "{left}");
    // (what `convert` writes, as a struct's field: a rule's member is left as the read)
    let units = format!(
        "{}converted: {{ from: Quantity, to: Unit, out: Quantity: {{ ..from, unit: to, dims: from.dims,\n    \
         amount: (from.amount * from.unit.scale + from.unit.offset - to.offset) / to.scale }} }};\n",
        crate::support::units()
    );
    let left = program(&units).what_is_left("converted").unwrap();
    assert!(left.contains("match (from.amount is Rational) {"), "{left}");
    assert!(!left.contains("TagIs"), "{left}");
    // it is the language: it reads back
    builds("t: { a: Rational | F64, d: match (a is Rational) { true => 1, false => 2 } };");
}

// The reactive page in the notebook (book section 15): a definition walks a set of lists
// with a pattern that takes each member apart, and reads `get` with a name that is any of a
// set; both are worked out as sets, for values not known yet.
#[test]
fn a_definition_takes_pairs_apart_from_a_set_of_lists() {
    let t = "T: { ps: [[Str, Int32]; _], ks: [k for [k, _] in ps], big: [k for [k, n: > 3] in ps] };\n";
    // (the compiler does not see that every member fits `[k, _]`, so the length is any)
    assert_eq!(type_of(t, "T.ks"), "[Str; _]");
    assert_eq!(type_of(t, "T.big"), "[Str; _]");
    shows(
        &format!("{t}v: (T: {{ ps: [[\"a\", 5], [\"b\", 1]] }}).big;"),
        "v",
        "[\"a\"]",
    );
}

#[test]
fn a_field_read_by_a_name_that_is_any_of_a_set() {
    let g = "G: { m: { x: 1, y: \"a\" }, at: Str, v: m.fields[at] or Missing };\n";
    assert_eq!(type_of(g, "G.v"), "Missing | 1 | \"a\"");
    shows(&format!("{g}r: (G: {{ at: \"y\" }}).v;"), "r", "\"a\"");
    shows(&format!("{g}r: (G: {{ at: \"z\" }}).v;"), "r", "Missing");
}

// A field that holds a map not known yet (a definition's input, given later in the REPL):
// the set of maps the pairs give, and a map given to it is that map, checked
#[test]
fn a_field_that_holds_a_map_takes_a_given_map() {
    let src = "Rates[k for [k, v] in [[Str, F64]; _]]: v;\n\
               s: { m: Rates: {}, eur: m[\"eur\"] or Missing };\n";
    builds(src);
    shows(
        &format!("{src}r: (s: {{ m: {{ self[\"eur\"]: 1.5f64 }} }}).eur;"),
        "r",
        "1.5f64",
    );
    shows(
        &format!("{src}r: (s: {{ m: {{ self[\"usd\"]: 2.0f64 }} }}).eur;"),
        "r",
        "Missing",
    );
    does_not_build(&format!("{src}bad: s: {{ m: {{ self[\"eur\"]: \"x\" }} }};"));
    // pairs that may give one name twice: `NotUnique` is among what it may be
    let t = "Rates[k for [k, v] in [[Str, F64]; _]]: v;\n\
             t: { m: Rates, n: match m { NotUnique => 0, x => 1 } };\n";
    shows(
        &format!("{t}u: (t: {{ m: {{ self[\"a\"]: 1.0f64 }} }}).n;"),
        "u",
        "1",
    );
}

// A map whose names are the members of a list given later (operators agent's finding): the
// names are texts, so it builds; every pair gives `None`, so it is always a map. A set of lists
// written in the `for` is the keys of a rule over lists (OPEN_QUESTIONS 148)
#[test]
fn a_map_from_the_members_of_a_set_of_texts() {
    let src = "Seen[m: [Str; _]]: None;\nv: Seen[[\"a\"]];\n";
    shows(src, "v", "None");
    let s = "s: { names: [Str; _], seen[m for m in names]: None };\n";
    shows(
        &format!("{s}t: (s: {{ names: [\"a\", \"b\", \"a\"] }}).seen;"),
        "t",
        "{ self[\"a\"]: None, self[\"b\"]: None }",
    );
    // a name walked in a set of lists is some member, in the members' set
    assert_eq!(
        type_of("v: [[m] for m in [Str; _]];", "v"),
        "[[Str] for _ in [Str; _]]"
    );
}

// A body that reads a field of a walked member of a set of lists: the member is a value not
// known yet, in the members' set, so any field its set has can be read
#[test]
fn a_walk_over_a_set_of_lists_reads_the_members_fields() {
    assert_eq!(
        type_of("v: [m.upper for m in [Str; _]];", "v"),
        "[Str for _ in [Str; _]]"
    );
    assert_eq!(
        type_of("v: [m.len for m in [Str; _]];", "v"),
        "[Int64: >= 0 for _ in [Str; _]]"
    );
    let p = "P: { x: Int32, y: Int32 };\nv: [p.x + 1 for p in [P; _]];\n";
    builds(p);
    // and with the members given
    let s = "s: { names: [Str; _], up: [n.upper for n in names] };\n";
    shows(
        &format!("{s}t: (s: {{ names: [\"a\", \"b\"] }}).up;"),
        "t",
        "[\"A\", \"B\"]",
    );
}

// A text step on a text in a set of a few texts is in the set of what it gives each of them,
// not all of `Str` (CLAUDE.md, "Everything boils down to sets"); given while running, the one
// answer.
#[test]
fn a_text_step_on_a_text_in_a_few_texts_is_in_their_answers() {
    assert_eq!(type_of("n: { s: \"ab\" | \"cd\", u: s.upper };\n", "n.u"), "\"AB\" | \"CD\"");
    assert_eq!(type_of("n: { s: \" a\" | \"b \", u: s.trim };\n", "n.u"), "\"a\" | \"b\"");
    shows("n: { s: \"ab\" | \"cd\", u: s.upper };\nr: (n: { s: \"cd\" }).u;", "r", "\"CD\"");
}


// A text step on a text in a regex is in the set of what it gives each text of it (book,
// Text; `textsets.rs`): `upper` and `lower` map each character, `trim` takes the white space at
// the ends away; where that is not worked out (a class of very many characters), in `Str`.
#[test]
fn a_text_step_on_a_text_in_a_regex_is_in_what_it_gives() {
    let t = |src: &str| type_of(src, "n.u");
    assert_eq!(t("n: { s: Str: r\"[a-z]+\", u: s.upper };\n"), "r\"[A-Z]+\"");
    assert_eq!(t("n: { s: Str: r\"[A-Z]+\", u: s.lower };\n"), "r\"[a-z]+\"");
    assert_eq!(t("n: { s: Str: r\" ?[a-z]+\", u: s.trim };\n"), "r\"[a-z]+\"");
    // every text trimmed: the texts with no white space at either end
    assert_eq!(t("n: { s: Str, u: s.trim };\n"), "r\"(?:\\S(?:(?s:.*)\\S)?)?\"");
    assert_eq!(t("n: { s: Str, u: s.upper };\n"), "Str");
    // given, the one answer
    shows("n: { s: Str: r\"[a-zß]+\", u: s.upper };\nr: (n: { s: \"straße\" }).u;", "r", "\"STRASSE\"");
}

// The `len` of a text given while running is in the lengths its set allows: a template's
// written parts count, and a text other than `""` has a character.
#[test]
fn the_len_of_a_text_keeps_what_its_set_says() {
    assert_eq!(type_of("n: { s: Str, l: f\"<{s}>\".len };\n", "n.l"), "Int64: >= 2");
    assert_eq!(type_of("n: { s: Str: != \"\", l: s.len };\n", "n.l"), "Int64: >= 1");
    assert_eq!(type_of("n: { s: Str: r\"<[a-z]{2,5}>\", l: s.len };\n", "n.l"), "Int: >= 4: <= 7");
    assert_eq!(type_of("n: { s: \"ab\" | \"abcd\", l: s.len };\n", "n.l"), "2 | 4");
    shows("n: { s: Str, l: f\"<{s}>\".len };\nr: (n: { s: \"ab\" }).l;", "r", "4");
}

// `reversed` of a list given while running (TODO.md, the lint's TodoMVC check): the members
// last to first as the program runs, as long as the list, each in the members' set.
#[test]
fn reversed_of_a_list_given_while_running() {
    let s = "B: { xs: [Int32; <= 4], back: xs.reversed, n: back.len, up: [x for x: > 0 in xs.reversed] };\n";
    assert_eq!(type_of(s, "B.back"), "[Int32; _]: { len: Int: >= 0: <= 4 }");
    assert_eq!(type_of(s, "B.up"), "[Int32: >= 1; _]");
    assert!(program(s).what_is_left("B.n").unwrap().contains("xs.len"), "as long as the list");
    shows(&format!("{s}r: (B: {{ xs: [1, -2, 3] }}).back;"), "r", "[3, -2, 1]");
    shows(&format!("{s}r: (B: {{ xs: [1, -2, 3] }}).up;"), "r", "[3, 1]");
}

// A part of a list given while running at ends known when compiling (`cs[..1]` of
// `cs: [Str; _]`, the chars of a text in `Str`) is a part as the program runs, and a part of
// a set of lists is a list of its members (the lexer benches, `examples/lex*.graph`)
#[test]
fn a_part_of_a_list_in_a_set_of_lists() {
    assert_eq!(type_of("M: { cs: [Str; _], v: (join: { parts: cs[..1], by: \"\" }).text };\n", "M.v"), "Str");
    assert_eq!(type_of("input: Str;\nN: { v: (join: { parts: input.chars[..2], by: \"\" }).text };\n", "N.v"), "Str");
    shows("M: { cs: [Str; _], v: (join: { parts: cs[..2], by: \"\" }).text };\nr: (M: { cs: [\"a\", \"b\", \"c\"] }).v;", "r", "\"ab\"");
}

// A set first worked out inside a walk of a list (`Int32`, `Int: Within: { … }`, met when a
// member's field is compared inside `is_unique`'s filter): the names its own work read while
// they were being worked out (`Within` in its own `both`) were answered when that work was
// done, so the walk does not wait for them, and its list is known
#[test]
fn a_set_first_met_inside_a_walk_leaves_the_walk_known() {
    let list = "[P: { a: 1, b: 2 }, P: { a: 2, b: 1 }, P: { a: 1, b: 2 }]";
    shows(&format!("P: {{ a: Int32, b: Int32 }};\noperators.eq[pair: {{ left: P, right: P }}]: equal_by_fields[pair];\nr: {list}.is_unique;"), "r", "false");
    shows(&format!("P: {{ a: Int: Within: {{ lo: -5, hi: 5 }}, b: Int8 }};\noperators.eq[pair: {{ left: P, right: P }}]: equal_by_fields[pair];\nr: {list}.is_unique;"), "r", "false");
    shows("P: { a: UInt8 };\noperators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];\nr: [m.a for m: == (P: { a: 1 }) in [P: { a: 1 }, P: { a: 2 }]];", "r", "[1]");
}

// `postlude.past` keeps the fields its facts name: inside `value`'s braces `fields` is
// `value`'s own, so the facts given are `^fields` (read as `fields`, the list read itself: it
// kept nothing, and a walk that first met the postlude waited on it, leaving `is_unique` of
// structs compared by their fields a set)
#[test]
fn the_past_pass_keeps_what_its_facts_name() {
    let f = |name: &str, copies: bool, read: bool, reads_copies: bool| {
        format!("{{ name: \"{name}\", copies: {copies}, written: false, read: {read}, alone: false, reads_copies: {reads_copies} }}")
    };
    let facts = [f("x", false, true, false), f("y", false, false, true), f("z", true, true, false)].join(", ");
    shows(&format!("r: (postlude.past: {{ facts: [{facts}] }}).value;"), "r", "{ kept: [\"x\", \"y\"], steps: 2 }");
}
