//! Book section 8, "Sets, and names that mention themselves": sets written as lists, sets and lists that read themselves.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::s07_for::XS;
use crate::support::*;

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
