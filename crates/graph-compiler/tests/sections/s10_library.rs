//! Book section 10, "The library": what values already have, what needs more than one value, texts, lists, maps and sets.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

// ---------------------------------------------------------------------------------------
// 10. The library
// ---------------------------------------------------------------------------------------

// What a value already has

#[test]
fn repr_writes_the_value_as_in_the_language() {
    // the test interface writes the value itself
    shows(
        "v: { a: [1, 2], b: \"x\" };",
        "v",
        "{ a: [1, 2], b: \"x\" }",
    );
    // `[1, "x"].repr` is the text `[1, "x"]`, 8 characters.
    holds("ok: [1, \"x\"].repr == \"[1, \\\"x\\\"]\";", "ok");
    shows("n: [1, \"x\"].repr.len;", "n", "8");
}

#[test]
fn repr_and_display_are_texts() {
    holds("ok: 12.repr == \"12\";", "ok");
    holds("ok: 12.display == \"12\";", "ok");
    holds("ok: true.display == \"true\";", "ok");
    holds("ok: [1, 2].repr == \"[1, 2]\";", "ok");
    // `"x".display` is `x`, without the quotes; its `repr` has them
    holds("ok: \"x\".display == \"x\";", "ok");
    shows("n: \"x\".repr.len;", "n", "3");
    holds("ok: None.repr == \"None\";", "ok");
}

#[test]
fn lists_and_tags_have_no_display() {
    fails("s: [1, 2].display;", "s");
    fails("s: None.display;", "s");
}

#[test]
fn struct_has_no_repr_or_display_until_it_gives_them() {
    fails("p: { x: 1 };\ns: p.repr;", "s");
    fails("p: { x: 1 };\ns: p.display;", "s");
    // a list has a `repr` only when its members have one
    fails("p: { x: 1 };\ns: [p].repr;", "s");
}

#[test]
fn struct_giving_display() {
    let p = "P: { x: Int32, display: (format: { text: \"P{}\", with: [x] }).value };\n";
    holds(&format!("{p}ok: (P: {{ x: 3 }}).display == \"P3\";"), "ok");
    holds(
        &format!(
            "{p}ok: (format: {{ text: \"<{{}}>\", with: [P: {{ x: 3 }}] }}).value == \"<P3>\";"
        ),
        "ok",
    );
}

#[test]
fn format_of_a_struct_without_display_does_not_build() {
    fails(
        "p: { x: 1 };\ns: (format: { text: \"{}\", with: [p] }).value;",
        "s",
    );
    // `{:?}` of a struct without its own `repr` writes the library's view (section 10)
    shows(
        "p: { x: 1 };\ns: (format: { text: \"{:?}\", with: [p] }).value;",
        "s",
        "\"{ x: 1 }\"",
    );
}

#[test]
fn number_abs() {
    shows("x: (-3).abs;", "x", "3");
    shows("x: 3.abs;", "x", "3");
}

#[test]
fn number_floor_ceil_round() {
    shows("x: (7 / 2).floor;", "x", "3");
    shows("x: (-7 / 2).floor;", "x", "-4");
    shows("x: (7 / 2).ceil;", "x", "4");
    shows("x: (17 / 5).round;", "x", "3");
    shows("x: (18 / 5).round;", "x", "4");
}

#[test]
fn the_operator_tables_answer_numbers() {
    shows("x: operators.add[{ left: 3, right: 4 }];", "x", "7");
    shows("x: operators.sub[{ left: 3, right: 4 }];", "x", "-1");
    shows("x: operators.mul[{ left: 3, right: 4 }];", "x", "12");
    holds("ok: operators.div[{ left: 3, right: 4 }] == 3 / 4;", "ok");
    shows("x: operators.rem[{ left: 3, right: 2 }];", "x", "1");
    shows("x: operators.eq[{ left: 3, right: 3 }];", "x", "true");
    // a number has no operator fields: the operators are tables (OPEN_QUESTIONS 139, C)
    does_not_build("x: 3.add;");
    holds("ok: operators.cmp[{ left: 3, right: 4 }] == Less;", "ok");
}

#[test]
fn list_sum_min_max() {
    let src = "xs: [3, 1, 2];\n";
    shows(&format!("{src}x: xs.sum;"), "x", "6");
    shows(&format!("{src}x: xs.min;"), "x", "1");
    shows(&format!("{src}x: xs.max;"), "x", "3");
    shows("low: [4, 9].min;", "low", "4");
}

#[test]
fn list_sorted_and_reversed() {
    let src = "xs: [3, 1, 2];\n";
    shows(&format!("{src}x: xs.sorted;"), "x", "[1, 2, 3]");
    shows(&format!("{src}x: xs.reversed;"), "x", "[2, 1, 3]");
}

