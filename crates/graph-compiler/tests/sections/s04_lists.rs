//! Section 4, "Lists" and "Again and again": `[items; n]`, `..` anywhere in brackets, and what
//! the compiler sees of sets of lists (OPEN_QUESTIONS 48). Section 8's "Again and again, as a
//! name": `[items; _]` is the set a name that mentions itself last in its brackets writes.

use crate::support::*;

// ---------------------------------------------------------------- [items; n]

#[test]
fn a_known_count_writes_the_members_out() {
    shows("z: [0; 4];", "z", "[0, 0, 0, 0]");
    shows("z: [0, 1; 2];", "z", "[0, 1, 0, 1]");
    shows("z: [7; 0];", "z", "[]");
    // the count is a whole number: `[x; -1]` is no list
    fails("z: [7; -1];", "z");
    // a set name stands for some member at each place, as if typed out
    assert_eq!(type_of("t: [Int32; 3];", "t"), "[Int32, Int32, Int32]");
    shows("ok: [1, 2, 3] is [Int32; 3];", "ok", "true");
    shows("ok: [1, 2] is [Int32; 3];", "ok", "false");
}

#[test]
fn any_number_of_members() {
    let src = "I: [Int32; _];\n";
    assert_eq!(type_of(&format!("{src}t: I;"), "t"), "[Int32; _]");
    holds(&format!("{src}ok: [1, 2] is I;"), "ok");
    holds(&format!("{src}ok: [] is I;"), "ok");
    shows(&format!("{src}ok: [1, \"a\"] is I;"), "ok", "false");
    // `[_; _]` is every list
    holds("ok: [1, \"a\", [2]] is [_; _];", "ok");
}

#[test]
fn a_count_that_is_a_set() {
    let src = "K: [Int32; >= 1: <= 3];\n";
    holds(&format!("{src}ok: [1, 2] is K;"), "ok");
    shows(&format!("{src}ok: [] is K;"), "ok", "false");
    shows(&format!("{src}ok: [1, 2, 3, 4] is K;"), "ok", "false");
    // `in` a list of counts
    let src = "P: [_; in [2, 4, 8]];\n";
    holds(&format!("{src}ok: [1, 2, 3, 4] is P;"), "ok");
    shows(&format!("{src}ok: [1, 2, 3] is P;"), "ok", "false");
}

#[test]
fn a_repeating_group() {
    let src = "R: [Int32, Str; _];\n";
    assert_eq!(type_of(&format!("{src}t: R;"), "t"), "[Int32, Str; _]");
    holds(&format!("{src}ok: [1, \"a\", 2, \"b\"] is R;"), "ok");
    holds(&format!("{src}ok: [] is R;"), "ok");
    shows(&format!("{src}ok: [1, \"a\", 2] is R;"), "ok", "false");
    shows(&format!("{src}ok: [\"a\", 1] is R;"), "ok", "false");
    // the count counts copies of the group, not members
    holds("ok: [1, \"a\", 2, \"b\"] is [Int32, Str; 2];", "ok");
    // a length that is a multiple of 3
    let src = "T: [_, _, _; _];\n";
    holds(&format!("{src}ok: [1, \"a\", true] is T;"), "ok");
    shows(&format!("{src}ok: [1, 2] is T;"), "ok", "false");
}

#[test]
fn a_count_from_another_field() {
    let src = "Packet: { count: UInt8, body: [UInt8; count] };\n";
    shows(
        &format!("{src}b: (Packet: {{ count: 2, body: [5, 6] }}).body;"),
        "b",
        "[5, 6]",
    );
    fails(
        &format!("{src}b: (Packet: {{ count: 3, body: [5, 6] }}).body;"),
        "b",
    );
}

// ---------------------------------------------------------------- `..` anywhere

#[test]
fn a_set_of_lists_spread_before_the_end() {
    let src = "Header: Str;\nChecksum: Int32;\nFrame: [Header, ..[Int32, Str; _], Checksum];\n";
    holds(&format!("{src}ok: [\"h\", 1, \"a\", 2, \"b\", 99] is Frame;"), "ok");
    holds(&format!("{src}ok: [\"h\", 99] is Frame;"), "ok");
    shows(&format!("{src}ok: [\"h\", 1, 99] is Frame;"), "ok", "false");
    // (was: a syntax error, then `E-UNSUPPORTED`)
    holds("C: [..[Int32; _], Str];\nok: [1, 2, \"end\"] is C;", "ok");
    // some member is 0
    holds("ok: [5, 0, 6] is [.._, 0, .._];", "ok");
    shows("ok: [5, 1, 6] is [.._, 0, .._];", "ok", "false");
}

