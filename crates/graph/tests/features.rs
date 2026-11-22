//! Kept fields, sources, failures as values, lists walked with `for`, values that may be
//! missing, Rust functions, structs inside structs, formatting, and what reaches the user as
//! an error. Rewritten from the earlier notation test for test, keeping each test's intent;
//! where the book changed what a program means, the comment says so. A program the new pipeline does not build yet is kept, ignored, as the
//! text `graph!` is given, with the run-time checks it is meant to pass written beside
//! it.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod book_support;
use book_support::*;

/// What `graph!` makes of a program, as text.
fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string()
}

/// Asserts that `graph!` makes Rust items for `name` from `src`, with no error and no
/// note that it could not.
#[track_caller]
fn makes_rust(src: &str, name: &str) {
    let code = expand(src);
    assert!(!code.contains("compile_error"), "{code}");
    assert!(!code.contains(&format!("`{name}`: E-")), "{code}");
}

// ---------------------------------------------------------------- kept fields and events

/// Was `counter` with `Events` and `Kept`; now section 12's `counter`: a list input of what
/// happened since the last settle, and a kept field named in `next`.
const COUNTER: &str = "main: {
    clicks: [Int32 for _ in Finite],
    step:   Int32,
    count:  Int64,
    total:  count + clicks.len * step,
    next:   { count: (wrap & { n: total, into: Int64 }).value },
    big:    next.count > 5,
};";

#[test]
#[ignore = "OPEN_QUESTIONS #11: `total` is an `Int`, and whether `clicks` is reset after each settle; and #1 (`wrap`'s `into`)"]
fn events_and_kept_state() {
    makes_rust(COUNTER, "main");
    // Run: `Main::new(MainInputs { step: 2, count: 0 })`; two clicks then settle gives
    // count 4; the next settle has no clicks and keeps 4 with `big` false; one click of 7
    // makes `big` true and `count` 6.
}

mod kept {
    // a kept field without a list input: `total` is what `next.total` was at the settle
    // before (book_rust.rs has the same shape; here it carries a count of steps)
    graph::graph! {
        main: { step: Int32, count: Int64, grown: count + step,
                next: { count: Int64 & match grown { t & Int64 => t, _ => 0 } },
                big: next.count > 5 };
        export main;
    }
}

#[test]
fn kept_state_is_what_next_said() {
    let mut g = kept::Main::new(kept::MainInputs { step: 2, count: 0 });
    assert_eq!(g.settle().count(), 2);
    assert_eq!(g.settle().count(), 4);
    let s = g.settle();
    assert_eq!(s.count(), 6);
    assert!(s.big());
}

// ---------------------------------------------------------------- sources

/// Was a `Source` with `Pending`; now a source is a field with no fields known, read with
/// `get`, which gives `Missing` until Rust has provided the name (section 12).
#[test]
#[ignore = "OPEN_QUESTIONS #11: what set a value read from a source lies in"]
fn reading_the_world() {
    makes_rust(
        "view: { http: {}, page: Str, value: Int32 & match (get & { from: http, at: page }).value {
            Missing => -1,
            n & Int16 => n * 2,
            _ => -2,
        } };",
        "view",
    );
    // Run: -1 until `provide_http("a", 21)`, then 42; providing another name wakes nothing;
    // `set_page("b")` with "b" provided as 5 gives 10.
}

// ---------------------------------------------------------------- failures are values

/// Was `#[failure] tag TooBig` with an output of `Result<i64, TooBig>`. The book has no
/// failure tags: a failure is a plain tag, and an output that is a value or a tag is an
/// `enum` (section 12).
const LIMITED: &str = "tag TooBig;
limit: { x: Int32, value: match x { > 100 => TooBig, v => v } };
add_limited: { a: Int32, b: Int32, value: match (limit & { x: a }).value {
    TooBig => TooBig,
    la     => match (limit & { x: b }).value { TooBig => TooBig, lb => la + lb },
} };";

#[test]
fn a_match_passes_failures_up_while_compiling() {
    shows(
        &format!("{LIMITED}r: (add_limited & {{ a: 1, b: 2 }}).value;"),
        "r",
        "3",
    );
    shows(
        &format!("{LIMITED}r: (add_limited & {{ a: 1, b: 500 }}).value;"),
        "r",
        "TooBig",
    );
    shows(
        &format!("{LIMITED}r: (add_limited & {{ a: 500, b: 1 }}).value;"),
        "r",
        "TooBig",
    );
}

