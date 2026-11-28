//! The library's written definitions (`prelude.graph`) and the answers its stores give agree
//! (section 10: "A store may answer a field more quickly than its definition … the store must
//! give the same answer").
//!
//! - A list's `len` is the store's answer (the length of the `Vec`); its meaning is
//!   `len: rest.len + 1` and `len: 0`. Checked at every position of several lists.
//! - `split`, `join`, `replace`, `sum` and `sorted` of values that arrive while the program
//!   runs are answered by Rust (the runtime's `text::split`, `str::replace`, an iterator's
//!   sum, a sort). Their meaning is the written definition, worked out here for known values
//!   and compared with what the same Rust gives.

use super::eval::Ev;
use super::val::*;
use super::BookProgram;
use crate::value::Value;
use proc_macro2::Span;

fn program(src: &str) -> BookProgram {
    crate::Source::text(src)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}\n{src}"))
}

fn show(p: &BookProgram, path: &str) -> String {
    p.show(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn text_list(xs: &[String]) -> String {
    let parts: Vec<String> = xs.iter().map(|x| format!("{x:?}")).collect();
    format!("[{}]", parts.join(", "))
}

/// `len: rest.len + 1` (and `len: 0`) of the library's `List`, worked out for the list seen
/// as its struct, against the store's length, at every position.
#[test]
fn written_len_agrees_with_the_store() {
    for src in [
        "xs: [];",
        "xs: [7];",
        "xs: [1, 2, 3];",
        "xs: [\"a\", [1, 2], { x: 1 }, 4];",
        "xs: [n for n in 0..40];",
        "xs: [n * 2 for n: % 3 == 0 in 0..25];",
    ] {
        let program = graph_syntax::book::parse_program_str(src).unwrap();
        let mut ev = Ev::new(&program).unwrap();
        let i = ev.by_name["xs"];
        let xs = ev.name_value(i).unwrap();
        let sp = Span::call_site();
        let n = ev.list_count(&xs, sp).unwrap();
        let li = ev.lib_by_name["List"];
        let V::Union(alts) = ev.name_value(li).unwrap() else {
            panic!("List is two alternatives")
        };
        let mut cur = xs.clone();
        for k in 0..=n {
            let own = ev.list_as_struct(&cur, sp).unwrap();
            let alt = alts
                .iter()
                .find_map(|a| match a {
                    V::Struct(sv) if sv.has("first") == own.has("first") => Some(sv.clone()),
                    _ => None,
                })
                .unwrap();
            let written = ev.statements_for(&alt, &own, "len").unwrap();
            let store = ev.list_count(&cur, sp).unwrap();
            match written {
                V::Val(Value::Num(r)) => {
                    assert_eq!(r, crate::value::rat(store as i64), "{src}: at position {k}")
                }
                _ => panic!("{src}: the written len at position {k} is not known"),
            }
            assert_eq!(store, n - k);
            if k < n {
                cur = ev.get_field(cur, "rest", sp).unwrap();
            }
        }
    }
}

/// `split`, `join` and `replace` as written, against the runtime's text functions.
#[test]
fn written_text_structs_agree_with_rust() {
    let cases = [
        ("a,b,c", ","),
        ("  two words ", " "),
        ("aaa", "aa"),
        ("", ","),
        ("no separator", "|"),
        ("x--y----z", "--"),
        (",lead,trail,", ","),
        ("°C,K", ","),
    ];
    for (t, by) in cases {
        // as written in `prelude.graph`: what Rust's functions give
        let src = format!(
            "ps: (split: {{ text: {t:?}, by: {by:?} }}).parts;\n\
             back: (join: {{ parts: ps, by: {by:?} }}).text;\n\
             swapped: (replace: {{ text: {t:?}, this: {by:?}, with: \"+\" }}).text_after;"
        );
        let p = program(&src);
        let rust_parts = graph_runtime::text::split(t, by);
        assert_eq!(
            show(&p, "ps"),
            text_list(&rust_parts),
            "split {t:?} by {by:?}"
        );
        let rust_back = graph_runtime::text::join(rust_parts.iter(), by);
        assert_eq!(show(&p, "back"), format!("{rust_back:?}"), "join of {t:?}");
        assert_eq!(
            show(&p, "swapped"),
            format!("{:?}", t.replace(by, "+")),
            "replace {by:?} in {t:?}"
        );
    }
}

/// `sum` and `sorted` as written in `List`, against an iterator's sum and a sort.
#[test]
fn written_list_fields_agree_with_rust() {
    let cases: [&[i64]; 5] = [
        &[3, 1, 2],
        &[5],
        &[-4, 10, -4, 0, 7, 7],
        &[9, 8, 7, 6, 5, 4, 3, 2, 1],
        &[2, 2],
    ];
    for xs in cases {
        let lit: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
        let src = format!(
            "xs: [{}];\ns: xs.sum;\no: xs.sorted;\nr: xs.reversed;\nlo: xs.min;\nhi: xs.max;",
            lit.join(", ")
        );
        let p = program(&src);
        assert_eq!(show(&p, "s"), xs.iter().sum::<i64>().to_string());
        let mut sorted = xs.to_vec();
        sorted.sort();
        let w = |v: &[i64]| {
            format!(
                "[{}]",
                v.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        assert_eq!(show(&p, "o"), w(&sorted));
        let mut rev = xs.to_vec();
        rev.reverse();
        assert_eq!(show(&p, "r"), w(&rev));
        assert_eq!(show(&p, "lo"), xs.iter().min().unwrap().to_string());
        assert_eq!(show(&p, "hi"), xs.iter().max().unwrap().to_string());
    }
}

/// The store's answers for `sum`, `min`, `max`, `reversed` and `sorted` of a known list,
/// against the written definitions in `List` worked out step by step.
#[test]
fn store_answers_of_list_fields_agree_with_the_written_ones() {
    for src in [
        "xs: [3, 1, 2];",
        "xs: [5];",
        "xs: [-4, 10, -4, 0, 7, 7];",
        "xs: [[2, \"b\"], [1, \"a\"], [2, \"a\"]];",
        "xs: [\"pear\", \"apple\", \"fig\"];",
        "xs: [1 / 2, 1 / 3, 2];",
        "xs: [];",
    ] {
        let program = graph_syntax::book::parse_program_str(src).unwrap();
        let mut ev = Ev::new(&program).unwrap();
        let i = ev.by_name["xs"];
        let xs = ev.name_value(i).unwrap();
        let sp = Span::call_site();
        for f in ["sum", "min", "max", "reversed", "sorted"] {
            let store = ev
                .library_list_field(&xs, f, sp)
                .map(|x| x.map(|v| ev.show_value(&v, sp)));
            let written = ev
                .written_list_field(&xs, f, sp)
                .map(|x| x.map(|v| ev.show_value(&v, sp)));
            match (store, written) {
                (Ok(Some(Ok(a))), Ok(Some(Ok(b)))) => assert_eq!(a, b, "{src} .{f}"),
                // both refuse (no `sum` of an empty list, no sum of texts)
                (Err(_), Err(_)) | (Err(_), Ok(None)) | (Ok(Some(Err(_))), Ok(Some(Err(_)))) => {}
                (Ok(Some(Err(_))), Ok(None)) | (Err(_), Ok(Some(Err(_)))) => {}
                (a, b) => panic!("{src} .{f}: the store says {a:?}, the definition {b:?}"),
            }
        }
    }
}

/// The names every program sees: the library's (`prelude.graph`) and the four sets the
/// language itself gives. A pattern reads a name in scope instead of making it (section 4),
/// so each new name here can turn some program's "name this part `x`" into "is it the
/// library's `x`?" (OPEN_QUESTIONS 75; it happened with `number`, now `numeral`).
///
/// Adding or removing a name fails this test on purpose. Before changing the list: check
/// the book's examples (`cargo test -p graph --test book_examples`), the libraries
/// (`html.graph`, `notebook.graph`, the units library, the examples) and the error corpus
/// for patterns that used the new name as a new one; `E-PATTERN-NEVER` and
/// `W-PATTERN-READS` find most of them. Then update the list.
#[test]
fn the_names_every_program_sees_are_frozen() {
    const NAMES: &[&str] = &[
        "AbelianGroup", "Add", "AddGroup", "AddMonoid", "AddSemigroup", "Bool",
        "BooleanAlgebra", "CommutativeRing", "Cons", "Div", "Empty", "Equivalence",
        "Entity", "EqualByFields", "Equatable", "EuclideanDomain", "Field", "Float32", "Float64", "Greater", "Html", "Int", "Int16",
        "Int32", "Int64", "Int8", "IntegralDomain", "Lattice", "Less", "List", "ListChanges", "Literal",
        "Missing", "Module", "Mul", "MulMonoid", "MulSemigroup", "Nat", "Neg", "None",
        "NotANumber", "NotUnique", "Numeric", "Only", "Operator", "OrderedField",
        "OrderedByFields", "OrderedMap", "OrderedRing", "PartialEq", "PartialOrd", "PartialOrder", "Rational", "Rem", "Ring",
        "Same", "Semiring", "Sound", "Str", "Sub", "Id", "Template", "TotalOrder", "UInt16",
        "UInt32", "UInt64", "UInt8", "Unordered", "VectorSpace", "bool_operators", "bools",
        "contains", "data", "ends_with", "esc", "format", "get", "holds",
        "html_part", "html_text", "insert", "integers", "join", "law", "list_moves", "list_operators",
        "naturals", "notation", "number_operators", "numeral", "numeral_digit",
        "numeral_fraction", "numeral_whole", "order", "otherwise", "rationals", "replace", "run", "same",
        "split", "split_from", "starts_with", "id_operators", "text_operators", "texts", "zip",
        // the event system (`events.graph`)
        "Address", "Arrived", "ConditionChanged", "Connected", "Event", "Handling", "Hearing", "Init", "Machine",
        "Receiver", "Sender", "Start", "Topic", "Watch", "When", "browser", "clock", "events",
        "files",
        // the program and the postlude (`graphlang.graph`)
        "Keeping", "Memoize", "Recompute", "main", "postlude",
    ];
    let program = graph_syntax::book::parse_program_str("").unwrap();
    let mut ev = Ev::new(&program).unwrap();
    let mut seen: Vec<String> = ev.lib_by_name.keys().cloned().collect();
    for n in ["Rational", "Float64", "Float32", "Str", "Id"] {
        if ev.builtin(n).is_some() && !seen.iter().any(|s| s == n) {
            seen.push(n.to_string());
        }
    }
    seen.sort();
    let mut frozen: Vec<String> = NAMES.iter().map(|s| s.to_string()).collect();
    frozen.sort();
    let added: Vec<&String> = seen.iter().filter(|n| !frozen.contains(n)).collect();
    let removed: Vec<&String> = frozen.iter().filter(|n| !seen.contains(n)).collect();
    assert!(
        added.is_empty() && removed.is_empty(),
        "the names every program sees changed: added {added:?}, removed {removed:?}. \
         Recheck the book's examples and the libraries for patterns that meant a new name \
         (see this test's comment), then update `NAMES`.\nNow: {seen:?}"
    );
}

/// `is_unique` as written in `List` (`Cons`: no member of the rest is `==` to the first, and
/// the rest is unique): `==` is the language's, so numbers compare by value, lists member by
/// member, and structs by their `eq` (`EqualByFields`: field by field).
#[test]
fn is_unique_compares_with_eq() {
    let p = "P: EqualByFields: { a: Int32, b: Int32 };\n";
    for (list, unique) in [
        ("[]", true),
        ("[7]", true),
        ("[3, 1, 2]", true),
        ("[3, 1, 3]", false),
        ("[1, 2, 3, 4, 5, 1]", false),
        ("[1, 1.0]", false),
        ("[1 / 2, 2 / 4]", false),
        ("[\"a\", \"b\", \"A\"]", true),
        ("[\"a\", \"b\", \"a\"]", false),
        ("[[1, 2], [2, 1]]", true),
        ("[[1, 2], [1, 2]]", false),
        ("[true, false]", true),
        ("[None, Missing, None]", false),
        ("[P: { a: 1, b: 2 }, P: { a: 1, b: 3 }]", true),
        ("[P: { a: 1, b: 2 }, P: { a: 2, b: 1 }, P: { a: 1, b: 2 }]", false),
    ] {
        let src = format!("{p}r: {list}.is_unique;");
        assert_eq!(show(&program(&src), "r"), unique.to_string(), "{list}");
    }
    // a struct with no `eq` has no `==`, so no `is_unique`
    let Err(e) = crate::Source::text("r: [{ a: 1 }, { a: 2 }].is_unique;").evaluate() else {
        panic!("a list of structs with no `eq` has no `is_unique`")
    };
    assert_eq!(e.code, "E-NO-FIELD", "{e}");
    assert!(e.message.contains("eq"), "{e}");
}

/// A list with no repeat, said as a condition of the struct that holds it: a list with a
/// repeat is refused, and the refusal names the list. The `type` form refuses the same lists.
#[test]
fn a_list_with_no_repeat_is_a_condition_of_its_struct() {
    for def in [
        "Users: { ids: [Int32; _], ids.is_unique: true };",
        "Users: { ids: [Int32; _], type: ids.is_unique };",
    ] {
        let ok = program(&format!("{def}\nu: Users: {{ ids: [3, 1, 2] }};\nn: u.ids.len;"));
        assert_eq!(show(&ok, "n"), "3");
        let Err(e) = crate::Source::text(&format!("{def}\nu: Users: {{ ids: [3, 1, 3] }};")).evaluate()
        else {
            panic!("{def}: a list with a repeat is refused")
        };
        assert_eq!(e.code, "E-NEVER", "{def}: {e}");
        assert!(e.to_string().contains("ids.is_unique"), "{def}: {e}");
    }
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    /// `is_unique` of a few hundred members is worked out within the budget: each member is
    /// compared with those after it, a walk with a pattern (`[m for m: == first in rest]`).
    #[test]
    #[ignore = "slow: the full tier"]
    fn is_unique_of_a_few_hundred_members() {
        let p = "P: EqualByFields: { a: Int32, b: Int32 };\n";
        // each member made from `i`; the second list ends with the member of `i` 0 again
        for (n, member) in [(300, "i"), (300, "f\"u{i}\""), (300, "[i, 1]"), (200, "P: { a: i, b: 1 }")] {
            let again = member.replace("{i}", "0").replace('i', "0");
            let src = format!(
                "{p}xs: [{member} for i in 0..{n}];\nr: xs.is_unique;\nq: [..xs, {again}].is_unique;"
            );
            let pr = program(&src);
            assert_eq!(show(&pr, "r"), "true", "{n} of {member}");
            assert_eq!(show(&pr, "q"), "false", "{n} of {member} and {again}");
        }
    }
}
