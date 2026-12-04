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
    lines(&target_code(name))
}

/// A target's code: everything before its scenarios.
fn target_code(name: &str) -> String {
    let path = format!(
        "{}/../graph-codegen/tests/targets/{name}.rs",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect(&path);
    // (or before `mod scenarios`, where a target keeps them in a module)
    let code = match text.find("the scenarios").or_else(|| text.find("#[cfg(test)]\nmod scenarios")) {
        Some(i) => &text[..i],
        None => &text[..],
    };
    // (round 5) the program a target holds as `PROGRAM` is not its code
    let mut code = code.to_string();
    if let Some(at) = code.find("pub const PROGRAM: &str = r") {
        let rest = &code[at + "pub const PROGRAM: &str = r".len()..];
        let hashes = rest.chars().take_while(|&c| c == '#').count();
        let close = format!("\"{};", "#".repeat(hashes));
        if let Some(end) = rest.find(&close) {
            let end = at + "pub const PROGRAM: &str = r".len() + end + close.len();
            code.replace_range(at..end, "");
        }
    }
    code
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
run.build.visible: true;
Step.build.visible: true;
"#;

const TAGGED: &str = r#"
OnClick: { id, target: Str };
OnFocus: { id, target: Str };
OnKey:   { id, target: Str, key: Str };
Ev: OnClick | OnFocus | OnKey;
word: { e: Ev, value: match e {
    OnClick  => "click",
    k: OnKey => f"key {k.key}",
    _        => "other",
} };
word.build.visible: true;
Ev.build.visible: true;
"#;

const CLAMP: &str = r#"
clamp: { n: Int32, value: Int8: n };
room:  { w: Int32, h: Int32, left: w % h };
s:     { n: Int32, n > 0: true, small: Int8: n };
clamped: { n: Int32, value: Int8: match n { m: Int8 => m, > 127 => 127, _ => -128 } };
clamp.build.visible: true; room.build.visible: true; s.build.visible: true; clamped.build.visible: true;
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
    // a set the program names and makes visible has a Rust item: its alias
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
    // a literal beside a typed operand has no suffix
    "f64 *",
    "2f64",
];

/// A pattern of `FORBIDDEN` a program's generated code still has, with why: each is waste
/// the generator does not yet avoid, to take out of this list when it does.
const KNOWN_GAPS: &[(&str, &str, &str)] = &[];

/// Patterns compared without spaces that no target has: a parenthesised `if`, `match` or
/// cast as a whole value, `else { if`, a getter that takes the view by reference.
const FORBIDDEN_SQUEEZED: &[&str] = &[
    "=(if",
    "=(match",
    "{(match",
    "{(if",
    "asi8)",
    "else{if",
    // no view of a last settle: the getters are the struct's (question 81)
    "Settled<'",
    "fn settle(",
];

/// What every target has and the generated code must have too (compared without spaces):
/// the inputs kept once, read with `inputs()`, changed at once with `update`, and
/// `#[must_use]` on `to_outputs` (question 81).
const EVERYWHERE: &[&str] = &["inputs:", "fn inputs(&self) ->", "pub fn update(&mut self, f: impl FnOnce(", "#[must_use]"];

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
    // (`TARGETS_DUMP=dir` writes each program's generated Rust there, to read beside its
    // target)
    if let Ok(dir) = std::env::var("TARGETS_DUMP") {
        std::fs::write(Path::new(&dir).join(format!("{name}.rs")), code).unwrap();
    }
    // (a pattern the target itself has is what a person writes there: two structs that
    // read one type of the program import it with `use super::`)
    let target_text = target_code(name);
    for bad in FORBIDDEN {
        if target_text.contains(bad) || KNOWN_GAPS.iter().any(|g| g.0 == name && g.1 == *bad) {
            continue;
        }
        assert!(!code.contains(bad), "{name}: `{bad}` in\n{code}");
    }
    for bad in FORBIDDEN_SQUEEZED {
        assert!(!has(code, bad), "{name}: `{bad}` in\n{code}");
    }
    // (codegen loop 4) a step no field names is named for what it is or written where it
    // is read: no `fn s41`, no `let s152`
    let numbered = code
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .find(|w| w.len() > 1 && w.starts_with('s') && w[1..].chars().all(|c| c.is_ascii_digit()));
    assert!(numbered.is_none(), "{name}: a step named `{}` in\n{code}", numbered.unwrap_or(""));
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
            // demand-driven: a cell for the struct output, lent; `update` forgets it when an
            // amount changes
            "speed: ::core::cell::OnceCell<Quantity>,",
            "pub fn speed(&self) -> &Quantity { self.speed.get_or_init(|| Quantity {",
            "self.speed.take();",
            "#[derive(Clone, Debug)] pub struct Pace",
            "#[must_use] pub const fn new",
            // the struct's items in its module, re-exported
            "pub use pace::*; mod pace {",
            // several inputs at once, each given to its setter
            "pub fn update(&mut self, f: impl FnOnce(&mut PaceInputs)) {",
            "pub const fn new(inputs: PaceInputs) -> Self",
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
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct RunInputs",
        ],
    );
}

#[test]
fn tagged_against_its_target() {
    let code = expand(TAGGED, None);
    check_with(
        "tagged",
        &code,
        TAGGED_CEILING,
        &[
            // one variant per tagged struct: the same fields, two variants
            "pub enum Ev { OnClick(OnClick), OnFocus(OnFocus), OnKey(OnKey), }",
            // one `match`, the arm binding its alternative
            "Ev::OnClick(",
            "=> format!(\"key {}\", ",
        ],
    );
    // nothing is written for the tag: no unit struct of its name
    assert!(!has(&code, "pub struct OnClick;"), "{code}");
    // (codegen loop 3) a text written in a `{}` hole is written as it is, not made first
    assert!(!code.contains(".to_string())"), "{code}");
    assert!(!code.contains("unreachable!"), "{code}");
    // a tagged struct alone (the target's `aim`, a program of its own here, since two
    // structs Rust runs share `OnClick` through `use super::`): a plain struct of its other
    // fields, and nothing for the tag
    let alone = expand(
        "OnClick: { id, target: Str };\naim: { c: OnClick, target: c.target }; aim.build.visible: true;",
        None,
    );
    assert!(has(&alone, "pub struct OnClick { pub target: Cow<'static, str>, }"), "{alone}");
    assert!(!has(&alone, "pub struct OnClick;"), "{alone}");
    assert!(!has(&alone, "pub id"), "{alone}");
}

#[test]
fn events_monitor_against_its_target() {
    check_code(
        "events_monitor",
        &example("sensor", "sensor.graph"),
        EVENTS_MONITOR,
        &[
            APP,
            &[
                // the program's name for its pool, its size a named constant
                "pub type Window = graph_std::PoolVec<u16, WINDOW_LEN>;",
                "pub const WINDOW_LEN: usize = 8;",
                // the window summed where it is kept, in a `u32`
                "counts.as_slice().iter().copied().map(u32::from).sum::<u32>()",
                // units folded: one literal for the gain times the volts per count
                "0.00080735595703125",
                // the rule's member a struct of its own: its member at `[]`, and its step from
                // the member at the rest (`self`), the pressure worked out once in it
                "const INIT: Self = Self { pressure: 50.0, smooth: 50.0, rate: 0.0",
                "fn step(self, mean: f64) -> Self {",
                "let pressure =",
                "smooth: self.smooth + (pressure - self.smooth) * 0.25,",
                // a window with no counts is no step: `means` leaves it out
                "counts.is_empty() {",
                "self.now = self.now.step(",
                // the watch's first look, sent by `start`
                "pub fn start(&mut self, out: &mut impl Outputs) {",
            ],
        ]
        .concat(),
    );
}

