//! Conformance tests for `Language.md` sections 2 to 6: statements, numbers, patterns,
//! narrowing, structs, `&`, `..`, pieces, scopes, conditions, lists, taking apart, `here`
//! and `tag`, `match`, and compile time and run time.
//!
//! One test per claim the book makes about what a program gives or that it does not build.
//! Nothing is built yet, so every test is ignored with the feature it waits for; a test
//! that depends on an open question names it (`OPEN_QUESTIONS.md`).

mod book_support;
use book_support::*;

// ---------------------------------------------------------------------------------------
// 2. Basic syntax
// ---------------------------------------------------------------------------------------

#[test]
fn statement_gives_its_number() {
    shows("answer: 42;", "answer", "42");
}

#[test]
fn text_is_shown_in_quotes() {
    shows(r#"greeting: "hello";"#, "greeting", r#""hello""#);
}

#[test]
fn statements_come_in_any_order() {
    shows("b: a + 1;\na: 2;", "b", "3");
}

#[test]
fn comments_run_to_end_of_line() {
    shows("a: 2; // a: 3;\n// a: 4;\n", "a", "2");
}

#[test]
fn arrow_writes_the_statement_the_other_way_round() {
    shows("answer: 42;\nanswer + 1 -> after;", "after", "43");
}

#[test]
fn ratio_is_exactly_one_third() {
    holds("ratio: 1 / 3;\nok: ratio * 3 == 1;", "ok");
}

#[test]
fn one_third_times_three_is_one() {
    shows("x: 1 / 3 * 3;", "x", "1");
}

#[test]
fn minus_sign_before_number_is_part_of_it() {
    shows("x: -128;", "x", "-128");
    shows("x: Int8 & -128;", "x", "-128");
}

#[test]
fn decimal_is_the_exact_fraction_it_looks_like() {
    holds("ok: 1609.344 == 1609344 / 1000;", "ok");
}

#[test]
fn exact_decimals_do_not_round() {
    holds("ok: 0.1 + 0.2 == 0.3;", "ok");
}

#[test]
fn exact_arithmetic_does_not_overflow() {
    shows("x: 2000000000 + 2000000000;", "x", "4000000000");
    shows("x: 9223372036854775807 * 4;", "x", "36893488147419103228");
}

#[test]
fn float_set_holds_no_plain_number() {
    // "Float64 & 1.5 leaves nothing."
    fails("x: Float64 & 1.5;", "x");
}

#[test]
fn float_of_a_number_is_a_float64() {
    holds(
        "x: 1.5.float;\nok: match x { _ & Float64 => true, _ => false };",
        "ok",
    );
}

#[test]
fn float_is_the_nearest_float64() {
    // 1.5 is a Float64 exactly; one third is not, and an exact number compared with a
    // float is compared exactly.
    holds("ok: 1.5.float == 1.5;", "ok");
    holds("ok: (1 / 3).float != 1 / 3;", "ok");
}

#[test]
fn float32_is_a_float32() {
    holds(
        "x: (1 / 3).float32;\nok: match x { _ & Float32 => true, _ => false };",
        "ok",
    );
}

#[test]
fn exact_number_meeting_float_becomes_that_float() {
    holds(
        "x: 1.5.float + 1;\nok: match x { _ & Float64 => true, _ => false };",
        "ok",
    );
    holds("x: 1.5.float + 1;\nok: x == 2.5;", "ok");
    holds(
        "x: 1.5.float32 * 2;\nok: match x { _ & Float32 => true, _ => false };",
        "ok",
    );
}

#[test]
fn float32_and_float64_do_not_meet() {
    fails("x: 1.float32 + 1.float;", "x");
}

#[test]
fn comparing_exact_with_float_is_exact() {
    // 0.1 is not a Float64, so the nearest float is not exactly one tenth.
    shows("x: 0.1.float == 0.1;", "x", "false");
    shows("x: 0.5.float == 0.5;", "x", "true");
}

#[test]
fn exact_division_by_zero_has_no_value() {
    fails("x: 1 / 0;", "x");
}

#[test]
fn exact_remainder_by_zero_has_no_value() {
    fails("x: 7 % 0;", "x");
}

#[test]
fn remainder_of_whole_numbers() {
    shows("x: 7 % 3;", "x", "1");
}

#[test]
#[ignore = "OPEN_QUESTIONS #11"]
fn remainder_of_negative_number_follows_rust() {
    shows("x: -7 % 2;", "x", "-1");
}

#[test]
fn exact_division_with_divisor_known_not_zero() {
    shows(
        "d: { n: Int & > 0, v: 10 / n };\nx: (d & { n: 4 }).v * 2;",
        "x",
        "5",
    );
}

#[test]
fn float_division_by_zero_does_what_rust_does() {
    holds("x: 1.float / 0.float;\nok: x > 1000000.float;", "ok");
    // 0.0 / 0.0 is not a number, which is not equal to itself.
    holds("n: 0.float / 0.float;\nok: n != n;", "ok");
}

#[test]
fn bools_combine_with_and_or_not() {
    shows("x: true and not false;", "x", "true");
    shows("x: false or true;", "x", "true");
    shows("x: true and false;", "x", "false");
    shows("x: not true;", "x", "false");
}

#[test]
fn comparisons_give_bools() {
    shows("x: 3 < 4;", "x", "true");
    shows("x: 3 >= 4;", "x", "false");
    shows("x: 3 != 4;", "x", "true");
    shows("x: 2 <= 2;", "x", "true");
    shows("x: 2 == 2;", "x", "true");
    shows("x: 2 > 2;", "x", "false");
}

#[test]
fn sized_whole_number_sets() {
    shows("x: Int8 & 127;", "x", "127");
    fails("x: Int8 & 128;", "x");
    fails("x: UInt8 & -1;", "x");
    shows("x: UInt8 & 255;", "x", "255");
    shows(
        "x: Int64 & 9223372036854775807;",
        "x",
        "9223372036854775807",
    );
    fails("x: Int64 & 9223372036854775808;", "x");
    shows(
        "x: UInt64 & 18446744073709551615;",
        "x",
        "18446744073709551615",
    );
}

#[test]
fn rational_int_nat() {
    holds("x: Rational & 1 / 2;\nok: x * 2 == 1;", "ok");
    fails("x: Int & 1 / 2;", "x");
    shows("x: Nat & 0;", "x", "0");
    fails("x: Nat & -1;", "x");
}

#[test]
fn numeric_str_bool_sets() {
    holds("x: Numeric & 1.5.float;\nok: x == 1.5;", "ok");
    shows("x: Numeric & 7;", "x", "7");
    fails(r#"x: Str & 3;"#, "x");
    shows("x: Bool & true;", "x", "true");
    fails("x: Bool & 1;", "x");
}

// Patterns

#[test]
fn pattern_named_set() {
    shows("x: Int32 & 5;", "x", "5");
}

#[test]
fn pattern_name_is_what_it_is_known_to_be() {
    shows("a: 3;\nx: a;", "x", "3");
}

#[test]
fn pattern_underscore_is_anything() {
    shows("x: _;\nx: 5;", "x", "5");
}

#[test]
fn pattern_comparison() {
    shows("x: > 0;\nx: 5;", "x", "5");
    fails("x: > 0;\nx: -1;", "x");
    shows("hi: 10;\nx: <= hi;\nx: 10;", "x", "10");
    shows("a: 4;\nx: Int & == a;", "x", "4");
}

#[test]
fn pattern_worked_out() {
    shows("w: 3;\nh: 4;\nx: w * h;", "x", "12");
    shows("a: 3;\nx: a + 1;", "x", "4");
}

#[test]
fn pattern_either() {
    let small = "Small: 1 | 2 | 3;\n";
    shows(&format!("{small}x: Small & 2;"), "x", "2");
    fails(&format!("{small}x: Small & 4;"), "x");
}

#[test]
fn pattern_both() {
    let adult = "Adult: Int & >= 18;\n";
    shows(&format!("{adult}x: Adult & 30;"), "x", "30");
    shows(&format!("{adult}x: Adult & 18;"), "x", "18");
    fails(&format!("{adult}x: Adult & 17;"), "x");
    fails(&format!("{adult}x: Adult & 37 / 2;"), "x");
}

#[test]
fn teen_is_from_thirteen_to_nineteen() {
    let teen = "Teen: Int & >= 13 & < 20;\n";
    shows(&format!("{teen}x: Teen & 13;"), "x", "13");
    shows(&format!("{teen}x: Teen & 19;"), "x", "19");
    fails(&format!("{teen}x: Teen & 20;"), "x");
    fails(&format!("{teen}x: Teen & 12;"), "x");
}

#[test]
fn in_list_is_its_members() {
    let primes = "primes: [2, 3, 5, 7];\nPrime: in primes;\n";
    shows(&format!("{primes}x: Prime & 5;"), "x", "5");
    fails(&format!("{primes}x: Prime & 4;"), "x");
}

#[test]
#[ignore = "OPEN_QUESTIONS #10"]
fn in_list_is_the_same_set_as_either() {
    holds(
        "primes: [2, 3, 5, 7];\nPrime: in primes;\nok: Prime == (2 | 3 | 5 | 7);",
        "ok",
    );
}

#[test]
fn parentheses_only_group() {
    shows("x: (2 + 3) * 4;", "x", "20");
}

#[test]
fn times_binds_tighter_than_plus() {
    shows("x: 2 + 3 * 4;", "x", "14");
    shows("x: 7 - 6 / 2;", "x", "4");
    shows("x: 2 + 7 % 4;", "x", "5");
}

#[test]
fn same_rank_groups_from_the_left() {
    shows("x: 10 - 3 - 2;", "x", "5");
    shows("x: 12 / 3 / 2;", "x", "2");
}

#[test]
fn dot_binds_most_tightly() {
    // `-3` is one number, and `.abs` binds to it before `*`.
    shows("x: 2 * -3.abs;", "x", "6");
    shows("x: -3.abs;", "x", "3");
}

#[test]
fn comparisons_bind_tighter_than_and() {
    shows("x: 1 < 2 and 3 < 4;", "x", "true");
    shows("x: 1 + 1 == 2 or 1 > 2;", "x", "true");
}

#[test]
fn comparison_binds_tighter_than_ampersand() {
    // `(1 + 1 == 2) & true` is true; read as `1 + 1 == (2 & true)` it would have no value.
    shows("x: 1 + 1 == 2 & true;", "x", "true");
}

#[test]
fn and_binds_tighter_than_ampersand() {
    // `(false and true) & true` is `false & true`, which is empty. Read as
    // `false and (true & true)` it would be false.
    fails("x: false and true & true;", "x");
}

#[test]
fn ampersand_binds_tighter_than_bar() {
    // `3 | (4 & 5)` is `3 | never`, which is 3. Read as `(3 | 4) & 5` it would be empty.
    shows("x: 3 | 4 & 5;", "x", "3");
}

#[test]
fn reserved_words_cannot_be_names() {
    for w in [
        "match", "for", "in", "and", "or", "not", "include", "extern", "tag", "here", "as", "fn",
        "any", "never", "type", "if", "then", "else", "where", "impl", "static",
    ] {
        rejected(&format!("{w}: 3;"));
    }
}

// ---------------------------------------------------------------------------------------
// 3. Narrowing, combining and copying
// ---------------------------------------------------------------------------------------

#[test]
fn several_statements_each_narrow() {
    shows("a: Int32;\na: > 0;\na: 3;", "a", "3");
}

#[test]
fn several_statements_are_the_same_as_ampersand() {
    shows("a: Int32 & > 0 & 3;", "a", "3");
}

#[test]
fn statements_about_one_name_have_no_order() {
    shows("a: 3;\na: > 0;\na: Int32;", "a", "3");
}

#[test]
fn empty_name_does_not_build_even_unread() {
    // section 3 (total): a name holds a value, so an empty one does not build, read or not
    does_not_build("a: Int8;\na: > 200;\nother: 1;");
}

#[test]
fn empty_set_does_not_build_while_nothing_reads_it() {
    // section 3 (total): "odd: Int8 & > 200; // does not build: odd has no value"
    does_not_build("odd: Int8 & > 200;\nc: 7;");
    // as a pattern, an empty set fits nothing
    shows("v: 5 is (Int8 & > 200);", "v", "false");
    shows("P: Int32 | (Int8 & > 200);\nv: 5 is P;", "v", "true");
}

#[test]
fn working_out_from_an_empty_name_does_not_build() {
    // "b: a + 1; // does not build: a has no value to add 1 to"
    does_not_build("odd: Int8 & > 200;\na: odd;\nb: a + 1;");
}

#[test]
fn using_a_name_in_a_pattern_does_not_narrow_it() {
    let src = "a: Int32;\na: > 0;\na: 3;\nb: a & Int8;";
    shows(src, "b", "3");
    shows(src, "a", "3");
    // `w & 5` makes a new value; `w` is still every Int32, so `w & 6` is 6.
    let src = "w: Int32;\nx: w & 5;\ny: w & 6;";
    shows(src, "x", "5");
    shows(src, "y", "6");
}

#[test]
fn name_of_a_wide_set_can_be_narrowed_on_its_own() {
    let src = "y: Int32;\nx: y;\nx: 7;\nz: y & 8;";
    shows(src, "x", "7");
    shows(src, "z", "8");
}

// Structs say what is known

#[test]
fn struct_field_is_read_with_dot() {
    shows("point: { x: 3, y: 4 };\npx: point.x;", "px", "3");
}

#[test]
fn struct_is_shown_as_written() {
    shows("point: { x: 3, y: 4 };", "point", "{ x: 3, y: 4 }");
}

#[test]
fn struct_says_nothing_about_other_fields() {
    // `{ x: 3, y: 4 }` is every struct whose x is 3 and y is 4, whatever else it has.
    holds(
        "p: { x: 3, y: 4, z: 5 };\nok: match p { _ & { x: 3, y: 4 } => true, _ => false };",
        "ok",
    );
    shows(
        "p: { x: 3, y: 4, z: 5 };\nq: p & { x: 3, y: 4 };\nv: q.z;",
        "v",
        "5",
    );
}

#[test]
fn point_is_inside_point_type() {
    holds(
        "Point: { x: Int32, y: Int32 };\npoint: { x: 3, y: 4 };\n\
         ok: match point { _ & Point => true, _ => false };",
        "ok",
    );
}

#[test]
fn reading_a_field_not_known_to_be_there_does_not_build() {
    does_not_build("point: { x: 3, y: 4 };\nc: point.colour;");
}

// Given and computed fields

#[test]
fn computed_field_from_given_fields() {
    shows(
        "room: { w: 3, h: 4, area: w * h };\nroom_area: room.area;",
        "room_area",
        "12",
    );
}

#[test]
fn field_name_means_what_that_field_holds() {
    let src = "T: { a: Int32, b: a, c: a - b };\nt: T & { a: 7 };";
    shows(src, "t.b", "7");
    shows(src, "t.c", "0");
}

#[test]
fn c_is_always_zero_even_before_a_is_given() {
    // "b is what a holds, so c is always 0"
    shows("T: { a: Int32, b: a, c: a - b };\nz: T.c;", "z", "0");
}

#[test]
fn computed_field_is_worked_out_from_inputs_as_they_are() {
    shows(
        "R: { w: Int32, h: Int32, area: w * h };\nx: (R & { w: 3, h: 4 }).area;",
        "x",
        "12",
    );
}

#[test]
fn computed_field_may_be_empty_for_some_inputs() {
    let s = "S: { n: Int32, small: Int8 & n };\n";
    shows(&format!("{s}x: (S & {{ n: 5 }}).small;"), "x", "5");
    fails(&format!("{s}x: (S & {{ n: 300 }}).small;"), "x");
}

#[test]
fn a_struct_with_an_empty_computed_field_is_never() {
    // OPEN_QUESTIONS #2, decided: "A struct with an empty field is empty" (section 3). Given
    // 300, `small` is `never`, so the whole struct is, and reading its `n` does not build
    // either. (This test was `empty_computed_field_leaves_the_given_ones_readable`, which
    // expected 300.)
    fails("S: { n: Int32, small: Int8 & n };\nx: (S & { n: 300 }).n;", "x");
    // "Nothing is wrong with the definition itself": given 5, both fields are there
    shows("S: { n: Int32, small: Int8 & n };\nx: (S & { n: 5 }).n;", "x", "5");
}

// Combining

const POINT: &str = "Point: { x: Int32, y: Int32 };\n";
const ROOM: &str = "Room: { w: Int32, h: Int32, area: w * h };\n";

#[test]
fn ampersand_of_structs_has_the_fields_of_both() {
    let src = format!(
        "{POINT}named: Point & {{ name: Str }};\nn: named & {{ x: 1, y: 2, name: \"a\" }};\n\
         ok: n.name == \"a\";"
    );
    holds(&src, "ok");
    shows(&src, "n.x", "1");
}

#[test]
fn ampersand_narrows_a_field() {
    let src = format!("{POINT}origin_x: Point & {{ x: 0 }};\no: origin_x & {{ y: 5 }};");
    shows(&src, "o.x", "0");
    shows(&src, "o.y", "5");
    fails(
        &format!("{POINT}o: Point & {{ x: 0 }} & {{ x: 1, y: 1 }};"),
        "o.x",
    );
}

#[test]
fn giving_fields_with_ampersand() {
    shows(
        &format!("{ROOM}kitchen: Room & {{ w: 3, h: 4 }};\nsize: kitchen.area;"),
        "size",
        "12",
    );
}

#[test]
fn fields_may_be_given_a_few_at_a_time() {
    shows(
        &format!("{ROOM}wide: Room & {{ w: 10 }};\nhall: wide & {{ h: 2 }};"),
        "hall.area",
        "20",
    );
}

#[test]
fn wide_still_waits_for_h() {
    // Its area cannot be worked out yet: asking for it gives an error.
    fails(&format!("{ROOM}wide: Room & {{ w: 10 }};"), "wide.area");
}

#[test]
fn value_that_does_not_fit_leaves_nothing() {
    let src = format!("{ROOM}bad: Room & {{ w: \"wide\" }};");
    fails(&src, "bad");
    fails(&src, "bad.w");
}

#[test]
fn struct_with_a_field_that_does_not_fit_is_never() {
    // "Room & { w: "wide" } is never": the whole struct, so not even h can be read.
    fails(
        &format!("{ROOM}bad: Room & {{ w: \"wide\", h: 4 }};"),
        "bad.h",
    );
}

#[test]
fn sides_of_ampersand_do_not_see_each_other() {
    // In `A & { y: x + 1 }` the braces do not see A's x, so `x` is the outer one.
    shows(
        "x: 10;\nA: { x: 1 };\nB: A & { y: x + 1 };\nv: B.y;",
        "v",
        "11",
    );
    does_not_build("A: { x: 1 };\nB: A & { y: x + 1 };\nv: B.y;");
}

#[test]
fn path_names_a_field_of_another_struct() {
    shows(
        &format!(
            "{ROOM}kitchen: Room & {{ w: 3, h: 4 }};\n\
             B: kitchen & {{ twice: kitchen.area * 2 }};\nv: B.twice;"
        ),
        "v",
        "24",
    );
}

#[test]
fn reading_a_field_of_a_combination_takes_parentheses() {
    shows(
        &format!("{ROOM}x: (Room & {{ w: 3, h: 4 }}).area;"),
        "x",
        "12",
    );
    // Without them, `.area` is read from `{ w: 3, h: 4 }`, which has none.
    does_not_build(&format!("{ROOM}x: Room & {{ w: 3, h: 4 }}.area;"));
}

// Copying

#[test]
fn copy_replaces_a_field() {
    shows(
        "origin: { x: 0, y: 0 };\nabove: { ..origin, y: 5 };",
        "above",
        "{ x: 0, y: 5 }",
    );
}

#[test]
fn copy_replaces_field_and_computed_follows() {
    shows(
        &format!(
            "{ROOM}kitchen: Room & {{ w: 3, h: 4 }};\nroom2: {{ ..kitchen, w: 5 }};\n\
             v: room2.area;"
        ),
        "v",
        "20",
    );
}

#[test]
fn copy_adds_a_computed_field_to_a_struct_still_waiting() {
    shows(
        &format!(
            "{ROOM}Room3: {{ ..Room, d: Int32, volume: area * d }};\n\
             v: (Room3 & {{ w: 2, h: 3, d: 4 }}).volume;"
        ),
        "v",
        "24",
    );
}

#[test]
fn copy_checks_nothing() {
    let src = format!(
        "{ROOM}kitchen: Room & {{ w: 3, h: 4 }};\nbig: {{ ..kitchen, area: \"big\" }};\n\
         ok: big.area == \"big\";\nis_room: match big {{ _ & Room => true, _ => false }};"
    );
    holds(&src, "ok");
    shows(&src, "is_room", "false");
}

#[test]
fn copy_is_how_a_default_is_written() {
    let src = "defaults: { colour: \"red\", size: 3 };\nmine: { ..defaults, size: 5 };\n\
               ok: mine.colour == \"red\";";
    holds(src, "ok");
    shows(src, "mine.size", "5");
}

#[test]
fn what_is_said_on_the_other_side_of_ampersand_narrows_a_copied_field() {
    let origin = "origin: { x: 0, y: 0 };\n";
    shows(
        &format!("{origin}z: {{ ..origin, y: 5 }} & {{ y: Int32 }};"),
        "z.y",
        "5",
    );
    fails(
        &format!("{origin}z: {{ ..origin, y: 5 }} & {{ y: 6 }};"),
        "z.y",
    );
}

const SHAPE: &str = "\
number_kinds: [Rational, Float32, Float64];
NumberKind:   in number_kinds;

Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };

Rectangle: Shape & {
    ..Shape,
    width:     number_type,
    height:    number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};

FloatRect: Rectangle & { number_type: == Float64 };
my_box:    FloatRect & { width: 1.float, height: 3.float };
box_area:  my_box.area;
";

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn float_rect_box_area_is_three() {
    holds(&format!("{SHAPE}ok: box_area == 3.float;"), "ok");
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn float_rect_area_is_a_float64() {
    holds(
        &format!("{SHAPE}ok: match box_area {{ _ & Float64 => true, _ => false }};"),
        "ok",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn float_rect_perimeter() {
    holds(&format!("{SHAPE}ok: my_box.perimeter == 8;"), "ok");
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn float_rect_takes_no_plain_number() {
    fails(
        &format!("{SHAPE}b: FloatRect & {{ width: 1, height: 3.float }};"),
        "b.width",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn rectangle_of_exact_numbers() {
    shows(
        &format!(
            "{SHAPE}r: Rectangle & {{ number_type: == Rational, width: 2, height: 3 }};\n\
             v: r.area;"
        ),
        "v",
        "6",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn rectangle_is_a_shape() {
    holds(
        &format!("{SHAPE}ok: match my_box {{ _ & Shape => true, _ => false }};"),
        "ok",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn width_and_height_are_one_kind_of_number() {
    // One number_type, so a float width and an exact height leave nothing.
    fails(
        &format!("{SHAPE}r: Rectangle & {{ width: 1.float, height: 3 }};\nv: r.area;"),
        "v",
    );
}

// Saying it in pieces

#[test]
fn struct_definition_in_pieces_shares_a_scope() {
    shows(
        "R: { w: Int32, h: Int32 };\nR: { area: w * h };\nR: { perimeter: w * 2 + h * 2 };\n\
         r: R & { w: 2, h: 5 };",
        "r.area",
        "10",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn rectangle_in_pieces() {
    let src = "\
number_kinds: [Rational, Float32, Float64];
NumberKind:   in number_kinds;
Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };
Rectangle: Shape & { ..Shape, width: number_type, height: number_type };
Rectangle: { area: width * height };
Rectangle: { perimeter: width * 2 + height * 2 };
r: Rectangle & { number_type: == Rational, width: 2, height: 3 };
";
    shows(src, "r.area", "6");
    shows(src, "r.perimeter", "10");
}

#[test]
#[ignore = "OPEN_QUESTIONS #4"]
fn another_piece_narrows_a_copied_field() {
    // "Anything said about the field elsewhere, in another piece of the definition ...,
    // narrows it as usual": x is 1 and 2 at once.
    fails("A: { x: 1 };\nB: { ..A };\nB: { x: 2 };\nv: B.x;", "v");
}

// Where a name is looked for

#[test]
fn a_field_that_mentions_itself_is_never() {
    // In `{ n: n - 1 }` the two `n`s are the same field.
    fails("x: { n: n - 1 };\nv: x.n;", "v");
}

#[test]
fn outer_name_is_used_by_another_name() {
    shows("outer_n: 5;\ns: { n: outer_n - 1 };", "s.n", "4");
}

#[test]
fn field_hides_outer_name() {
    shows("w: 100;\nr: { w: 3, a: w * 2 };", "r.a", "6");
}

#[test]
fn name_is_looked_for_outwards() {
    shows("k: 7;\ns: { a: { b: k } };", "s.a.b", "7");
}

#[test]
fn field_of_the_struct_around() {
    shows("s: { n: 2, inner: { m: n * 3 } };", "s.inner.m", "6");
}

#[test]
fn path_starting_from_a_field() {
    shows("s: { p: { x: 1, y: 2 }, q: p.y * 10 };", "s.q", "20");
}

#[test]
fn copied_fields_are_names_in_the_braces() {
    shows(
        "base: { k: 4 };\ns: { ..base, twice: k * 2 };",
        "s.twice",
        "8",
    );
}

// Conditions

const SPAN: &str = "Span: { lo: Int32, hi: Int32, lo <= hi: true };\n";

#[test]
fn condition_that_holds() {
    let src = format!("{SPAN}s: Span & {{ lo: 2, hi: 9 }};");
    shows(&src, "s.lo", "2");
    shows(&src, "s.hi", "9");
}

#[test]
fn condition_that_fails_is_never() {
    fails(&format!("{SPAN}s: Span & {{ lo: 9, hi: 2 }};"), "s");
}

#[test]
fn struct_whose_condition_fails_has_no_fields_to_read() {
    fails(&format!("{SPAN}s: Span & {{ lo: 9, hi: 2 }};"), "s.lo");
}

#[test]
fn field_set_may_mention_other_fields() {
    let window = "Window: { from: Int32 & <= to, to: Int32 };\n";
    shows(
        &format!("{window}w: Window & {{ from: 3, to: 5 }};"),
        "w.from",
        "3",
    );
    fails(
        &format!("{window}w: Window & {{ from: 6, to: 5 }};"),
        "w.from",
    );
}

// ---------------------------------------------------------------------------------------
// 4. Data structures
// ---------------------------------------------------------------------------------------

const PAIR: &str = "pair: [10, 20];\n";

#[test]
fn list_in_brackets_is_shown_in_brackets() {
    shows(PAIR, "pair", "[10, 20]");
}

#[test]
fn list_is_first_and_rest() {
    shows(PAIR, "pair.first", "10");
    shows(PAIR, "pair.rest.first", "20");
    shows(PAIR, "pair.rest.rest.len", "0");
}

#[test]
fn empty_list_has_len_zero() {
    shows("empty: [];", "empty.len", "0");
    shows("empty: [];", "empty", "[]");
}

#[test]
fn list_is_the_struct_it_is_short_for() {
    holds(
        &format!("{PAIR}ok: pair == (Cons & {{ first: 10, rest: Cons & {{ first: 20, rest: Empty }} }});"),
        "ok",
    );
}

#[test]
fn len_is_computed() {
    shows(PAIR, "pair.len", "2");
}

#[test]
fn list_with_a_rest() {
    let src = format!("{PAIR}longer: [1, 2, ..pair];");
    shows(&src, "longer", "[1, 2, 10, 20]");
    shows(&src, "longer.len", "4");
}

#[test]
fn each_position_has_its_own_set() {
    holds(
        "x: [Str, Int32] & [\"a\", 5];\nok: x[0] == \"a\" and x[1] == 5;",
        "ok",
    );
    fails("x: [Str, Int32] & [5, \"a\"];", "x");
}

#[test]
fn ampersand_works_position_by_position() {
    shows("x: [10, _] & [_, 20];", "x", "[10, 20]");
}

#[test]
fn length_is_ordinary_narrowing() {
    fails("x: [10, 20] & [10, 20, 30];", "x");
}

#[test]
fn lists_of_different_lengths_leave_nothing_at_all() {
    // "leaves nothing": not even the first member.
    fails("x: [10, 20] & [10, 20, 30];", "x.first");
}

#[test]
fn position_read_only_when_known_to_be_there() {
    does_not_build(&format!("{PAIR}x: pair[2];"));
}

#[test]
fn position_counts_from_zero() {
    let src = "xs: [5, 6, 7];\ni: 2;\n";
    shows(&format!("{src}a: xs[0];"), "a", "5");
    shows(&format!("{src}a: xs[1];"), "a", "6");
    shows(&format!("{src}a: xs[i];"), "a", "7");
}

#[test]
fn len_counts_members() {
    shows("xs: [5, 6, 7];\nn: xs.len;", "n", "3");
}

#[test]
fn range_is_a_list() {
    shows("r: 0..5;", "r", "[0, 1, 2, 3, 4]");
}

#[test]
fn range_without_end_does_not_build() {
    // (was: `1..` does not end, and `n[3]` is 4) every list ends (section 8, total)
    does_not_build("n: 1..;\na: n[3];");
    shows("n: 1..1001;\na: n[999];", "a", "1000");
}

#[test]
fn part_of_a_list() {
    let ys = "ys: [0, 1, 2, 3, 4, 5, 6];\n";
    shows(&format!("{ys}a: ys[2..5];"), "a", "[2, 3, 4]");
    shows(&format!("{ys}a: ys[..3];"), "a", "[0, 1, 2]");
}

#[test]
fn list_rest_may_be_any_list_in_a_set() {
    holds(
        "Ints: [] | [Int32, ..Ints];\nok: match [1, 2] { _ & Ints => true, _ => false };",
        "ok",
    );
}

// Structs

#[test]
fn new_struct_copies_and_replaces() {
    shows(
        "point: { x: 3, y: 4 };\np2: { ..point, x: 10 };",
        "p2",
        "{ x: 10, y: 4 }",
    );
}

#[test]
fn named_struct_is_a_type() {
    shows(
        &format!(
            "{POINT}mirror: {{ p: Point, flipped: Point & {{ x: p.y, y: p.x }} }};\n\
             there: (mirror & {{ p: {{ x: 1, y: 2 }} }}).flipped;"
        ),
        "there",
        "{ x: 2, y: 1 }",
    );
}

const INTERFACE: &str = "\
HasArea: { area: Float64 };
Circle:  { r: Float64, area: r * r * 3.0 };
Square:  { side: Float64, area: side * side };
measure: { shape: HasArea, twice: shape.area * 2.0 };
";

#[test]
fn struct_is_an_interface() {
    holds(
        &format!(
            "{INTERFACE}m1: (measure & {{ shape: Circle & {{ r: 1.float }} }}).twice;\n\
             ok: m1 == 6;"
        ),
        "ok",
    );
}

#[test]
fn any_struct_with_an_area_meets_the_interface() {
    holds(
        &format!(
            "{INTERFACE}m2: (measure & {{ shape: Square & {{ side: 2.float }} }}).twice;\n\
             ok: m2 == 8;"
        ),
        "ok",
    );
}

// Taking apart

const TAKE: &str = "\
pair:   [10, 20];
longer: [1, 2, ..pair];
point:  { x: 3, y: 4 };
";

#[test]
fn take_apart_a_list() {
    let src = format!("{TAKE}[one, two]: pair;");
    shows(&src, "one", "10");
    shows(&src, "two", "20");
}

#[test]
fn take_apart_first_and_rest() {
    let src = format!("{TAKE}[head, ..tail]: longer;");
    shows(&src, "head", "1");
    shows(&src, "tail", "[2, 10, 20]");
}

#[test]
fn take_apart_a_struct() {
    let src = format!("{TAKE}{{ x: left, y: up }}: point;");
    shows(&src, "left", "3");
    shows(&src, "up", "4");
}

#[test]
fn take_apart_only_the_field_wanted() {
    shows(&format!("{TAKE}{{ x: across }}: point;"), "across", "3");
}

#[test]
fn patterns_nest() {
    let src = format!("{TAKE}[[a, b], {{ y: c }}]: [pair, point];");
    shows(&src, "a", "10");
    shows(&src, "b", "20");
    shows(&src, "c", "4");
}

#[test]
fn name_in_a_pattern_narrows_the_name_beside_it() {
    let src = format!("{TAKE}limit: 10;\n[limit, x]: pair;");
    shows(&src, "limit", "10");
    shows(&src, "x", "20");
    // If the two differ, limit is never.
    fails(&format!("{TAKE}limit: 11;\n[limit, x]: pair;"), "limit");
}

#[test]
fn name_and_set_in_a_pattern() {
    shows(&format!("{TAKE}[n & > 5, m]: pair;"), "n", "10");
}

#[test]
fn set_after_underscore_names_nothing() {
    shows("[_ & Str, k]: [\"a\", 1];", "k", "1");
    fails("[_ & Str, j]: [1, 1];", "j");
}

#[test]
fn comparing_in_a_pattern() {
    shows(
        &format!("{TAKE}limit: 10;\n[== limit, z]: pair;"),
        "z",
        "20",
    );
    fails(&format!("{TAKE}limit: 11;\n[== limit, z]: pair;"), "z");
}

#[test]
fn value_that_does_not_fit_leaves_names_empty() {
    fails(&format!("{TAKE}[one]: pair;"), "one");
    // Every name in the pattern is left empty, not only the one whose piece failed.
    let src = format!("{TAKE}[n & > 50, m]: pair;");
    fails(&src, "n");
    fails(&src, "m");
}

#[test]
fn first_and_rest_pattern_fits_one_or_more() {
    let src = "[h, ..r]: [7];";
    shows(src, "h", "7");
    shows(src, "r", "[]");
    fails("[h, ..r]: [];", "h");
}

// Sameness and brands

#[test]
#[ignore = "OPEN_QUESTIONS #10"]
fn same_definition_is_the_same_struct() {
    holds(
        "A: { x: Int32, succ: x + 1 };\nB: { x: Int32, succ: x + 1 };\nok: A == B;",
        "ok",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #10"]
fn field_names_are_part_of_a_struct() {
    holds(
        "A: { x: Int32, succ: x + 1 };\nC: { y: Int32, succ: y + 1 };\nok: A != C;",
        "ok",
    );
}

#[test]
fn two_uses_of_here_are_never_equal() {
    let src = "metres: here;\nfeet: here;\n";
    shows(&format!("{src}ok: metres == feet;"), "ok", "false");
    shows(&format!("{src}ok: metres == metres;"), "ok", "true");
}

#[test]
fn brands_keep_structs_of_one_shape_apart() {
    let src = "\
metres: here;
feet:   here;
Metres: { brand: metres, value: Float64 };
Feet:   { brand: feet,   value: Float64 };
m: Metres & { value: 1.float };
";
    shows(
        &format!("{src}ok: match m {{ _ & Feet => true, _ => false }};"),
        "ok",
        "false",
    );
    shows(
        &format!("{src}ok: match m {{ _ & Metres => true, _ => false }};"),
        "ok",
        "true",
    );
    fails(
        &format!("{src}both: Metres & Feet & {{ value: 1.float }};"),
        "both.brand",
    );
}

#[test]
fn tag_is_equal_only_to_itself() {
    let src = "tag Odd;\ntag Even;\n";
    shows(&format!("{src}ok: Odd == Odd;"), "ok", "true");
    shows(&format!("{src}ok: Odd == Even;"), "ok", "false");
}

// ---------------------------------------------------------------------------------------
// 5. Match
// ---------------------------------------------------------------------------------------

const SIGN: &str = "\
sign: { n: Int32, word: match n {
    0   => \"zero\",
    > 0 => \"positive\",
    _   => \"negative\",
} };
";

#[test]
fn match_picks_the_arm_that_fits() {
    holds(
        &format!("{SIGN}ok: (sign & {{ n: 0 }}).word == \"zero\";"),
        "ok",
    );
    holds(
        &format!("{SIGN}ok: (sign & {{ n: 5 }}).word == \"positive\";"),
        "ok",
    );
    holds(
        &format!("{SIGN}ok: (sign & {{ n: -5 }}).word == \"negative\";"),
        "ok",
    );
}

#[test]
fn match_of_a_known_value() {
    shows("x: match 7 { > 5 => 1, _ => 0 };", "x", "1");
}

#[test]
fn arm_order_does_not_matter() {
    shows("x: match 7 { _ => 0, > 5 => 1 };", "x", "1");
    shows("x: match 3 { > 5 => 1, < 5 => 2, _ => 0 };", "x", "2");
    shows("x: match 3 { < 5 => 2, _ => 0, > 5 => 1 };", "x", "2");
}

#[test]
fn value_fitting_two_arms_does_not_build() {
    does_not_build("x: match 5 { > 0 => 1, > 3 => 2, _ => 0 };");
}

#[test]
fn arms_that_may_overlap_do_not_build() {
    // The compiler cannot see that no Int32 fits both `> 0` and `> 3`.
    does_not_build("s: { n: Int32, w: match n { > 0 => 1, > 3 => 2, _ => 0 } };");
}

#[test]
fn at_most_one_arm_is_only_a_name() {
    does_not_build("x: match 3 { 3 => 1, a => 2, _ => 3 };");
}

#[test]
fn default_arm_taken_when_no_other_fits() {
    shows("x: match 2 { 3 => 1, _ => 0 };", "x", "0");
}

#[test]
fn in_the_default_arm_the_value_is_in_no_other_arm() {
    // In the arm `m`, `m` is known not to be a Str, so it is an Int32 and `m + 1` builds.
    let src = "t: { n: Int32 | Str, v: match n { _ & Str => 0, m => m + 1 } };\n";
    shows(&format!("{src}x: (t & {{ n: 4 }}).v;"), "x", "5");
    shows(&format!("{src}x: (t & {{ n: \"a\" }}).v;"), "x", "0");
}

#[test]
fn unmatched_values_make_a_partial_match_empty() {
    let src = "s: { n: Int32, w: match n { > 0 => 1, < 0 => 2 } };";
    builds(src);
    shows(&format!("{src} x: (s & {{ n: 3 }}).w;"), "x", "1");
    shows(&format!("{src} x: (s & {{ n: -3 }}).w;"), "x", "2");
    fails(&format!("{src} x: (s & {{ n: 0 }}).w;"), "x");
    fails("x: match 0 { > 0 => 1, < 0 => 2 };", "x");
}

#[test]
fn arm_names_a_new_value() {
    let src = "s: { n: Int32, v: match n { m & Int8 => m * 2, _ => 0 } };\n";
    shows(&format!("{src}x: (s & {{ n: 5 }}).v;"), "x", "10");
    shows(&format!("{src}x: (s & {{ n: 500 }}).v;"), "x", "0");
}

const DESCRIBE: &str = "\
describe: { v: _, word: match v {
    0         => \"zero\",
    [p, q]    => \"a pair\",
    []        => \"empty\",
    _ & Str   => \"text\",
    _         => \"something else\",
} };
";

#[test]
fn arm_takes_the_value_apart() {
    let d = |v: &str, word: &str| {
        holds(
            &format!("{DESCRIBE}ok: (describe & {{ v: {v} }}).word == \"{word}\";"),
            "ok",
        )
    };
    d("0", "zero");
    d("[1, 2]", "a pair");
    d("[]", "empty");
    d("\"hi\"", "text");
    d("[1, 2, 3]", "something else");
    d("7", "something else");
    d("{ a: 1 }", "something else");
}

#[test]
fn struct_matched_is_put_in_parentheses() {
    shows("x: match ({ a: 1 }) { { a: n } => n };", "x", "1");
}

// Arms over structs

const SHAPES: &str = "\
Circle:  { r: Float64, area: r * r * 3.0 };
Square:  { side: Float64, area: side * side };
";

#[test]
fn arms_over_structs() {
    holds(
        &format!(
            "{SHAPES}c: Circle & {{ r: 1.float }};\n\
             kind: match c {{\n    a & Circle => \"circle\",\n    b & Square => \"square\",\n}};\n\
             ok: kind == \"circle\";"
        ),
        "ok",
    );
}

#[test]
fn match_refused_when_value_could_fit_two_arms() {
    // The book's own example, `Circle & Square & { r: 1.float, side: 1.float }`, is empty
    // (its two areas differ), so this uses one that is plainly in both.
    let src = "A1: { a: Int32 };\nB1: { b: Int32 };\nv: A1 & B1 & { a: 1, b: 2 };\n\
               k: match v { x & A1 => 1, y & B1 => 2 };";
    fails(src, "k");
}

#[test]
fn book_circle_and_square_example_is_refused() {
    fails(
        &format!(
            "{SHAPES}c2: Circle & Square & {{ r: 1.float, side: 1.float }};\n\
             kind: match c2 {{ a & Circle => \"circle\", b & Square => \"square\" }};"
        ),
        "kind",
    );
}

// Failures are values

const HALF: &str = "\
tag Odd;
half: { n: Int, value: match n % 2 {
    0 => (n / 2).floor,
    _ => Odd,
} };
quarter: { of: Int, value: match (half & { n: of }).value {
    == Odd => Odd,
    h      => (half & { n: h }).value,
} };
";

#[test]
fn half_of_an_even_number() {
    shows(&format!("{HALF}x: (half & {{ n: 4 }}).value;"), "x", "2");
    shows(&format!("{HALF}x: (half & {{ n: -6 }}).value;"), "x", "-3");
}

#[test]
fn half_of_an_odd_number_is_the_tag() {
    holds(
        &format!("{HALF}ok: (half & {{ n: 3 }}).value == Odd;"),
        "ok",
    );
}

#[test]
fn quarter_matches_the_failure() {
    shows(
        &format!("{HALF}x: (quarter & {{ of: 8 }}).value;"),
        "x",
        "2",
    );
    holds(
        &format!("{HALF}ok: (quarter & {{ of: 6 }}).value == Odd;"),
        "ok",
    );
    holds(
        &format!("{HALF}ok: (quarter & {{ of: 5 }}).value == Odd;"),
        "ok",
    );
}

// Proving a field is there

const AREA_OF: &str = "\
HasArea: { area: Float64 };
Circle:  { r: Float64, area: r * r * 3.0 };
tag NoArea;
area_of: { thing: _, area: match thing {
    s & HasArea => s.area,
    _           => NoArea,
} };
";

#[test]
fn arm_that_fits_proves_the_field() {
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: Circle & {{ r: 1.float }} }}).area == 3;"),
        "ok",
    );
}

#[test]
fn value_without_the_interface_gives_the_default() {
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: 5 }}).area == NoArea;"),
        "ok",
    );
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: {{ side: 1 }} }}).area == NoArea;"),
        "ok",
    );
    // An area that is not a Float64 does not meet HasArea.
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: {{ area: 1 }} }}).area == NoArea;"),
        "ok",
    );
}