mod failures {
    graph::graph! {
        tag TooBig;
        limit: { x: Int32, value: match x { > 100 => TooBig, v => v } };
        add_limited: { a: Int32, b: Int32, value: match (limit & { x: a }).value {
            TooBig => TooBig,
            la     => match (limit & { x: b }).value { TooBig => TooBig, lb => la + lb },
        } };
        export add_limited;
    }
}

#[test]
fn a_match_passes_failures_up() {
    use failures::*;
    // an output that is a value or a tag is an `enum` (section 12)
    let mut g = AddLimited::new(AddLimitedInputs { a: 1, b: 2 });
    assert_eq!(*g.settle().value(), AddLimitedValue::Value(3));
    g.set_b(500);
    assert_eq!(*g.settle().value(), AddLimitedValue::TooBig);
    g.set_a(500);
    g.set_b(1);
    assert_eq!(*g.settle().value(), AddLimitedValue::TooBig);
}

// ---------------------------------------------------------------- lists walked with `for`

/// Was `map`, `filter`, `fold` and `len` from the library; now `for` (section 7), and the
/// fields `.sum` and `.len` of a list (section 10).
const STATS: &str = "stats: { xs: [Int16 for _ in Finite], k: Int16,
    scaled: [x * k for x in xs],
    big:    [x for x & > 10 in scaled],
    total:  big.sum,
    count:  big.len,
};";

#[test]
fn collections_while_compiling() {
    let src = format!("{STATS}s: stats & {{ xs: [1, 5, 20], k: 3 }};");
    shows(&src, "s.scaled", "[3, 15, 60]");
    shows(&src, "s.total", "75");
    shows(&src, "s.count", "2");
}

mod stats {
    graph::graph! {
        stats: { xs: [Int16 for _ in Finite], k: Int16,
            scaled: [x * k for x in xs],
            big:    [x for x & > 10 in scaled],
            total:  big.sum,
            count:  big.len,
        };
        export stats;
    }
}

#[test]
fn collections() {
    use stats::*;
    let mut g = Stats::new(StatsInputs {
        xs: vec![1, 5, 20].into(),
        k: 3,
    });
    {
        let s = g.settle();
        assert_eq!(s.scaled().as_slice(), [3, 15, 60]);
        assert_eq!(s.total(), 75);
        assert_eq!(s.count(), 2);
    }
    g.set_xs(vec![1, 5, 20, 4]);
    assert_eq!(g.settle().total(), 87);
}

#[test]
fn a_loop_is_a_plain_loop() {
    // nothing here recurses: each `for` is a loop over the list, with no memo of instances
    let out = expand(
        "stats: { xs: [Int16 for _ in Finite], k: Int16, scaled: [x * k for x in xs], big: [x for x & > 10 in scaled], total: big.sum, count: big.len };\nexport stats;",
    );
    assert!(out.contains("pub struct Stats "), "{out}");
    for bad in ["TemplateMemo", "mix (", "__id_"] {
        assert!(!out.contains(bad), "{bad}: {out}");
    }
}

// ---------------------------------------------------------------- values that may be missing

/// Was `Optional` and `Some`; now `Int32 | None` (section 10), whose Rust form is
/// `Option<i32>` (section 12).
const SUCC: &str = "succ: { o: Int32 | None, value: Int64 & match o { None => 0, v => v + 1 } };";

#[test]
fn options_while_compiling() {
    shows(&format!("{SUCC}r: (succ & {{ o: 4 }}).value;"), "r", "5");
    shows(&format!("{SUCC}r: (succ & {{ o: None }}).value;"), "r", "0");
}

mod options {
    graph::graph! {
        succ: { o: Int32 | None, value: Int64 & match o { None => 0, v => v + 1 } };
        export succ;
    }
}

#[test]
fn options() {
    makes_rust(SUCC, "succ");
    // `Int32 | None` is an `Option<i32>` (section 12)
    let mut g = options::Succ::new(options::SuccInputs { o: Some(4) });
    assert_eq!(g.settle().value(), 5);
    g.set_o(None);
    assert_eq!(g.settle().value(), 0);
}

#[test]
fn a_match_must_cover_every_value() {
    // was E-NONEXHAUSTIVE; the arms must cover everything the value could be (section 5)
    does_not_build("f: { o: Int32 | None, value: match o { v & Int32 => v } };");
}