/// The web sensor gives its window no store (`Window: [UInt16; <= 8]` alone): the program on
/// events keeps it in a pool of as many as the set holds at most.
#[test]
fn a_bounded_list_with_no_store_is_a_pool() {
    let path = format!("{}/../graph-web/examples/sensor.graph", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).expect(&path);
    assert!(!text.contains("export Window"), "the web sensor names no store");
    let dir = std::path::Path::new(&path).parent().map(|d| d.to_path_buf());
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            graph_codegen::expand(graph_compiler::Source::text(&text).relative_to(dir), graph_codegen::Tooling::Without).to_string()
        })
        .unwrap()
        .join()
        .unwrap();
    let ts: proc_macro2::TokenStream = out.parse().unwrap();
    let code = prettyplease::unparse(&syn::parse2::<syn::File>(ts).expect("Rust"));
    assert!(!code.contains("compile_error"), "{code}");
    assert!(has(&code, "pub type Window = ::graph_std::PoolVec<u16, WINDOW_LEN>;"), "{code}");
    assert!(has(&code, "pub const WINDOW_LEN: usize = 8;"), "{code}");
    assert!(has(&code, "pub struct Samples { pub counts: Window, }"), "{code}");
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
            // a class that arrives is a choice of two known texts
            "{ \"badge badge-success\" } else { \"badge badge-ghost\" }",
            // a set narrower than its Rust type is a type of its own
            "pub struct Unread(i32);",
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
            "const REPLACEMENTS: &[(char, &str)] = &[",
            // (codegen loop 3) steps named for their fields; the comments walked with the join
            // that writes them, in `talk`'s own cell; a choice of known texts lent, no cell
            "db: ::core::cell::OnceCell<HashMap<String, String>>,",
            "comment_into(&mut text, x, cap);",
            "fn class(&self) -> &'static str",
            // (codegen loop 4) the join written into the text its format makes; the escaped
            // name written into each part, never made; whether the user is missing worked
            // out where it is read: the cells are the map and the parts
            "let mut text = String::from(\"<ul class=\\\"comments\\\">\");",
            "text.push_str(\"</ul>\");",
            "cells[db, talk, side, top, shown]",
            "fn db(users: &[(String, String)])",
        ],
    );
}

#[test]
fn events_order_against_its_target() {
    // the answers to one event before the answers to those answers, worked out when compiling;
    // `e.id` of a kind that carries nothing else the kind; every event `rec` took kept
    check_events(
        "order",
        EVENTS_ORDER,
        &[
            "Rec(RecEvent),",
            "rec_lines: ::std::collections::VecDeque<RecEvent>,",
            "In::Starter(Go) => { self.rec_lines.push_front(RecEvent::Note); self.rec_lines.push_front(RecEvent::Pong); }",
        ],
    );
}

#[test]
fn events_lines_against_its_target() {
    // the library's `FileLines` (OPEN_QUESTIONS 140): its request sent by `start`, its fields
    // named for what they are, a count that keeps no line
    check_events(
        "lines",
        EVENTS_LINES,
        &[
            "Log(FileLinesEvent),",
            "fn read_lines(&mut self, e: ReadLines);",
            "log_count: i64,",
            "log_status: Status,",
            "log_reason: Option<Reason>,",
            "out.read_lines(ReadLines {",
        ],
    );
}

#[test]
fn events_text_against_its_target() {
    // the library's `FileText` (OPEN_QUESTIONS 140): each chunk added to the kept `String` in
    // place, an answer that is no chunk leaving it as it is (no `format!`, no clone)
    check_events(
        "text",
        EVENTS_TEXT,
        &[
            "Settings(FileTextEvent),",
            "fn read_file(&mut self, e: ReadFile);",
            "settings_text: String,",
            "settings_text: String::new(),",
            "self.settings_text.push_str(&c.text);",
            "out.read_file(ReadFile {",
        ],
    );
    let code = expand_text(&event_program("events/text"));
    assert!(!code.contains("format!") && !code.contains("settings_text.clone()"), "{code}");
}

#[test]
fn events_mirror_against_its_target() {
    // the watches look again; the first looks in `start`; a count stepped in an arm changed
    check_events(
        "mirror",
        EVENTS_MIRROR,
        &[
            "b_count: i64,",
            "out.show(Show { n: 0 }); out.show(Show { n: 1 });",
            "self.a_count += 1; self.b_count += 1; out.show(Show { n: self.b_count });",
        ],
    );
}

#[test]
fn scale_counter_against_its_target() {
    let code = expand_text(&event_program("scale_counter"));
    assert!(!code.contains("compile_error"), "{code}");
    check_code(
        "scale_counter",
        &code,
        SCALE_COUNTER,
        &[
            EVERYWHERE,
            APP,
            &[
                "#[derive(Clone, Copy, Debug, PartialEq, Default)] pub struct ScaleInputs",
                // the exact sum tested against `Int64` is Rust's checked sum
                "self.acc_total = match self.acc_total.checked_add(i64::from(a.step)) { Some(t) => t, None => 0, };",
                // what is sent reads the total just kept
                "out.total(Total { total: self.acc_total, big: self.acc_total > 5, });",
                // `Init`'s total, sent before any event
                "pub fn start(&mut self, out: &mut impl Outputs) { out.total(Total { total: 0, big: false }); }",
            ],
        ]
        .concat(),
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
            "pub const fn new(inputs: ClampInputs) -> Result<Self, Refusal>",
            // a range test is a range pattern, a match on ranges range arms
            // (codegen loop 4: the parameter named as the input every call gives it)
            "const fn int8(n: i32) -> bool { matches!(n, -128..=127) }",
            "if !int8(inputs.n) {",
            // the program's literal, not `i8::MIN`
            "_ => -128,",
            "128.. => 127,",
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
// Then the demand-driven round (question 81): the targets lost their settle and flags, and
// `choices`, `clamp`, `lists` and `page` were raised to where the generator is (it gives a
// cell, or a getter, to a step the target works out inline, and `clamp`'s conditions are
// written in `check` and in the setters' `update` where the target remakes the struct).
// Then the runner's `ran` (each struct's cells named in its `impl_graph!`, `cells [..]`):
// `prettyplease` lays a long macro call out over three or four lines where the targets write
// one, so `choices`, `lists` and `page` were raised by those lines.
const PACE: f64 = 1.00;
const STEP_RUN: f64 = 0.98;
// `{ id }` (2026-11-26): `aim` keeps a cell for `c.target` where the target lends it.
// Codegen loop 1 (2026-11-27): every ceiling lowered to where the generator is, the ratio
// rounded up to 0.01 (crates/graph-codegen/tests/targets/README.md, "Codegen loop 1").
// Codegen loop 2 (2026-11-27): lowered again where the generator came closer (README,
// "Codegen loop 2"); codegen loop 3 too (README, "Codegen loop 3").
// Codegen loop 4 (README, "Codegen loop 4"): lowered where the generator came closer.
const TAGGED_CEILING: f64 = 0.67;
const PAGE: f64 = 0.85;
// (components, question 133: 0.96 → 1.00 while the generated card had a `pub struct Default { on:
// … }` of no use, `html.graph`'s table's entry for `default`, kept because `#[derive(Default)]`
// named it; back to 0.96 once an attribute's names were no uses of an item, `item_uses`)
const CARD: f64 = 0.96;
// (codegen loop 5: counted without its `PROGRAM`; event-rust: `acc` on `EventHandler`, its step
// written in its arm)
const SCALE_COUNTER: f64 = 1.06;
const CLAMP_CEILING: f64 = 1.19;
const LISTS: f64 = 1.09;
const CHOICES: f64 = 1.07;
// Codegen loop 2: `Amount`'s test is written in its `new`, as the target writes it (no `fn
// test`), and `prettyplease` lays the `BigRational` comparison out over three lines there: one
// line more than the `fn` and its call.
// Codegen loop 3: `out`'s work, one expression of inputs, is written in its cell as the target
// writes it (no free `fn` and its call), and `prettyplease` lays the closure over more lines.
const SHARES: f64 = 1.15;
const SETS: f64 = 1.37;
const FIELDS_BY_NAME: f64 = 1.51;

const LIST_FORMS: &str = r#"
tagged: { p: [Str, Int32: > 0], label: p[0], after: p[1] + 1 };
pairs:  { xs: [Int32: > 0, Str; <= 3], n: xs.len };
shapes: { xs: [Int32; _], alternating: xs is [Int32: > 0, Int32: < 0; _],
          has_zero: xs is [.._, 0, .._] };
ends:   { xs: [Int32; _], both: match xs { [a, ..m, b] => a + b + m.len, _ => 0 } };
tagged.build.visible: true; pairs.build.visible: true; shapes.build.visible: true; ends.build.visible: true;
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
            "const NEXT: [u32;",
            // (the list walked where it is kept)
            "for x in self.inputs.xs.iter()",
            // (codegen loop 2) both ends read by a slice pattern
            "[at, rest @ .., back] =>",
            // (codegen loop 6) "some member is 0" a walk that stops there
            "self.inputs.xs.iter().any(|x| *x == 0)",
        ],
    );
}

const CHOICE_FORMS: &str = r#"
one:    { x: (Int32: > 0) | Str, n: match x { i: Int32 => i + 1, s: Str => s.len } };
maybe:  { x: Int32 | Str | None, n: match x { i: Int32 => i, s: Str => s.len, None => -1 } };
Flag:   Int32 | Bool;
flags:  { xs: [Flag; _], n: xs.len, first: match xs { [x, .._] => x, _ => false } };
column: { xs: [F64; <= 3] | [Str; _], n: xs.len, first: match xs { [x, .._] => x, _ => "none" } };
one.build.visible: true; maybe.build.visible: true; flags.build.visible: true; column.build.visible: true;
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
            "pub enum ColumnXs { F64(graph_std::VecList<f64>), Str(graph_std::VecList<String>), }",
            // a `match` on the value is a Rust `match`, its value bound in the arm
            "OneX::Int32(i) => *i as i64 + 1,",
            "ColumnXs::F64(items) => items.len() as i64,",
            // the door tests the variant given
            "OneX::Int32(i) => *i >= 1,",
        ],
    );
}

