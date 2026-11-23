//! Lists described with no end (chapter "Data structures", page "Lists", "Lists with no
//! end"; OPEN_QUESTIONS 58): every read ends, and everything kept ends.

use crate::support::*;

const NAT: &str = "naturals: [n for n in 0..];\n\
                   squares:  [n * n for n in naturals];\n\
                   ones:     [1, ..ones];\n\
                   powers:   [1, ..[p * 2 for p in powers]];\n";

#[test]
fn reads_that_work() {
    shows(&format!("{NAT}x: naturals[7];"), "x", "7");
    shows(&format!("{NAT}x: squares[..5];"), "x", "[0, 1, 4, 9, 16]");
    shows(&format!("{NAT}x: squares[3..6];"), "x", "[9, 16, 25]");
    shows(&format!("{NAT}x: naturals[2..][0];"), "x", "2");
    shows(&format!("{NAT}x: [n + 1 for n in naturals][4];"), "x", "5");
    shows(&format!("{NAT}x: match naturals {{ [h, .._] => h }};"), "x", "0");
    shows(&format!("{NAT}x: match naturals {{ [] => 0, [h, ..t] => t[0] }};"), "x", "1");
    shows(&format!("{NAT}x: powers[10];"), "x", "1024");
    shows(&format!("{NAT}x: ones[99];"), "x", "1");
    shows(&format!("{NAT}x: [1, 2, ..naturals][3];"), "x", "1");
    shows(&format!("{NAT}x: [[a, b] for a in naturals, b in 0..2][3];"), "x", "[1, 1]");
    shows(&format!("{NAT}x: [n for n in Nat][..3];"), "x", "[0, 1, 2]");
    // a part is a list that ends
    holds(&format!("{NAT}x: squares[..5] is List;"), "x");
    shows(&format!("{NAT}x: squares[..5].sum;"), "x", "30");
}

#[test]
fn reads_that_need_the_end_are_refused() {
    for read in [
        "naturals.len",
        "squares.sum",
        "squares.max",
        "squares.sorted",
        "naturals.enumerated",
        "naturals == naturals",
        "squares is [Int; _]",
        "ones is List",
        "match naturals { [.._, l] => l }",
        "[n for n in naturals, n < 5: true][0]",
        "[n for n & > 3 in naturals][0]",
    ] {
        fails(&format!("{NAT}x: {read};"), "x");
    }
    let e = source(&format!("{NAT}x: naturals.len;")).evaluate().err().expect("refused");
    assert_eq!(e.code, "E-NO-END");
    assert!(e.message.contains("take a part first, `xs[..n].len`"), "{}", e.message);
    let e = source(&format!("{NAT}x: [n for n in naturals, n < 5: true];"))
        .evaluate()
        .err()
        .expect("refused");
    assert!(e.message.contains("its next member may never come"), "{}", e.message);
}

#[test]
fn a_filter_over_a_part_builds() {
    shows(&format!("{NAT}x: [n for n in naturals[..100], n < 5: true];"), "x", "[0, 1, 2, 3, 4]");
}

#[test]
fn what_is_kept_ends() {
    // a field is kept
    does_not_build("s: { xs: [n for n in 0..] };");
    does_not_build("s: { xs: [1, ..xs] };");
}

#[test]
fn still_nothing() {
    does_not_build("xs: [..xs];");
    does_not_build("a: b;\nb: a;");
    does_not_build("s: { n: n - 1 };\nx: s.n;");
    does_not_build("zs: [Int32, ..zs];");
}

#[test]
fn lists_that_end_keep_their_len() {
    shows("p: [1, ..[q * 2 for q in [2, 4]]];\nn: p.len;", "n", "3");
    shows("powers: [1, ..[powers[i] * 2 for i in 0..63]];\nn: powers.len;", "n", "64");
}

#[test]
fn a_member_at_a_position_that_arrives() {
    // `squares[k]` is worked out from the description at `k`; a part of a length that
    // arrives is the range walked
    let src = format!("{NAT}pick: {{ k: Int32 & >= 0 & < 1000, one: squares[k], some: squares[..k] }};\n");
    shows(&format!("{src}x: (pick & {{ k: 12 }}).one;"), "x", "144");
    shows(&format!("{src}x: (pick & {{ k: 3 }}).some;"), "x", "[0, 1, 4]");
}
