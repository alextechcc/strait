//! The library's written definitions (`prelude.graph`) and the answers its stores give agree
//! (section 10: "A store may answer a field more quickly than its definition … the store must
//! give the same answer").
//!
//! - A list's `len` and its entries are the store's (the length of the `Vec`, the member
//!   kept at a position); `first: self[0]` and `rest: self[1..]` are written from them.
//!   Checked at every position of several lists.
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

/// `first: self[0]` and `rest: self[1..]` of the library's `List` (OPEN_QUESTIONS 159), worked
/// out as written for the list seen as its record, against what its store keeps, at every
/// position: `first` is the member there (or `None` past the end), `rest` the members after
/// it, and its `len` one fewer.
#[test]
fn written_first_and_rest_agree_with_the_store() {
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
        let items = ev.list_items(&xs, sp).unwrap().expect("a list that ends");
        let mut cur = xs.clone();
        for k in 0..=n {
            let first = ev.get_field(cur.clone(), "first", sp).unwrap();
            let want = match items.get(k) {
                Some(x) => x.clone(),
                None => ev.none_value(),
            };
            let (a, b) = (ev.show_value(&first, sp).unwrap(), ev.show_value(&want, sp).unwrap());
            assert_eq!(a, b, "{src}: `first` at position {k}");
            match ev.get_field(cur.clone(), "len", sp).unwrap() {
                V::Val(Value::Num(r)) => {
                    assert_eq!(r, std::rc::Rc::new(crate::value::rat((n - k) as i64)), "{src}: at position {k}")
                }
                _ => panic!("{src}: the len at position {k} is not one number"),
            }
            let rest = ev.get_field(cur.clone(), "rest", sp).unwrap();
            assert_eq!(ev.list_count(&rest, sp).unwrap(), (n - k).saturating_sub(1), "{src}: `rest` at position {k}");
            cur = rest;
        }
    }
}

/// `rest` (`self[1..]`) of a long list is a view of its members, not a copy, and the same
/// value each time it is read: a field that reads itself at `rest` walks the list once
/// (OPEN_QUESTIONS 159, 144).
#[test]
fn rest_of_a_long_list_is_a_view() {
    let program = graph_syntax::book::parse_program_str("xs: [n for n in 0..200];").unwrap();
    let mut ev = Ev::new(&program).unwrap();
    let i = ev.by_name["xs"];
    let xs = ev.name_value(i).unwrap();
    let sp = Span::call_site();
    let xs = match ev.list_items(&xs, sp).unwrap() {
        Some(items) => super::lists::list_of(items),
        None => panic!("a list that ends"),
    };
    let r1 = ev.get_field(xs.clone(), "rest", sp).unwrap();
    let r2 = ev.get_field(xs.clone(), "rest", sp).unwrap();
    let (V::Gen(g1, o1), V::Gen(g2, o2)) = (&r1, &r2) else {
        panic!("the rest of a long list is a view of its members")
    };
    assert!(std::rc::Rc::ptr_eq(g1, g2) && o1 == o2 && *o1 == 1);
    let r3 = ev.get_field(r1.clone(), "rest", sp).unwrap();
    let V::Gen(g3, o3) = &r3 else { panic!("a view's rest is a view") };
    assert!(std::rc::Rc::ptr_eq(g1, g3) && *o3 == 2);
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
        // worked out as written, not with Rust's `str` (`texts.rs`)
        let program = graph_syntax::book::parse_program_str(&src).unwrap();
        let mut ev = Ev::new(&program).unwrap();
        ev.texts_as_written = true;
        let mut show = |path: &str| {
            let i = ev.by_name[path];
            let v = ev.name_value(i).unwrap();
            ev.show_value(&v, Span::call_site()).unwrap()
        };
        let rust_parts = graph_runtime::text::split(t, by);
        assert_eq!(
            show("ps"),
            text_list(&rust_parts),
            "split {t:?} by {by:?}"
        );
        let rust_back = graph_runtime::text::join(rust_parts.iter(), by);
        assert_eq!(show("back"), format!("{rust_back:?}"), "join of {t:?}");
        assert_eq!(
            show("swapped"),
            format!("{:?}", t.replace(by, "+")),
            "replace {by:?} in {t:?}"
        );
    }
}