#[test]
fn min_of_an_empty_list_does_not_build() {
    // "min and max, like first, need one known not to be empty."
    does_not_build("e: [];\nm: e.min;");
    does_not_build("e: [];\nm: e.max;");
    does_not_build("e: [];\nm: e.first;");
}

#[test]
fn sort_by_a_key() {
    shows(
        "ps: [[2, \"b\"], [1, \"a\"], [3, \"c\"]];\n\
         by: [p for [_, p] in [[p[0], p] for p in ps].sorted];",
        "by",
        "[[1, \"a\"], [2, \"b\"], [3, \"c\"]]",
    );
}

#[test]
fn lists_compare_member_by_member() {
    shows("x: [1, 2] < [1, 3];", "x", "true");
    shows("x: [2] > [1, 5];", "x", "true");
    shows("x: [[2, 1], [1, 9]].sorted;", "x", "[[1, 9], [2, 1]]");
}

#[test]
fn text_trim_and_upper() {
    holds(
        "line: \"  two words \";\nshout: line.trim.upper;\nok: shout == \"TWO WORDS\";",
        "ok",
    );
}

#[test]
fn text_len_lower_chars() {
    shows("x: \"abc\".len;", "x", "3");
    holds("ok: \"ABC\".lower == \"abc\";", "ok");
    shows("x: \"ab\".chars;", "x", "[\"a\", \"b\"]");
}

/// A text's chars are its Unicode scalar values, as Rust's `char` (book, "What a value
/// already has"); a part of them and their rest are lists as any other.
#[test]
fn chars_are_unicode_scalar_values() {
    let src = "word:  \"naïve\";\n\
               n:     word.len;\n\
               third: word.chars[2];\n\
               tail:  match word.chars {\n    [first, ..rest] => rest.len,\n    []              => 0,\n};\n";
    shows(src, "n", "5");
    shows(src, "third", "\"ï\"");
    shows(src, "tail", "4");
    shows("x: \"日本\".chars;", "x", "[\"日\", \"本\"]");
    // `é` as one code point is one char; as `e` and a combining accent, two
    shows("x: \"\u{e9}\".len;", "x", "1");
    shows("x: \"e\u{301}\".len;", "x", "2");
    shows("x: \"héllo\".chars[1..3];", "x", "[\"é\", \"l\"]");
}

#[test]
fn text_int_and_float() {
    shows("x: \"42\".int;", "x", "42");
    holds("ok: \"x\".int == NotANumber;", "ok");
    holds("ok: \"1.5\".f64 == 1.5;", "ok");
    holds(
        "ok: match \"1.5\".f64 { _: F64 => true, _ => false };",
        "ok",
    );
    holds("ok: \"x\".f64 == NotANumber;", "ok");
}

#[test]
fn struct_fields_and_keys() {
    let src = "point: { x: 3, y: 4 };\n";
    // (`keys` is gone, Q7)
    holds(
        &format!("{src}ok: [k for k: _ in point] == [.self, .x, .y];"),
        "ok",
    );
    shows(&format!("{src}n: [k for k: _ in point].len;"), "n", "3");
    shows(&format!("{src}n: (data: {{ struct: point }}).names.len;"), "n", "2");
    shows(&format!("{src}v: [w for [_, w] in (data: {{ struct: point }}).value][1];"), "v", "4");
    holds(&format!("{src}ok: [k for k: _ in point][1] == .x;"), "ok");
}

#[test]
fn fields_put_number_names_first_then_alphabetical() {
    holds(
        "m: { k: v for [k, v] in [[.b, 1], [10, \"y\"], [.a, 3], [2, \"x\"]] };\n\
         ok: [k for k: _ in m] == [2, 10, .a, .b, .self];",
        "ok",
    );
}

#[test]
fn fields_of_a_struct_with_computed_fields() {
    // OPEN_QUESTIONS 7, decided: `fields` lists every field, computed ones too
    holds(
        "room: { w: 3, h: 4, area: w * h };\nok: [k for k: _ in room] == [.area, .h, .self, .w];",
        "ok",
    );
}

