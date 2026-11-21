//! Conformance tests for `Language.md` sections 7, 8 and 10: walking with `for`, sets and
//! names that mention themselves, endless lists, and the library.
//!
//! One test per claim the book makes about what a program gives or that it does not build.
//! Nothing is built yet, so every test is ignored with the feature it waits for; a test
//! that depends on an open question names it (`OPEN_QUESTIONS.md`).

mod book_support;
use book_support::*;

// ---------------------------------------------------------------------------------------
// 7. Walking with for
// ---------------------------------------------------------------------------------------

const XS: &str = "xs: [3, 1, 2];\n";

#[test]
fn for_in_brackets_changes_each_member() {
    shows(
        &format!("{XS}doubled: [x * 2 for x in xs];"),
        "doubled",
        "[6, 2, 4]",
    );
}

#[test]
fn for_pattern_chooses_members() {
    shows(&format!("{XS}big: [x for x & > 1 in xs];"), "big", "[3, 2]");
}

#[test]
fn for_pattern_takes_members_apart() {
    shows(
        "pairs: [[1, \"one\"], [2, \"two\"]];\nfirsts: [a for [a, b] in pairs];",
        "firsts",
        "[1, 2]",
    );
}

#[test]
fn members_that_do_not_fit_the_pattern_are_left_out() {
    shows(
        "xs: [[1, 2], [3], [4, 5]];\nys: [a for [a, b] in xs];",
        "ys",
        "[1, 4]",
    );
}

#[test]
fn for_conditions_keep_members() {
    shows(
        &format!("{XS}evens: [x for x in xs, x % 2: 0];"),
        "evens",
        "[2]",
    );
}

#[test]
fn two_in_parts_give_every_combination() {
    shows(
        "grid: [[x, y] for x in 0..3, y in 0..2];",
        "grid",
        "[[0, 0], [0, 1], [1, 0], [1, 1], [2, 0], [2, 1]]",
    );
}

#[test]
fn name_in_two_in_parts_joins_two_walks() {
    shows(
        "prices: { apple: 3, pear: 2 };\ncounts: { apple: 4, pear: 5 };\n\
         cost: { [k, p * c] for [k, p] in prices.fields, [k, c] in counts.fields };",
        "cost",
        "{ apple: 12, pear: 10 }",
    );
}

#[test]
fn join_keeps_only_names_in_both() {
    shows(
        "prices: { apple: 3, pear: 2 };\ncounts: { apple: 4, kiwi: 5 };\n\
         cost: { [k, p * c] for [k, p] in prices.fields, [k, c] in counts.fields };",
        "cost",
        "{ apple: 12 }",
    );
}

#[test]
fn for_in_braces_walks_fields() {
    shows(
        "point: { x: 3, y: 4 };\ntwice: { [k, v * 2] for [k, v] in point.fields };",
        "twice",
        "{ x: 6, y: 8 }",
    );
}

#[test]
fn field_name_as_a_value() {
    shows("s: { [.x, 1] for _ in [0] };", "s", "{ x: 1 }");
}

#[test]
fn two_pairs_with_one_name_and_one_value_give_one_field() {
    shows(
        "s: { [k, 1] for k in [.a, .a, .b] };",
        "s",
        "{ a: 1, b: 1 }",
    );
}

#[test]
fn two_values_for_one_name_give_not_unique() {
    holds(
        "s: { [k, v] for [k, v] in [[.a, 1], [.a, 2]] };\nok: s == NotUnique;",
        "ok",
    );
}

#[test]
fn walk_the_positions_to_have_them() {
    shows(
        &format!("{XS}numbered: [[i, xs[i]] for i in 0..xs.len];"),
        "numbered",
        "[[0, 3], [1, 1], [2, 2]]",
    );
}

#[test]
fn list_of_any_number_of_int32s() {
    let l = "L: [Int32 for _ in Finite];\n";
    holds(
        &format!("{l}ok: match [1, 2, 3] {{ _ & L => true, _ => false }};"),
        "ok",
    );
    holds(
        &format!("{l}ok: match [] {{ _ & L => true, _ => false }};"),
        "ok",
    );
    shows(
        &format!("{l}ok: match [\"a\"] {{ _ & L => true, _ => false }};"),
        "ok",
        "false",
    );
}