/// Texts held as Rust strings, `chars` as views and the six text structs answered with
/// Rust's `str` (`texts.rs`; DESIGN_TYPES §7, decided E), against `chars` as a list of one
/// text per char and the structs worked out from their written definitions: over many texts,
/// non-ASCII ones among them (a char is a Unicode scalar value: `é` written as `e` and a
/// combining accent is two).
#[test]
fn texts_agree_with_the_written_definitions() {
    let alphabet = ["a", "b", " ", ",", "-", "é", "e\u{301}", "日", "🙂", "ß"];
    // a small generator, the same texts every run
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut texts: Vec<String> = vec![String::new(), "a".into(), "日本".into(), "ab,ba".into()];
    for _ in 0..40 {
        let len = next(8);
        texts.push((0..len).map(|_| alphabet[next(alphabet.len())]).collect());
    }
    let paths = [
        "ps", "jn", "rp", "sw", "ew", "ct", "cs", "n", "mid", "spelt", "head", "same", "steps", "low",
    ];
    let mut checked = 0;
    for (i, t) in texts.iter().enumerate() {
        let by = match i % 4 {
            0 => texts[(i * 7 + 3) % texts.len()].chars().take(2).collect::<String>(),
            1 => t.chars().skip(1).take(1).collect(),
            2 => ",".to_string(),
            _ => t.chars().rev().take(2).collect::<Vec<_>>().into_iter().rev().collect(),
        };
        let src = format!(
            "t: {t:?};\n\
             b: {by:?};\n\
             ps: (split: {{ text: t, by: b }}).parts;\n\
             jn: (join: {{ parts: ps, by: \"+\" }}).text;\n\
             rp: (replace: {{ text: t, this: b, with: \"_\" }}).text_after;\n\
             sw: (starts_with: {{ text: t, this: b }}).value;\n\
             ew: (ends_with: {{ text: t, this: b }}).value;\n\
             ct: (contains: {{ text: t, this: b }}).value;\n\
             cs: t.chars;\n\
             n: t.chars.len;\n\
             mid: t.chars[1..3];\n\
             spelt: (join: {{ parts: t.chars[1..], by: \"\" }}).text;\n\
             head: match t.chars {{ [c, ..rest] => [c, rest.len, (join: {{ parts: rest, by: \"\" }}).text], [] => [] }};\n\
             same: t.chars[..b.len] == b.chars;\n\
             steps: [(join: {{ parts: t.chars[..k], by: \"\" }}).text is r\"[a-zé ,]*b?\" for k in 0..t.len + 1];\n\
             low: [(join: {{ parts: t.chars[k..], by: \"\" }}).text is r\"(?s).*[^a]\" for k in 0..t.len + 1];\n"
        );
        let program = graph_syntax::book::parse_program_str(&src).unwrap_or_else(|e| panic!("{e}\n{src}"));
        let answers = |written: bool| -> Vec<String> {
            let mut ev = Ev::new(&program).unwrap();
            ev.texts_as_written = written;
            let sp = Span::call_site();
            paths
                .iter()
                .map(|p| {
                    let i = ev.by_name[*p];
                    match ev.name_value(i).and_then(|v| ev.show_value(&v, sp)) {
                        Ok(s) => s,
                        Err(e) => format!("error {}", e.code),
                    }
                })
                .collect()
        };
        let (views, written) = (answers(false), answers(true));
        for (k, p) in paths.iter().enumerate() {
            assert_eq!(views[k], written[k], "{p} of {t:?} (by {by:?}): views, then as written");
        }
        // and what Rust's own functions give
        let n = t.chars().count();
        assert_eq!(views[7], n.to_string(), "the len of {t:?}");
        if !by.is_empty() {
            assert_eq!(views[0], text_list(&t.split(&*by).map(String::from).collect::<Vec<_>>()), "split {t:?} by {by:?}");
            assert_eq!(views[2], format!("{:?}", t.replace(&*by, "_")), "replace {by:?} in {t:?}");
        }
        assert_eq!(views[3], t.starts_with(&*by).to_string());
        assert_eq!(views[4], t.ends_with(&*by).to_string());
        assert_eq!(views[5], t.contains(&*by).to_string());
        assert_eq!(views[9], format!("{:?}", t.chars().skip(1).collect::<String>()), "the chars of {t:?} from 1, joined");
        checked += 1;
    }
    assert_eq!(checked, texts.len());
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
        "AbelianGroup", "Addable", "AddGroup", "AddMonoid", "AddSemigroup", "Bool",
        "BooleanAlgebra", "Checked", "CommutativeRing", "Dividable", "Equivalence",
        "Entity", "Equatable", "EuclideanDomain", "Field", "Float32", "Float64", "Greater", "Html", "Int", "Int16",
        "Int32", "Int64", "Int8", "IntegralDomain", "Lattice", "Less", "List", "ListChanges", "Literal",
        "Map", "Missing", "Failure", "Err", "Module", "Multipliable", "MulMonoid", "MulSemigroup", "Nat", "Negatable", "NonEmpty", "None",
        "NotANumber", "NotUnique", "Closed", "OrderedField",
        "OrderedMap", "OrderedRing", "Comparable", "PartialOrder", "Rational", "Modular", "Ring",
        "Same", "Semiring", "Str", "Subtractable", "Id", "Template", "TotalOrder", "UInt16",
        "UInt32", "UInt64", "UInt8", "Union", "Unordered", "VectorSpace", "bools",
        "broken_laws", "contains", "ends_with", "esc", "every_struct", "format",
        "html_part", "html_text", "inserted", "inserted_by", "integers", "join", "law",
        "law_failures", "law_tries", "laws_hold", "list_moves",
        "naturals", "notation", "numeral", "numeral_digit",
        "numeral_fraction", "numeral_whole", "order", "rationals", "replace", "run", "same",
        "split", "split_from", "starts_with", "texts", "zip",
        // what the operators mean: the pairs the prelude's rules are about, and the members a
        // rule of `operators.eq` and `operators.cmp` reads (OPEN_QUESTIONS 139, 146)
        "NumberPair", "FloatPair", "SameKindPair", "IdPair", "equal_by_fields", "ordered_by_fields",
        // sets that stand for a set (`has`), with their own `both` and `either`
        "Congruent", "Excluded", "JoinSemilattice", "MeetSemilattice", "SetAlgebra", "Span", "Within",
        "class_holds", "classes", "congruent_both", "either_all", "end_further", "end_place",
        "ends_apart", "euclid", "euclid_s", "spans", "spans_apart",
        // the event system (`events.graph`)
        "Address", "Changed", "Event", "EventHandler", "Host", "Init", "Recurrence", "clock", "files",
        // (rate shaping: `EventHandler`'s `quiet`, `at_most` and `in_groups_of`, and the
        // clock's events)
        "TickRequest", "Batched", "Debounced", "Throttled", "Tick", "newest_before",
        // (the outside world, OPEN_QUESTIONS 140, 141: what is asked of it, its answers, the
        // folds and the values held open)
        "env", "args", "ReadFile", "ReadLines", "WriteFile", "Opened", "Chunk", "Line", "Ended",
        "Written", "Failed", "NotFound", "Denied", "IoError", "Waiting", "Loaded", "FileText",
        "FileLines", "Append", "Replace", "OpenFile", "OpenRequest", "Write", "Close", "EnvGet",
        "Found", "EnvWatch", "WatchEnv", "ArgsGet", "Arguments",
        // the numbers (NUMBERS_PROPOSAL stage 1)
        "TiesAwayFromZero", "BFloat16", "BinaryFloats", "Cents", "Decimal", "Dyadic", "F32", "F64",
        "Float16", "Infinity", "MinusInfinity", "MinusZero", "Places", "TiesToEven", "bfloat16",
        "binary16", "binary32", "binary64", "binary_fraction", "binary_near", "binary_of", "binary_scaled", "binary_whole", "binary_whole_at",
        "decimal_of", "decimal_place", "decimal_text", "denominator", "denominator_from", "f32",
        "f64", "float_answer", "float_compared", "float_display", "float_display_text", "float_repr", "float_repr_text",
        "floor_log", "floor_log_down", "floor_log_from", "floor_log_up", "ieee", "ieee_abs",
        "ieee_add", "ieee_cmp", "ieee_compared", "ieee_div", "ieee_eq", "ieee_mul", "ieee_narrow",
        "ieee_neg", "ieee_negative", "ieee_rem", "ieee_signed", "ieee_whole", "nearest",
        "nearest_above", "nearest_at", "nearest_size", "number_f64", "number_f32", "number_zero", "float_zero", "float_abs", "float_floor", "float_ceil", "float_round", "float_f64", "float_f32", "float_of", "power", "round", "shortest", "shortest_at",
        "shortest_digits", "reads_as", "reads_back_as", "valuation", "valuation_from", "whole_of", "Number",
        // the program and the postlude (`graphlang.graph`)
        "LRU", "Memoization", "Memoized", "Parallel", "Parallelism", "Recomputed", "Sequential", "main", "postlude",
        // how the program is compiled, and the passes' facts and choices (DESIGN_OPTIMIZER §10)
        "CompilerMode", "Debug", "Release", "mode", "InlinedStep", "NamedStep", "CountRead", "SearchRead",
        "WindowRead", "NewestRead", "WholeRead", "ListRead", "ListReader", "KeptCount", "KeptSum",
        "KeptParity", "KeptFlag", "KeptDropped", "KeptNewest", "KeptValue", "KeptNothing", "KeptWhole",
        "PastField", "PassWarning",
        // (branch `folds-pass`: how a rule reads itself, and a recurrence folded into a loop)
        "RuleReads", "Folded",
        // the operators' syntax, which the parser's tables agree with
        "LeftAssociative", "NonAssociative", "RightAssociative", "operators",
        // the program's text as data (DESIGN_TYPES §6)
        "SyntaxPos", "SyntaxPlace", "SyntaxStatement", "SyntaxInclusion", "SyntaxRustPath",
        "SyntaxExternType", "SyntaxExternRustFn", "SyntaxItem", "SyntaxName", "SyntaxNumeral",
        "SyntaxQuoted", "SyntaxRegex", "SyntaxTruth", "SyntaxOuter", "SyntaxAnything",
        "SyntaxNothing", "SyntaxIdentity", "SyntaxFieldName", "SyntaxField", "SyntaxIndex",
        "SyntaxSlice", "SyntaxRange", "SyntaxPrefixed", "SyntaxSection", "SyntaxSubject",
        "SyntaxPatternTest", "SyntaxOp", "SyntaxList", "SyntaxSpread", "SyntaxRepeated",
        "SyntaxBraces", "SyntaxCopy", "SyntaxRule", "SyntaxWalk", "SyntaxClause", "SyntaxMatch", "SyntaxArm",
        "SyntaxUnparsed", "SyntaxExpr", "SyntaxNarrowed", "SyntaxListPattern",
        "SyntaxStructPattern", "SyntaxFieldPattern", "SyntaxPattern", "SyntaxError",
        "SyntaxWarning", "SyntaxFix", "SyntaxDiagnostic", "SyntaxSilence", "SyntaxFile",
        "pos_from", "place_from", "program_errors", "program_of", "syntax",
        // the parser written in the language (`parse.graph`, DESIGN_TYPES §7)
        "Lexeme", "LexemeComment", "LexemeNumber", "LexemeQuoted", "LexemeRaw", "LexemeSpace",
        "LexemeSymbol", "LexemeWord", "ParseContext", "ParseFailure", "ParseNode", "ParseToken",
        "Parsed", "parse", "parse_arm_next", "parse_arms", "parse_at_section", "parse_binary",
        "parse_binary_ops", "parse_climb", "parse_climb_op", "parse_climb_rest", "parse_close_at",
        "parse_describe", "parse_diagnostic", "parse_doc_line", "parse_each",
        "parse_escaped", "parse_expr", "parse_extern_end", "parse_extern_inputs",
        "parse_extern_made", "parse_failed_at", "parse_field_pattern", "parse_first_char",
        "parse_habit", "parse_head", "parse_hole_code", "parse_hole_end", "parse_hole_end_at",
        "parse_hole_laid", "parse_hole_layout", "parse_inclusion", "parse_add_name", "parse_lit_piece",
        "parse_name_index", "parse_repeated", "parse_spec_count", "parse_spec_counts", "parse_spec_name",
        "parse_spec_names", "parse_word_start",
        "parse_inclusive_end", "parse_index", "parse_index_close", "parse_is_pattern", "parse_item",
        "parse_item_statement", "parse_statement_head",
        "parse_last_len", "parse_left_of", "parse_list_body", "parse_list_next", "parse_longest_in",
        "parse_match_rest", "parse_name", "parse_next_size", "parse_numeral", "parse_numeral_made",
        "parse_operand", "parse_outer", "parse_outward", "parse_hole_name", "parse_bound_count", "parse_out", "parse_out_braces", "parse_out_entry", "parse_out_rule", "parse_out_left", "parse_out_walk", "parse_out_arm", "parse_out_pattern", "parse_pattern_names", "parse_past", "parse_pattern_item",
        "parse_pattern_of", "parse_prefix_ops", "parse_prefixed", "parse_prefixed_op",
        "parse_primary", "parse_rank_of_both", "parse_rank_of_cmp", "parse_rank_of_post",
        "parse_rank_of_range", "parse_raw_inner", "parse_rel", "parse_rel_place", "parse_relative",
        "parse_relative_item", "parse_relative_node", "parse_reserved", "parse_reserved_hint", "parse_rule_of", "parse_rule_owner",
        "parse_rust_joined", "parse_rust_path", "parse_rust_text", "parse_section",
        "parse_section_cmp", "parse_slice_end", "parse_starts_operand", "parse_statement_after",
        "parse_statements", "parse_struct_body", "parse_struct_next", "parse_takes_apart",
        "parse_template", "parse_template_hole", "parse_template_node", "parse_template_pieces",
        "parse_token_kept", "parse_token_skip", "parse_token_step", "parse_tokens",
        "parse_touching", "parse_unescaped", "parse_unquoted", "parse_walk", "parse_walk_next",
        "parse_whole", "parse_word",
        // (branch `parser-speed-2`: specs as Rust writes them, `\` at a line's end, `include [ … ]`)
        "parse_after_space", "parse_include_file", "parse_include_files", "parse_spec_shown",
        "parse_template_continued",
        // the tools over a program's text (`tooling.graph`, DESIGN_TYPES §8)
        "tool_about", "tool_arm", "tool_best", "tool_better", "tool_braces", "tool_chain",
        "tool_chain_parts", "tool_chain_right", "tool_check", "tool_checked", "tool_checks",
        "tool_children", "tool_closest", "tool_closure",
        "tool_def_at", "tool_defined_at", "tool_definition", "tool_diagnostics", "tool_direct",
        "tool_distance", "tool_distance_cell", "tool_distance_row", "tool_distance_rows",
        "tool_each_of", "tool_entry", "tool_every_entries", "tool_owner_statement", "tool_path_pattern", "tool_pattern_node", "tool_entry_named", "tool_entry_parts", "tool_field_names",
        "tool_field_pattern", "tool_field_patterns", "tool_field_patterns_next", "tool_fields_of",
        "tool_frame_names", "tool_from_closure", "tool_from_of", "tool_halves", "tool_halves_at",
        "tool_holds", "tool_holds_list", "tool_if", "tool_in_file", "tool_in_frame", "tool_index",
        "tool_index_find", "tool_is_pattern", "tool_item", "tool_language", "tool_left_names",
        "tool_left_read", "tool_left_tests", "tool_left_uses", "tool_lookup",
        "tool_made", "tool_made_too", "tool_merged", "tool_name_error",
        "tool_names", "tool_names_of", "tool_near_one", "tool_once", "tool_other",
        "tool_other_word", "tool_outline", "tool_pattern", "tool_pattern_then", "tool_patterns",
        "tool_patterns_next", "tool_place_unless", "tool_placed_in", "tool_places_once",
        "tool_read", "tool_read_at", "tool_reads_def", "tool_references", "tool_right",
        "tool_rule", "tool_same_def", "tool_slip", "tool_slip_diagnostic", "tool_statement",
        "tool_statement_holds", "tool_test_shape", "tool_tests", "tool_top_defs",
        "tool_top_statement", "tool_tops_read", "tool_unknown_diagnostic", "tool_use_of",
        "tool_value_fields", "tool_value_fields_own", "tool_walk",
        "tool_walk_clause", "tool_walk_for", "tool_written", "tool_written_by",
        "tool_written_name", "ToolChecked", "ToolContext", "ToolDef", "ToolEntry",
        "ToolFieldName", "ToolFile", "ToolIndex", "ToolLanguageSet", "ToolPatternName",
        "ToolPlace", "ToolSlip", "ToolTopName", "ToolUnknown", "ToolUse",
        // (branch `tooling-2`: the hover card, completion, the names of a file)
        "ToolCard", "ToolSymbol", "tool_balanced", "tool_before_comment", "tool_begins",
        "tool_card", "tool_card_field", "tool_comment_at", "tool_card_outside", "tool_card_top", "tool_completion",
        "tool_dedup", "tool_docs", "tool_fields_after", "tool_head", "tool_hover", "tool_line_part",
        "tool_one_line", "tool_past", "tool_same_pos", "tool_sets",
        "tool_statement_at", "tool_statement_named_at", "tool_symbol", "tool_symbols",
        "tool_uncommented", "tool_unwrapped", "tool_unwrapped_in",
        // (branch `repl-tooling`: a file's names kept with it, the fields read after a `.`)
        "tool_at_pos", "tool_begins_from", "tool_field_named", "tool_field_of_name",
        "tool_field_use", "tool_fields_in", "tool_found_diagnostics", "tool_index_begins",
        "tool_lower", "tool_lower_at",
        // (branch `hover-card`: the steps a value is narrowed through, the card's flow)
        "ToolSaid", "ToolStep", "tool_flow_below", "tool_flow_chain", "tool_flow_copies", "tool_flow_near", "tool_flow_near_next",
        "tool_flow_next", "tool_flow_order", "tool_kept", "tool_said", "tool_said_by",
        "tool_says", "tool_step", "tool_steps", "tool_tested",
        // (branch `flow-graph`: the steps as a merged tree, each with the steps it narrows)
        "tool_step_narrows", "tool_step_narrows_next"
    ];
    let program = graph_syntax::book::parse_program_str("").unwrap();
    let mut ev = Ev::new(&program).unwrap();
    let mut seen: Vec<String> = ev.lib_by_name.keys().cloned().collect();
    for n in ["Number", "Str", "Id"] {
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

/// `is_unique` as written in `List` (no member of the rest is `==` to the first, and
/// the rest is unique): `==` is the language's, so numbers compare by value, lists member by
/// member, and structs by the rules of `operators.eq` (`equal_by_fields`: field by field).
#[test]
fn is_unique_compares_with_eq() {
    let p = "P: { a: Int32, b: Int32 };\noperators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];\n";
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
/// repeat is refused, and the refusal names the list. The `Checked` form refuses the same lists.
#[test]
fn a_list_with_no_repeat_is_a_condition_of_its_struct() {
    for def in [
        "Users: { ids: [Int32; _], ids.is_unique: true };",
        "Users: Checked: { ids: [Int32; _], valid_if: ids.is_unique };",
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

/// The members every struct has, as the parser writes them outward in a text's holes
/// (`graph_syntax::book::operators::EVERY_STRUCT`), are the prelude's `every_struct`.
#[test]
fn every_struct_agrees_with_the_parser() {
    let p = program("v: every_struct;");
    let want: Vec<String> = graph_syntax::book::operators::EVERY_STRUCT.iter().map(|n| format!("{n:?}")).collect();
    assert_eq!(show(&p, "v"), format!("[{}]", want.join(", ")));
}

/// The prelude's `operators` and the parser's own tables (`graph_syntax::book::operators`,
/// which the parser climbs by) agree entry for entry, both ways: the same operators in each
/// table, each with the same field, rank and associativity, the same brackets, and the same
/// symbols in the same order. Until the parser is written in the language and reads the
/// prelude's tables itself, this is what keeps the two one (decided 2026-11-25).
#[test]
fn operators_agree_with_the_parser() {
    use graph_syntax::book::operators as ops;
    let text = |t: &str| format!("{t:?}");
    for (table, rust) in [("binary", ops::BINARY), ("prefix", ops::PREFIX), ("postfix", ops::POSTFIX)] {
        let mut src = format!("count: [k for [k, _] in operators.{table}].len;\n");
        for (i, f) in rust.iter().enumerate() {
            let at = format!("operators.{table}[{}]", text(f.text));
            src.push_str(&format!(
                "e{i}: {at};\nfield{i}: {at}.field;\nrank{i}: {at}.rank;\nassoc{i}: {at}.associativity;\n\
                 fixity{i}: {at} is operators.Fixity;\n"
            ));
        }
        let p = program(&src);
        // as many entries as the parser's, and each of the parser's is there: the same keys
        assert_eq!(show(&p, "count"), rust.len().to_string(), "operators.{table}: {}", show(&p, "count"));
        for (i, f) in rust.iter().enumerate() {
            let what = format!("operators.{table}[{:?}]: {}", f.text, show(&p, &format!("e{i}")));
            let field = f.field.map_or("None".to_string(), |x| text(x));
            assert_eq!(show(&p, &format!("field{i}")), field, "{what}");
            assert_eq!(show(&p, &format!("rank{i}")), f.rank.to_string(), "{what}");
            assert_eq!(show(&p, &format!("assoc{i}")), f.associativity.name(), "{what}");
            assert_eq!(show(&p, &format!("fixity{i}")), "true", "{what}");
        }
    }
    let mut src = "count: [k for [k, _] in operators.surround].len;\n".to_string();
    for (i, (open, _)) in ops::SURROUND.iter().enumerate() {
        src.push_str(&format!("close{i}: operators.surround[{}].close;\n", text(open)));
    }
    src.push_str("symbols: operators.symbols;\nrank_set: operators.Fixity.rank;\n");
    let p = program(&src);
    assert_eq!(show(&p, "count"), ops::SURROUND.len().to_string(), "operators.surround");
    for (i, (open, close)) in ops::SURROUND.iter().enumerate() {
        assert_eq!(show(&p, &format!("close{i}")), text(close), "operators.surround[{open:?}]");
    }
    let symbols: Vec<String> = ops::SYMBOLS.iter().map(|s| s.to_string()).collect();
    assert_eq!(show(&p, "symbols"), text_list(&symbols), "operators.symbols");
    // a rank is a `UInt8`, a `u8` in Rust (DESIGN_TYPES §6: sized sets for the compiler's data)
    assert!(p.same_type("rank_set", "UInt8").unwrap(), "rank: {}", p.type_of("rank_set").unwrap());
}

/// The converter's forms (`graph_syntax::book::data::FORMS`, which it writes the parser's tree
/// with) and the prelude's `Syntax…` forms agree, both ways: each form of the one is a form of
/// the other, with the same fields in the same order; the unions have the same alternatives in
/// order; and each form has an id of its own.
#[test]
fn syntax_forms_agree_with_the_converter() {
    use graph_syntax::book::data;
    use graph_syntax::book::{Entry, ExprKind, Item};
    let lib = graph_syntax::book::parse_program_str(super::library::LIBRARY_SOURCE).unwrap();
    let mut forms: Vec<(String, Vec<String>)> = Vec::new();
    let mut unions: Vec<(String, Vec<String>)> = Vec::new();
    let mut tags: Vec<String> = Vec::new();
    fn alternatives(e: &graph_syntax::book::Expr, out: &mut Vec<String>) {
        match &e.kind {
            ExprKind::Binary { op: graph_syntax::book::BinOp::Either, left, right, .. } => {
                alternatives(left, out);
                alternatives(right, out);
            }
            ExprKind::Name(n) => out.push(n.name.to_string()),
            _ => out.push(format!("{e}")),
        }
    }
    // the braces of a definition, past the names it gives its value and the sets it narrows
    fn braces(e: &graph_syntax::book::Expr) -> Option<&Vec<Entry>> {
        match &e.kind {
            ExprKind::Struct { entries } => Some(entries),
            ExprKind::Binary { op: graph_syntax::book::BinOp::Both, right, .. } => braces(right),
            _ => None,
        }
    }
    for it in &lib.items {
        let Item::Statement(st) = it else { continue };
        let Some(n) = st.left.as_name() else { continue };
        let Some(short) = n.name.strip_prefix("Syntax") else { continue };
        match &st.right.kind {
            ExprKind::Id { .. } => tags.push(short.to_string()),
            ExprKind::Binary { op: graph_syntax::book::BinOp::Either, .. } => {
                let mut alts = Vec::new();
                alternatives(&st.right, &mut alts);
                unions.push((short.to_string(), alts.into_iter().map(|a| a.trim_start_matches("Syntax").to_string()).collect()));
            }
            _ => {
                let entries = braces(&st.right).unwrap_or_else(|| panic!("{}: braces", n.name));
                let fields: Vec<String> = entries
                    .iter()
                    .filter_map(|en| match en {
                        Entry::Statement(f) => f.left.as_name().map(|x| x.name.to_string()),
                        _ => None,
                    })
                    .collect();
                forms.push((short.to_string(), fields));
            }
        }
    }
    // the forms with an id, field for field; the plain ones (`Pos`, `Place`) by their data
    // fields (their `from` gives the place counted from a statement's `at`)
    let with_id: Vec<&(String, Vec<String>)> = forms.iter().filter(|(_, fs)| fs.first().is_some_and(|f| f == "id")).collect();
    assert_eq!(with_id.len(), data::FORMS.len(), "forms: {:?}", with_id.iter().map(|f| &f.0).collect::<Vec<_>>());
    for (name, fields) in data::FORMS {
        let (_, written) = with_id.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("the prelude has no `Syntax{name}`"));
        let mine: Vec<String> = std::iter::once("id".to_string()).chain(fields.iter().map(|(f, _)| f.to_string())).collect();
        // (a file's `program` is worked out from its statements: not data)
        let written: Vec<String> = written.iter().filter(|f| !(*name == "File" && *f == "program")).cloned().collect();
        assert_eq!(written, mine, "`Syntax{name}`'s fields");
    }
    for (name, fields) in data::PLAIN_FORMS {
        let (_, written) = forms.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("the prelude has no `Syntax{name}`"));
        let data_fields: Vec<&String> = written.iter().filter(|f| *f != "from").collect();
        assert_eq!(data_fields, fields.iter().map(|f| f.to_string()).collect::<Vec<_>>().iter().collect::<Vec<_>>(), "`Syntax{name}`");
    }
    assert_eq!(forms.len(), data::FORMS.len() + data::PLAIN_FORMS.len());
    for (name, alts) in data::UNIONS {
        let (_, written) = unions.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("the prelude has no `Syntax{name}`"));
        let mut mine: Vec<String> = alts.iter().map(|a| a.to_string()).collect();
        if *name == "Pattern" {
            mine.push("Expr".into());
        }
        assert_eq!(*written, mine, "`Syntax{name}`'s alternatives");
    }
    assert_eq!(unions.len(), data::UNIONS.len());
    assert_eq!(tags, data::TAGS.iter().map(|t| t.to_string()).collect::<Vec<_>>());
    // an id for each form, and the kinds of expression are `Expr.any_of`'s
    let mut src = String::new();
    for (i, (name, _)) in data::FORMS.iter().enumerate() {
        src.push_str(&format!("i{i}: Syntax{name}.id;\n"));
    }
    src.push_str("kinds: [a.id for a in SyntaxExpr.any_of].len;\npatterns: SyntaxPattern.any_of.len;\n");
    let p = program(&src);
    let ids: std::collections::BTreeSet<String> = (0..data::FORMS.len()).map(|i| show(&p, &format!("i{i}"))).collect();
    assert_eq!(ids.len(), data::FORMS.len(), "{ids:?}");
    let exprs = data::UNIONS.iter().find(|u| u.0 == "Expr").unwrap().1.len();
    assert_eq!(show(&p, "kinds"), exprs.to_string());
    assert_eq!(show(&p, "patterns"), (exprs + 3).to_string());
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    /// `is_unique` of a few hundred members is worked out within the budget: each member is
    /// compared with those after it, a walk with a pattern (`[m for m: == first in rest]`).
    #[test]
    #[ignore = "slow: the full tier"]
    fn is_unique_of_a_few_hundred_members() {
        let p = "P: { a: Int32, b: Int32 };\noperators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];\n";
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

// The floats' agreement with Rust: thousands of operations, worked out as the prelude writes
// them (the full tier: `cargo test … -- --ignored slow::`).
mod floats {
    use super::*;
    mod slow {
    use super::*;

    // ---------------------------------------------------------------- Rust's floats

    /// A float written so that it reads back as itself: its `repr` (`F64` in the prelude).
    fn float_lit(x: f64, kind: &str, suffix: &str) -> String {
        if x.is_nan() {
            format!("({kind}: {{ holds: NotANumber }})")
        } else if x == f64::INFINITY {
            format!("({kind}: {{ holds: Infinity }})")
        } else if x == f64::NEG_INFINITY {
            format!("({kind}: {{ holds: MinusInfinity }})")
        } else if x == 0.0 && x.is_sign_negative() {
            format!("-(0{suffix})")
        } else {
            format!("{x}{suffix}")
        }
    }

    /// An `F32` written so that it reads back as itself (its `repr`: Rust's `{}` of the `f32`).
    fn f32_lit(x: f32) -> String {
        if x.is_nan() || x.is_infinite() || x == 0.0 {
            float_lit(x as f64, "F32", "f32")
        } else {
            format!("{x}f32")
        }
    }

    /// Each `[name, expression, what Rust gives]` worked out in programs of a few dozen
    /// statements each (a program is one request of the compiler's budget), and the ones that
    /// disagree.
    fn disagreements(items: &[(String, String, String)]) -> Vec<String> {
        // the written operators recurse deeply: on a thread with room for them
        let items = items.to_vec();
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || disagreements_here(&items))
            .unwrap()
            .join()
            .unwrap()
    }

    fn disagreements_here(items: &[(String, String, String)]) -> Vec<String> {
        let mut wrong = Vec::new();
        for chunk in items.chunks(60) {
            let src: String = chunk.iter().map(|(n, e, _)| format!("{n}: {e};\n")).collect();
            let p = program(&src);
            for (name, e, w) in chunk {
                let got = show(&p, name);
                if &got != w {
                    wrong.push(format!("{name}: {e} is {got}, Rust gives {w}"));
                }
            }
        }
        wrong
    }

    /// How many of `f64_samples` are chosen, before the bit patterns.
    const EDGES: usize = 27;

    /// The floats tried: zeros of both signs, the infinities, NaN, the smallest subnormal and
    /// normal, the largest, sums that are ties, and bit patterns from a fixed sequence.
    fn f64_samples() -> Vec<f64> {
        let mut xs = vec![
            0.0, -0.0, 1.0, -1.0, 0.1, 0.2, 0.3, 1.5, 2.5, -7.25, 1.0 / 3.0, 100.0,
            f64::from_bits(1), f64::MIN_POSITIVE, f64::MIN_POSITIVE / 3.0, f64::MAX, -f64::MAX,
            f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 9007199254740992.0, 9007199254740994.0,
            1.0 + f64::EPSILON, 4503599627370497.5, 1e300, 1e-300, 123456789.125,
        ];
        let mut s: u64 = 0x2545_F491_4F6C_DD1D;
        for _ in 0..14 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let f = f64::from_bits(s);
            if f.is_finite() {
                xs.push(f);
            }
        }
        xs
    }

    /// The prelude's `F64` arithmetic, comparisons and `display` give what Rust's `f64` does
    /// (IEEE 754): the generated Rust and the evaluator's run-time steps use Rust's own `f64`
    /// operators for floats that arrive while the program runs, so they must agree with what
    /// is written. Over zeros, infinities, NaN, subnormals, the largest float, ties and bit
    /// patterns.
    #[test]
    #[ignore = "slow: the full tier"]
    fn floats_agree_with_rust() {
        let xs = f64_samples();
        let lit = |x: f64| format!("({})", float_lit(x, "F64", "f64"));
        let repr = |x: f64| float_lit(x, "F64", "f64");
        let mut items: Vec<(String, String, String)> = Vec::new();
        for (i, &a) in xs.iter().enumerate() {
            items.push((format!("d{i}"), format!("{}.display", lit(a)), format!("{:?}", format!("{a}"))));
            items.push((format!("n{i}"), format!("-{}", lit(a)), repr(-a)));
            for (j, &b) in xs.iter().enumerate() {
                // among the chosen values (the first `EDGES`), every pair for `+` and `*` and a
                // third of them for the others; a bit pattern with half of the others, for `+`
                // and `*`
                let edges = i < EDGES && j < EDGES;
                let ops: &[(&str, fn(f64, f64) -> f64)] = if edges && (i + j) % 3 == 0 {
                    &[("+", |a, b| a + b), ("*", |a, b| a * b), ("-", |a, b| a - b), ("/", |a, b| a / b), ("%", |a, b| a % b)]
                } else if edges || (i + j) % 2 == 0 {
                    &[("+", |a, b| a + b), ("*", |a, b| a * b)]
                } else {
                    &[]
                };
                for (k, (op, f)) in ops.iter().enumerate() {
                    items.push((format!("r{i}_{j}_{k}"), format!("{} {op} {}", lit(a), lit(b)), repr(f(a, b))));
                }
                if edges && (i + j) % 2 == 0 {
                    items.push((
                        format!("c{i}_{j}"),
                        format!("[{a} == {b}, {a} < {b}, {a} <= {b}]", a = lit(a), b = lit(b)),
                        format!("[{}, {}, {}]", a == b, a < b, a <= b),
                    ));
                }
            }
        }
        let wrong = disagreements(&items);
        assert!(wrong.is_empty(), "{} of {} disagree:\n{}", wrong.len(), items.len(), wrong.join("\n"));
    }

    /// `F32`'s operators, and `F32` beside `F64`, give what Rust's `f32` (and `f32 as f64`) do.
    #[test]
    #[ignore = "slow: the full tier"]
    fn f32_agrees_with_rust() {
        let xs: Vec<f32> = vec![
            0.0, -0.0, 1.0, 0.1, 0.2, 0.3, 1.5, -2.75, 1.0 / 3.0, f32::MAX, f32::MIN_POSITIVE,
            f32::from_bits(1), f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 16777216.0, 3.4e38,
        ];
        let lit = |x: f32| format!("({})", f32_lit(x));
        let mut items: Vec<(String, String, String)> = Vec::new();
        for (i, &a) in xs.iter().enumerate() {
            items.push((format!("d{i}"), format!("{}.display", lit(a)), format!("{:?}", format!("{a}"))));
            items.push((format!("w{i}"), format!("{}.f64", lit(a)), float_lit(a as f64, "F64", "f64")));
            for (j, &b) in xs.iter().enumerate() {
                let ops: &[(&str, fn(f32, f32) -> f32)] =
                    &[("+", |a, b| a + b), ("*", |a, b| a * b), ("-", |a, b| a - b), ("/", |a, b| a / b)];
                for (k, (op, f)) in ops.iter().enumerate() {
                    items.push((format!("r{i}_{j}_{k}"), format!("{} {op} {}", lit(a), lit(b)), f32_lit(f(a, b))));
                }
                // an F32 beside an F64 is an F64, exactly
                items.push((
                    format!("m{i}_{j}"),
                    format!("{} + ({})", lit(a), float_lit(b as f64, "F64", "f64")),
                    float_lit(a as f64 + b as f64, "F64", "f64"),
                ));
            }
        }
        let wrong = disagreements(&items);
        assert!(wrong.is_empty(), "{} of {} disagree:\n{}", wrong.len(), items.len(), wrong.join("\n"));
    }

    /// An exact number's `f64` and `f32` (the prelude's `nearest`) are Rust's `as f64` and `as
    /// f32` of a whole number, and its `F64` beside an `F64` is Rust's `x * k` with `k` the
    /// constant the compiler rounds: the conversions the generated Rust uses.
    #[test]
    #[ignore = "slow: the full tier"]
    fn numbers_to_floats_agree_with_rust() {
        let mut ints: Vec<i64> = vec![0, 1, -1, 3, 1 << 53, (1 << 53) + 1, (1 << 53) + 3, i64::MAX, i64::MIN, 16777217, -16777217, 123456789012345678];
        let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..24 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            ints.push(s as i64 >> (s % 40));
        }
        let mut items: Vec<(String, String, String)> = Vec::new();
        for (i, n) in ints.iter().enumerate() {
            items.push((format!("a{i}"), format!("({n}).f64"), float_lit(*n as f64, "F64", "f64")));
            items.push((format!("b{i}"), format!("({n}).f32"), f32_lit(*n as f32)));
        }
        // fractions: the nearest, from the exact value (Rust: the literal, rounded once), and an
        // exact number beside an `F64` (two roundings, as Rust's `3.0 * 0.1`)
        for (i, (text, f)) in [("0.1", 0.1f64), ("1 / 3", 1.0 / 3.0), ("2.675", 2.675), ("0.00001", 1e-5), ("123456.789", 123456.789)]
            .iter()
            .enumerate()
        {
            items.push((format!("q{i}"), format!("({text}).f64"), float_lit(*f, "F64", "f64")));
            items.push((format!("k{i}"), format!("3f64 * ({text})"), float_lit(3.0 * f, "F64", "f64")));
        }
        let wrong = disagreements(&items);
        assert!(wrong.is_empty(), "{} of {} disagree:\n{}", wrong.len(), items.len(), wrong.join("\n"));
    }
}
}