const SHARE_FORMS: &str = r#"
THIRD:  1 / 3;
split:  { cents: Int32: >= 0, people: Int32: >= 1: <= 12, each: cents / people, over: each > 100 };
scaled: { amount: Rational: >= 0, by: Int32: >= 1: <= 8, out: amount * by / 3 };
THIRD.build.visible: true; split.build.visible: true; scaled.build.visible: true;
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
            "pub amount: Amount",
            "pub struct Amount(::graph_std::BigRational);",
            "pub struct People(i32);",
        ],
    );
}

const SET_FORMS: &str = r#"
Percent: in 0..=100;
Byte:    in 0..=255;
level:   Int32: >= 0;
Unit:    F64: >= 0.0: <= 1.0;
Percent.build.visible: true; Byte.build.visible: true; level.build.visible: true; Unit.build.visible: true;
"#;

/// A visible set of many values: its Rust type, named for it, and its test when it is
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

const FIELDS_BY_NAME_FORMS: &str = r#"
Point:  { x: Int32, y: Int32, z: Int32 };
Prices[k: Str]: Int32;
pick: {
    k: "x" | "y" | "z",
    p: Point,
    v: p.fields[k],
    w: p.fields["y"],
    flat: { fields[n for n in ["x", "z"]]: p.fields[n] },
    prices: Prices,
    item: Str,
    price: prices[item] or -1,
};
pick.build.visible: true;
"#;

const ORDERED_MAP_FORMS: &str = r#"
items: [[Str, Int32]; _];
item:  Str;
menu:  OrderedMap: { pairs: items };
till: {
    names: menu.keys,
    count: menu.values.len,
    first: match menu.values { [v, .._] => v, [] => 0 },
    price: match menu.at {
        NotUnique => -2,
        found     => found[item] or -1,
    },
};
till.build.visible: true;
"#;

const ORDERED_MAP: f64 = 1.30;

/// An ordered map whose pairs arrive while the program runs: the pairs kept once, as Rust
/// gives them; `at` one map, worked out on its first read and kept; `found[item] or -1` one
/// lookup.
#[test]
fn ordered_map_against_its_target() {
    check_with(
        "ordered_map",
        &expand(ORDERED_MAP_FORMS, None),
        ORDERED_MAP,
        &[
            "pub struct TillInputs { pub menu_pairs: graph_std::VecList<(String, i32)>, pub item: String, }",
            ".get(&self.inputs.item)",
            "price: ::core::cell::OnceCell<i32>,",
            // (codegen loop 2) the map and whether its names are unique, made in one pass;
            // `names` made as the output's `Vec`; the first value by a slice pattern
            "OnceCell<Option<HashMap<String, i32>>>",
            "graph_std::VecList::from_vec(",
            "[at, ..] =>",
            // (codegen loop 3) `menu.at` named `at`; each name looked up, copied only into
            // the map
            "at: ::core::cell::OnceCell<Option<HashMap<String, i32>>>,",
            "Some(was) if *was != *value => return None,",
            // (codegen loop 6) the slice walked as it is, counted with `len()`
            "HashMap::with_capacity(menu_pairs.len()); for (key, value) in menu_pairs {",
        ],
    );
}

/// A field read by a worked-out name (`p.fields[k]`): a known name is the field, a name chosen
/// as the program runs a `match` on the text; an entry of a map from Rust, one `get`.
#[test]
fn fields_by_name_against_their_target() {
    check_with(
        "fields_by_name",
        &expand(FIELDS_BY_NAME_FORMS, None),
        FIELDS_BY_NAME,
        &[
            "match self.inputs.k.0.as_str() { \"x\" =>",
            "pub struct PickFlat { pub x: i32, pub z: i32, }",
            ".prices.get(&self.inputs.item)",
            // (codegen loop 2) one text among known texts, tested in `new`
            "if matches!(v.as_str(), \"x\" | \"y\" | \"z\")",
            // (codegen loop 6, README "Conventions" 5) the map named as the program names it
            "pub type Prices = HashMap<String, i32>;",
            "pub prices: Prices,",
        ],
    );
}

/// Positions of a list given by Rust, counted from either end, and `or`
/// (`targets/positions.rs`).
const POSITIONS_FORMS: &str = r#"
Ends: {
    ys:    [Int32; _],
    i:     Int32,
    n:     Int32 | None,
    first: ys[0] or 0,
    last:  ys[-1] or 0,
    back:  ys[-2] or 0,
    at:    ys[i] or -1,
    or_n:  n or 7,
    or_at: n or (ys[i] or -1),
};
Ends.build.visible: true;
"#;
const POSITIONS: f64 = 1.02;

#[test]
fn positions_against_their_target() {
    check_with(
        "positions",
        &expand(POSITIONS_FORMS, None),
        POSITIONS,
        &[
            ".as_slice().first().copied().unwrap_or(0",
            ".as_slice().last().copied().unwrap_or(0",
            ".iter().rev().nth(1).copied()",
            "::graph_std::at(",
            "self.inputs.n.unwrap_or(7",
            "self.inputs.n.unwrap_or_else(||",
        ],
    );
}

/// Parts of a list given by Rust at positions chosen while running, and a whole quotient
/// (`targets/slices.rs`).
const SLICES_FORMS: &str = r#"
Part:   { xs: [Int32; _], a: UInt8, b: UInt8, p: xs[a..b] };
Groups: { xs: [Int32; _], whole: (xs.len - xs.len % 3) / 3 };
Part.build.visible: true;
Groups.build.visible: true;
"#;
const SLICES: f64 = 1.00;

#[test]
fn slices_against_their_target() {
    check_with(
        "slices",
        &expand(SLICES_FORMS, None),
        SLICES,
        &[
            // a part of a list as it is given, lent: no cell, no copy but `to_outputs`'
            "pub fn p(&self) -> &[i32] {",
            ".min(self.inputs.xs.len() as i64)",
            "p: self.p().to_vec().into(),",
            // a whole quotient is integer division
            "/ 3",
        ],
    );
}

/// Fields `List` writes of a list given by Rust: `rest` lent and summed, a sum of floats from
/// the last member, the least and greatest of a list known not to be empty
/// (`targets/list_fields.rs`).
#[test]
fn list_fields_against_their_target() {
    let code = expand_text(&event_program("list_fields"));
    check_with(
        "list_fields",
        &code,
        LIST_FIELDS,
        &[
            // `rest` lent, to the list's end
            "pub fn rest(&self) -> &[i32] {",
            "as usize..] }",
            // floats summed from the last, as `first + rest.sum` adds them
            ".iter().rev().map(",
            // the first of the least and of the greatest, from the last
            ".reduce(|kept, x| if x <= kept { x } else { kept })",
            ".reduce(|kept, x| if x >= kept { x } else { kept })",
        ],
    );
    // (a part of a list made for a step that reads it is a run-time vector made from a
    // `Vec`, which has no `from_vec`)
    assert!(!code.contains("Vector::from_vec"), "{code}");
}
const LIST_FIELDS: f64 = 1.60;

/// A list given by Rust, last to first (`targets/reversed.rs`).
const REVERSED_FORMS: &str = r#"
Back: { xs: [Int32; _], back: xs.reversed, up: [x for x: > 0 in xs.reversed], n: back.len };
Back.build.visible: true;
"#;
const REVERSED: f64 = 1.35;

#[test]
fn reversed_against_its_target() {
    check_with(
        "reversed",
        &expand(REVERSED_FORMS, None),
        REVERSED,
        &[
            // copied once from the end, and walked from the end with no copy between
            ".iter().rev().copied().collect()",
            ".iter().rev().filter(",
            // as long as the list
            "self.inputs.xs.len()",
        ],
    );
}

// ---------------------------------------------------------------- programs on events

/// The program a target of a program on events is written for (its `PROGRAM`).
/// `build.parallel: Parallel` (question 116): the walk that makes a text a member runs at once,
/// with rayon through graph-std, and the one of a few operations a member stays one loop.
#[test]
fn parallel_against_its_target() {
    let program = event_program("parallel");
    let code = expand_text(&program);
    check_with(
        "parallel",
        &code,
        // (prettyplease lays each rayon chain one call a line; the target writes it on one)
        1.45,
        &[
            "use ::graph_std::rayon::prelude::*;",
            ".par_iter().with_min_len(64).map(",
            ".par_iter().with_min_len(64).filter(",
            ".sum::<i128>()",
            "const _: ::graph_std::ParallelFeature = ::graph_std::ParallelFeature;",
            "self.inputs.points.iter().map(|x| *x as i64 * 2)",
        ],
    );
}