#[test]
fn for_walks_only_lists() {
    does_not_build("xs: [x for x in 5];");
    does_not_build("point: { x: 3, y: 4 };\nxs: [v for v in point];");
}

// ---------------------------------------------------------------------------------------
// 8. Sets, and names that mention themselves
// ---------------------------------------------------------------------------------------

#[test]
fn set_written_as_a_list() {
    let v = "Vowel: in [\"a\", \"e\", \"i\", \"o\", \"u\"];\n";
    holds(&format!("{v}x: Vowel & \"e\";\nok: x == \"e\";"), "ok");
    fails(&format!("{v}x: Vowel & \"b\";"), "x");
}

#[test]
fn set_from_a_list_made_by_for() {
    // The top-level name is `y`, not `x`: with Rust's rule (section 4) a top-level `x`
    // would make the pattern `x` of the `for` a test instead of a new name.
    let sq = "Squares: in [x * x for x in 1..10];\n";
    shows(&format!("{sq}y: Squares & 49;"), "y", "49");
    fails(&format!("{sq}y: Squares & 50;"), "y");
    // 1..10 stops before 10.
    fails(&format!("{sq}y: Squares & 100;"), "y");
}

const INTS: &str = "Ints: [] | [Int32, ..Ints];\n";

#[test]
fn ints_holds_lists_of_int32s() {
    shows(&format!("{INTS}x: Ints & [1, 2];"), "x", "[1, 2]");
    shows(&format!("{INTS}x: Ints & [];"), "x", "[]");
    fails(&format!("{INTS}x: Ints & [1, \"a\"];"), "x");
    fails(&format!("{INTS}x: Ints & [1, 3000000000];"), "x");
}

#[test]
#[ignore = "OPEN_QUESTIONS #9"]
fn endless_list_of_int32s_is_in_ints() {
    holds(
        &format!(
            "{INTS}zeros: [0, ..[z for z in zeros]];\n\
             ok: match zeros {{ _ & Ints => true, _ => false }};"
        ),
        "ok",
    );
}

const TREE: &str = "\
tag Leaf;
Tree: Leaf | { left: Tree, right: Tree };
";

#[test]
fn tree_of_any_depth() {
    let src = format!("{TREE}t: Tree & {{ left: Leaf, right: {{ left: Leaf, right: Leaf }} }};\n");
    holds(&format!("{src}ok: t.right.left == Leaf;"), "ok");
    holds(
        &format!("{TREE}ok: match Leaf {{ _ & Tree => true, _ => false }};"),
        "ok",
    );
}

#[test]
fn tree_refuses_what_is_not_a_tree() {
    fails(&format!("{TREE}t: Tree & {{ left: 1, right: Leaf }};"), "t");
}

#[test]
#[ignore = "not built: a set built from itself by arithmetic (Pow2: 1 | Pow2 * 2)"]
fn set_built_from_itself_by_arithmetic_holds_every_number() {
    // The book's warning: checking 3 asks whether 1.5 is in it, then 0.75, and no step
    // ever goes wrong, so 3 is in it too.
    shows("Pow2: 1 | Pow2 * 2;\nx: Pow2 & 3;", "x", "3");
}

const POWERS: &str = "powers: [1, ..[powers[i] * 2 for i in 0..63]];\n";

#[test]
fn set_of_powers_from_a_list() {
    let src = format!("{POWERS}Pow2: in powers;\n");
    shows(&format!("{src}x: Pow2 & 1024;"), "x", "1024");
    fails(&format!("{src}x: Pow2 & 3;"), "x");
}

#[test]
fn naturals_do_not_build() {
    // (was: `naturals` goes on, `naturals[5]` is 5) section 8 (total): every list ends, and
    // `naturals` never reaches the empty list, so it does not build
    does_not_build("naturals: [0, ..[n + 1 for n in naturals]];\nx: naturals[5];");
    shows(
        "naturals: [n for n in 0..5];\nx: naturals[..5].len;",
        "x",
        "5",
    );
}

#[test]
fn tenth_power_of_two() {
    shows(&format!("{POWERS}tenth: powers[10];"), "tenth", "1024");
}