/// The sized whole numbers agree with Rust's primitives (CLAUDE.md, "the Rust primitives";
/// OPEN_QUESTIONS 118): `Int32: a op b` as the prelude writes it (an exact answer, then
/// `Within`'s test) is what Rust's `i32::checked_op` gives, `None` where the answer leaves
/// the set; and so for every sized set whose `build.rust` names a primitive, and for `Bool`'s
/// `and`, `or` and `not` against Rust's `bool`. The evaluator works such numbers out with
/// Rust's `i128` (`ops.rs`, `arith_vals`), and the generated Rust with the primitive itself;
/// both rest on this.
mod sized_ints {
    use super::*;

    /// Each `[name, expression, what Rust gives]`, in programs of a few dozen statements.
    fn disagreements(items: &[(String, String, String)]) -> Vec<String> {
        let mut wrong = Vec::new();
        for chunk in items.chunks(60) {
            let src: String = chunk.iter().map(|(n, e, _)| format!("{n}: {e};\n")).collect();
            let p = program(&src);
            for (name, e, w) in chunk {
                let got = show(&p, name);
                if &got != w {
                    wrong.push(format!("{name}: {e} is {got}, Rust gives {w}"));
                }
            }
        }
        wrong
    }

    /// The values tried of a set from `lo` to `hi`: its ends and those next to them, 0, ±1,
    /// ±2 and a few between.
    fn samples(lo: i128, hi: i128) -> Vec<i128> {
        let mut xs = vec![lo, lo + 1, -2, -1, 0, 1, 2, 7, hi - 1, hi, hi / 3, lo / 5];
        xs.retain(|x| lo <= *x && *x <= hi);
        xs.sort();
        xs.dedup();
        xs
    }

