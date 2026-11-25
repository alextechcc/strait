//! Each program's generated Rust against its hand-written target
//! (`crates/graph-codegen/tests/targets/`): lines of code (not blank, not comments; for a
//! target, everything before its scenarios) within a ceiling of the target's, and none of
//! the patterns that do no work.
//!
//! The ceilings are where the generator is today; each is lowered as the generator comes
//! closer to its target (the aim is about 1.2).

use std::path::Path;

fn expand(src: &str, dir: Option<&Path>) -> String {
    let (src, dir) = (src.to_string(), dir.map(Path::to_path_buf));
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::expand(
                graph_compiler::Source::tokens(ts).relative_to(dir),
                graph_codegen::Tooling::Without,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap();
    let ts: proc_macro2::TokenStream = out.parse().unwrap();
    prettyplease::unparse(&syn::parse2::<syn::File>(ts).expect("Rust"))
}

fn lines(code: &str) -> usize {
    // (a doc of several lines is a `/** … */` block as `prettyplease` writes it: a comment)
    let mut in_block = false;
    code.lines()
        .map(str::trim)
        .filter(|l| {
            if in_block {
                in_block = !l.contains("*/");
                return false;
            }
            if l.starts_with("/*") {
                in_block = !l.contains("*/");
                return false;
            }
            !l.is_empty() && !l.starts_with("//")
        })
        .count()
}

fn target(name: &str) -> usize {
    let path = format!(
        "{}/../graph-codegen/tests/targets/{name}.rs",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect(&path);
    let code = match text.find("the scenarios") {
        Some(i) => &text[..i],
        None => &text[..],
    };
    lines(code)
}

fn example(dir: &str, file: &str) -> String {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../graph/examples")
        .join(dir);
    let src = std::fs::read_to_string(d.join(file)).unwrap();
    expand(&src, Some(&d))
}

const STEP: &str = r#"
Inc:  { kind: "inc", x: Int32, result: x + 1 };
Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
Step: Inc | Dbl;
run:  { step: Step, out: step.result };
export run;
export Step;
"#;

const SCALE_ACC: &str = r#"
scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
acc:   { step: Int32, total: Int64, grown: total + step,
         next: { total: Int64: match grown { t: Int64 => t, _ => 0 } },
         big: next.total > 5 };
export scale;
export acc;
"#;

const CLAMP: &str = r#"
clamp: { n: Int32, value: Int8: n };
room:  { w: Int32, h: Int32, left: w % h };
s:     { n: Int32, n > 0: true, small: Int8: n };
clamped: { n: Int32, value: Int8: match n { m: Int8 => m, > 127 => 127, _ => -128 } };
export clamp; export room; export s; export clamped;
"#;

/// Patterns of code that does no work: an always-true guard, a slot read back out of an
/// `Option` it is always in, a memo of template instances with nothing recursive, hashing of
/// values, and a value cloned whole to read one field.
const FORBIDDEN: &[&str] = &[
    "if true",
    "slot evaluated",
    "TemplateMemo",
    "__id_",
    "mix(",
    "clone().0",
    "clone().1",
    // a refusal is a named constant, not a `Refusal` made where it is returned
    "Err(Refusal::new(",
    "Err(::graph_runtime::Refusal::new(",
    // a range test is a range pattern
    "(i8::MIN as i32) <=",
    // a set the program names and exports has a Rust item: its alias
    "has no Rust item of its own",
    // a struct's items are in a module of its own, not a `const _` block; with nothing to
    // hide, no `#[allow]`; the expansion's diagnostics are not an item of the crate
    "const _: () = {",
    "#[allow(",
    "__graph_notes",
    // no parameter is a `&String` where a `&str` would do, no prelude item is imported, and a
    // type with no arguments is not written as `<T>::`
    "use ::core::result::Result",
    // no module needs the invocation's items: a type one struct needs is in its module
    "use super::",
    // the expansion's own locals have plain names
    "let __",
    "for __",
    "(__",
    // a text is written with `write!`, a door test's `fn` is named for what it tests, a
    // long path the module uses is written short
    "write_fmt",
    "fn condition",
    "::graph_std::text::CharMap(",
    "use ::core::option::Option",
    "<Events>::",
    // the view's getters take it by value (it is a `Copy` borrow)
    "(&self) -> &str",
    // a literal beside a typed operand has no suffix
    "f64 *",
    "2f64",
];

/// Patterns compared without spaces that no target has: a parenthesised `if`, `match` or
/// cast as a whole value, `else { if`, a getter that takes the view by reference.
const FORBIDDEN_SQUEEZED: &[&str] = &[
    "=(if",
    "=(match",
    "{(match",
    "{(if",
    "asi8)",
    "else{if",
    "(&self)->&'a",
    "(&self)->&str",
];

/// What every target has and the generated code must have too (compared without spaces):
/// `Clone, Copy` on the settled view, `#[must_use]` on `to_outputs`.
const EVERYWHERE: &[&str] = &["#[derive(Clone,Copy)]pubstruct", "#[must_use]"];

/// Whether the code has this, compared without spaces (`prettyplease` spaces the tokens of a
/// macro's arguments as it likes).
fn has(code: &str, want: &str) -> bool {
    let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    squeeze(code).contains(&squeeze(want))
}

/// The code is within `ceiling` times its target's lines and has none of the patterns that
/// do no work, and each of `wanted` is in it: what the target has that the generator must
/// keep writing.
fn check_with(name: &str, code: &str, ceiling: f64, wanted: &[&str]) {
    check_code(name, code, ceiling, &[EVERYWHERE, wanted].concat());
}

/// The same, with only `wanted` asked for (a program with no struct Rust runs).
fn check_code(name: &str, code: &str, ceiling: f64, wanted: &[&str]) {
    for bad in FORBIDDEN {
        assert!(!code.contains(bad), "{name}: `{bad}` in\n{code}");
    }
    for bad in FORBIDDEN_SQUEEZED {
        assert!(!has(code, bad), "{name}: `{bad}` in\n{code}");
    }
    // helpers have plain names inside their struct's module: no item is `__`-named
    for line in code.lines() {
        let l = line.trim_start();
        for kw in ["fn __", "const __", "struct __", "mod __", "static __"] {
            assert!(!l.contains(kw), "{name}: `{kw}` in `{l}`");
        }
    }
    for want in wanted {
        assert!(has(code, want), "{name}: no `{want}` in\n{code}");
    }
    let (got, want) = (lines(code), target(name));
    let ratio = got as f64 / want as f64;
    eprintln!("{name}: generated {got} lines, target {want}: {ratio:.2}");
    assert!(
        ratio <= ceiling,
        "{name}: {got} lines against {want} ({ratio:.2} > {ceiling})"
    );
}

#[test]
fn pace_against_its_target() {
    check_with(
        "pace",
        &example("units_book", "pace.graph"),
        PACE,
        &[
            "#[derive(Clone, Copy, Debug, PartialEq, Default)] pub struct PaceInputs",
            "#[derive(Clone, Debug)] pub struct Pace",
            "#[must_use] pub const fn new",
            // the struct's items in its module, re-exported
            "pub use pace::*; mod pace {",
            // the view's getters take the view by value; no lifetime where none is returned
            // (a struct output is lent: the view's lifetime is named)
            "impl<'a> PaceSettled<'a> {",
            "pub const fn speed(self) -> &'a Quantity",
            // several inputs at once, each given to its setter
            "pub fn update(&mut self, f: impl FnOnce(&mut PaceInputs)) {",
            "pub const fn to_inputs(&self) -> PaceInputs",
            "pub const fn to_outputs(self) -> PaceOutputs",
            "pub const fn new(inputs: PaceInputs) -> Self",
            "The outputs of the last settle.",
        ],
    );
}

#[test]
fn step_run_against_its_target() {
    check_with(
        "step_run",
        &expand(STEP, None),
        STEP_RUN,
        &[
            // a known field is a constant of its alternative, a computed one a `const fn`
            "pub const KIND: &'static str = \"inc\";",
            "pub const KIND: &'static str = \"dbl\";",
            "pub const fn result(self) -> i64",
            // the choice's fields match and delegate; the struct reads them
            "pub const fn kind(self) -> &'static str",
            "Step::Inc(_) => Inc::KIND",
            "Step::Inc(s) => s.result()",
            "step.result()",
            // a one-call value is written where it is worked out, with no rebinding
            "self.next_out = v.result();",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct RunInputs",
        ],
    );
}

#[test]
fn monitor_against_its_target() {
    check_with(
        "monitor",
        &example("sensor", "sensor.graph"),
        MONITOR,
        &[
            // the program's names for its pools, their sizes named constants
            "pub type Window = graph_std::PoolVec<u16, WINDOW_LEN>;",
            "pub const WINDOW_LEN: usize = 8;",
            "pub type Events = graph_std::PoolVec<Event, EVENTS_LEN>;",
            "pub samples: Window",
            // the bound the `u32` sum relies on, checked when compiling
            "const _: () = assert!(WINDOW_LEN as u64 * u16::MAX as u64 <= u32::MAX as u64);",
            // the known event lists built when compiling
            "const { Events::new() }",
            "const { Events::from_array([",
            // a type only the struct needs is in the struct's module, beside it (so `graph!`
            // works inside a function body too), its paths short
            "pub use monitor::*; mod monitor { use ::core::convert::Infallible; use ::std::borrow::Cow;",
            "pub struct Event { pub level: Cow<'static, str>,",
            // literals as Rust spells them, the program's order, format arguments inline
            "0.000_807_355_957_031_25",
            // a known value the program names is a constant of that name
            "const LIMIT: f64 = 80.0;",
            "avg > LIMIT",
            // a lossless conversion outside `const` is `from`; no type a call already says
            "f64::from(samples.as_slice().iter().copied().map(u32::from).sum::<u32>())",
            "let sensor_count = sensor_count(&samples);",
            "\"pressure {avg:.1} kPa is above 80 kPa\"",
            "} else if !alarm && kept_alarm {",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct EventLook",
        ],
    );
}

#[test]
fn card_against_its_target() {
    check_with(
        "card",
        &example("components", "card.graph"),
        CARD,
        &[
            // every element, attribute and class of the components is in the one text
            "<h2 class=\\\"card-title\\\">Profile</h2>",
            "<button class=\\\"btn btn-primary btn-sm\\\" hx-post=\\\"/message\\\" hx-swap=\\\"none\\\">Message</button>",
            // the name escaped as it is written, in one pass; a number written as it is
            "CharMap(name, REPLACEMENTS), unread,",
            // a class that arrives is a choice of two known texts
            "{ \"badge badge-success\" } else { \"badge badge-ghost\" }",
            // a set narrower than its Rust type is a type of its own
            "pub struct Unread(i32);",
            "pub const fn view(self) -> &'a str",
        ],
    );
}

#[test]
fn page_against_its_target() {
    check_with(
        "page",
        &example("reactive_page", "page.graph"),
        PAGE,
        &[
            "#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)] pub struct PageInputs",
            // a borrowed output borrows from the struct, so it outlives the view
            "impl<'a> PageSettled<'a> {",
            "pub const fn view(self) -> &'a str",
            // `write!` into the buffer; the escape table written once
            "use ::core::fmt::Write as _;",
            "let _ = write!(out, \"<main>{top}<div class=\\\"body\\\">{side}{talk}</div></main>\");",
            "const REPLACEMENTS: &[(char, &str)] = &[",
            "CharMap(found_selected.unwrap_or(selected), REPLACEMENTS)",
            // each comment written straight into the list's buffer, by a `fn` named for the
            // component it shows
            "fn comment_into(",
            "comment_into(&mut text, x,",
            // a value that becomes a field named as the field; no type the call already says
            "let side = side(&self.selected, found_selected);",
            "self.side = side;",
            // a loop over a slice is over the slice; a map refused for a repeated id gives its
            // memory back; one block for a `fn`'s body
            "for x in items {",
            "return HashMap::new();",
            "-> HashMap<String, String> { let pairs =",
        ],
    );
}

#[test]
fn scale_counter_against_its_target() {
    check_with(
        "scale_counter",
        &expand(SCALE_ACC, None),
        SCALE_COUNTER,
        &[
            "#[derive(Clone, Copy, Debug, PartialEq, Default)] pub struct ScaleInputs",
            // a one-operation value is written where it is worked out
            "pub const fn set_a(&mut self, v: f64) { self.a = v; self.next_double = v * 2.0; }",
            // the literal the program writes, on its side
            "total > 5",
            // the program's pattern name; `&&` inside `||` shown
            "Some(t) => t,",
            "self.stale || (self.carry && self.total != self.kept_total)",
        ],
    );
}

#[test]
fn clamp_against_its_target() {
    check_with(
        "clamp",
        &expand(CLAMP, None),
        CLAMP_CEILING,
        &[
            // refusals named for what fails, written once
            "pub const VALUE_NOT_INT8: Refusal = Refusal::new(\"clamp\", \"n\",",
            "pub const LEFT_EMPTY: Refusal",
            "pub const SMALL_NOT_INT8: Refusal",
            "pub const N_NOT_POSITIVE: Refusal",
            "return Err(Self::VALUE_NOT_INT8);",
            // a fallible `fn` says what it returns
            "/// # Errors",
            "/// [`Self::LEFT_EMPTY`] when `h != 0` does not hold; the struct keeps the old `h`.",
            "pub const fn new(inputs: ClampInputs) -> Result<Self, Refusal>",
            // the conditions tested on the inputs `update` leaves, then each given
            // (one input tested: its setter first, refused before anything changed)
            "-> Result<(), Refusal> { let mut inputs = self.to_inputs(); f(&mut inputs); self.set_h(inputs.h)?; self.set_w(inputs.w); Ok(()) }",
            // a range test is a range pattern, a match on ranges range arms
            "const fn int8(p0: i32) -> bool { matches!(p0, -128..=127) }",
            "if !int8(inputs.n) {",
            // the program's literal, not `i8::MIN`
            "_ => -128,",
            // a setter's summary, a blank line, then `# Errors`
            "what reads it is worked out again by `settle`. /// /// # Errors",
            "-128..=127 => n as i8,",
            "128.. => 127,",
            // an input proven not 0 at the door is a `NonZeroI32`: the remainder has no
            // divide-by-zero branch
            "h: NonZeroI32,",
            "let Some(h) = NonZeroI32::new(inputs.h) else { return Err(Self::LEFT_EMPTY); };",
            "let Some(v) = NonZeroI32::new(v) else { return Err(Self::LEFT_EMPTY); };",
            "if self.h.get() != v.get() {",
            "const fn left(w: i32, h: NonZeroI32) -> i32 { w.wrapping_rem(h.get()) }",
            // what makes `wrapping_rem` exact, checked when compiling
            "const _: () = assert!(i32::MIN.wrapping_rem(-1) == 0);",
            // `Default` exactly where the default inputs pass the door
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)] pub struct ClampInputs",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct RoomInputs",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct SInputs",
        ],
    );
}

