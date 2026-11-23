//! The library's written definitions (`library.graph`) and the answers its stores give agree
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
        "xs: 0..40;",
        "xs: [n * 2 for n in 0..25, n % 3: 0];",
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
        // once as written in `library.graph`, once as the store answers known texts: both
        // are what Rust's functions give
        for as_written in [true, false] {
        super::library::TEXTS_AS_WRITTEN.with(|w| w.set(as_written));
        let src = format!(
            "ps: (split & {{ text: {t:?}, by: {by:?} }}).parts;\n\
             back: (join & {{ parts: ps, by: {by:?} }}).text;\n\
             swapped: (replace & {{ text: {t:?}, this: {by:?}, with: \"+\" }}).text_after;"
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
        super::library::TEXTS_AS_WRITTEN.with(|w| w.set(false));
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