    /// `a op b` narrowed to the set `name`: its value, or `"none"` where it leaves the set.
    fn items(name: &str, lo: i128, hi: i128) -> Vec<(String, String, String)> {
        let xs = samples(lo, hi);
        let mut out = Vec::new();
        for (i, &a) in xs.iter().enumerate() {
            for (j, &b) in xs.iter().enumerate() {
                for (k, op) in ["+", "-", "*", "%"].iter().enumerate() {
                    // (`%` by 0 has no answer in either; Rust's `checked_rem` says `None` for
                    // `MIN % -1`, whose remainder, 0, is in the set: the language's, and
                    // `wrapping_rem`'s)
                    let want = match *op {
                        "+" => a.checked_add(b),
                        "-" => a.checked_sub(b),
                        // (past `i128` is past every set here too)
                        "*" => a.checked_mul(b),
                        _ if b == 0 => continue,
                        _ => Some(a % b),
                    }
                    .filter(|v| lo <= *v && *v <= hi);
                    let want = match want {
                        Some(v) => v.to_string(),
                        None => "\"none\"".to_string(),
                    };
                    out.push((
                        format!("{}_{i}_{j}_{k}", name.to_lowercase()),
                        format!("match ({a}) {op} ({b}) {{ v: {name} => v, _ => \"none\" }}"),
                        want,
                    ));
                }
            }
        }
        out
    }