#[test]
fn field_of_anything_cannot_be_read() {
    // "thing.area would not" build.
    does_not_build("bad: { thing: _, area: thing.area };");
}

// ---------------------------------------------------------------------------------------
// 6. Compile time and run time
// ---------------------------------------------------------------------------------------

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn scaled_waits_for_r_and_k() {
    holds(
        &format!(
            "{SHAPE}scaled: {{ r: FloatRect, k: Float64, area: r.area * k }};\n\
             ok: (scaled & {{ r: my_box, k: 2.float }}).area == 6;"
        ),
        "ok",
    );
}

#[test]
fn name_nobody_reads_may_not_describe_no_value() {
    // `stuck` describes no value (section 8): it does not build, though nothing reads it
    does_not_build("stuck: { n: n - 1 };\nv: 1;");
}

const CLAMP_WIDE: &str = "clamp: { n: Int32, value: Int8 & n };\n";
const CLAMP: &str = "\
clamp: { n: Int32, value: Int8 & match n {
    m & Int8 => m,
    > 127    => 127,
    _        => -128,
} };
";

#[test]
fn wide_value_does_not_fit_narrower_set() {
    shows(
        &format!("{CLAMP_WIDE}x: (clamp & {{ n: 5 }}).value;"),
        "x",
        "5",
    );
    fails(
        &format!("{CLAMP_WIDE}x: (clamp & {{ n: 300 }}).value;"),
        "x",
    );
}