#[test]
fn answers_against_its_target() {
    let program = event_program("answers");
    let code = expand_text(&program);
    check_with(
        "answers",
        &code,
        1.3,
        &[
            "fn fib(n: u8, answers: &mut ::graph_std::Lru<u8, u64>) -> u64 {",
            "if let Some(v) = answers.get(&n) { return *v; }",
            "answers.insert(n, v);",
            "fib(n, &mut self.fib.borrow_mut())",
            "pub fn value(&self) -> u64 { self.fib(self.inputs.n) }",
        ],
    );
}

#[test]
fn rule_answers_against_its_target() {
    // a rule that reads its own members, read at a key from Rust: a `fn` that recurses,
    // given its table, and the struct's output is that `fn` at its input (OPEN_QUESTIONS 139)
    let program = event_program("rule_answers");
    let code = expand_text(&program);
    // (the target's `match n` is an `as i32` comparison, as in every template's work)
    check_with(
        "rule_answers",
        &code,
        1.3,
        &[
            "fn fib(n: u8, answers: &mut HashMap<u8, u64>) -> u64 {",
            "if let Some(v) = answers.get(&n) { return *v; }",
            "answers.insert(n, v);",
            "fib(n, &mut self.fib.borrow_mut())",
            "pub fn number(&self) -> u64 { self.fib(self.inputs.n) }",
        ],
    );
}

#[test]
fn rule_folds_against_its_target() {
    // a rule that reads its own members only a few keys back, read at a key from Rust: one
    // loop from the least key up over a window of locals, no table, no recursion
    // (`postlude.folds`, DESIGN_OPTIMIZER §7)
    let program = event_program("rule_folds");
    let code = expand_text(&program);
    // (the target's `match n` is an `as i32` comparison, and its `checked_add(…).unwrap_or(0)`
    // a `match` on it, as in every template's work)
    check_with(
        "rule_folds",
        &code,
        1.3,
        &[
            "fn fib(at: u16) -> u64 {",
            "let (mut back1, mut back2) = (0u64, 0u64);",
            "for n in 0..=at {",
            "(back1, back2) = (v, back1);",
            "fn steps(at: u16) -> u64 {",
            "let (mut back1, mut back2, mut back3) = (0u64, 0u64, 0u64);",
            "(back1, back2, back3) = (v, back1, back2);",
            "pub fn number(&self) -> u64 { fib(self.inputs.n) }",
            "pub fn stepped(&self) -> u64 { steps(self.inputs.n) }",
            "pub const fn new(inputs: NthInputs) -> Self",
        ],
    );
    assert!(!code.contains("HashMap") && !code.contains("RefCell"), "{code}");
}

#[test]
fn rule_list_folds_against_its_target() {
    // a rule over lists that reads itself at its rest, read at a list from Rust: one loop over
    // the slice from its oldest member, the member at `[]` first, the rest never made
    // (`postlude.folds`, OPEN_QUESTIONS 144)
    let program = event_program("rule_list_folds");
    let code = expand_text(&program);
    check_with(
        "rule_list_folds",
        &code,
        1.3,
        &[
            "fn total(xs: &[f64]) -> f64 {",
            "for &x in xs.iter().rev() {",
            "back1 = back1 + x;",
            "fn smoothed(xs: &[f64]) -> f64 {",
            "total(self.inputs.xs.as_slice())",
            "smoothed(self.inputs.xs.as_slice())",
        ],
    );
    assert!(!code.contains("HashMap") && !code.contains("to_vec") && !code.contains("[1..]"), "{code}");
}

#[test]
fn rule_list_window_against_its_target() {
    // a rule over lists that reads itself at its rest and at `xs[2..]`, read at a list from
    // Rust: one loop over the slice's tails from `[]` up, the two members before each kept in
    // locals, no tail made (`postlude.folds` with a window of two, OPEN_QUESTIONS 144)
    let program = event_program("rule_list_window");
    let code = expand_text(&program);
    // (the target's `match xs[k..]` on slice patterns is a chain of tests of the tail's `len`
    // and a read of its first member, as in every template's work)
    check_with(
        "rule_list_window",
        &code,
        1.1,
        &[
            "fn filtered(xs: &[f64]) -> f64 {",
            "let (mut back1, mut back2) =",
            "for k in (0..=xs.len()).rev() {",
            "(back1, back2) = (v, back1);",
            "back1 * 1.5 - back2 * 0.7",
            "filtered(self.inputs.xs.as_slice())",
        ],
    );
    assert!(!code.contains("HashMap") && !code.contains("to_vec") && !code.contains("[1..]") && !code.contains("[2..]"), "{code}");
}

#[test]
fn rule_list_window_read_at_rest_rest_against_its_target() {
    // the same rule reading itself two keys back as `rest.rest` (`[].rest` is `[]`, so the rest
    // of a rest is a list; it was `E-NO-FIELD`, "nothing says `rest` (a list) has a field
    // `rest`"): the same loop
    let program = event_program("rule_list_window").replace("filtered[xs[2..]]", "filtered[rest.rest]");
    assert!(program.contains("filtered[rest.rest]"), "{program}");
    let code = expand_text(&program);
    check_with(
        "rule_list_window",
        &code,
        1.1,
        &[
            "fn filtered(xs: &[f64]) -> f64 {",
            "let (mut back1, mut back2) =",
            "for k in (0..=xs.len()).rev() {",
            "(back1, back2) = (v, back1);",
            "back1 * 1.5 - back2 * 0.7",
            "filtered(self.inputs.xs.as_slice())",
        ],
    );
    assert!(!code.contains("HashMap") && !code.contains("to_vec") && !code.contains("[1..]") && !code.contains("[2..]"), "{code}");
}

#[test]
fn rule_list_struct_against_its_target() {
    // a rule over lists whose members are structs, read at a list from Rust: one loop over the
    // slice from its oldest member, the member kept a struct of the set the rule says (its
    // `before` the member the loop keeps), a field read twice a local; the member read twice
    // by the struct kept in a cell (OPEN_QUESTIONS 144)
    let program = event_program("rule_list_struct");
    let code = expand_text(&program);
    check_with(
        "rule_list_struct",
        &code,
        // (`prettyplease` lays the struct values over several lines, and `update` compares
        // the inputs before forgetting the member, where the target forgets it)
        1.2,
        &[
            "pub struct Trend { pub rate: f64, pub smooth: f64, }",
            "fn trend(xs: &[f64]) -> Trend {",
            "for &x in xs.iter().rev() {",
            "let smooth = back1.smooth * 0.8 + x * 0.2;",
            "back1 = Trend { rate: smooth - back1.smooth, smooth, };",
            "trend: ::core::cell::OnceCell<Trend>,",
            "*self.trend.get_or_init(|| trend(self.inputs.xs.as_slice()))",
            "self.trend().rate",
        ],
    );
    assert!(!code.contains("HashMap") && !code.contains("to_vec") && !code.contains("before"), "{code}");
}

#[test]
fn rule_list_struct_written_in_place_against_its_target() {
    // the same rule with the set of its members written in place, `trend[xs]: { smooth: F64,
    // rate: F64 }: …` (it was `E-UNSUPPORTED`, "a value it is made from has no Rust type"): the
    // struct is named for the rule, `Trend`, as a struct in braces is named for its field, and
    // the Rust is the named set's
    let program = event_program("rule_list_struct")
        .replace("/// Readings, newest first, smoothed, and how much the newest moved them.\nTrend: { smooth: F64, rate: F64 };\n", "")
        .replace("trend[xs: [F64; _]]: Trend:", "trend[xs: [F64; _]]: { smooth: F64, rate: F64 }:");
    assert!(!program.contains("Trend"), "{program}");
    let code = expand_text(&program);
    check_with(
        "rule_list_struct",
        &code,
        1.2,
        &[
            "pub struct Trend { pub rate: f64, pub smooth: f64, }",
            "fn trend(xs: &[f64]) -> Trend {",
            "for &x in xs.iter().rev() {",
            "let smooth = back1.smooth * 0.8 + x * 0.2;",
            "back1 = Trend { rate: smooth - back1.smooth, smooth, };",
            "trend: ::core::cell::OnceCell<Trend>,",
            "*self.trend.get_or_init(|| trend(self.inputs.xs.as_slice()))",
            "self.trend().rate",
        ],
    );
    assert!(!code.contains("HashMap") && !code.contains("to_vec") && !code.contains("before"), "{code}");
}