// The ceilings: where the generator is today, each the ratio rounded up to 0.01
// (TARGETS_ROUND_A3.md, then the generator's last round). `pace` and `step_run` are above 1
// because their targets lost a helper and three `Store` impls the generator never wrote;
// `clamp` is above its old 1.12 because `room` now keeps `h` as a `NonZeroI32`, as its
// target does (the import and the `left` helper it reads `h.get()` in).
// Then each target lost the line or three it had for the copies of graph-std and
// graph-runtime it used before they were dev-dependencies (structure round S2): the ceilings
// were raised to keep the most lines each generated program may have where it was (`clamp`
// at 1.136, since 1.14 would allow one line more).
// `pace` and `monitor` were raised to 4.9 and 1.9 while every known leaf was a `const` of
// its own (rust-gaps G1); with one `const` of a plain struct per known struct (`SPEED_UNIT:
// Unit`) and none of them in `…Outputs` (G2), shown in their targets, they are back where
// they were.
// With the Rust API of question 80 (sets as types, `to_inputs` and `update`, struct outputs
// lent), generated and targets both grew; `card`, `clamp`, `monitor`, `sets`, `scale_counter`
// and `shares` were raised to where the generator is: most of the difference is each
// `Refusal::new(set, inputs, reason, line, column)` constant, which `prettyplease` lays out
// one argument a line where the targets write it on two.
const PACE: f64 = 1.05;
const STEP_RUN: f64 = 1.06;
const MONITOR: f64 = 1.15;
const PAGE: f64 = 1.08;
const CARD: f64 = 1.13;
const SCALE_COUNTER: f64 = 1.2;
const CLAMP_CEILING: f64 = 1.25;
const LISTS: f64 = 1.25;
const CHOICES: f64 = 1.25;
const SHARES: f64 = 1.19;
const SETS: f64 = 1.37;