#[test]
fn clamp_with_match() {
    shows(&format!("{CLAMP}x: (clamp & {{ n: 5 }}).value;"), "x", "5");
    shows(
        &format!("{CLAMP}x: (clamp & {{ n: 300 }}).value;"),
        "x",
        "127",
    );
    shows(
        &format!("{CLAMP}x: (clamp & {{ n: -1000 }}).value;"),
        "x",
        "-128",
    );
}

#[test]
fn sum_of_two_int32s_is_an_int() {
    let src = "s: { a: Int32, b: Int32, c: a + b };\nx: (s & { a: 2147483647, b: 1 }).c;\n";
    shows(src, "x", "2147483648");
    fails(&format!("{src}y: Int32 & x;"), "y");
}

const CELSIUS: &str = "\
Celsius: Float64 & >= -273.15;
warmer:  { t: Celsius, by: Float64, total: t + by, value: Celsius & match total {
    ok & Celsius => ok,
    _            => t,
} };
";

#[test]
fn set_with_a_bound() {
    holds(
        &format!("{CELSIUS}ok: (warmer & {{ t: 20.float, by: 5.float }}).value == 25;"),
        "ok",
    );
    holds(
        &format!("{CELSIUS}ok: (warmer & {{ t: -270.float, by: -10.float }}).value == -270;"),
        "ok",
    );
    fails(&format!("{CELSIUS}x: Celsius & -300.float;"), "x");
}