#[test]
fn a_match_that_says_never_has_no_value_for_the_rest() {
    let src = "f: { o: Int32 | None, value: match o { v & Int32 => v, _ => never } };";
    builds(src);
    shows(&format!("{src} r: (f & {{ o: 4 }}).value;"), "r", "4");
    fails(&format!("{src} r: (f & {{ o: None }}).value;"), "r");
}

// ---------------------------------------------------------------- a units conversion that compiles to one multiplication

/// Was spec 18.3 with `NonZero` and `Keyword`; now a tag for the dimension and the
/// condition `from.dim == u.dim` (section 3).
const KM_TO_M: &str = "tag Length;
Unit: { scale: Rational & > 0, dim: Length };
Quantity: { value: Float64, unit: Unit };
km: Unit & { scale: 1000, dim: Length };
m:  Unit & { scale: 1, dim: Length };
to: { q: Quantity, u: Unit,
      from: q.unit,
      from.dim == u.dim: true,
      factor: from.scale / u.scale,
      value: Quantity & { value: q.value * factor, unit: u } };
km_to_m: { d: Float64, value: (to & { q: Quantity & { value: d, unit: km }, u: m }).value.value };
export km_to_m;";

#[test]
fn s18_3_generated_code_is_one_multiplication() {
    let out = expand(KM_TO_M);
    let start = out.find("pub struct KmToM ").expect(&out);
    let code = &out[start..out.find("mod __graph_navigation").unwrap_or(out.len())];
    assert!(code.contains("* 1000.0"), "{code}");
    assert!(
        !code.contains("Quantity") && !code.contains("Unit"),
        "no unit or quantity remains: {code}"
    );
    // the struct itself, its settle and its outputs: one multiplication where the value is
    // worked out (in `new` and in the setter: one operation is written where it is used)
    let code = &code[..code.find("# [cfg (rust_analyzer)]").unwrap_or(code.len())];
    assert_eq!(code.matches(" * ").count(), 2, "{code}");
    assert_eq!(code.matches(" * 1000.0").count(), 2, "{code}");
}

#[test]
fn errors_reach_the_user_as_compile_errors() {
    // an output said to be an Int32 that may not be one: Rust's inputs are tested where they
    // are given (rule 4), and `new` returns a `Result`
    let out = expand("f: { a: Int32, b: Int32, value: Int32 & a + b };\nexport f;");
    assert!(out.contains("Result < Self , Mismatch >"), "{out}");
    // was E-UNBOUNDED: an `Int` with no size the compiler can show has no Rust form
    let out = expand("f: { x: Int32, value: x * x * x * x * x };\nexport f;");
    assert!(out.contains("`f`: E-UNBOUNDED"), "{out}");
    // a program that does not build is a compile error
    let out = expand("f: { x: Int32, value: x.colour };");
    assert!(
        out.contains("compile_error") && out.contains("E-NO-FIELD"),
        "{out}"
    );
}

// ---------------------------------------------------------------- maps and ranges

/// Was `Map`, `map_values`, `fold_entries`, `range`, `keys`, `slice`, `dissoc` and `get`;
/// now a map made with a `for` in braces (section 7), `.keys`, a range, a part of a list,
/// and `get` (section 10). `dissoc` has no counterpart in the book.
const SUMMARY: &str = "summary: { prices: { apple: Int32, pear: Int32 }, n: UInt8, extra: Str,
    doubled: { [k, p * 2] for [k, p] in prices.fields },
    total:   [v for [_, v] in doubled.fields].sum,
    names:   [k for [k, _] in prices.fields],
};";

#[test]
fn maps_and_ranges_while_compiling() {
    let src = format!(
        "{SUMMARY}s: summary & {{ prices: {{ apple: 1, pear: 5 }}, n: 5, extra: \"pear\" }};"
    );
    shows(&src, "s.total", "12");
    shows(&src, "s.names", "[\"apple\", \"pear\"]");
    let get = |at: &str| {
        format!("prices: {{ apple: 1, pear: 5 }};\nfound: (get & {{ from: prices, at: \"{at}\" }}).value;")
    };
    shows(&get("pear"), "found", "5");
    shows(&get("zz"), "found", "Missing");
}

#[test]
fn get_with_a_name_given_later() {
    shows(
        "s: { prices: { apple: Int32, pear: Int32 }, extra: Str, found: (get & { from: prices, at: extra }).value };\n\
         r: (s & { prices: { apple: 1, pear: 5 }, extra: \"pear\" }).found;",
        "r",
        "5",
    );
}