const LIST_FORMS: &str = r#"
tagged: { p: [Str, Int32: > 0], label: p[0], after: p[1] + 1 };
pairs:  { xs: [Int32: > 0, Str; <= 3], n: xs.len };
shapes: { xs: [Int32; _], alternating: xs is [Int32: > 0, Int32: < 0; _],
          has_zero: xs is [.._, 0, .._] };
ends:   { xs: [Int32; _], both: match xs { [a, ..m, b] => a + b + m.len, _ => 0 } };
export tagged; export pairs; export shapes; export ends;
"#;

/// The Rust forms of sets of lists (OPEN_QUESTIONS 48): a tuple, a `Vec` of groups, and a
/// set made of parts tested by its automaton in one pass.
#[test]
fn lists_against_their_target() {
    check_with(
        "lists",
        &expand(LIST_FORMS, None),
        LISTS,
        &[
            // a list narrower than its Rust type is a type of its own
            "pub struct TaggedInputs { pub p: P, }",
            "pub struct P((String, i32));",
            "pub struct PairsInputs { pub xs: Xs, }",
            "pub struct Xs(graph_std::VecList<(i32, String)>);",
            "xs.len() as i32 * 2",
            "const NEXT: [u32;",
            "for x in items.iter()",
            // `..` before the end: the last member read from the end, the middle's length
            // worked out, not the middle made
            "as_slice()[(",
        ],
    );
}