    #[test]
    fn the_sized_sets_agree_with_rusts_checked_operations() {
        // (the answer in `i128` filtered by the set's ends is what Rust's `checked_op` of the
        // primitive gives: checked here for each)
        assert_eq!(i32::MAX.checked_add(1), None);
        assert_eq!(i8::MIN.checked_mul(-1), None);
        assert_eq!(u8::MIN.checked_sub(1), None);
        let mut all = Vec::new();
        for (name, lo, hi) in [
            ("Int8", i8::MIN as i128, i8::MAX as i128),
            ("Int16", i16::MIN as i128, i16::MAX as i128),
            ("Int32", i32::MIN as i128, i32::MAX as i128),
            ("Int64", i64::MIN as i128, i64::MAX as i128),
            ("UInt8", 0, u8::MAX as i128),
            ("UInt16", 0, u16::MAX as i128),
            ("UInt32", 0, u32::MAX as i128),
            ("UInt64", 0, u64::MAX as i128),
        ] {
            all.extend(items(name, lo, hi));
        }
        // and the order, and `Bool`'s operators against Rust's `bool`
        for (i, (a, b)) in [(i32::MIN, -1), (-1, -1), (0, 5), (i32::MAX, i32::MIN)].into_iter().enumerate() {
            all.push((format!("o{i}"), format!("[({a}) < ({b}), ({a}) <= ({b}), ({a}) == ({b})]"), format!("[{}, {}, {}]", a < b, a <= b, a == b)));
        }
        for (i, (a, b)) in [(false, false), (false, true), (true, false), (true, true)].into_iter().enumerate() {
            all.push((format!("b{i}"), format!("[{a} and {b}, {a} or {b}, not {a}, {a} == {b}]"), format!("[{}, {}, {}, {}]", a && b, a || b, !a, a == b)));
        }
        let wrong = disagreements(&all);
        assert!(wrong.is_empty(), "{} of {} disagree:\n{}", wrong.len(), all.len(), wrong.join("\n"));
    }
}