#[test]
fn ranges_and_parts_while_compiling() {
    let src = "n: 5;\nidx: 0..n;\nfirsts: match idx.len { < 2 => idx, _ => idx[..2] };\n";
    shows(src, "firsts", "[0, 1]");
}

#[test]
fn ranges_of_a_length_given_later() {
    shows(
        "s: { n: UInt8, idx: 0..n };\nr: (s & { n: 3 }).idx;",
        "r",
        "[0, 1, 2]",
    );
}

#[test]
#[ignore = "not built: maps whose names arrive from Rust, and ranges of a length that arrives from Rust, given to Rust"]
fn run_time_maps_and_ranges() {
    makes_rust(
        "summary: { pairs: [[Str, Int32] for _ in Finite], n: UInt8, extra: Str,
            prices: { [k, v] for [k, v] in pairs },
            idx: 0..n,
            found: match prices { NotUnique => -1, m => match (get & { from: m, at: extra }).value { Missing => -1, v => v } },
        };",
        "summary",
    );
    // Run: pairs [("a", 1), ("b", 5)], n 5, extra "b": idx [0, 1, 2, 3, 4], found 5; with no
    // pairs and extra "zz", found -1.
}

// ---------------------------------------------------------------- inputs tested at the door

/// Was `Events` of `Level`; now a list input whose members must be `Level`s.
mod levels {
    graph::graph! {
        Level: Int32 & >= 0;
        sum: { levels: [Level for _ in Finite], value: levels.sum };
        export sum;
    }
}

#[test]
fn events_are_tested_at_the_door() {
    // was `Events` of `Level`; now a list input whose members are tested when it is given
    assert!(levels::Sum::new(levels::SumInputs {
        levels: vec![-1].into()
    })
    .is_err());
    let mut g = levels::Sum::new(levels::SumInputs {
        levels: vec![4, 5].into(),
    })
    .unwrap();
    assert_eq!(g.settle().value(), 9);
}

// ---------------------------------------------------------------- any graph through the trait

mod generic {
    use graph::Graph;
    graph::graph! {
        area: { a: Float64, b: Float64, value: a * b };
        export area;
    }
    /// Any graph can be driven through the trait.
    fn once<G: Graph>(inputs: G::Inputs) -> G::Outputs
    where
        G::InputError: std::fmt::Debug,
        G::Trap: std::fmt::Debug,
    {
        G::eval(inputs).unwrap()
    }
    #[test]
    fn graphs_implement_a_trait() {
        assert_eq!(once::<Area>(AreaInputs { a: 2.0, b: 3.0 }).value, 6.0);
        // this graph cannot trap and its inputs cannot be refused: no Result anywhere
        let mut g = Area::new(AreaInputs { a: 1.0, b: 1.0 });
        let v: f64 = g.settle().value();
        assert_eq!(v, 1.0);
    }
}

// ---------------------------------------------------------------- structs inside structs

/// Was `{ a: a, b: b, ..sum }.is` with `wrap`. In the book `{ a: a }` inside braces is a
/// field that is itself (section 3), so the outer fields have other names:
/// `(sum & { a: x, b: y }).value`.
const TWICE: &str = "sum: { a: Int16, b: Int16, value: a + b };
twice: { x: Int16, y: Int16, s: (sum & { a: x, b: y }).value, value: Int64 & s * 2 };";

#[test]
fn a_struct_is_used_inside_another_while_compiling() {
    shows(
        &format!("{TWICE}r: (twice & {{ x: 1, y: 2 }}).value;"),
        "r",
        "6",
    );
}

mod twice {
    graph::graph! {
        sum: { a: Int16, b: Int16, value: a + b };
        twice: { x: Int16, y: Int16, s: (sum & { a: x, b: y }).value, value: Int64 & s * 2 };
        export twice;
    }
}

#[test]
fn a_struct_is_used_inside_another_at_run_time() {
    use twice::*;
    assert_eq!(Twice::new(TwiceInputs { x: 1, y: 2 }).settle().value(), 6);
}

// ---------------------------------------------------------------- lists: rest patterns, member tests, lengths

/// Was `[..Int32]`, `ok & [..Level]`, `map`, `push` and `ys.0`; now `[Int32 for _ in
/// Finite]`, `ok & [Level for _ in Finite]`, `for` and `ys[0]`. `push` added a member at the
/// end; in the book `..` is always the rest at the end, so the member is added at the front:
/// `[0, ..ys]`.
const VECTORS: &str = "Level: Int32 & >= 0;
tail_levels: { xs: [Int32 for _ in Finite], value: match xs {
    []              => -1,
    [first, ..rest] => match rest { ok & [Level for _ in Finite] => ok.len + first, _ => -2 },
} };
ends: { xs: [Int32 for _ in Finite],
    ys: [x + 1 for x in xs],
    zs: [0, ..ys],
    value: match xs.len { > 0 => ys[0] + zs[1], _ => 0 },
};";