#[test]
fn a_list_that_reads_itself_has_a_whole_len() {
    // (was: an endless `powers` has no whole `len`) every list ends (section 8)
    shows(&format!("{POWERS}n: powers.len;"), "n", "64");
}

#[test]
fn every_list_is_finite() {
    // (was: an endless list is a `List` but not `Finite`) `Finite` is another name for
    // `List` (section 10)
    holds(
        &format!("{POWERS}ok: match powers {{ _ & List => true, _ => false }};"),
        "ok",
    );
    holds(
        &format!("{POWERS}ok: match powers {{ _ & Finite => true, _ => false }};"),
        "ok",
    );
}

#[test]
fn sum_of_a_list_that_reads_itself() {
    // (was: an endless list where `Finite` is needed does not build)
    shows(&format!("{POWERS}s: powers[..4].sum;"), "s", "15");
}

#[test]
fn list_reads_itself_by_position() {
    shows(
        "facts: [1, ..[facts[n - 1] * n for n in 1..10]];\nf5: facts[5];",
        "f5",
        "120",
    );
}

#[test]
fn carrying_a_value_along_a_list() {
    let src =
        format!("{XS}sums: [0, ..[sums[i] + xs[i] for i in 0..xs.len]];\ntotal: sums[xs.len];");
    shows(&src, "total", "6");
    shows(&src, "sums", "[0, 3, 4, 6]");
}

const FACT: &str = "\
fact: { n: Nat, value: Int & match n {
    0 | 1   => 1,
    m & > 1 => m * (fact & { n: m - 1 }).value,
} };
";

#[test]
fn fact_of_five() {
    shows(
        &format!("{FACT}f5: (fact & {{ n: 5 }}).value;"),
        "f5",
        "120",
    );
}

#[test]
fn fact_of_zero_and_one() {
    shows(&format!("{FACT}x: (fact & {{ n: 0 }}).value;"), "x", "1");
    shows(&format!("{FACT}x: (fact & {{ n: 1 }}).value;"), "x", "1");
}

#[test]
fn fact_of_a_negative_number_is_never() {
    fails(&format!("{FACT}x: (fact & {{ n: -1 }}).value;"), "x");
}

#[test]
fn computed_field_of_a_struct_combining_with_itself_must_say_its_set() {
    // "Each computed field must then say what set it is in."
    does_not_build(
        "fact: { n: Nat, value: match n {\n    0 | 1   => 1,\n    \
         m & > 1 => m * (fact & { n: m - 1 }).value,\n} };\nf3: (fact & { n: 3 }).value;",
    );
}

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
    let p = "P: { x: Int32, display: (format & { text: \"P{}\", with: [x] }).value };\n";
    holds(&format!("{p}ok: (P & {{ x: 3 }}).display == \"P3\";"), "ok");
    holds(
        &format!(
            "{p}ok: (format & {{ text: \"<{{}}>\", with: [P & {{ x: 3 }}] }}).value == \"<P3>\";"
        ),
        "ok",
    );
}