/// A sum starts from the `zero` of what is added (OPEN_QUESTIONS 42 amended, 130): each kind of
/// number says its own; a list of a set's members that may be empty sums to their `zero`, so a
/// sum of `F64`s is an `F64`; `[]` written alone sums to `0`.
#[test]
fn a_sum_starts_from_its_members_zero() {
    shows("a: 7.zero;", "a", "0");
    shows("a: (1 / 3).zero;", "a", "0");
    // (IEEE's `-0 + x` is `x` for every float: Rust's `iter().sum::<f64>()` starts from it)
    shows("a: 2.5f64.zero;", "a", "-(0f64)");
    shows("a: 2.5f32.zero;", "a", "-(0f32)");
    shows("a: [].sum;", "a", "0");
    shows("a: [2.5f64].sum;", "a", "2.5f64");
    let r = "R: { xs: [F64; _], total: xs.sum, twice: [x * 2.0f64 for x in xs].sum };\n";
    assert_eq!(type_of(&format!("{r}r: R;"), "r.total"), type_of("f: F64;", "f"));
    assert_eq!(type_of(&format!("{r}r: R;"), "r.twice"), type_of("f: F64;", "f"));
    let r = "R: { xs: [F32; _], total: xs.sum };\n";
    assert_eq!(type_of(&format!("{r}r: R;"), "r.total"), type_of("f: F32;", "f"));
}

/// OPEN_QUESTIONS 129 (b), 131: a field a struct writes meets what the sets it is in say of
/// it; no name is kept back, since the compiler provides no field.
#[test]
fn library_field_names_are_not_reserved() {
    shows("s: { graph: 1 };\nv: s.graph;", "v", "1");
    // a struct that does not write `graph` has none
    shows("s: { w: 1 };\nok: s is { graph: _ };", "ok", "false");
    // a struct that is not a number, a text or a list may write the names of their fields
    for f in ["round", "min", "abs", "sum", "trim", "f64", "sorted"] {
        shows(&format!("s: {{ {f}: 1 }};"), &format!("s.{f}"), "1");
    }
    shows("stats: { values: [Int32; _], sum: values.sum, count: values.len };\nr: (stats: { values: [3, 4] }).sum;", "r", "7");
    // the program is a struct like any other: a top-level `sum`
    shows("sum: [3, 4].sum;\nmore: sum + 1;", "more", "8");
    // a list written as a struct meets the library's `sum`: two sums that differ have no value
    shows("pair: Cons: { first: 2, rest: Empty, sum: 2 };\ns: pair.sum;", "s", "2");
    fails("pair: Cons: { first: 1, rest: Empty, sum: 5 };\ns: pair.sum;", "s");
    // `type` is not the library's: a struct may have one, of any value
    shows("s: { type: true };", "s.type", "true");
    shows("s: { type: 1 };", "s.type", "1");
}

#[test]
fn any_struct_may_have_a_field_named_as_an_operator() {
    // it is data like any other field
    builds("s: { add: { left: _, right: _, value: left } };");
}

#[test]
fn numbers_are_not_structs() {
    shows(
        "ok: match 3 { _: { abs: _ } => true, _ => false };",
        "ok",
        "false",
    );
    shows("ok: match 3 { _: {} => true, _ => false };", "ok", "false");
    shows(
        "ok: match ({ a: 1 }) { _: {} => true, _ => false };",
        "ok",
        "true",
    );
}