#[test]
fn taking_apart_a_list_input() {
    let src = "g: { xs: [Int32 for _ in Finite], value: match xs { [] => -1, [first, ..rest] => first + rest.len } };\n";
    shows(
        &format!("{src}r: (g & {{ xs: [5, 6, 7] }}).value;"),
        "r",
        "7",
    );
    shows(&format!("{src}r: (g & {{ xs: [] }}).value;"), "r", "-1");
}

#[test]
#[ignore = "not built: whether a list not known when compiling is in a narrower set of lists (`ok & [Level for _ in Finite]`), member by member as the program runs"]
fn rest_patterns_and_member_tests_while_compiling() {
    let t = |xs: &str, v: &str| {
        shows(
            &format!("{VECTORS}r: (tail_levels & {{ xs: {xs} }}).value;"),
            "r",
            v,
        )
    };
    t("[]", "-1");
    t("[10, 1, 2, 3]", "13");
    t("[10, 1, -2, 3]", "-2");
}

#[test]
#[ignore = "not built: a member of a list not known when compiling, read by position (`ys[0]` after `match xs.len { > 0 => … }`)"]
fn lengths_while_compiling() {
    shows(
        &format!("{VECTORS}r: (ends & {{ xs: [5, 6] }}).value;"),
        "r",
        "12",
    );
    shows(
        &format!("{VECTORS}r: (ends & {{ xs: [5] }}).value;"),
        "r",
        "12",
    );
    shows(
        &format!("{VECTORS}r: (ends & {{ xs: [] }}).value;"),
        "r",
        "0",
    );
}

#[test]
#[ignore = "not built: a `match` on the shape of a list input, given to Rust"]
fn rest_patterns_and_element_tests() {
    makes_rust(VECTORS, "tail_levels");
    // Run: [] gives -1, [10, 1, 2, 3] gives 13, [10, 1, -2, 3] gives -2;
    // `Count::new` with members [1, -1] of `[Level for _ in Finite]` is refused.
}

// ---------------------------------------------------------------- sources read from inside a `for`

#[test]
#[ignore = "OPEN_QUESTIONS #11: what set a value read from a source lies in"]
fn a_mapped_function_reads_a_source() {
    makes_rust(
        "Price: Int32 & >= 0;
        basket: { prices: {}, skus: [Str for _ in Finite],
            each: [match (get & { from: prices, at: sku }).value { Missing => 0, p & Price => p, _ => 0 } for sku in skus],
            value: each.sum,
        };",
        "basket",
    );
    // Run: 0 until both prices are provided; providing "a" as -5 is refused; 5 and 7 give
    // 12; taking "a" back gives 7.
}

// ---------------------------------------------------------------- Rust functions, and types in any order

pub fn first_n(n: i32) -> graph::graph_std::VecList<i32> {
    (0..n).collect::<Vec<_>>().into()
}

mod rust_functions_and_types {
    graph::graph! {
        B: { a: A };
        A: { v: Int32 };  // defined after its use
        inner: { b: B, value: b.a.v };
        export A;
        export B;
        export inner;
    }
}

#[test]
fn types_come_in_any_order() {
    use rust_functions_and_types::*;
    let mut g = Inner::new(InnerInputs {
        b: B { a: A { v: 9 } },
    });
    assert_eq!(g.settle().value(), 9);
}

mod rust_functions {
    graph::graph! {
        extern first_n: fn (Int32) => [Int32 for _ in Finite] = crate::first_n;
        count: { k: Int32, value: (first_n & { of: [k] }).value.len };
        export count;
    }
}

#[test]
fn rust_functions_are_used() {
    let mut g = rust_functions::Count::new(rust_functions::CountInputs { k: 4 });
    assert_eq!(g.settle().value(), 4);
}

// ---------------------------------------------------------------- structs given structs

/// Was `twice: { f: _, x: _, … }`, checked where it is used. In the book a field of `_`
/// is not known to have any field, so `f.value` does not build: the struct given is
/// described with an interface (section 4).
const BUMP: &str = "Step1: { y: Int32, value: Int32 };
twice: { f: Step1, x: Int32, value: (f & { y: (f & { y: x }).value }).value };
bump: { n: Int32, value: (twice & { f: { y: Int32, value: Int32 & match y { m & < 100 => m + 1, m => m } }, x: n }).value };";