#[test]
fn taking_apart_with_a_spread_before_the_end() {
    let src = "xs: [1, 2, 3, 4];\n[first, ..middle, last]: xs;\n";
    shows(src, "first", "1");
    shows(src, "middle", "[2, 3]");
    shows(src, "last", "4");
    shows(
        "e: match [1, 2, 3] { [a, .._, b] => a + b, _ => 0 };",
        "e",
        "4",
    );
    shows(
        "k: match [\"h\", 7] { [Str, ..[Int32, Str; _], Int32] => \"frame\", _ => \"other\" };",
        "k",
        "\"frame\"",
    );
}

#[test]
fn a_pattern_that_names_things_fits_in_one_way_only() {
    // `[..a, ..b]` could cut `[1, 2, 3]` in four places: `a` would hold four values
    does_not_build("t: match [1, 2, 3] { [..a, ..b] => 1, _ => 2 };");
    // with no names, any one way is enough
    holds("ok: [1, 2, 3] is [.._, .._];", "ok");
}

#[test]
fn a_name_the_pattern_reads_makes_no_name_so_any_one_way_is_enough() {
    // `Delete` is read (a name of the file): a test, not a name made. A list with two
    // `Delete`s fits in two ways, and asking whether it fits is not ambiguous.
    let kinds = "Delete: { id };\nToggle: { id };\n";
    holds(&format!("{kinds}ok: [Delete, Toggle, Delete] is [.._, Delete, .._];"), "ok");
    shows(&format!("{kinds}x: [Toggle, Toggle] is [.._, Delete, .._];"), "x", "false");
    shows(&format!("{kinds}x: match [Delete, Delete] {{ [.._, Delete, .._] => 1, _ => 0 }};"), "x", "1");
    // a pattern that does make a name still fits in one way only
    does_not_build(&format!("{kinds}x: match [Delete, Toggle, Delete] {{ [.._, d: Delete, .._] => 1, _ => 0 }};"));
    // a field whose pattern names nothing is named as the field: that is a name made
    does_not_build("x: match [{ n: 1 }, { n: 2 }] { [.._, { n: Int32 }, .._] => n, _ => 0 };");
}

// ---------------------------------------------------------------- vary or uniform

#[test]
fn members_that_vary_or_one_kind_for_all() {
    holds("ok: [1, \"a\", 2] is [Int32 | Str; _];", "ok");
    shows("ok: [1, \"a\"] is ([Int32; _] | [Str; _]);", "ok", "false");
    holds("ok: [1, 2] is ([Int32; _] | [Str; _]);", "ok");
    let src = "same: { k: Int32, xs: [k; _] };\n";
    shows(&format!("{src}x: (same: {{ k: 7, xs: [7, 7] }}).xs;"), "x", "[7, 7]");
    fails(&format!("{src}x: (same: {{ k: 7, xs: [7, 8] }}).xs;"), "x");
}

// ---------------------------------------------------------------- & of sets of lists

#[test]
fn combining_sets_of_lists() {
    // Int32s in threes
    let src = "M: [Int32; _]: [_, _, _; _];\n";
    holds(&format!("{src}ok: [1, 2, 3] is M;"), "ok");
    shows(&format!("{src}ok: [1, 2, 3, 4] is M;"), "ok", "false");
    shows(&format!("{src}ok: [1, 2, \"c\"] is M;"), "ok", "false");
    // a group of three narrowed to six members is two groups
    assert_eq!(
        type_of("t: [Int32, Str, Bool; _]: { len: 6 };", "t"),
        "[Int32, Str, true | false, Int32, Str, true | false]"
    );
    // no list of a group of two has three members
    does_not_build("E: [Int32, Int64; _]: { len: 3 };");
    // starts with a text and ends with a number
    let src = "W: [Str, ..List]: [..List, Int32];\n";
    holds(&format!("{src}ok: [\"a\", 2] is W;"), "ok");
    shows(&format!("{src}ok: [2, \"a\"] is W;"), "ok", "false");
}

#[test]
fn match_arms_over_sets_of_lists_are_told_apart() {
    shows(
        "k: match [1, 2] { [Int32; _] => 1, [Str; _] => 2, _ => 3 };",
        "k",
        "1",
    );
}

// ---------------------------------------------------------------- the bugs it fixed