#[test]
fn answers_itself_against_its_target() {
    // a definition whose asks are not seen to end marks the givens it works on, and an ask of
    // givens marked is `Err`: a `Result` out, no stack overflow, no settled `TemplateMemo`
    let program = event_program("answers_itself");
    let code = expand_text(&program);
    // (the target's `checked_add(1).unwrap_or(0)` is a `match` on it, and `at == 0` an
    // `as i32` comparison, as in every template's work)
    check_with(
        "answers_itself",
        &code,
        1.35,
        &[
            "asking: &mut ::std::collections::HashSet<u8>",
            "-> Result<u8, ::graph_runtime::Trap> {",
            "if !asking.insert(at) {",
            "asking.remove(&at);",
            "hops(self.inputs.at, &mut ::std::collections::HashSet::new())",
            "pub fn to_outputs(&self) -> Result<HopsOutputs, ::graph_runtime::Trap> {",
            "trap ::graph_runtime::Trap",
        ],
    );
}

fn event_program(name: &str) -> String {
    let path = format!("{}/../graph-codegen/tests/targets/{name}.rs", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).expect(&path);
    // (`r#"…"#` or `r##"…"##`, as many `#`s as the text needs)
    let at = text.find("PROGRAM: &str = r").expect("a PROGRAM") + "PROGRAM: &str = r".len();
    let hashes = text[at..].chars().take_while(|&c| c == '#').count();
    let start = at + hashes + 1;
    let close = format!("\"{};", "#".repeat(hashes));
    let end = start + text[start..].find(&close).expect("its end");
    text[start..end].to_string()
}

/// A program in a file (its `include`s read relative to it) expanded as `graph!` would.
fn expand_file(path: &str) -> String {
    let src = std::fs::read_to_string(path).expect(path);
    let dir = std::path::Path::new(path).parent().map(|p| p.to_path_buf());
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || graph_codegen::expand(graph_compiler::Source::text(&src).relative_to(dir), graph_codegen::Tooling::Without).to_string())
        .unwrap()
        .join()
        .unwrap();
    let ts: proc_macro2::TokenStream = out.parse().unwrap();
    prettyplease::unparse(&syn::parse2::<syn::File>(ts).expect("Rust"))
}

/// A program written as text (`f"…"` is no Rust token) expanded as `graph!` would.
fn expand_text(src: &str) -> String {
    let src = src.to_string();
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            graph_codegen::expand(graph_compiler::Source::text(&src), graph_codegen::Tooling::Without).to_string()
        })
        .unwrap()
        .join()
        .unwrap();
    let ts: proc_macro2::TokenStream = out.parse().unwrap();
    prettyplease::unparse(&syn::parse2::<syn::File>(ts).expect("Rust"))
}

/// What every `App` has (the events design of 2026-11-28): an `In` variant by path, the
/// `Outputs` trait (one method per kind sent outside), `new()` the program before any event,
/// `handle` one event with its callbacks.
const APP: &[&str] = &["pub enum In {", "pub trait Outputs {", "pub enum Out {", "impl<F: FnMut(Out)> Outputs for F {", "pub fn handle(&mut self, e: In,"];

/// A program against its target (`targets/events/{name}.rs`).
fn check_events(name: &str, ceiling: f64, wanted: &[&str]) {
    let path = format!("events/{name}");
    let code = expand_text(&event_program(&path));
    assert!(!code.contains("compile_error"), "{name}: {code}");
    check_code(&path, &code, ceiling, &[APP, wanted].concat());
}

// The programs on `EventHandler` (README, "Targets for `EventHandler`, `Changed` and hosts"):
// each generated `App` within a ceiling of its target's lines, with what the target has that
// the generator must keep writing. `crates/graph/tests/all/events_agree.rs` runs each against
// its target and the evaluator.

#[test]
fn ev_counter_against_its_target() {
    // H1, H3, H4: a kind's unit struct in `In`, a count, an empty `Outputs`, a `const fn new`
    check_events("counter", EV_COUNTER, &["Counter(OnClick),", "counter_count: i64,", "self.counter_count += 1;", "pub trait Outputs {}", "impl Outputs for () {}", "pub const fn new() -> Self"]);
}

#[test]
fn ev_panel_against_its_target() {
    // a handler that sends to a thing inside: a direct update in its own arm
    check_events("panel", EV_PANEL, &["Panel(Press),", "counter_count: i64,"]);
}

#[test]
fn ev_log_against_its_target() {
    // a list no thing owns, by its name; the newest hundred, of only the field read
    check_events("log", EV_LOG, &["const LOG_LINES: usize = 100;", "log_lines: ::std::collections::VecDeque<String>,", "self.log_lines.push_front(n.text);", "VecDeque::with_capacity(LOG_LINES)"]);
}

#[test]
fn ev_log_all_against_its_target() {
    // a walk of the whole topic: every notice, newest first, of only the field read; no bound,
    // so no constant and a `const fn new` (the keep policy's `KeptWhole`, with `W-KEEPS-ALL`)
    check_events("log_all", EV_LOG_ALL, &["log_lines: ::std::collections::VecDeque<String>,", "self.log_lines.push_front(n.text);", "VecDeque::new()", "pub const fn new() -> Self"]);
}

#[test]
fn ev_door_against_its_target() {
    // one step for both doors, a `const fn` of the value one step ago and the event
    check_events(
        "door",
        EV_DOOR,
        &[
            "pub enum Status { #[default] Closed, Open, Locked, }",
            "const fn step(self, e: DoorEvent) -> Status",
            "(Status::Closed, DoorEvent::Push) => Status::Open,",
            "In::FrontDoor(e) => self.front_door = self.front_door.step(e),",
            "In::BackDoor(e) => self.back_door = self.back_door.step(e),",
        ],
    );
}

#[test]
fn ev_filter_against_its_target() {
    // `events` narrowed to a list: the instance's values `const`s, the step one line of `f64`
    check_events("filter", EV_FILTER, &["const SMOOTHING: f64 = 0.2;", "const INITIAL: f64 = 20.0;", "self.room_value = self.room_value * SMOOTHING + r.value * (1.0 - SMOOTHING);"]);
}

#[test]
fn ev_form_against_its_target() {
    // `match event`: the event's text, moved in
    check_events("form", EV_FORM, &["In::Name(t) => self.name_text = t.text,", "email_text: String,"]);
}

#[test]
fn ev_viewer_against_its_target() {
    // `send` in the arm; an `Outputs` method for a kind sent outside
    check_events("viewer", EV_VIEWER, &["Read(Read),", "fn read(&mut self, e: Read);", "out.read(Read { path: l.path.clone() });", "In::Viewer("]);
}

#[test]
fn ev_http_against_its_target() {
    // a `to` chosen at run time, the method's first argument
    check_events("http", EV_HTTP, &["pub struct Entity(pub u64);", "fn reply(&mut self, to: Entity, e: Reply);", "pub struct App;"]);
}

#[test]
fn ev_timer_against_its_target() {
    // `Changed`: the value at the start of `handle`, nothing stored; the first look `start`
    check_events("timer", EV_TIMER, &["let garage = self.garage;", "pub fn start(&mut self, out: &mut impl Outputs)", "out.stop_timer(StopTimer);", "garage: Status,", "In::Timer(Tick)"]);
}

#[test]
fn ev_readout_against_its_target() {
    // `Str | None` an `Option<String>`; `Changed`'s `old` in `handle` the value before, so the
    // `match` on it is its second arm when compiling; the first look `start`
    check_events(
        "readout",
        EV_READOUT,
        &[
            "pub previous: Option<String>,",
            "fn draw(&mut self, e: Draw);",
            "let sensor_current = self.sensor_current;",
            "if self.sensor_current != sensor_current {",
            "previous: Some(format!(\"{} mA\", sensor_current)),",
            "Screen(Repaint),",
        ],
    );
}

#[test]
fn ev_rally_against_its_target() {
    // a cycle of events: the run's queue, one event waiting at most (`next`), counted against
    // the limit; `handle` says when a cascade does not end
    check_events(
        "rally",
        EV_RALLY,
        &[
            "Left(Ball),",
            "limit: usize,",
            "let mut next = Some(e);",
            "while let Some(e) = next.take() {",
            "next = Some(In::Right(Ball { n: e.n - 1 }));",
            "caused += 1;",
            "-> Result<(), ::graph_runtime::Cascade>",
            "pub fn set_limit(&mut self, limit: usize)",
        ],
    );
}

#[test]
fn ev_alarm_against_its_target() {
    // `Changed` on `f64` tests, compared on their own; a change into a list inside, pushed in
    // place; the first look's move already in the log
    check_events(
        "alarm",
        EV_ALARM,
        &["let front_door = self.front_door;", "DoorMoved { old: Some(front_door), new: self.front_door", "const LOG_MOVES: usize = 100;", "out.cooled(Cooled);", "out.too_hot(TooHot);"],
    );
}