// What needs more than one value

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn wrap_brings_a_number_into_a_size() {
    shows(
        "sum32: (wrap: { n: 2000000000 + 2000000000, into: Int32 }).value;",
        "sum32",
        "-294967296",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn saturate_brings_a_number_into_a_size() {
    shows(
        "x: (saturate: { n: 2000000000 + 2000000000, into: Int32 }).value;",
        "x",
        "2147483647",
    );
    shows("x: (saturate: { n: -1, into: UInt8 }).value;", "x", "0");
}

#[test]
fn split_text() {
    shows(
        "line: \"  two words \";\nwords: (split: { text: line.trim, by: \" \" }).parts;",
        "words",
        "[\"two\", \"words\"]",
    );
}

#[test]
fn starts_with_ends_with_and_contains() {
    let v = |what: &str, text: &str, this: &str| {
        value(
            &format!("x: ({what}: {{ text: {text:?}, this: {this:?} }}).value;"),
            "x",
        )
    };
    assert_eq!(v("starts_with", "hello", "he"), "true");
    assert_eq!(v("starts_with", "hello", "lo"), "false");
    assert_eq!(v("ends_with", "hello", "lo"), "true");
    assert_eq!(v("ends_with", "hello", "he"), "false");
    assert_eq!(v("contains", "hello", "ell"), "true");
    assert_eq!(v("contains", "hello", "xyz"), "false");
    // the empty text is at the start, at the end and inside of every text
    assert_eq!(v("starts_with", "hello", ""), "true");
    assert_eq!(v("ends_with", "", ""), "true");
    assert_eq!(v("contains", "hello", ""), "true");
    // a `this` longer than the text
    assert_eq!(v("starts_with", "he", "hello"), "false");
    assert_eq!(v("ends_with", "lo", "hello"), "false");
}

/// The written definitions give what Rust's `str::starts_with`, `ends_with` and `contains`
/// give (section 10: a store's answer must agree with the definition).
#[test]
fn text_tests_agree_with_rust() {
    let texts = ["", "a", "ab", "aba", "abab", "a.b", "°C", "a\nb"];
    for text in texts {
        for this in texts {
            let src = format!(
                "t: {text:?}; p: {this:?};\n\
                 s: (starts_with: {{ text: t, this: p }}).value;\n\
                 e: (ends_with: {{ text: t, this: p }}).value;\n\
                 c: (contains: {{ text: t, this: p }}).value;"
            );
            let p = program(&src);
            let got = [p.show("s").unwrap(), p.show("e").unwrap(), p.show("c").unwrap()];
            let want = [
                text.starts_with(this).to_string(),
                text.ends_with(this).to_string(),
                text.contains(this).to_string(),
            ];
            assert_eq!(got, want, "{text:?} {this:?}");
        }
    }
}

/// A text not known when compiling, asked about a known `this`: a Bool not known yet, and
/// the answer once the text is given.
#[test]
fn text_tests_of_a_text_in_str() {
    let src = "q: { name: Str,\n\
               dot: (starts_with: { text: name, this: \".\" }).value,\n\
               rs: (ends_with: { text: name, this: \".rs\" }).value,\n\
               x: (contains: { text: name, this: \"x\" }).value };\n\
               r: q: { name: \".x.rs\" };\n\
               s: q: { name: \"main.c\" };";
    builds(src);
    shows(src, "r.dot", "true");
    shows(src, "r.rs", "true");
    shows(src, "r.x", "true");
    shows(src, "s.dot", "false");
    shows(src, "s.rs", "false");
    shows(src, "s.x", "false");
}

#[test]
fn join_texts() {
    holds(
        "ok: (join: { parts: [\"a\", \"b\", \"c\"], by: \"-\" }).text == \"a-b-c\";",
        "ok",
    );
}

#[test]
fn replace_in_text() {
    holds(
        "ok: (replace: { text: \"a-b-c\", this: \"-\", with: \"+\" }).text_after == \"a+b+c\";",
        "ok",
    );
}

#[test]
fn format_follows_rust() {
    // `2 of "three"`: `{}` writes 2's display, `{:?}` the text's repr: 12 characters.
    shows(
        "label: (format: { text: \"{} of {:?}\", with: [2, \"three\"] }).value;\nn: label.len;",
        "n",
        "12",
    );
    holds(
        "ok: (format: { text: \"{} and {}\", with: [1, true] }).value == \"1 and true\";",
        "ok",
    );
    holds(
        "ok: (format: { text: \"{:>4}\", with: [7] }).value == \"   7\";",
        "ok",
    );
    holds(
        "ok: (format: { text: \"{}\", with: [\"hi\"] }).value == \"hi\";",
        "ok",
    );
}

#[test]
fn same_compares_field_by_field() {
    shows(
        "x: (same: { a: { x: 1, y: 2 }, b: { x: 1, y: 2 } }).value;",
        "x",
        "true",
    );
    shows(
        "x: (same: { a: { x: 1, y: 2 }, b: { x: 1, y: 3 } }).value;",
        "x",
        "false",
    );
}

#[test]
fn equal_by_fields_and_ordered_by_fields_give_eq_and_cmp() {
    let p = "Point: { x: Int32, y: Int32 };\n\
             operators.eq[pair: { left: Point, right: Point }]: equal_by_fields[pair];\n\
             operators.cmp[pair: { left: Point, right: Point }]: ordered_by_fields[pair];\n";
    shows(
        &format!("{p}x: (Point: {{ x: 1, y: 2 }}) == (Point: {{ x: 1, y: 2 }});"),
        "x",
        "true",
    );
    shows(
        &format!("{p}x: (Point: {{ x: 1, y: 2 }}) == (Point: {{ x: 1, y: 3 }});"),
        "x",
        "false",
    );
    shows(
        &format!("{p}x: (Point: {{ x: 1, y: 5 }}) < (Point: {{ x: 2, y: 0 }});"),
        "x",
        "true",
    );
}

const PRICES: &str = "prices: { apple: 3, pear: 2 };\n";

#[test]
fn get_reads_a_field_by_name() {
    shows(
        &format!("{PRICES}x: (get: {{ from: prices, at: .apple }}).value;"),
        "x",
        "3",
    );
}

#[test]
fn get_of_a_missing_name_is_missing() {
    holds(
        &format!("{PRICES}ok: (get: {{ from: prices, at: .kiwi }}).value == Missing;"),
        "ok",
    );
}

// Lists

#[test]
fn list_in_brackets_is_finite() {
    holds("ok: match [1, 2] { _: List => true, _ => false };", "ok");
    holds("ok: match [] { _: List => true, _ => false };", "ok");
}

#[test]
fn list_made_by_for_from_finite_lists_is_finite() {
    holds(
        "ok: match [x for x in [1, 2]] { _: List => true, _ => false };",
        "ok",
    );
}

#[test]
fn struct_written_out_with_first_and_rest_is_a_list() {
    let src = "written_out: Cons: { first: 10, rest: Cons: { first: 20, rest: Empty } };\n";
    shows(&format!("{src}n: written_out.len;"), "n", "2");
    holds(&format!("{src}ok: written_out == [10, 20];"), "ok");
}

// Values that may be missing, maps and sets

#[test]
fn value_that_may_be_missing() {
    let m = "maybe: Int32 | None;\n";
    shows(&format!("{m}x: maybe: 5;"), "x", "5");
    holds(&format!("{m}x: maybe: None;\nok: x == None;"), "ok");
    fails(&format!("{m}x: maybe: \"a\";"), "x");
}

#[test]
fn not_mine_is_no_longer_a_tag() {
    // an operator has no value for the pairs it does not know (`_ => never`, section 9)
    does_not_build("x: NotMine;");
}

#[test]
fn library_tags_are_distinct() {
    let tags = [
        "None",
        "Missing",
        "NotANumber",
        "Less",
        "Same",
        "Greater",
        "Unordered",
        "NotUnique",
    ];
    for a in tags {
        for b in tags {
            let expected = if a == b { "true" } else { "false" };
            shows(&format!("x: {a} == {b};"), "x", expected);
        }
    }
}

#[test]
fn map_from_pairs_the_compiler_can_see() {
    shows(
        "m: { k: v for [k, v] in [[.a, 1], [.b, 2]] };\nx: (get: { from: m, at: .b }).value;",
        "x",
        "2",
    );
}

const USERS: &str = "\
names: [\"ann\", \"bo\", \"ann\"];
users: in names;
";

#[test]
fn set_held_as_data_is_a_set() {
    // "users: in names;  // \"ann\" | \"bo\""
    assert_eq!(type_of(USERS, "users"), "\"ann\" | \"bo\"");
    holds(&format!("{USERS}ok: \"ann\" is users;"), "ok");
    shows(&format!("{USERS}ok: \"cy\" is users;"), "ok", "false");
    shows(&format!("{USERS}count: users.len;"), "count", "2");
}

#[test]
fn a_set_made_from_a_list_that_ends_can_be_walked() {
    // each member once, in the order they first come in the list
    let src = "seen: in [\"cy\", \"ann\", \"bo\", \"ann\", \"cy\"];\n";
    shows(
        &format!("{src}w: [s for s in seen.members];"),
        "w",
        "[\"cy\", \"ann\", \"bo\"]",
    );
    shows(&format!("{src}n: seen.len;"), "n", "3");
    shows(
        &format!("{src}w: [[n, s] for n in (in [1, 1, 2]).members, s: \"bo\" in seen.members];"),
        "w",
        "[[1, \"bo\"], [2, \"bo\"]]",
    );
}

#[test]
fn a_set_of_structs_made_from_a_list() {
    let src = "p: { x: 1 };\nq: { x: 2 };\nps: in [p, q, p, { x: 1 }];\n";
    shows(&format!("{src}n: ps.len;"), "n", "2");
    shows(
        &format!("{src}xs: [m.x for m in ps.members];"),
        "xs",
        "[1, 2]",
    );
    holds(&format!("{src}ok: {{ x: 2 }} is ps;"), "ok");
}

#[test]
fn sets_not_made_from_a_list_that_ends_cannot_be_walked_or_counted() {
    // whole numbers have an order: a set of them is walked from its least member up, a
    // member at a time when it is long
    shows("xs: [v for v in Int32];\nx: xs[2];", "x", "-2147483646");
    does_not_build("Word: Str: r\"[a-z]+\";\nxs: [w for w in Word];");
    does_not_build("n: Int32.len;");
    does_not_build(
        "naturals: [0, ..[n + 1 for n in naturals]];\nN: in naturals;\nxs: [v for v in N];",
    );
    does_not_build("naturals: [0, ..[n + 1 for n in naturals]];\nN: in naturals;\nk: N.len;");
}

#[test]
fn in_keys_is_the_set_of_names() {
    // a map's keys, with `in`: a set of the names
    // (`keys` is gone, Q7: the names are the first of each pair of `fields`)
    let src = "names: [\"ann\", \"bo\", \"ann\"];\nm: { name: None for name in names };\nSeen: in [k for k: _ in m];\n";
    holds(&format!("{src}x: Seen: \"bo\";\nok: x == \"bo\";"), "ok");
    fails(&format!("{src}x: Seen: \"cy\";"), "x");
}

#[test]
fn a_map_from_pairs_that_arrive_is_a_map_or_not_unique() {
    let src = "s: { incoming: [[Str, F64]; _],\n     rates: { k: v for [k, v] in incoming },\n     use: match rates { NotUnique => 0.0f64, m => match (get: { from: m, at: \"usd\" }).value { Missing => 0.0f64, x => x } } };\n";
    let t = type_of(src, "s.rates");
    assert!(t.contains("NotUnique") && t.contains("map"), "{t}");
    // (`incoming` nobody narrows is its set, OPEN_QUESTIONS 95: each arm takes its part, #123)
    assert_eq!(type_of(src, "s.use"), "0f64 | F64");
}

#[test]
fn get_with_a_name_in_str_on_a_struct_of_one_value() {
    let src = "prices: { apple: 3, pear: 2 };\ns: { k: Str, p: (get: { from: prices, at: k }).value };\n";
    assert_eq!(type_of(src, "s.p"), "3 | 2 | Missing");
}

#[test]
fn the_number_sets_are_written_in_the_prelude_with_their_rust_forms() {
    // (each one's `build.rust`, `Int32.build.rust: "i32";`)
    let forms: Vec<(String, String)> = graph_compiler::book::library::rust_types().into_iter().collect();
    // each sized set is the Rust integer of its bits, and holds exactly that integer's values
    for (name, bits, signed) in [
        ("Int8", 8u32, true), ("Int16", 16, true), ("Int32", 32, true), ("Int64", 64, true),
        ("UInt8", 8, false), ("UInt16", 16, false), ("UInt32", 32, false), ("UInt64", 64, false),
    ] {
        let rust = format!("{}{bits}", if signed { "i" } else { "u" });
        assert!(forms.contains(&(name.to_string(), rust.clone())), "{name} = {rust}: {forms:?}");
        let (lo, hi) = if signed {
            (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
        } else {
            (0, (1i128 << bits) - 1)
        };
        let src = format!("x: {name};\nlo: (Int: >= {lo}: <= {hi}) == {name};");
        holds(&src, "lo");
        assert_eq!(type_of(&src, "x"), name);
    }
    // the leaves are the language's; the rest are prelude patterns
    holds("ok: (Rational: % 1 == 0) == Int;", "ok");
    holds("ok: (Int: >= 0) == Nat;", "ok");
    shows("x: 1.5 is (Number | F64);", "x", "true");
    shows("x: true is Bool;", "x", "true");
    // a program may name its own `Int`, which hides the prelude's in that program only
    shows("Int: 3;\nx: Int + 1;", "x", "4");
}

// ---------------------------------------------------------------- values by key, in order

const ROWS: &str = "rows: OrderedMap: { pairs: [[n, f\"row {n}\"] for n in 0..3] };\n";

#[test]
fn an_ordered_map_reads_by_position_and_by_key() {
    // the library's example
    shows(&format!("{ROWS}v: rows.values[2];"), "v", "\"row 2\"");
    shows(&format!("{ROWS}v: rows.at[1];"), "v", "\"row 1\"");
    shows(&format!("{ROWS}v: rows.keys;"), "v", "[0, 1, 2]");
    shows(
        &format!("{ROWS}v: rows.pairs;"),
        "v",
        "[[0, \"row 0\"], [1, \"row 1\"], [2, \"row 2\"]]",
    );
    shows(&format!("{ROWS}v: (get: {{ from: rows.at, at: 2 }}).value;"), "v", "\"row 2\"");
    shows(&format!("{ROWS}v: (get: {{ from: rows.at, at: 7 }}).value;"), "v", "Missing");
}

#[test]
fn an_ordered_map_keeps_the_order_the_pairs_were_added_in() {
    // a struct is walked by its names; the ordered map's `keys` and `values` by `pairs`
    let src = "m: OrderedMap: { pairs: [[\"pear\", 2], [\"apple\", 3], [\"fig\", 1]] };\n";
    shows(&format!("{src}v: m.keys;"), "v", "[\"pear\", \"apple\", \"fig\"]");
    shows(&format!("{src}v: m.values;"), "v", "[2, 3, 1]");
    shows(&format!("{src}v: (data: {{ struct: m.at }}).names;"), "v", "[\"apple\", \"fig\", \"pear\"]");
    shows(&format!("{src}v: m.at.apple;"), "v", "3");
    shows(&format!("{src}v: m.at[\"fig\"];"), "v", "1");
    // the same entries in another order are another value
    let both = format!("{src}n: OrderedMap: {{ pairs: [[\"apple\", 3], [\"fig\", 1], [\"pear\", 2]] }};\n");
    shows(&format!("{both}v: (same: {{ a: m, b: n }}).value;"), "v", "false");
    shows(&format!("{both}v: (same: {{ a: m.at, b: n.at }}).value;"), "v", "true");
    shows(&format!("{both}v: (same: {{ a: m, b: m }}).value;"), "v", "true");
}

#[test]
fn an_ordered_map_with_two_values_for_one_key_has_at_not_unique() {
    // the rule of `{ k: v for [k, v] in pairs }`: one name with two values is `NotUnique`
    let src = "m: OrderedMap: { pairs: [[\"a\", 1], [\"b\", 3], [\"a\", 2]] };\n";
    shows(&format!("{src}v: m.at;"), "v", "NotUnique");
    shows(&format!("{src}v: m.keys;"), "v", "[\"a\", \"b\", \"a\"]");
    shows(&format!("{src}v: m.values[2];"), "v", "2");
    // one name given twice with one value is one field
    let once = "m: OrderedMap: { pairs: [[\"a\", 1], [\"b\", 3], [\"a\", 1]] };\n";
    shows(&format!("{once}v: m.at;"), "v", "{ a: 1, b: 3 }");
    shows(&format!("{once}v: m.keys.len;"), "v", "3");
}

#[test]
fn an_ordered_map_reads_only_what_is_there() {
    // a key it does not have does not build; a position past the end is `None`
    does_not_build(&format!("{ROWS}v: rows.at[5];"));
    shows(&format!("{ROWS}v: rows.values[3];"), "v", "None");
    // its members are pairs
    fails("m: OrderedMap: { pairs: [1, 2] };", "m");
    shows("m: OrderedMap: { pairs: [] };\nv: m.at;", "v", "{}");
    shows("m: OrderedMap: { pairs: [] };\nv: m.keys;", "v", "[]");
}

#[test]
fn an_ordered_map_from_pairs_that_arrive_is_read_with_get() {
    let src = "s: { entries: [[Str, Int32]; _], key: Str,\n     m: OrderedMap: { pairs: entries },\n     price: match m.at { NotUnique => -2, found => match (get: { from: found, at: key }).value { Missing => -1, c => c } } };\n";
    let t = type_of(src, "s.m.at");
    assert!(t.contains("NotUnique") && t.contains("map"), "{t}");
    // (`entries` nobody narrows is its set, OPEN_QUESTIONS 95: each arm takes its part, #123;
    // each set of entries below picks its arm)
    assert_eq!(type_of(src, "s.price"), "Int32");
    for (entries, key, price) in [
        ("[[\"tea\", 3], [\"milk\", 2]]", "milk", "2"),
        ("[[\"tea\", 3]]", "milk", "-1"),
        ("[[\"tea\", 3], [\"tea\", 2]]", "tea", "-2"),
        ("[[\"tea\", 3], [\"tea\", 3]]", "tea", "3"),
    ] {
        shows(
            &format!("{src}v: (s: {{ entries: {entries}, key: \"{key}\" }}).price;"),
            "v",
            price,
        );
    }
    // a key that may be any text is not known to be one of the map's names
    does_not_build(&format!("{src}t: {{ e: [[Str, Int32]; _], k: Str, v: match (OrderedMap: {{ pairs: e }}).at {{ NotUnique => 0, m => m[k] }} }};"));
}

// ---------------------------------------------------------------- the list members of the prelude

#[test]
fn the_list_members_product_distinct_take_drop_count_counts() {
    let xs = "xs: [3, 4, 3, 5, 4];\n";
    shows(&format!("{xs}v: xs.product;"), "v", "720");
    shows("v: [].product;", "v", "1");
    shows(&format!("{xs}v: xs.distinct;"), "v", "[3, 4, 5]");
    shows("v: [\"b\", \"a\", \"b\"].distinct;", "v", "[\"b\", \"a\"]");
    shows(&format!("{xs}v: xs.take[2];"), "v", "[3, 4]");
    shows(&format!("{xs}v: xs.take[9];"), "v", "[3, 4, 3, 5, 4]");
    shows(&format!("{xs}v: xs.take[0];"), "v", "[]");
    shows(&format!("{xs}v: xs.drop[3];"), "v", "[5, 4]");
    shows(&format!("{xs}v: xs.drop[9];"), "v", "[]");
    shows("v: [].take[2];", "v", "[]");
    shows(&format!("{xs}v: xs.count[3];"), "v", "2");
    shows(&format!("{xs}v: xs.count[7];"), "v", "0");
    shows("v: [\"a\", \"b\", \"a\"].count[\"a\"];", "v", "2");
    shows("v: [\"a\", \"b\", \"a\"].counts;", "v", "{ a: 2, b: 1 }");
    shows(&format!("{xs}v: (data: {{ struct: xs.counts }}).value;"), "v", "[[3, 2], [4, 2], [5, 1]]");
}

/// The day-1 program (TODO, "Found converting a Rust program by hand"), from its numbers on:
/// the product of the three most frequent numbers, ties to the smaller, then of the three
/// least frequent.
const DAY_ONE: &str = "\
counts: numbers.counts;
pairs:  (data: { struct: counts }).value;
part1:  [n for [_, n] in [[0 - c, n] for [n, c] in pairs].sorted.take[3]].product;
part2:  [n for [_, n] in [[c, n] for [n, c] in pairs].sorted.take[3]].product;
";

#[test]
fn the_day_one_program_from_its_numbers() {
    let src = format!("numbers: [3, 4, 3, 5, 3, 4, 7, 7, 7, 9];\n{DAY_ONE}");
    shows(&src, "part1", "84");
    shows(&src, "part2", "180");
}

/// The whole day-1 program, from its text: the numbers among the lines (`"+7"` is 7, `"x"` and
/// `"-2"` are no `UInt32`).
#[test]
fn the_day_one_program() {
    let src = format!(
        "text: \"3\\n4\\n3\\nx\\n5\\n3\\n4\\n-2\\n7\\n7\\n+7\\n9\\n\";\n\
         numbers: [n for n: UInt32 in [line.number for line in text.lines]];\n{DAY_ONE}"
    );
    shows(&src, "part1", "84");
    shows(&src, "part2", "180");
}

#[test]
fn the_text_members_lines_split_trimmed_number() {
    shows("v: \"one\\ntwo\\r\\n\\nthree\\n\".lines;", "v", "[\"one\", \"two\", \"\", \"three\"]");
    shows("v: \"\".lines;", "v", "[]");
    shows("v: \"\\n\".lines;", "v", "[\"\"]");
    shows("v: \"a\".lines;", "v", "[\"a\"]");
    shows("v: \"a,b,,c\".split[\",\"];", "v", "[\"a\", \"b\", \"\", \"c\"]");
    shows("v: \"  two words \\n\".trimmed;", "v", "\"two words\"");
    shows("v: \"   \".trimmed;", "v", "\"\"");
    shows("v: \"x\".trimmed;", "v", "\"x\"");
    shows("v: \"-12.5\".number;", "v", "-12.5");
    shows("v: \"+7\".number;", "v", "7");
    shows("v: \"seven\".number;", "v", "None");
    shows("v: \"seven\".number or 0;", "v", "0");
    // a member of a text is no field of the program's: a struct of the program may have its own
    shows("s: { lines: 3 };\nv: s.lines;", "v", "3");
}

#[test]
fn a_key_computation_is_named_first() {
    let size = "size[w: Str]: w.len;\nws: [\"ccc\", \"a\", \"bb\", \"d\"];\n";
    shows(&format!("{size}v: ws.sorted_by[size];"), "v", "[\"a\", \"d\", \"bb\", \"ccc\"]");
    shows(&format!("{size}v: ws.min_by[size];"), "v", "\"a\"");
    shows(&format!("{size}v: ws.max_by[size];"), "v", "\"ccc\"");
    shows(&format!("{size}v: [].sorted_by[size];"), "v", "[]");
    let people = "Person: { name: Str, age: Int };\nage[p: Person]: p.age;\n\
                  people: [Person: { name: \"ann\", age: 40 }, Person: { name: \"bo\", age: 7 }];\n";
    shows(&format!("{people}v: [p.name for p in people.sorted_by[age]];"), "v", "[\"bo\", \"ann\"]");
    // a rule over numbers is read at numbers
    shows("neg[n: Int]: 0 - n;\nv: [3, 1, 2].sorted_by[neg];", "v", "[3, 2, 1]");
}

#[test]
fn a_rule_in_braces_is_a_member_or_a_map_that_arrives() {
    // worked out from its key, or from a field: one member at each key
    let money = "M: { cents: Int, twice[n: Int]: cents * n };\na: M: { cents: 3 };\n";
    shows(&format!("{money}v: a.twice[2];"), "v", "6");
    // one value at every key
    shows("s: { k: 0, zero[_: Int]: 0, also[n: Int]: [] };\nv: [s.also[4], s.zero[2]];", "v", "[[], 0]");
    // a whole number at a key is the number, not the text that spells it
    shows("s: { items: [3, 4, 3], c[x: _]: [m for m: == x in items].len };\nv: s.c[3];", "v", "2");
}