// `L3: List: { len: 3 }` grew without end in the REPL (more than 1 GB); then it was a set
// whose `len` the compiler could not see had a value. It is the lists of three members.
#[test]
fn list_narrowed_to_three_members() {
    let src = "L3: List: { len: 3 };\n";
    assert_eq!(type_of(&format!("{src}t: L3;"), "t"), "[_, _, _]");
    holds(&format!("{src}ok: [1, 2, 3] is L3;"), "ok");
    shows(&format!("{src}ok: [1, 2] is L3;"), "ok", "false");
    holds(&format!("{src}x: L3;\nok: x.len == 3;"), "ok");
}

// `B: Ints: { len: <= 2 }; [1, 2] is B` gave `false`.
#[test]
fn a_name_that_mentions_itself_narrowed_by_len() {
    let src = "Ints: [] | [Int32, ..Ints];\nB: Ints: { len: <= 2 };\n";
    assert_eq!(type_of(&format!("{src}t: B;"), "t"), "[] | [Int32] | [Int32, Int32]");
    holds(&format!("{src}ok: [1, 2] is B;"), "ok");
    shows(&format!("{src}ok: [1, 2, 3] is B;"), "ok", "false");
    // inline: the name before `:` in a pattern is a new name, so the set is written after
    // `_ &` (section 4)
    holds(&format!("{src}ok: [1, 2] is (_: Ints: {{ len: <= 2 }});"), "ok");
}

// `X: Ints: Triples` was `E-DEPTH`: the two names were unfolded without end.
#[test]
fn two_names_that_mention_themselves_combined() {
    let src = "Ints: [] | [Int32, ..Ints];\nTriples: [] | [_, _, _, ..Triples];\nX: Ints: Triples;\n";
    holds(&format!("{src}ok: [1, 2, 3] is X;"), "ok");
    holds(&format!("{src}ok: [1, 2, 3, 4, 5, 6] is X;"), "ok");
    shows(&format!("{src}ok: [1, 2] is X;"), "ok", "false");
    shows(&format!("{src}ok: [1, \"a\", 3] is X;"), "ok", "false");
    // the named form and `[_; _]` forms are the same sets
    holds(
        "Ints: [] | [Int32, ..Ints];\nok: [1, 2] is ([Int32; _]: Ints);",
        "ok",
    );
    // two such names with no list in common but `[]`
    let src = "Ints: [] | [Int32, ..Ints];\nStrs: [] | [Str, ..Strs];\nE: Ints: Strs;\n";
    holds(&format!("{src}ok: [] is E;"), "ok");
    shows(&format!("{src}ok: [1] is E;"), "ok", "false");
}

#[test]
fn a_name_that_mentions_itself_before_the_end_is_still_checked() {
    // as many `A`s as `B`s: not a set the automaton keeps, but a known list is checked by
    // the definition
    let src = "S: [] | [0, ..S, 1];\n";
    holds(&format!("{src}ok: [0, 0, 1, 1] is S;"), "ok");
    shows(&format!("{src}ok: [0, 1, 1] is S;"), "ok", "false");
}

// The work is bounded: a count far past what is written out is not unfolded.
#[test]
fn a_large_count_is_not_written_out_between_sets() {
    holds("ok: [1, 2] is [Int32; <= 1000000];", "ok");
    let src = "Big: [Int32; <= 1000000]: [_, _, ..List];\n";
    builds(src);
}

// ---------------------------------------------------------------- fields of a list not known yet