#[test]
fn format_of_a_struct_without_display_does_not_build() {
    fails(
        "p: { x: 1 };\ns: (format & { text: \"{}\", with: [p] }).value;",
        "s",
    );
    // `{:?}` of a struct without its own `repr` writes the library's view (section 10)
    shows(
        "p: { x: 1 };\ns: (format & { text: \"{:?}\", with: [p] }).value;",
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
fn number_has_operator_fields() {
    shows("x: (3.add & { left: 3, right: 4 }).value;", "x", "7");
    shows("x: (3.sub & { left: 3, right: 4 }).value;", "x", "-1");
    shows("x: (3.mul & { left: 3, right: 4 }).value;", "x", "12");
    holds("ok: (3.div & { left: 3, right: 4 }).value == 3 / 4;", "ok");
    shows("x: (3.rem & { left: 3, right: 2 }).value;", "x", "1");
    shows("x: (3.eq & { left: 3, right: 3 }).value;", "x", "true");
    holds("ok: (3.cmp & { left: 3, right: 4 }).value == Less;", "ok");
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

#[test]
fn text_int_and_float() {
    shows("x: \"42\".int;", "x", "42");
    holds("ok: \"x\".int == NotANumber;", "ok");
    holds("ok: \"1.5\".float == 1.5;", "ok");
    holds(
        "ok: match \"1.5\".float { _ & Float64 => true, _ => false };",
        "ok",
    );
    holds("ok: \"x\".float == NotANumber;", "ok");
}

#[test]
fn struct_fields_and_keys() {
    let src = "point: { x: 3, y: 4 };\n";
    // (`keys` is gone, Q7)
    holds(
        &format!("{src}ok: [k for [k, _] in point.fields] == [.x, .y];"),
        "ok",
    );
    shows(&format!("{src}n: point.fields.len;"), "n", "2");
    shows(&format!("{src}v: point.fields[1][1];"), "v", "4");
    holds(&format!("{src}ok: point.fields[0][0] == .x;"), "ok");
}

#[test]
fn fields_put_number_names_first_then_alphabetical() {
    holds(
        "m: { [k, v] for [k, v] in [[.b, 1], [10, \"y\"], [.a, 3], [2, \"x\"]] };\n\
         ok: [k for [k, _] in m.fields] == [2, 10, .a, .b];",
        "ok",
    );
}

#[test]
fn fields_of_a_struct_with_computed_fields() {
    // OPEN_QUESTIONS 7, decided: `fields` lists every field, computed ones too
    holds(
        "room: { w: 3, h: 4, area: w * h };\nok: [k for [k, _] in room.fields] == [.area, .h, .w];",
        "ok",
    );
}

#[test]
fn library_field_names_are_reserved() {
    for f in [
        "type", "round", "graph", "min", "fields", "abs", "sum", "trim", "float",
    ] {
        rejected(&format!("s: {{ {f}: 1 }};"));
    }
}

#[test]
fn any_struct_may_give_an_operator_field() {
    builds("s: { add: { left: _, right: _, value: NotMine } };");
}

#[test]
fn numbers_are_not_structs() {
    shows(
        "ok: match 3 { _ & { abs: _ } => true, _ => false };",
        "ok",
        "false",
    );
    shows("ok: match 3 { _ & {} => true, _ => false };", "ok", "false");
    shows(
        "ok: match ({ a: 1 }) { _ & {} => true, _ => false };",
        "ok",
        "true",
    );
}

// What needs more than one value

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn wrap_brings_a_number_into_a_size() {
    shows(
        "sum32: (wrap & { n: 2000000000 + 2000000000, into: Int32 }).value;",
        "sum32",
        "-294967296",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn saturate_brings_a_number_into_a_size() {
    shows(
        "x: (saturate & { n: 2000000000 + 2000000000, into: Int32 }).value;",
        "x",
        "2147483647",
    );
    shows("x: (saturate & { n: -1, into: UInt8 }).value;", "x", "0");
}

#[test]
fn split_text() {
    shows(
        "line: \"  two words \";\nwords: (split & { text: line.trim, by: \" \" }).parts;",
        "words",
        "[\"two\", \"words\"]",
    );
}

#[test]
fn join_texts() {
    holds(
        "ok: (join & { parts: [\"a\", \"b\", \"c\"], by: \"-\" }).text == \"a-b-c\";",
        "ok",
    );
}

#[test]
fn replace_in_text() {
    holds(
        "ok: (replace & { text: \"a-b-c\", this: \"-\", with: \"+\" }).text_after == \"a+b+c\";",
        "ok",
    );
}

#[test]
fn format_follows_rust() {
    // `2 of "three"`: `{}` writes 2's display, `{:?}` the text's repr: 12 characters.
    shows(
        "label: (format & { text: \"{} of {:?}\", with: [2, \"three\"] }).value;\nn: label.len;",
        "n",
        "12",
    );
    holds(
        "ok: (format & { text: \"{} and {}\", with: [1, true] }).value == \"1 and true\";",
        "ok",
    );
    holds(
        "ok: (format & { text: \"{:>4}\", with: [7] }).value == \"   7\";",
        "ok",
    );
    holds(
        "ok: (format & { text: \"{}\", with: [\"hi\"] }).value == \"hi\";",
        "ok",
    );
}

#[test]
fn same_compares_field_by_field() {
    shows(
        "x: (same & { a: { x: 1, y: 2 }, b: { x: 1, y: 2 } }).value;",
        "x",
        "true",
    );
    shows(
        "x: (same & { a: { x: 1, y: 2 }, b: { x: 1, y: 3 } }).value;",
        "x",
        "false",
    );
}

#[test]
fn by_fields_gives_eq_and_cmp() {
    let p = "Point: { ..by_fields, x: Int32, y: Int32 };\n";
    shows(
        &format!("{p}x: (Point & {{ x: 1, y: 2 }}) == (Point & {{ x: 1, y: 2 }});"),
        "x",
        "true",
    );
    shows(
        &format!("{p}x: (Point & {{ x: 1, y: 2 }}) == (Point & {{ x: 1, y: 3 }});"),
        "x",
        "false",
    );
    shows(
        &format!("{p}x: (Point & {{ x: 1, y: 5 }}) < (Point & {{ x: 2, y: 0 }});"),
        "x",
        "true",
    );
}

const PRICES: &str = "prices: { apple: 3, pear: 2 };\n";

#[test]
fn get_reads_a_field_by_name() {
    shows(
        &format!("{PRICES}x: (get & {{ from: prices, at: .apple }}).value;"),
        "x",
        "3",
    );
}

#[test]
fn get_of_a_missing_name_is_missing() {
    holds(
        &format!("{PRICES}ok: (get & {{ from: prices, at: .kiwi }}).value == Missing;"),
        "ok",
    );
}

// Lists

#[test]
fn list_in_brackets_is_finite() {
    holds("ok: match [1, 2] { _ & Finite => true, _ => false };", "ok");
    holds("ok: match [] { _ & List => true, _ => false };", "ok");
}

#[test]
fn list_made_by_for_from_finite_lists_is_finite() {
    holds(
        "ok: match [x for x in [1, 2]] { _ & Finite => true, _ => false };",
        "ok",
    );
}

#[test]
fn struct_written_out_with_first_and_rest_is_a_list() {
    let src = "written_out: Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } };\n";
    shows(&format!("{src}n: written_out.len;"), "n", "2");
    holds(&format!("{src}ok: written_out == [10, 20];"), "ok");
}

// Values that may be missing, maps and sets

#[test]
fn value_that_may_be_missing() {
    let m = "maybe: Int32 | None;\n";
    shows(&format!("{m}x: maybe & 5;"), "x", "5");
    holds(&format!("{m}x: maybe & None;\nok: x == None;"), "ok");
    fails(&format!("{m}x: maybe & \"a\";"), "x");
}

#[test]
fn library_tags_are_distinct() {
    let tags = [
        "None",
        "Missing",
        "NotANumber",
        "NotMine",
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
        "m: { [k, v] for [k, v] in [[.a, 1], [.b, 2]] };\nx: (get & { from: m, at: .b }).value;",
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
        &format!("{src}w: [[n, s] for n in (in [1, 1, 2]).members, s in seen.members, s == \"bo\": true];"),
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
    does_not_build("xs: [v for v in Int32];");
    does_not_build("Word: Str & r\"[a-z]+\";\nxs: [w for w in Word];");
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
    let src = "names: [\"ann\", \"bo\", \"ann\"];\nm: { [name, None] for name in names };\nSeen: in [k for [k, _] in m.fields];\n";
    holds(&format!("{src}x: Seen & \"bo\";\nok: x == \"bo\";"), "ok");
    fails(&format!("{src}x: Seen & \"cy\";"), "x");
}

#[test]
fn a_map_from_pairs_that_arrive_is_a_map_or_not_unique() {
    let src = "s: { incoming: [[Str, Float64] for _ in Finite],\n     rates: { [k, v] for [k, v] in incoming },\n     use: match rates { NotUnique => 0.0.float, m => match (get & { from: m, at: \"usd\" }).value { Missing => 0.0.float, x => x } } };\n";
    let t = type_of(src, "s.rates");
    assert!(t.contains("NotUnique") && t.contains("map"), "{t}");
    assert_eq!(type_of(src, "s.use"), "0.float | Float64");
}

#[test]
fn get_with_a_name_not_known_on_a_known_struct() {
    let src = "prices: { apple: 3, pear: 2 };\ns: { k: Str, p: (get & { from: prices, at: k }).value };\n";
    assert_eq!(type_of(src, "s.p"), "3 | 2 | Missing");
}