const CHOICE_FORMS: &str = r#"
one:    { x: (Int32: > 0) | Str, n: match x { i: Int32 => i + 1, s: Str => s.len } };
maybe:  { x: Int32 | Str | None, n: match x { i: Int32 => i, s: Str => s.len, None => -1 } };
Flag:   Int32 | Bool;
flags:  { xs: [Flag; _], n: xs.len, first: match xs { [x, .._] => x, _ => false } };
column: { xs: [Float64; <= 3] | [Str; _], n: xs.len, first: match xs { [x, .._] => x, _ => "none" } };
export one; export maybe; export flags; export column;
"#;

/// A choice of values of different Rust types (OPEN_QUESTIONS 48): an `enum` of them, matched
/// as one; `[A | B; _]` a `Vec` of it; `[A; _] | [B; _]` an `enum` of `Vec`s.
#[test]
fn choices_against_their_target() {
    check_with(
        "choices",
        &expand(CHOICE_FORMS, None),
        CHOICES,
        &[
            "pub enum OneX { Int32(i32), Str(String), }",
            "pub enum MaybeX { Int32(i32), Str(String), None, }",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum Flag { Int32(i32), Bool(bool), }",
            "pub xs: graph_std::VecList<Flag>",
            "pub enum ColumnXs { Float64(graph_std::VecList<f64>), Str(graph_std::VecList<String>), }",
            // a `match` on the value is a Rust `match`, its value bound in the arm
            "OneX::Int32(i) => *i as i64 + 1,",
            "MaybeX::None => -1,",
            "ColumnXs::Float64(items) => items.len() as i64,",
            // the door tests the variant given
            "OneX::Int32(i) => *i >= 1,",
        ],
    );
}