// `w: [UInt16; <= 8]; t: w.sum;` was E-NO-FIELD: a name that is still a set of lists (an input
// of the web notebook) did not have the fields of a list (sections 6, 7 "Walking a set of lists",
// 10), while the same set given as a struct's field did. Reading a field of a set reads it of a
// member not known yet, whatever kind of value the set holds.
#[test]
fn a_set_of_lists_has_the_fields_of_a_list_everywhere() {
    let cases = [
        ("[UInt16; _]", &["len", "sum", "sorted", "enumerated", "pairs"][..]),
        ("[UInt16; <= 8]", &["len", "sum", "sorted", "enumerated", "pairs"][..]),
        // `[UInt16; 3]` is `[UInt16, UInt16, UInt16]`, a set of lists too (its `min` was
        // E-NO-FIELD at the top level, its members being compared as sets)
        ("[UInt16; 3]", &["len", "sum", "sorted", "min", "max", "first", "enumerated", "pairs"][..]),
    ];
    for (set, fields) in cases {
        for field in fields {
            // the name itself, a struct reading the name, and a struct given the list
            let top = type_of(&format!("w: {set};\nt: w.{field};"), "t");
            let read = type_of(
                &format!("w: {set};\nm: {{ total: w.{field} }};\nt: m.total;"),
                "t",
            );
            let given = type_of(
                &format!("m: {{ w: {set}, total: w.{field} }};\nt: m.total;"),
                "t",
            );
            assert_eq!(top, read, "`{field}` of `{set}`, read in a struct");
            assert_eq!(top, given, "`{field}` of `{set}`, given to a struct");
        }
    }
    let src = "w: [UInt16; <= 8];\n";
    assert_eq!(type_of(&format!("{src}t: w.len;"), "t"), "Int: >= 0: <= 8");
    assert_eq!(type_of(&format!("{src}t: w.sorted;"), "t"), "[UInt16; _]: { len: <= 8 }");
    assert_eq!(type_of("w: [UInt16; 3];\nt: w.len;", "t"), "3");
    assert_eq!(type_of("w: [UInt16; 3];\nt: w.min;", "t"), "UInt16");
    assert_eq!(type_of("w: [UInt16; 3];\nt: w.sum;", "t"), "Int: >= 0: <= 196605");
    // a list that may be empty has no `max` (section 10), here as in a struct
    fails(&format!("{src}t: w.max;"), "t");
    fails("m: { w: [UInt16; <= 8], top: w.max };\nt: m.top;", "t");
    // a set of lists written with a group (`[A, B; _]`): its `len` too
    let src = "w: [Int32, Str; _];\n";
    assert_eq!(
        type_of(&format!("{src}t: w.len;"), "t"),
        type_of("m: { w: [Int32, Str; _], n: w.len };\nt: m.n;", "t"),
    );
}

// The same for a name that is a set of structs or of texts.
#[test]
fn a_set_of_structs_or_texts_has_the_fields_of_its_members() {
    let src = "spot: { x: Int32, y: Int32 };\n";
    assert_eq!(
        type_of(&format!("{src}d: spot.x + 1;"), "d"),
        type_of("m: { spot: { x: Int32, y: Int32 }, d: spot.x + 1 };\nd: m.d;", "d"),
    );
    assert_eq!(
        type_of("name: Str;\nn: name.len;", "n"),
        type_of("m: { name: Str, n: name.len };\nn: m.n;", "n"),
    );
}

// `sorted` of a list of a known length whose members are not known (`[UInt16; 3]`) was
// E-NO-FIELD inside the library's `insert`, and of two members lost the length (`[UInt16,
// UInt16] | [UInt16, .._]`). The list is sorted as the program runs: as long as the list,
// and a set of lists keeps what it says of `len`.
#[test]
fn sorted_of_members_in_a_set_keeps_the_length() {
    for n in [2, 3, 5] {
        let want = format!("[{}]", vec!["UInt16"; n].join(", "));
        assert_eq!(type_of(&format!("w: [UInt16; {n}];\nt: w.sorted;"), "t"), want);
        assert_eq!(
            type_of(&format!("m: {{ w: [UInt16; {n}], s: w.sorted }};\nt: m.s;"), "t"),
            want
        );
        assert_eq!(
            type_of(&format!("w: [UInt16; {n}];\nt: w.sorted.len;"), "t"),
            n.to_string()
        );
    }
    let src = "w: [UInt16; <= 8];\n";
    assert_eq!(type_of(&format!("{src}t: w.sorted;"), "t"), "[UInt16; _]: { len: <= 8 }");
    assert_eq!(type_of(&format!("{src}t: w.sorted.len;"), "t"), "Int: >= 0: <= 8");
    // known members are still sorted while compiling
    shows("t: [3, 1, 2].sorted;", "t", "[1, 2, 3]");
    // a float may not be a number: two members could be `Unordered`
    fails("w: [F64; 3];\nt: w.sorted;", "t");
}

// The bounds of `sum` of a list not known come from the members' set and the set of `len`:
// `k` members of `lo..=hi` sum to between `k * lo` and `k * hi`.
#[test]
fn sum_of_a_list_in_a_set_is_bounded_by_its_length() {
    for (set, want) in [
        ("[UInt16; <= 8]", "Int: >= 0: <= 524280"),
        ("[Int8; 3]", "Int: >= -384: <= 381"),
        ("[Int8; >= 2: <= 4]", "Int: >= -512: <= 508"),
    ] {
        assert_eq!(type_of(&format!("w: {set};\nt: w.sum;"), "t"), want, "{set}");
        assert_eq!(
            type_of(&format!("m: {{ w: {set}, s: w.sum }};\nt: m.s;"), "t"),
            want,
            "{set}, given to a struct"
        );
    }
}