#[test]
fn a_struct_of_any_shape_cannot_be_read() {
    does_not_build("twice: { f: _, x: _, value: (f & { y: (f & { y: x }).value }).value };");
}

#[test]
fn structs_over_structs() {
    shows(&format!("{BUMP}r: (bump & {{ n: 5 }}).value;"), "r", "7");
}

// ---------------------------------------------------------------- formatting

/// Was `{ of: […], ..format }.is`; now `(format & { text, with }).value` (section 10).
#[test]
fn format_is_a_library_struct() {
    shows(
        "t: (format & { text: \"{}-{:>4}|{:.3}|{{{1}}}|{:05}\", with: [\"a\", 12, 5 / 18, 7] }).value;",
        "t",
        &format!("{:?}", format!("{}-{:>4}|0.278|{{{1}}}|{:05}", "a", 12, 7)),
    );
}

#[test]
#[ignore = "not built: `format`'s sign with zero padding (`{:+05}` of 7 is `+0007` in Rust)"]
fn format_sign_and_zero_padding() {
    shows(
        "t: (format & { text: \"{:+05}\", with: [7] }).value;",
        "t",
        "\"+0007\"",
    );
}

#[test]
fn format_at_run_time() {
    makes_rust(
        "report: { name: Str, n: Int32, x: Float64, ok: Bool,
            line:  (format & { text: \"{} has {:03} items at {:.2} ({}), {}\", with: [name, n, x, \"each\", ok] }).value,
            plain: (format & { text: \"{} {}\", with: [x, 1.5] }).value,
            again: (format & { text: \"{0}{0}\", with: [n] }).value,
        };",
        "report",
    );
    // Run: name "box", n 7, x 2.0, ok true gives "box has 007 items at 2.00 (each), true",
    // "2 1.5" and "77".
}

#[test]
fn a_wrong_format_does_not_build() {
    let bad = |src: &str| does_not_build(src);
    bad("t: (format & { text: \"{} {}\", with: [1] }).value;");
    bad("v: [1, 2];\nt: (format & { text: \"{}\", with: [v] }).value;");
}

#[test]
#[ignore = "not built: `format` refusing a value its text does not use, as Rust's `format!` does"]
fn format_with_a_value_too_many() {
    does_not_build("t: (format & { text: \"{}\", with: [1, 2] }).value;");
}

#[test]
#[ignore = "unclear: section 10 gives `{}`, `{:?}`, width, alignment and precision; whether other Rust forms such as `{:x}` are refused"]
fn format_hex_is_refused() {
    does_not_build("t: (format & { text: \"{:x}\", with: [1] }).value;");
}

#[test]
#[ignore = "unclear: whether `{}` of an exact number that is not whole (`1 / 3`) is refused (section 10 says `{}` is for text, numbers and Bools)"]
fn format_of_a_third() {
    does_not_build("t: (format & { text: \"{}\", with: [1 / 3] }).value;");
}

// ---------------------------------------------------------------- go-to-definition

/// Editors resolve a name through the identifier in the expansion that carries its span,
/// so what is generated must be spanned at the source that declares or uses it.
#[test]
fn generated_names_point_into_the_source() {
    use proc_macro2::{TokenStream, TokenTree};
    fn lines(ts: TokenStream, name: &str, out: &mut Vec<usize>) {
        for t in ts {
            match t {
                TokenTree::Group(g) => lines(g.stream(), name, out),
                TokenTree::Ident(i) if i == name => out.push(i.span().start().line),
                _ => {}
            }
        }
    }
    let src =
        "P: { alpha: Int32, beta: Int32 };\nf: { p: P,\n twice: Int64 & p.alpha * 2 };\nexport f;";
    let out = graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().unwrap()).relative_to(None),
        graph_codegen::Tooling::With,
    );
    let at = |name: &str| {
        let mut v = Vec::new();
        lines(out.clone(), name, &mut v);
        v.sort();
        v.dedup();
        v
    };
    assert_eq!(at("alpha").first(), Some(&1), "the field at its definition");
    assert!(
        at("twice").contains(&3),
        "an output at the field that names it: {:?}",
        at("twice")
    );
    assert!(
        at("set_p").contains(&2),
        "a setter at its input: {:?}",
        at("set_p")
    );
}