const STEP: &str = "\
Inc:  { kind: \"inc\", x: Int32, result: x + 1 };
Dbl:  { kind: \"dbl\", x: Int32, result: x * 2 };
Step: Inc | Dbl;
run:  { step: Step, out: step.result };
";

#[test]
fn one_of_several_structs() {
    shows(
        &format!("{STEP}x: (run & {{ step: Inc & {{ x: 3 }} }}).out;"),
        "x",
        "4",
    );
    shows(
        &format!("{STEP}x: (run & {{ step: Dbl & {{ x: 3 }} }}).out;"),
        "x",
        "6",
    );
}

#[test]
fn alternatives_with_a_differing_field_are_never_both() {
    fails(&format!("{STEP}x: Inc & Dbl & {{ x: 3 }};"), "x");
}

#[test]
fn narrowing_never_throws_a_field_away() {
    shows(
        &format!("{POINT}t: {{ x: 1, y: 2, z: 3 }};\nu: Point & t;"),
        "u.z",
        "3",
    );
}

#[test]
fn type_of_a_known_value_is_that_value() {
    holds("a: 3;\nok: a.type == 3;", "ok");
}

#[test]
fn type_is_the_set_known() {
    holds("S: { n: Int32, ok: n.type == Int32 };\nv: S.ok;", "v");
}

#[test]
fn graph_is_a_list_of_steps() {
    let src = "\
trip:  { km: Float64, hours: Float64, speed: km / hours, fast: speed > 100.0 };
steps: trip.graph;
[{ op: o, text: t, reads: r }, ..others]: steps;
ok: r.len >= 0;
";
    holds(src, "ok");
}

// Rust's rule for bare names in arms (a design decision of 2026-11-20; the book's sections 4
// and 5 are being updated to say it): a bare name in an arm that means a name of the top
// level (a statement of the file, a tag, a set of the language or library) is that name's
// set, and the arm is a test. Any other bare name makes a new name that fits anything.

#[test]
fn bare_struct_name_in_an_arm_is_a_test() {
    holds(
        &format!(
            "{SHAPES}c: Circle & {{ r: 1.float }};\n\
             kind: match c {{ Circle => \"circle\", Square => \"square\" }};\n\
             ok: kind == \"circle\";"
        ),
        "ok",
    );
}

#[test]
fn bare_tag_name_in_an_arm_is_a_test() {
    shows(
        &format!("{HALF}x: match (half & {{ n: 7 }}).value {{ Odd => 0, h => h }};"),
        "x",
        "0",
    );
    shows(
        &format!("{HALF}x: match (half & {{ n: 8 }}).value {{ Odd => 0, h => h }};"),
        "x",
        "4",
    );
}

#[test]
fn bare_name_of_a_known_value_tests_equality() {
    let src = "limit: 10;\n";
    shows(&format!("{src}x: match 10 {{ limit => 1, _ => 0 }};"), "x", "1");
    shows(&format!("{src}x: match 3 {{ limit => 1, _ => 0 }};"), "x", "0");
}

#[test]
fn bare_set_name_of_the_language_is_a_test() {
    let src = "s: { n: Int32, v: match n { Int8 => 1, _ => 0 } };\n";
    shows(&format!("{src}x: (s & {{ n: 5 }}).v;"), "x", "1");
    shows(&format!("{src}x: (s & {{ n: 500 }}).v;"), "x", "0");
}

#[test]
fn unknown_bare_name_in_an_arm_is_a_catch_all() {
    // `limt` is misspelt: it names nothing, so it is a new name and fits anything
    shows("limit: 10;\nx: match 3 { limt => limt + 1 };", "x", "4");
    // and, as a name that fits anything, it is the one default arm
    does_not_build("limit: 10;\nx: match 3 { limt => 1, _ => 0 };");
}

#[test]
fn bare_name_of_a_field_around_the_arm_is_a_new_name() {
    // `n` is a field of the struct around the arm, not a top-level name: a new name
    shows(
        "n: 99;\ns: { n: Int32, v: match 5 { n => n } };\nx: (s & { n: 1 }).v;",
        "x",
        "5",
    );
}

// ---------------------------------------------------------------------------------------
// Regexes (section 2) and `is` (section 5)
// ---------------------------------------------------------------------------------------

const WORD: &str = "Word: Str & r\"[a-z]+\";\n";

#[test]
fn regex_is_the_set_of_texts_it_matches() {
    shows(&format!("{WORD}w: Word & \"abc\";"), "w", "\"abc\"");
    fails(&format!("{WORD}w: Word & \"Abc\";"), "w");
    // the whole text, not a part of it
    fails(&format!("{WORD}w: Word & \"abc1\";"), "w");
}

#[test]
fn regex_as_match_arms_on_a_known_text() {
    shows(
        "k: match \"hello\" { r\"h.*\" => 1, r\"[0-9]+\" => 2, _ => 3 };",
        "k",
        "1",
    );
}

#[test]
fn regex_asks_only_about_something_known_to_be_a_text() {
    does_not_build("S: { t: Int32 | Str, ok: t is r\"a\" };");
    builds("S: { t: Int32 | Str, ok: match t { s & Str => s is r\"a\", _ => false } };");
}

#[test]
fn regex_arms_that_overlap_do_not_build() {
    // "ab" matches both
    does_not_build("S: { t: Str, k: match t { r\"a.*\" => 1, r\".*b\" => 2, _ => 3 } };");
    builds("S: { t: Str, k: match t { r\"a.*\" => 1, r\"b.*\" => 2, _ => 3 } };");
}

#[test]
fn unmatched_texts_make_a_partial_regex_match_empty() {
    builds("S: { t: Str, k: match t { r\"(?s).*\" => 1 } };");
    // `.` does not match a new line
    builds("S: { t: Str, k: match t { r\".*\" => 1 } };");
    fails("S: { t: Str, k: match t { r\".*\" => 1 } }; x: (S & { t: \"\\n\" }).k;", "x");
    // "" is in neither
    builds("S: { t: Str, k: match t { r\"(?s)a.*\" => 1, r\"(?s)[^a].*\" => 2 } };");
    fails("S: { t: Str, k: match t { r\"(?s)a.*\" => 1, r\"(?s)[^a].*\" => 2 } }; x: (S & { t: \"\" }).k;", "x");
    builds("S: { t: Str, k: match t { r\"(?s)a.*\" => 1, r\"(?s)[^a].*\" => 2, \"\" => 3 } };");
}

#[test]
fn a_text_value_narrowed_by_a_regex_arm() {
    builds("S: { t: Str, w: Word & match t { x & Word => x, _ => \"none\" } };\nWord: Str & r\"[a-z]+\";");
}

#[test]
fn is_asks_whether_a_value_fits_a_pattern() {
    let src = "Adult: Int & >= 18;\nage: 30;\nname: \"ann\";\nn: 3;\ncolours: [\"red\", \"green\"];\nc: \"blue\";\n";
    holds(&format!("{src}ok: age is Adult;"), "ok");
    holds(&format!("{src}ok: name is r\"[a-z]+\";"), "ok");
    holds(&format!("{src}ok: n is < 4;"), "ok");
    shows(&format!("{src}ok: c is in colours;"), "ok", "false");
    holds(&format!("{src}ok: [1, 2] is [_, _];"), "ok");
    shows(&format!("{src}ok: [1, 2] is [_];"), "ok", "false");
}

#[test]
fn is_binds_as_the_comparisons_do() {
    holds("n: 3;\nok: n is < 4 and n is > 1;", "ok");
    holds("n: 3;\nok: not n is 4;", "ok");
}

#[test]
fn is_is_reserved() {
    rejected("is: 3;");
}

#[test]
fn is_on_a_value_not_known_is_a_run_time_bool() {
    assert_eq!(type_of("S: { n: Int32, small: n is < 4 };", "S.small"), "true | false");
}