const SHARE_FORMS: &str = r#"
THIRD:  1 / 3;
split:  { cents: Int32: >= 0, people: Int32: >= 1: <= 12, each: cents / people, over: each > 100 };
scaled: { amount: Rational: >= 0, by: Int32: >= 1: <= 8, out: amount * by / 3 };
export THIRD; export split; export scaled;
"#;

/// Exact numbers that are not whole: a known one a `const` `Ratio`, one the compiler can bound
/// a `Ratio` of the narrowest integers, one nothing bounds a `BigRational`.
#[test]
fn shares_against_their_target() {
    check_with(
        "shares",
        &expand(SHARE_FORMS, None),
        SHARES,
        &[
            "pub const THIRD: ::graph_std::Ratio<i32> = ::graph_std::Ratio::<i32>::new_raw(1, 3);",
            // (in the struct's module `Ratio` is imported, as the target writes it)
            "each: Ratio<i32>",
            "Ratio::new(cents, people)",
            "pub amount: Amount",
            "pub struct Amount(::graph_std::BigRational);",
            "pub const fn out(self) -> &'a ::graph_std::BigRational",
            "pub struct People(i32);",
            "(amount * ::graph_std::BigInt::from(by)) / ::graph_std::BigInt::from(3)",
        ],
    );
}

const SET_FORMS: &str = r#"
Percent: in 0..=100;
Byte:    in 0..=255;
level:   Int32: >= 0;
Unit:    Float64: >= 0.0: <= 1.0;
export Percent; export Byte; export level; export Unit;
"#;

/// An exported set of many values: its Rust type, named for it, and its test when it is
/// narrower than the type.
#[test]
fn sets_against_their_target() {
    check_code(
        "sets",
        &expand(SET_FORMS, None),
        SETS,
        &[
            // a set narrower than its Rust type is a type of its own, made by its `new`
            "pub struct Percent(i32);",
            "pub const fn new(v: i32) -> ::core::result::Result<Self, ::graph_runtime::Refusal> { if matches!(v, 0..= 100) { Ok(Self(v)) } else { Err(Self::REFUSAL) } }",
            // a set of every value of its Rust type is that type
            "/// Every value of the type is in the set. pub type Byte = u8;",
            "pub struct Level(i32);",
            "if v >= 0 { Ok(Self(v)) }",
            "pub struct Unit(f64);",
            "if v >= 0.0 && v <= 1.0 { Ok(Self(v)) }",
        ],
    );
}