/// The prelude's sets of numbers (`Within`, `Congruent`) and the compiler's canonical form of
/// sets of numbers (`numset.rs`) agree: what a type's own `both` and `either` give, worked out
/// from what the prelude writes, holds exactly the numbers the canonical form's `meet` and
/// `join` of the two sets hold. Tried on spans with closed, open and missing ends (overlapping,
/// touching, with gaps, empty meets) and on classes of remainders (holding one another, met by
/// the Chinese remainder theorem, sharing nothing).
mod number_sets {
    use super::*;
    use crate::book::numset::{NumSet, Step};
    use std::ops::Bound;

    /// An end as the prelude writes it and as a bound.
    fn end(e: Option<(i64, bool)>) -> (String, Bound<crate::value::Rat>) {
        let r = |k: i64| crate::value::Rat::from_integer(k.into());
        match e {
            None => ("None".into(), Bound::Unbounded),
            Some((k, false)) => (k.to_string(), Bound::Included(r(k))),
            Some((k, true)) => (format!("Excluded: {{ at: {k} }}"), Bound::Excluded(r(k))),
        }
    }

    /// The canonical form of a value the prelude's operators give: a `Within` or
    /// `Congruent`, a `Union` written by hand of such, or nothing.
    fn form(ev: &mut Ev, v: &V) -> NumSet {
        let sp = Span::call_site();
        if v.is_never() {
            return NumSet::empty();
        }
        if let Some(ns) = ev.number_form(v, sp).expect("a form") {
            return ns;
        }
        let alts = ev.get_field(v.clone(), "any_of", sp).expect("a union of sets");
        let mut acc = NumSet::empty();
        let mut i = 0;
        while let Ok(Some(a)) = ev.list_at(&alts, i, sp) {
            acc = acc.join(&form(ev, &a.read())).expect("one form");
            i += 1;
        }
        acc
    }

