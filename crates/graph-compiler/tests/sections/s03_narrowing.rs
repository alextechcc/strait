//! Book section 3, "Narrowing, combining and copying": narrowing, structs, given and computed fields, `:`, `..`, pieces, scopes and conditions.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

// ---------------------------------------------------------------------------------------
// 3. Narrowing, combining and copying
// ---------------------------------------------------------------------------------------

#[test]
fn several_statements_each_narrow() {
    shows("a: Int32;\na: > 0;\na: 3;", "a", "3");
}

#[test]
fn several_statements_are_the_same_as_ampersand() {
    shows("a: Int32: > 0: 3;", "a", "3");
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
    // section 3 (total): "odd: Int8: > 200; // does not build: odd has no value"
    does_not_build("odd: Int8: > 200;\nc: 7;");
    // inside a set, an empty set adds nothing; a pattern that is empty whatever it is
    // given does not build (section 4)
    does_not_build("v: 5 is (Int8: > 200);");
    shows("P: Int32 | (Int8: > 200);\nv: 5 is P;", "v", "true");
}

#[test]
fn working_out_from_an_empty_name_does_not_build() {
    // "b: a + 1; // does not build: a has no value to add 1 to"
    does_not_build("odd: Int8: > 200;\na: odd;\nb: a + 1;");
}

#[test]
fn using_a_name_in_a_pattern_does_not_narrow_it() {
    let src = "a: Int32;\na: > 0;\na: 3;\nb: a: Int8;";
    shows(src, "b", "3");
    shows(src, "a", "3");
    // `w: 5` makes a new value; `w` is still every Int32, so `w: 6` is 6.
    let src = "w: Int32;\nx: w: 5;\ny: w: 6;";
    shows(src, "x", "5");
    shows(src, "y", "6");
}

#[test]
fn name_of_a_wide_set_can_be_narrowed_on_its_own() {
    let src = "y: Int32;\nx: y;\nx: 7;\nz: y: 8;";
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
        "p: { x: 3, y: 4, z: 5 };\nok: match p { _: { x: 3, y: 4 } => true, _ => false };",
        "ok",
    );
    shows(
        "p: { x: 3, y: 4, z: 5 };\nq: p: { x: 3, y: 4 };\nv: q.z;",
        "v",
        "5",
    );
}

#[test]
fn point_is_inside_point_type() {
    holds(
        "Point: { x: Int32, y: Int32 };\npoint: { x: 3, y: 4 };\n\
         ok: match point { _: Point => true, _ => false };",
        "ok",
    );
}

#[test]
fn reading_a_field_its_set_does_not_give_does_not_build() {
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
    let src = "T: { a: Int32, b: a, c: a - b };\nt: T: { a: 7 };";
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
        "R: { w: Int32, h: Int32, area: w * h };\nx: (R: { w: 3, h: 4 }).area;",
        "x",
        "12",
    );
}

#[test]
fn computed_field_may_be_empty_for_some_inputs() {
    let s = "S: { n: Int32, small: Int8: n };\n";
    shows(&format!("{s}x: (S: {{ n: 5 }}).small;"), "x", "5");
    fails(&format!("{s}x: (S: {{ n: 300 }}).small;"), "x");
}

#[test]
fn a_struct_with_an_empty_computed_field_is_never() {
    // OPEN_QUESTIONS #2, decided: "A struct with an empty field is empty" (section 3). Given
    // 300, `small` is `never`, so the whole struct is, and reading its `n` does not build
    // either. (This test was `empty_computed_field_leaves_the_given_ones_readable`, which
    // expected 300.)
    fails(
        "S: { n: Int32, small: Int8: n };\nx: (S: { n: 300 }).n;",
        "x",
    );
    // "Nothing is wrong with the definition itself": given 5, both fields are there
    shows(
        "S: { n: Int32, small: Int8: n };\nx: (S: { n: 5 }).n;",
        "x",
        "5",
    );
}

// Combining

pub(crate) const POINT: &str = "Point: { x: Int32, y: Int32 };\n";
const ROOM: &str = "Room: { w: Int32, h: Int32, area: w * h };\n";

#[test]
fn ampersand_of_structs_has_the_fields_of_both() {
    let src = format!(
        "{POINT}named: Point: {{ name: Str }};\nn: named: {{ x: 1, y: 2, name: \"a\" }};\n\
         ok: n.name == \"a\";"
    );
    holds(&src, "ok");
    shows(&src, "n.x", "1");
}

#[test]
fn ampersand_narrows_a_field() {
    let src = format!("{POINT}origin_x: Point: {{ x: 0 }};\no: origin_x: {{ y: 5 }};");
    shows(&src, "o.x", "0");
    shows(&src, "o.y", "5");
    fails(
        &format!("{POINT}o: Point: {{ x: 0 }}: {{ x: 1, y: 1 }};"),
        "o.x",
    );
}

#[test]
fn giving_fields_with_ampersand() {
    shows(
        &format!("{ROOM}kitchen: Room: {{ w: 3, h: 4 }};\nsize: kitchen.area;"),
        "size",
        "12",
    );
}