// ---------------------------------------------------------------- `rest` of a list given later

// `List` writes `rest: self[1..]`, and `[].rest` is `[]`: the `rest` of a list that may be
// empty is a list, so `rest.rest` builds wherever the list is given later (it was refused,
// "nothing says `xs` (a list) has a field `rest`"). Its `first` may be `None` and is matched.
#[test]
fn the_rest_of_a_list_that_may_be_empty_is_a_list() {
    let s = "s: { xs: [Int; _], r: xs.rest.rest, n: xs.rest.rest.len };\n";
    builds(s);
    shows(&format!("{s}t: (s: {{ xs: [1, 2, 3] }}).r;"), "t", "[3]");
    shows(&format!("{s}t: (s: {{ xs: [1] }}).r;"), "t", "[]");
    shows(&format!("{s}t: (s: {{ xs: [] }}).n;"), "t", "0");
    // inside an arm that took a member off: `rest` is a list that may be empty
    let arm = "s: { xs: [Int; _], r: match xs { [] => [], [x, ..rest] => rest.rest } };\n";
    shows(&format!("{arm}t: (s: {{ xs: [1, 2, 3, 4] }}).r;"), "t", "[3, 4]");
    shows(&format!("{arm}t: (s: {{ xs: [1, 2] }}).r;"), "t", "[]");
    // a rule over lists reading itself two keys back as `rest.rest`, as it does at `xs[2..]`
    let rule = |back: &str| {
        format!(
            "filtered[xs: [F64; _]]: F64: match xs {{\n    [] => 0f64,\n    [x] => x,\n    [x, ..rest] => x + filtered[rest] * 1.5 - filtered[{back}] * 0.7,\n}};\nsummary: {{ xs: [F64; _], out: filtered[xs] }};\nt: (summary: {{ xs: [1f64, 2f64, 3f64, 4f64] }}).out;\n"
        )
    };
    assert_eq!(value(&rule("rest.rest"), "t"), value(&rule("xs[2..]"), "t"));
    // the first of a rest may be `None`: read into only once matched
    let e = source("s: { xs: [Str; _], n: xs.rest.first.len };").evaluate().err().expect("does not build");
    assert_eq!(e.code, "E-MAY-FAIL", "{e}");
    builds("s: { xs: [Str; _], n: (xs.rest.first or \"\").len };");
}

/// Every field of a list given later but its `len` and its entries is `List`'s written
/// definition worked out over the list as the set it is in (TODO "No silent `None`"): what an
/// arm knows of `len` reaches the reads of its entries, a field reading itself at `rest` is
/// found from its tails, and an arm giving `never` taken leaves the field no value.
#[test]
fn fields_of_a_list_given_later_are_lists_written_definition() {
    // (`xs.first + 1`, `min` of a list that may be empty and `count[x]` are in the error
    // corpus, `cargo-graph`)
    builds("s: { xs: [Int32; _], n: (xs.first or 0) + 1 };");
    // `NonEmpty` makes `first` a member (its `len` is above 0)
    assert_eq!(type_of("s: { xs: NonEmpty: [Str; _], f: xs.first };\n", "s.f"), "Str");
    builds("s: { xs: NonEmpty: [Str; _], n: xs.first.len, m: xs[0].len };");
    // what an arm knows of `len` holds where an entry is read
    assert_eq!(
        type_of("s: { xs: [Int32; _], n: match xs.len { 0 => 0, 1 => xs[0], _ => xs[0] + xs[1] } };\n", "s.n"),
        "Int: >= -4294967296: <= 4294967294"
    );
    assert_eq!(type_of("s: { xs: NonEmpty: [Str; _], m: xs[0] };\n", "s.m"), "Str");
    // a field reading itself at `rest` (`sum`), and through a rule that reads itself
    // (`sorted`'s `inserted`): the set each is in, from the written definitions
    assert_eq!(type_of("s: { xs: [UInt8; <= 3], t: xs.sum };\n", "s.t"), "Int: >= 0: <= 765");
    assert_eq!(type_of("s: { xs: [UInt8; _], t: xs.sorted };\n", "s.t"), "[UInt8; _]");
    shows("s: { xs: [UInt8; _], t: xs.sorted };\nr: (s: { xs: [3, 1, 2] }).t;", "r", "[1, 2, 3]");
    // with a key that shrinks at each step it is worked out (`drop[n]` reads `drop[n - 1]`)
    builds("s: { xs: [Int32; _], d: xs.drop[2] };");
}