    fn agree(sets: &[(String, NumSet)]) {
        let mut src = String::new();
        for (i, (text, _)) in sets.iter().enumerate() {
            src.push_str(&format!("s{i}: {text};\n"));
        }
        let p = program(&src);
        let mut ev = p.into_ev();
        let sp = Span::call_site();
        let vals: Vec<V> = (0..sets.len()).map(|i| {
            let k = ev.by_name[&format!("s{i}")];
            ev.name_value(k).expect("a set")
        }).collect();
        let mut wrong = Vec::new();
        for i in 0..sets.len() {
            for j in 0..sets.len() {
                for (op, want) in [
                    ("both", sets[i].1.meet(&sets[j].1)),
                    ("either", sets[i].1.join(&sets[j].1)),
                ] {
                    let Some(want) = want else { continue };
                    // the type's own operator, as the prelude writes it (`None`: no answer, the
                    // pair is empty for `both`)
                    let got = match ev.own_answer(&vals[i], &vals[j], op, sp).expect("an answer") {
                        Some(v) => form(&mut ev, &v),
                        None => NumSet::empty(),
                    };
                    if got != want {
                        wrong.push(format!("`{}` {op} `{}`: the prelude gives {got:?}, the canonical form {want:?}", sets[i].0, sets[j].0));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} disagree:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn spans_agree_with_the_canonical_form() {
        let ends = [None, Some((0, false)), Some((0, true)), Some((3, false)), Some((3, true)), Some((5, false)), Some((9, true))];
        let mut sets = Vec::new();
        for lo in ends {
            for hi in ends {
                let (lt, lb) = end(lo);
                let (ht, hb) = end(hi);
                let ns = NumSet::interval(lb, hb);
                // a `Within` holds a number (an empty one is refused)
                if ns.is_empty() {
                    continue;
                }
                sets.push((format!("Within: {{ lo: {lt}, hi: {ht} }}"), ns));
            }
        }
        // every third span, so that the pairs stay few
        let sets: Vec<_> = sets.into_iter().enumerate().filter(|(i, _)| i % 3 == 0).map(|(_, s)| s).collect();
        agree(&sets);
    }

    #[test]
    fn classes_agree_with_the_canonical_form() {
        let r = |k: i64| crate::value::Rat::from_integer(k.into());
        let mut sets = Vec::new();
        for (m, rem) in [(1, 0), (2, 0), (2, 1), (3, 1), (4, 0), (4, 2), (6, 3), (5, 2), (10, 4)] {
            let ns = NumSet::new(vec![(Bound::Unbounded, Bound::Unbounded)], Step::Every { m: r(m), res: vec![r(rem)] });
            sets.push((format!("Congruent: {{ m: {m}, r: {rem} }}"), ns));
        }
        agree(&sets);
    }

    #[test]
    fn a_within_met_with_numbers_is_their_canonical_form() {
        // the fast form is used only where it holds what the prelude's `has` lets in
        let p = program("a: Int: Within: { lo: 0, hi: 255 };\nb: UInt8;\nc: Rational: Within: { lo: Excluded: { at: 0 }, hi: None };\nd: Int: Congruent: { m: 2, r: 1 };\ne: Int: (% 2 == 1 | % 2 == -1);\nf: Rational: > 0;\n");
        assert_eq!(p.type_of("a").unwrap(), p.type_of("b").unwrap());
        assert_eq!(p.type_of("c").unwrap(), p.type_of("f").unwrap());
        assert_eq!(p.type_of("d").unwrap(), p.type_of("e").unwrap());
        for (x, set, holds) in [("5", "Within: { lo: 0, hi: 9 }", true), ("0", "Within: { lo: Excluded: { at: 0 }, hi: 9 }", false), ("-3", "Congruent: { m: 4, r: 1 }", true), ("3", "Congruent: { m: 4, r: 1 }", false)] {
            let p = program(&format!("s: {set};\nr: {x} is s;\nt: s.has[{x}];\n"));
            assert_eq!(show(&p, "r"), holds.to_string(), "{x} is {set}");
            assert_eq!(show(&p, "t"), holds.to_string(), "{x} has {set}");
        }
    }
}

/// The library's tree read when the compiler was built (`LIBRARY_PACKED`, `build.rs`) is the
/// tree the parser gives its text now, node for node and place for place: packed again, the
/// parsed tree and the unpacked one are the bytes built in. Every place is where it was read
/// (line, column and the text written there), and none is on the text's first line (where
/// the unpacked text's `r#"` is).
#[test]
fn the_packed_library_is_the_library_read() {
    use graph_syntax::book::packed;
    use super::library::{LIBRARY_PACKED, LIBRARY_SOURCE};
    assert!(!LIBRARY_PACKED.is_empty(), "the library was not packed when the compiler was built");
    let parsed = graph_syntax::book::parse_program_str(LIBRARY_SOURCE).unwrap();
    assert!(packed::pack(&parsed, LIBRARY_SOURCE).unwrap() == LIBRARY_PACKED, "the library's text changed since it was packed, or the packer writes it otherwise");
    let unpacked = packed::unpack(LIBRARY_PACKED, LIBRARY_SOURCE).unwrap();
    assert!(packed::pack(&unpacked, LIBRARY_SOURCE).unwrap() == LIBRARY_PACKED);
    // (the trees' shapes, written with no places: the same)
    let plain = |p: &graph_syntax::book::Program| {
        let d = format!("{p:?}");
        let mut out = String::with_capacity(d.len());
        let mut rest = d.as_str();
        while let Some(at) = rest.find("bytes(") {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            rest = &rest[rest.find(')').unwrap() + 1..];
        }
        out.push_str(rest);
        out
    };
    assert!(plain(&parsed) == plain(&unpacked), "the unpacked tree is not the parsed one");
    // the text written at each statement's place
    let (a, b) = (&parsed.items, &unpacked.items);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x.span(), y.span());
        assert_eq!((x.start(), x.end()), (y.start(), y.end()));
        assert_eq!(x.source_text(), y.source_text());
    }
}