#[test]
fn ev_router_against_its_target() {
    // a `match` on the `Entity`, a thing that hears a direct update, the rest out
    check_events("router", EV_ROUTER, &["pub enum Entity { Kitchen, Hall, Pager, Host(u64), }", "Entity::Kitchen =>", "fn reading(&mut self, e: Reading);", "self.noticed += 1"]);
}

#[test]
fn ev_search_against_its_target() {
    // rates on `EventHandler`: `quiet` the newest event waiting and a `TickRequest`, the clock's
    // `Tick` into the handler; `at_most` the time of the newest that passed; `in_groups_of` a
    // fixed buffer
    check_events(
        "search",
        EV_SEARCH,
        &[
            "search_waiting: Option<Typed>,",
            "follow_last: Option<i64>,",
            "batched: [Reading; IN_GROUPS_OF],",
            "const IN_GROUPS_OF: usize = 3;",
            "out.tick_request(TickRequest { ms: QUIET });",
            "Search(Tick),",
            "if let Some(",
            ".take() {",
            ".is_none_or(|t|",
        ],
    );
}

#[test]
fn ev_knob_against_its_target() {
    // a host's trait for a device library: its kinds the crate's, LISTEN, the routing, the
    // commands to the host's sink, the first look in `start`
    let text = event_program("events/knob");
    let target = std::fs::read_to_string(format!("{}/../graph-codegen/tests/targets/events/knob.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let lib_at = target.find("LIBRARY: &str = r#\"").unwrap() + "LIBRARY: &str = r#\"".len();
    let lib = &target[lib_at..lib_at + target[lib_at..].find("\"#;").unwrap()];
    // the library and the program as one text (no file to include)
    let src = format!("{lib}{}", text.replace("include \"knob.graph\";\n", ""));
    let code = expand_text(&src);
    assert!(!code.contains("compile_error"), "knob: {code}");
    check_code(
        "events/knob",
        &code,
        EV_KNOB,
        &[
            APP,
            &[
                "Volume(knob::KnobEvent),",
                "impl<O: Outputs> knob::DeviceApp<O> for App {",
                "kind: \"Turned\",",
                "fields: &[\"position\"],",
                "([VOLUME], e) => In::Volume(e),",
                "device(&[VOLUME], knob::SetLed { on: false });",
                "volume_level: i32,",
            ],
        ]
        .concat(),
    );
}

#[test]
fn ev_elements_against_its_target() {
    // the browser's `Host` read from `html.graph`: elements that are `EventHandler`s, a narrowed
    // kind tested in its arm and in `LISTEN`'s `only`
    let dir = format!("{}/../graph/tests/programs/events/elements.graph", env!("CARGO_MANIFEST_DIR"));
    let code = expand_file(&dir);
    assert!(!code.contains("compile_error"), "elements: {code}");
    check_code(
        "events/elements",
        &code,
        EV_ELEMENTS,
        &[
            APP,
            &[
                "TitleBox(graph_html::KeyDown),",
                "impl<O: Outputs> graph_html::BrowserApp<O> for App {",
                "only: &[(\"key\", &[\"Enter\", \"Escape\"])],",
                "if e.key == \"Enter\" || e.key == \"Escape\" {",
            ],
        ]
        .concat(),
    );
}

#[test]
fn ev_nested_against_its_target() {
    // elements that hear inside other structs, by their paths; only the nested field read
    // crosses (`target.value`), moved into what is kept
    let dir = format!("{}/../graph/tests/programs/events/nested.graph", env!("CARGO_MANIFEST_DIR"));
    let code = expand_file(&dir);
    assert!(!code.contains("compile_error"), "nested: {code}");
    check_code(
        "events/nested",
        &code,
        EV_NESTED,
        &[
            APP,
            &[
                "CounterPlus(graph_html::Click),",
                "EntryTitleBox(graph_html::KeyDown),",
                "at: &[Some(COUNTER), Some(PLUS)],",
                "fields: &[\"key\", \"target.value\"],",
                "([COUNTER, PLUS], graph_html::BrowserEvent::Click(c)) => In::CounterPlus(c),",
                "self.entry_title = k.target.value;",
            ],
        ]
        .concat(),
    );
}

#[test]
fn ev_watching_against_its_target() {
    // a page (`BrowserPage`) lowered: the first page a `const`, each part's command at a
    // `const` path, the page now one `format!`; two counts read only as their difference one
    // number
    let dir = format!("{}/../graph/tests/programs/events/watching.graph", env!("CARGO_MANIFEST_DIR"));
    let code = expand_file(&dir);
    assert!(!code.contains("compile_error"), "watching: {code}");
    check_code(
        "events/watching",
        &code,
        EV_WATCHING,
        &[
            APP,
            &[
                "Connected(graph_html::Connected),",
                "room_temperature: i64,",
                "self.room_temperature += 1;",
                "self.room_temperature -= 1;",
                "const FIRST_PAGE: &str =",
                "fn page_html(&self) -> String {",
                "([CONNECTED], graph_html::BrowserEvent::Connected(c)) => In::Connected(c),",
            ],
        ]
        .concat(),
    );
}

#[test]
fn ev_todos_against_its_target() {
    // things made while running: a `BTreeMap` of rows by their `Add`'s place, `In` by path with
    // the key first, a count read only as whether it is odd a flipped `bool`, a row whose flag
    // nothing reads dropped once it is set
    check_events(
        "todos",
        EV_TODOS,
        &[
            "TodosRows(Place, RowEvent),",
            "todos_rows: ::std::collections::BTreeMap<Place, Row>,",
            "self.todos_rows.insert(place, Row { title: a.title, done: false });",
            "row.done = !row.done;",
            "In::TodosRows(k, RowEvent::Delete) => {",
            "self.todos_rows.remove(&k);",
        ],
    );
}

#[test]
fn ev_page_against_its_target() {
    // a page that holds rows: a keyed list of things made while running on a `BrowserPage`,
    // each row put in by its key and taken out by it, its parts at key paths, its elements
    // written with addresses that hold the key; a row dropped once a flag that never goes back
    // is set (a count read only as whether it is above 0), the rows keyed by their position
    let dir = format!("{}/../graph/tests/programs/events/page.graph", env!("CARGO_MANIFEST_DIR"));
    let code = expand_file(&dir);
    assert!(!code.contains("compile_error"), "page: {code}");
    check_code(
        "events/page",
        &code,
        EV_PAGE,
        &[
            APP,
            &[
                "impl<O: Outputs> graph_html::BrowserApp<O> for App {",
                "TodosRowsDoneBox(u64, graph_html::Change),",
                "todos_rows: ::std::collections::BTreeMap<u64, Row>,",
                "let n = self.todos_rows_made;",
                "row.done = !row.done;",
                "if self.todos_rows.remove(&k).is_some() {",
                "fn row_html(k: u64, row: &Row) -> String {",
                "for (&k, row) in &self.todos_rows { html.push_str(&row_html(k, row)); }",
                "at: &[Some(TODOS), Some(ROWS), None, Some(DONE_BOX)],",
                "=> In::TodosRowsDoneBox(*k, c),",
            ],
        ]
        .concat(),
    );
}

#[test]
fn ev_board_against_its_target() {
    // rows made from a kept list's members (R7–R10): the rule's member at `moves` kept as its
    // fields, its list the rows in order, stepped in place (`push`, `retain`, a walk that names
    // itself as `position` and `swap`), `said[k]` kept in the row it made (proved to be the
    // `Add`'s words), one arm per kind of the topic
    check_events(
        "board",
        EV_BOARD,
        &[
            "BoardItems(i32, Toggle),",
            "board_items: Vec<Item>,",
            "board_made: i32,",
            "if let Some(row) = self.board_items.iter_mut().find(|row| row.n == k) {",
            "In::Moves(MovesEvent::Add(adding)) => {",
            "let typed = adding.value.trim();",
            "let n = self.board_made;",
            "self.board_made += 1;",
            ".skip(1)",
            "self.board_items.swap(i, i + 1);",
            "self.board_items.retain(|row| row.n != gone.which)",
        ],
    );
}

// The ceilings of the new design's programs: where the generator is, each ratio rounded up.
const EV_COUNTER: f64 = 1.00;
const EV_PANEL: f64 = 1.04;
const EV_KNOB: f64 = 1.05;
// (the generated code names `graph_runtime::host` and `graph_html` items by their paths, which
// prettyplease lays out over several lines; the target `use`s them)
const EV_ELEMENTS: f64 = 1.59;
const EV_NESTED: f64 = 1.70;
const EV_LOG: f64 = 1.04;
const EV_LOG_ALL: f64 = 1.04;
const EV_DOOR: f64 = 1.06;
const EV_FILTER: f64 = 0.97;
const EV_FORM: f64 = 1.12;
const EV_VIEWER: f64 = 0.81;
const EV_HTTP: f64 = 1.15;
const EV_TIMER: f64 = 0.99;
const EV_ALARM: f64 = 1.10;
// (prettyplease lays the `Draw`s out over several lines, the target on one)
const EV_READOUT: f64 = 1.15;
const EV_ROUTER: f64 = 1.14;
const EV_SEARCH: f64 = 1.08;
// (prettyplease lays the signature and the `Cascade` out over several lines)
const EV_RALLY: f64 = 1.17;
// (the generator writes the watches and the page's parts in each arm that can change them,
// where the target writes them once, in a method both arms call)
// (components, question 133: 2.40 → 2.55; `alerts` and `changes` take events, so the page
// knows them by their addresses: each path to what is inside them has a key step
// (`Step::Key("changes".to_string())`) where it had a place, written in each of the three arms
// that change it, and `prettyplease` lays each such path over a line a step)
const EV_WATCHING: f64 = 2.55;
const EV_TODOS: f64 = 1.05;
// (prettyplease lays the first rows and the push out over several lines, the target on one)
const EV_BOARD: f64 = 1.20;
// (prettyplease lays the commands and their paths out over several lines, the target on one)
const EV_PAGE: f64 = 2.0;
// (branch `todomvc-tight`, README T7–T9: the card's method as the target writes it, with
// `prettyplease` laying each command over several lines where the target writes one: 1.28)
// (components, question 133: the target written again for the migrated program, 443 lines, the
// generator at 888 (2.005). Of the difference, about 150 lines are `prettyplease`'s layout of what the
// target writes a line each: the 13 `LISTEN` entries, the 14 path steps and the 14 arms of
// `browser`. Most of the rest is each element's event handled in an arm of its own, the effect
// of the kind it sends written out there, where the target hands the kind to the method of what
// takes it (`todo`, `todos`, `every_todo`): README, "An element's event is the kind it sends",
// TODO)
const EV_TODOMVC: f64 = 2.01;

#[test]
fn ev_todomvc_against_its_target() {
    // TodoMVC (README T1–T6): a set of texts an `enum`, the todos made by one kind of the list's
    // events and kept by a second part, each todo's values named for its fields, every todo's
    // handler over a topic one walk of the map (a `retain` where it drops itself), the card's
    // body a part whose nodes come and go, compared from what it reads as it was
    let dir = format!("{}/../graph-web/examples/todomvc.graph", env!("CARGO_MANIFEST_DIR"));
    let code = expand_file(&dir);
    assert!(!code.contains("compile_error"), "todomvc: {code}");
    check_code(
        "events/todomvc",
        &code,
        EV_TODOMVC,
        &[
            APP,
            &[
                "pub enum Filter { All, Active, Completed, }",
                "TodomvcAdded(u64, TodoEvent),",
                "todomvc_added: ::std::collections::BTreeMap<u64, Todo>,",
                "todomvc_heard: u64,",
                "self.todomvc_theme = !self.todomvc_theme;",
                "EveryTodoEvent::ClearCompleted => { self.todomvc_added.retain(|_, row| !row.done) }",
                "for row in self.todomvc_added.values_mut() { row.done = e.done; }",
                "let Some(row) = self.todomvc_added.get_mut(&k) else { return };",
                "if (left == 0) != (was_left == 0) {",
                "if left != was_left {",
                "const fn visible(todomvc_filter: Filter, row: &Todo) -> bool {",
                "const fn todo_class(row: &Todo) -> &'static str {",
                "html: self.foot_html(),",
                "html: EMPTY.to_string(),",
            ],
        ]
        .concat(),
    );
}

// event-rust (2026-12-04): `order` and `mirror` on `EventHandler` (`targets/events/`): the log's
// order worked out when compiling, the watches looking again in place; `events_monitor`'s
// ceiling is the earlier generator's, kept for when it is written again
const EVENTS_MONITOR: f64 = 1.34;
const EVENTS_ORDER: f64 = 1.03;
const EVENTS_MIRROR: f64 = 1.00;
const EVENTS_LINES: f64 = 1.30;
// rust-folds (2026-12-04): `FileText`, its chunks added in place
const EVENTS_TEXT: f64 = 1.15;

// ---- the targets the comparison did not cover before codegen loop 1 (2026-11-27): each
// program as its target's doc writes it

const PRICE_FORMS: &str = r#"
Tax:   { net: Int32, rate: 20, label: f"{rate}%", tax: net * rate / 100 };
Price: { n: Int32, t: Tax: { net: n }, gross: n + t.tax, double_rate: t.rate * 2,
         shown: t.label, fixed: (Tax: { net: 50 }).tax };
Price.build.visible: true;
"#;
const PRICE: f64 = 1.02;

#[test]
fn price_against_its_target() {
    check_with("price", &expand(PRICE_FORMS, None), PRICE, &[]);
}

const LISTED_STRUCT_FORMS: &str = r#"
Foo: { n: Int32, a: n * 2, junk: n + 100 };
Out: { n: Int32, f: Foo: { n }, a: f.a };
Out.build.visible: true;
"#;
const LISTED_STRUCT: f64 = 1.09;

#[test]
fn listed_struct_against_its_target() {
    check_with("listed_struct", &expand(LISTED_STRUCT_FORMS, None), LISTED_STRUCT, &[]);
}

const FILE_INPUTS_FORMS: &str = r#"
n: Int32;  m: Int32;
foo: { a: n * 2, junk: n + 100 };
baz: { r: m - 1, other: f"{m}" };
Out: { n, m, a: foo.a, b: baz.r };
Out.build.visible: true;
"#;
const FILE_INPUTS: f64 = 1.05;

#[test]
fn file_inputs_against_its_target() {
    check_with("file_inputs", &expand(FILE_INPUTS_FORMS, None), FILE_INPUTS, &[]);
}

const OVERLAP_FORMS: &str = r#"
Pair: { x: Int32, d: x * 2, s: f"x is {x}" };
n: Int32;
A: { n, p: Pair: { x: n }, twice: p.d };
B: { n, q: Pair: { x: n } };
A.build.visible: true;
B.build.visible: true;
"#;
const OVERLAP: f64 = 1.02;

#[test]
fn overlap_against_its_target() {
    check_with("overlap", &expand(OVERLAP_FORMS, None), OVERLAP, &[]);
}

const MEMBERS_FORMS: &str = r#"
Users:    3 | 5 | 8;
Plain:    { comments: [{ user: Int32, text: Str }; _], count: comments.len };
Fixed:    { comments: [{ user: Users, text: Str }; _], count: comments.len };
Authored: { author: Int32, comments: [{ user: author, text: Str }; _], count: comments.len };
Thread:   { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
Plain.build.visible: true; Fixed.build.visible: true; Authored.build.visible: true; Thread.build.visible: true;
"#;
const MEMBERS: f64 = 1.16;

#[test]
fn members_against_its_target() {
    // (codegen loop 2) the body of `Thread`'s loop is lent `ids` as a slice; (codegen loop
    // 3) a member compared with a list's members is `contains`, and the body, one
    // expression, is written in the loop; one number among known numbers is `matches!`; a
    // condition on each member says what each must hold
    check_with(
        "members",
        &expand(MEMBERS_FORMS, None),
        MEMBERS,
        &[
            ".all(|x| inputs.ids.as_slice().contains(&x.user))",
            ".all(|x| x.user == inputs.author)",
            ".all(|x| matches!(x.user, 3 | 5 | 8))",
            "\"`user: author` does not hold for every comment\"",
            "\"`user: in ids` does not hold for every comment\"",
        ],
    );
}

const PICKS_FORMS: &str = r#"
Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 };
Viewer: {
    users[who: Str]: Str,
    selected: in [k for [k, _] in users],
    comments: [{ author: in [k for [k, _] in users], words: Str }; _],
    shown:    selected,
    count:    comments.len,
};
Pick.build.visible: true; Viewer.build.visible: true;
"#;
const PICKS: f64 = 1.12;

#[test]
fn picks_against_its_target() {
    // (codegen loop 3) the comments' condition says what each must hold, written in `new`
    check_with(
        "picks",
        &expand(PICKS_FORMS, None),
        PICKS,
        &[
            "\"`author: in [k for [k, _] in users]` does not hold for every comment\"",
            ".all(|x| inputs.users.contains_key(&*x.author))",
            // (codegen loop 6, README "Conventions" 5) Rust's `HashMap`, given as it is
            "pub users: HashMap<String, String>,",
            "pub fn set_users(&mut self, v: HashMap<String, String>)",
        ],
    );
}

const TYPED_FORMS: &str = r#"
Count: Int32: >= 0: <= 999;
Age:   Count;
Small: Count: < 10;
Span:  { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };
Ages:  { a: Age, b: Small, total: a + b };
Span.build.visible: true; Ages.build.visible: true;
"#;
const TYPED: f64 = 1.13;

#[test]
fn typed_against_its_target() {
    check_with("typed", &expand(TYPED_FORMS, None), TYPED, &[]);
}

const SPAN_FORMS: &str = "Span: { lo: Int32, hi: Int32, lo <= hi: true };\nSpan.build.visible: true;";
const SPAN: f64 = 1.13;

#[test]
fn span_against_its_target() {
    check_with("span", &expand(SPAN_FORMS, None), SPAN, &[]);
}

const UNIQUE_FORMS: &str = r#"
Users:   { ids: [Int32; _], ids.is_unique: true, count: ids.len };
Tags:    Checked: { names: [Str; _], valid_if: names.is_unique, count: names.len };
Samples: { xs: [F64; _], xs.is_unique: true, count: xs.len };
Users.build.visible: true; Tags.build.visible: true; Samples.build.visible: true;
"#;
const UNIQUE: f64 = 1.24;

#[test]
fn unique_against_its_target() {
    check_with("unique", &expand(UNIQUE_FORMS, None), UNIQUE, &[]);
}

const THERMOSTAT_UI_FORMS: &str = r#"Heat: id; Cool: id; Off: id;
Mode: Heat | Cool | Off;
thermostat: {
    celsius: F64,
    target:  F64,
    mode:    Mode,
    fahrenheit: celsius * 1.8 + 32.0,
    error:      target - celsius,
    on: match mode { Heat => error > 0.5, Cool => error < -0.5, Off => false },
};
thermostat.build.visible: true;
acc: { clicks: [Int32; _], step: Int32, total: Int64, grown: total + clicks.len * step,
       fitted: Int64: match grown { t: Int64 => t, _ => 0 }, big: fitted > 5 };
acc.build.visible: true;
"#;
// (codegen loop 5: counted without its `PROGRAM`, and without the unit structs both lost)
const THERMOSTAT_UI: f64 = 1.12;

/// (the target adds `graph_ui::Interface` to derives, a word on lines that are there anyway)
#[test]
fn thermostat_ui_against_its_target() {
    check_with("thermostat_ui", &expand(THERMOSTAT_UI_FORMS, None), THERMOSTAT_UI, &[]);
}

const COUNTER_FORMS: &str = r#"Count: 0..=999;
Inc: id;
Reset: id;
step: { was: Count, message: Inc | Reset,
    now: Count: match message {
        Inc   => [was + 1, 999].min,
        Reset => 0,
    },
};
step.build.visible: true;
"#;
// Codegen loop 4: `now`'s steps no field names (`s41`, `s44`) are written where they are
// read, and `prettyplease` lays the `if` over five lines (0.96 → 0.99).
// (codegen loop 5: counted without its `PROGRAM`, and without the unit structs both lost)
const COUNTER: f64 = 1.14;

#[test]
fn counter_against_its_target() {
    check_with("counter", &expand(COUNTER_FORMS, None), COUNTER, &[]);
}

// ---- round 5 (2026-11-27): programs people write, each checked against the evaluator by its
// target's scenarios (and, since codegen loop 6, the generated code by
// `crates/graph/tests/round5_rust.rs`). Codegen loop 6 lowered `card`, `counter`,
// `fields_by_name`, `lists`, `order`, `picks` and `port_parser` to where the generator is.

const ORDER: f64 = 1.09;
const PORT_PARSER: f64 = 1.17;
const TRIP: f64 = 1.24;

/// The web REPL's `inputs` example: every kind of input a form has.
#[test]
fn order_against_its_target() {
    check_with(
        "order",
        &expand_text(&event_program("order")),
        ORDER,
        &[
            // (codegen loop 5) no `struct` for an id only an alternative; a known field per
            // alternative a `const`; the regex a byte pattern; one sum; the arm's binding read;
            // known texts on two inputs a `&'static str` from a `match` on the pair
            "pub enum Size { Small, Large, }",
            "pub const KIND: &'static str = \"circle\";",
            "matches!(v.as_bytes(), [b'A'..=b'Z', b'A'..=b'Z', b'A'..=b'Z'])",
            "if v.len() <= 4 && v.iter().all(",
            "pub pieces: i64,",
            ".map(|x| x.qty as i64).sum::<i64>()",
            "Shape::Circle(alt) => alt.r * alt.r * 3.14159,",
            "pub post: &'static str,",
            "(Size::Large, true) => \"freight, express\",",
            "None => format!(",
            // (codegen loop 6) the conventions: `i32`/`i64`/`i128` steps, a map Rust gives a
            // `HashMap` named as its set, given as it is; a tag given as itself; a walk of a
            // short list no cell; a step's `fn` called once written in its cell
            "pub count: i32,",
            "self.inputs.items.0.len() as i32",
            "pub type Prices = HashMap<String, i32>;",
            "pub prices: Prices,",
            "pub fn set_prices(&mut self, v: Prices)",
            "pub fn set_size(&mut self, v: Size)",
            "pub fn pieces(&self) -> i64 { self.inputs.items.0.iter()",
            "self.slip.get_or_init(|| match &self.inputs.note {",
        ],
    );
    let code = expand_text(&event_program("order"));
    // (codegen loop 6, README "Conventions" 6) `Shape` is only an input's type: no `kind()`
    for gone in ["fn kind(", "graph_runtime::Map", "pieces: ::core::cell::OnceCell", "fn each(", "fn slip(note"] {
        assert!(!code.contains(gone), "{gone} in\n{code}");
    }
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    /// The web REPL's `error_sets` example: a text read as a number, its errors as data.
    #[test]
    #[ignore = "slow: the full tier"]
    fn port_parser_against_its_target() {
        check_with(
            "port_parser",
            &expand_text(&event_program("port_parser")),
            PORT_PARSER,
            &[
                // (codegen loop 5) the result named for the visible struct's field, built in its own
                // `enum`; `.int` matched once where it is read; one cell
                "pub enum PortParserResult {",
                "pub const MAXIMUM:",
                "cells[result]",
                ".is_empty()",
                // (codegen loop 6) the range test and conversion one `try_from`; the result's
                // work written in its cell
                "pub const MAXIMUM: i32 = 65535;",
                "match u16::try_from(x) { Ok(i) => PortParserResult::UInt16(i),",
                "const EMPTY_INPUT: EmptyInput = EmptyInput {",
                "PortParserResult::EmptyInput(EMPTY_INPUT)",
            ],
        );
        let code = expand_text(&event_program("port_parser"));
        for gone in ["Timeout", "AccessDenied", "ErrorSet", "unreachable", "ParsePortValue", "fn result(port_text", "&String"] {
            assert!(!code.contains(gone), "{gone} in\n{code}");
        }
    }
}

/// Units added, compared and converted at run time, after the units library.
#[test]
fn trip_against_its_target() {
    let units = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph/examples/units/units.graph"),
    )
    .unwrap();
    check_with(
        "trip",
        &expand_text(&format!("{units}\n{}", event_program("trip"))),
        TRIP,
        &[
            // (codegen loop 5) known numbers folded as IEEE does; `whole` read off its cell
            "self.inputs.distance_amount + (self.inputs.walk_amount + 0.0) / 1000.0",
            "self.inputs.walk_amount < self.inputs.distance_amount * 1000.0",
            "self.whole().amount * 1000.0 + 0.0",
            "self.inputs.outside_amount + 273.15",
            // (codegen loop 6) the struct `add` makes is a `Quantity`, as `pace`'s is
            "pub struct Quantity {",
            "pub whole: Quantity,",
        ],
    );
}

/// (codegen loop 5) The web REPL's example ends with `label: Order.label;`: a value, whose
/// set is described as all of `Str`, as `code`'s regex is; it is not taken for `code`'s set
/// (`pub type Label = Code;`).
#[test]
fn a_set_is_not_taken_for_another_of_the_same_description() {
    let code = expand_text(&format!("{}\nlabel: Order.label;\n", event_program("order")));
    assert!(!has(&code, "pub type Label"), "{code}");
    assert!(has(&code, "pub struct Code(String);"), "{code}");
}

#[test]
fn a_quotient_is_sized_by_what_rust_runs_not_by_what_is_reasoned_about() {
    // `Congruent`'s `has` reasons about an `x: Rational` with no bound while compiling (and
    // `Within`, which the sized sets are written with, meets it): that is no step Rust runs,
    // so the quotient of two `Int32`s is still a `Ratio<i64>`, not a `BigRational`
    let src = "r: { w: Int32, h: Int32, q: Int64: w / h };\nr.build.visible: true;\nz: Congruent: { m: 2, r: 0 };\n";
    let code = expand_text(src);
    assert!(!code.contains("BigRational"), "{code}");
    assert!(code.contains("Ratio::new(self.inputs.w as i64, self.inputs.h as i64)"), "{code}");
}