#[test]
fn fields_may_be_given_a_few_at_a_time() {
    shows(
        &format!("{ROOM}wide: Room: {{ w: 10 }};\nhall: wide: {{ h: 2 }};"),
        "hall.area",
        "20",
    );
}

#[test]
fn wide_still_waits_for_h() {
    // Its area cannot be worked out yet: asking for it gives an error.
    fails(&format!("{ROOM}wide: Room: {{ w: 10 }};"), "wide.area");
}

#[test]
fn value_that_does_not_fit_leaves_nothing() {
    let src = format!("{ROOM}bad: Room: {{ w: \"wide\" }};");
    fails(&src, "bad");
    fails(&src, "bad.w");
}

#[test]
fn struct_with_a_field_that_does_not_fit_is_never() {
    // "Room: { w: "wide" } is never": the whole struct, so not even h can be read.
    fails(
        &format!("{ROOM}bad: Room: {{ w: \"wide\", h: 4 }};"),
        "bad.h",
    );
}

#[test]
fn the_braces_on_the_right_of_colon_see_the_left_fields() {
    // In `A: { y: x + 1 }` the braces see A's x, which hides the one outside
    shows(
        "x: 10;\nA: { x: 1 };\nB: A: { y: x + 1 };\nv: B.y;",
        "v",
        "2",
    );
    shows("A: { x: 1 };\nB: A: { y: x + 1 };\nv: B.y;", "v", "2");
    // `^x` is the one outside
    shows("x: 10;\nA: { x: 1 };\nB: A: { y: ^x + 1 };\nv: B.y;", "v", "11");
    // the braces on the left do not see the fields on the right
    does_not_build("A: { y: x + 1 };\nB: A: { x: 1 };\nv: B.y;");
}

#[test]
fn path_names_a_field_of_another_struct() {
    shows(
        &format!(
            "{ROOM}kitchen: Room: {{ w: 3, h: 4 }};\n\
             B: kitchen: {{ twice: kitchen.area * 2 }};\nv: B.twice;"
        ),
        "v",
        "24",
    );
}

#[test]
fn reading_a_field_of_a_combination_takes_parentheses() {
    shows(
        &format!("{ROOM}x: (Room: {{ w: 3, h: 4 }}).area;"),
        "x",
        "12",
    );
    // Without them, `.area` is read from `{ w: 3, h: 4 }`, which has none.
    does_not_build(&format!("{ROOM}x: Room: {{ w: 3, h: 4 }}.area;"));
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
            "{ROOM}kitchen: Room: {{ w: 3, h: 4 }};\nroom2: {{ ..kitchen, w: 5 }};\n\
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
             v: (Room3: {{ w: 2, h: 3, d: 4 }}).volume;"
        ),
        "v",
        "24",
    );
}

#[test]
fn copy_checks_nothing() {
    let src = format!(
        "{ROOM}kitchen: Room: {{ w: 3, h: 4 }};\nbig: {{ ..kitchen, area: \"big\" }};\n\
         ok: big.area == \"big\";\nis_room: match big {{ _: Room => true, _ => false }};"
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

// OPEN_QUESTIONS 101: the name written after `..` keeps its outer meaning in its braces;
// every other copied field is a name there, as before (question 64)

#[test]
fn a_copied_field_is_a_name_in_the_braces() {
    // question 64's usual values: `size` is the copied field
    let src = "defaults: { size: \"md\" };\nb: { ..defaults, label: f\"{size}\" };";
    shows(src, "b.label", "\"md\"");
    // and hides a name of the same spelling outside the braces
    let src = "size: \"xl\";\ndefaults: { size: \"md\" };\nb: { ..defaults, label: f\"{size}\" };";
    shows(src, "b.label", "\"md\"");
}

#[test]
fn the_name_after_dots_keeps_its_outer_meaning() {
    // `node` has a field `node`: inside the copy, `node` is still the value copied
    let src = "node: { node: 1, n: 10 };\nc: { ..node, n: node.n + 1 };";
    shows(src, "c.n", "11");
    // the copied field of that name is still a field of the result
    shows(src, "c.node", "1");
    // a path after `..`: its first name keeps its outer meaning
    let src = "a: { b: { a: 5, k: 1 } };\nc: { ..a.b, k: a.b.k + 1, j: k };";
    shows(src, "c.k", "2");
    shows(src, "c.a", "5");
    // `j: k` reads the field `k` these braces write
    shows(src, "c.j", "2");
    // a field the braces write of that spelling is a name there, as any written field is
    let src = "x: { x: 1, y: 2 };\nc: { ..x, x: 7, z: x + 1 };";
    shows(src, "c.z", "8");
}

#[test]
fn what_is_said_on_the_other_side_of_ampersand_narrows_a_copied_field() {
    let origin = "origin: { x: 0, y: 0 };\n";
    shows(
        &format!("{origin}z: {{ y: Int32 }}: {{ ..origin, y: 5 }};"),
        "z.y",
        "5",
    );
    // `y: 6` on the right of a copy whose `y` is 5 leaves nothing: an error at `y: 6`
    does_not_build(&format!("{origin}z: {{ ..origin, y: 5 }}: {{ y: 6 }};"));
    // a wider set on the right is refused too
    does_not_build(&format!("{origin}z: {{ ..origin, y: 5 }}: {{ y: Int32 }};"));
}

pub(crate) const SHAPE: &str = "\
number_kinds: [Rational, F32, F64];
NumberKind:   in number_kinds;

Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };

Rectangle: Shape: {
    ..Shape,
    width:     number_type,
    height:    number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};

FloatRect: Rectangle: { number_type: == F64 };
my_box:    FloatRect: { width: 1f64, height: 3f64 };
box_area:  my_box.area;
";

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn float_rect_box_area_is_three() {
    holds(&format!("{SHAPE}ok: box_area == 3f64;"), "ok");
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn float_rect_area_is_a_float64() {
    holds(
        &format!("{SHAPE}ok: match box_area {{ _: F64 => true, _ => false }};"),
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
        &format!("{SHAPE}b: FloatRect: {{ width: 1, height: 3f64 }};"),
        "b.width",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn rectangle_of_exact_numbers() {
    shows(
        &format!(
            "{SHAPE}r: Rectangle: {{ number_type: == Rational, width: 2, height: 3 }};\n\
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
        &format!("{SHAPE}ok: match my_box {{ _: Shape => true, _ => false }};"),
        "ok",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn width_and_height_are_one_kind_of_number() {
    // One number_type, so a float width and an exact height leave nothing.
    fails(
        &format!("{SHAPE}r: Rectangle: {{ width: 1f64, height: 3 }};\nv: r.area;"),
        "v",
    );
}

// Saying it in pieces

#[test]
fn struct_definition_in_pieces_shares_a_scope() {
    shows(
        "R: { w: Int32, h: Int32 };\nR: { area: w * h };\nR: { perimeter: w * 2 + h * 2 };\n\
         r: R: { w: 2, h: 5 };",
        "r.area",
        "10",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn rectangle_in_pieces() {
    let src = "\
number_kinds: [Rational, F32, F64];
NumberKind:   in number_kinds;
Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };
Rectangle: Shape: { ..Shape, width: number_type, height: number_type };
Rectangle: { area: width * height };
Rectangle: { perimeter: width * 2 + height * 2 };
r: Rectangle: { number_type: == Rational, width: 2, height: 3 };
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
    let src = format!("{SPAN}s: Span: {{ lo: 2, hi: 9 }};");
    shows(&src, "s.lo", "2");
    shows(&src, "s.hi", "9");
}

#[test]
fn condition_that_fails_is_never() {
    fails(&format!("{SPAN}s: Span: {{ lo: 9, hi: 2 }};"), "s");
}

#[test]
fn struct_whose_condition_fails_has_no_fields_to_read() {
    fails(&format!("{SPAN}s: Span: {{ lo: 9, hi: 2 }};"), "s.lo");
}

#[test]
fn field_set_may_mention_other_fields() {
    let window = "Window: { from: Int32: <= to, to: Int32 };\n";
    shows(
        &format!("{window}w: Window: {{ from: 3, to: 5 }};"),
        "w.from",
        "3",
    );
    fails(
        &format!("{window}w: Window: {{ from: 6, to: 5 }};"),
        "w.from",
    );
}

#[test]
fn a_whole_number_test_by_remainder_refuses_a_fraction() {
    // `% 1 == 0` and `.floor == value` are one test (types as data, A3)
    for test in ["value % 1 == 0", "value.floor == value"] {
        let src = format!("W: {{ value: Rational, {test}: true }};\nw: W: {{ value: 3 }};");
        shows(&src, "w.value", "3");
        does_not_build(&format!("W: {{ value: Rational, {test}: true }};\nh: W: {{ value: 3.5 }};"));
    }
}

#[test]
fn a_condition_whose_left_has_no_value_does_not_hold() {
    // `value / 0` has no value, so the struct has an empty value (section 3)
    does_not_build("W: { value: Rational, (value / 0 == 1): true };\nh: W: { value: 3 };");
}

// A struct with fields called `first` and `len` is narrowed as a struct, as `{ len: Int }` is:
// it is no set of lists (only the library's `Empty` and `Cons` make lists), so `:` keeps it and
// says what its `len` is, and refuses to widen it.
#[test]
fn a_struct_with_fields_called_first_and_len_is_narrowed_as_a_struct() {
    shows("s: { first: 1, len: Int }: { len: 3 };", "s", "{ first: 1, len: 3 }");
    shows("s: { len: Int }: { len: 3 };", "s", "{ len: 3 }");
    does_not_build("s: { first: 1, len: 3 }: { len: <= 5 };");
    does_not_build("s: { len: 3 }: { len: <= 5 };");
    shows(
        "P: { first: Int, rest: Str, len: Int };\np: P: { first: 1, rest: \"x\", len: 2 };",
        "p",
        "{ first: 1, len: 2, rest: \"x\" }",
    );
}
