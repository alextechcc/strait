//! The page's commands (`html.graph`, "changing the page in place"): `Diff`, what each part
//! of a page asks for (`text_changes`, `attribute_change`, `keyed_changes`), hooks, and
//! `ListChanges`. The commands a program works out are read as Rust commands
//! (`graph_html::commands`) and carried out on a page (`graph_html::patch::Dom`), as
//! `graph-patch.js` carries them out in a browser.

use graph_compiler::book::BookProgram;
use graph_html::commands;
use graph_html::patch::{diff, Command, Dom, Node, Step, Value};

const HTML: &str = include_str!("../../html.graph");

/// A todo page, for the commands of its parts: a title, a count, and keyed rows, each row
/// fading out as it leaves when it is done.
const TODO: &str = r#"
TodoRow: { words: Str, done: Bool,
    view: match done {
        true  => li: { class: "done", on_removed: FadeOut: { ms: 200 }, body: [input: { type_: "checkbox", checked: done }, span: { body: words }] },
        false => li: { class: "", body: [input: { type_: "checkbox", checked: done }, span: { body: words }] },
    },
};
TodoPage: { title: Str, rows: { pairs: [[_, _]; _] }, left: Nat,
    count: f"{left} left",
    view: div: { body: [
        h1: { body: title },
        span: { class: "count", body: count },
        ul: { body: keyed_rows: { rows } },
    ] },
};
"#;

fn program(src: &str) -> BookProgram {
    graph_compiler::Source::text(&format!("{HTML}\n{src}")).evaluate().unwrap_or_else(|e| panic!("{e}"))
}

/// The commands `expr` gives.
fn commands_of(p: &BookProgram, expr: &str) -> Vec<Command> {
    let h = p.eval_expr(expr, &[]).unwrap_or_else(|e| panic!("{expr}: {e}"));
    commands::read(p, &h).unwrap_or_else(|e| panic!("{expr}: {e}"))
}

/// The page `expr` is, as nodes.
fn nodes_of(p: &BookProgram, expr: &str) -> Vec<Node> {
    let h = p.eval_expr(expr, &[]).unwrap_or_else(|e| panic!("{expr}: {e}"));
    commands::nodes(p, &h).unwrap_or_else(|e| panic!("{expr}: {e}"))
}

/// `commands` carried out on the page `old`.
fn carried_out(old: &[Node], commands: &[Command]) -> Dom {
    let mut page = Dom::page(old);
    page.apply(commands);
    page.settled()
}

use Step::{Key, Place};

#[test]
fn from_no_page_the_commands_are_one_insert_of_the_whole_page() {
    let p = program("");
    let page = r#"div: { class: "a", body: [h1: { body: "Hi" }, ul: { body: [li: { key: 3, body: "x" }] }] }"#;
    assert_eq!(
        commands_of(&p, &format!("(Diff: {{ from: [], to: {page} }}).changes")),
        [Command::Insertion { at: vec![Place(0)], html: r#"<div class="a"><h1>Hi</h1><ul><li data-key="3">x</li></ul></div>"#.into() }]
    );
}

#[test]
fn a_text_that_changed_is_one_set_text() {
    let p = program("");
    assert_eq!(
        commands_of(&p, r#"(Diff: { from: button: { body: ["Clicked ", 1] }, to: button: { body: ["Clicked ", 2] } }).changes"#),
        [Command::TextChange { at: vec![Place(0), Place(0)], text: "Clicked 2".into() }]
    );
    // the part asks for the same command itself
    assert_eq!(
        commands_of(&p, r#"(text_changes: { at: [{ place: 0 }, { place: 0 }], old: "Clicked 1", new: "Clicked 2" }).changes"#),
        [Command::TextChange { at: vec![Place(0), Place(0)], text: "Clicked 2".into() }]
    );
    // the first time there is nothing before: the page's first `Insertion` put the text in
    assert_eq!(commands_of(&p, r#"(text_changes: { at: [{ place: 0 }], old: None, new: "x" }).changes"#), []);
    // an empty text is no node: it is put in, or taken out
    assert_eq!(
        commands_of(&p, r#"(text_changes: { at: [{ place: 0 }, { place: 0 }], old: "", new: "x" }).changes"#),
        [Command::Insertion { at: vec![Place(0), Place(0)], html: "x".into() }]
    );
    assert_eq!(
        commands_of(&p, r#"(text_changes: { at: [{ place: 0 }, { place: 0 }], old: "x", new: "" }).changes"#),
        [Command::Removal { at: vec![Place(0), Place(0)] }]
    );
}

/// Lines known by no key: a line added at the top of a log that keeps three is one in and the
/// last one out, and of two buttons that showed the same count, the one whose count changed
/// has its text changed where it is (the button after it is as it was).
#[test]
fn a_line_added_is_put_in_and_a_count_changed_is_changed_in_place() {
    let p = program("");
    let lines = |ws: &[&str]| format!("ul: {{ body: [{}] }}", ws.iter().map(|w| format!("li: {{ body: \"{w}\" }}")).collect::<Vec<_>>().join(", "));
    assert_eq!(
        commands_of(&p, &format!("(Diff: {{ from: {}, to: {} }}).changes", lines(&["a", "b", "c"]), lines(&["x", "a", "b"]))),
        [Command::Insertion { at: vec![Place(0), Place(0)], html: "<li>x</li>".into() }, Command::Removal { at: vec![Place(0), Place(3)] }]
    );
    let buttons = |ns: &[u32]| format!("div: {{ body: [{}] }}", ns.iter().map(|n| format!("button: {{ body: {n} }}")).collect::<Vec<_>>().join(", "));
    for (old, new) in [(&[0, 0], &[1, 0]), (&[0, 1], &[1, 1])] {
        assert_eq!(
            commands_of(&p, &format!("(Diff: {{ from: {}, to: {} }}).changes", buttons(old), buttons(new))),
            [Command::TextChange { at: vec![Place(0), Place(0), Place(0)], text: "1".into() }],
            "{old:?} to {new:?}"
        );
    }
}

#[test]
fn an_attribute_is_set_written_alone_or_taken_away() {
    let p = program("");
    assert_eq!(
        commands_of(&p, r#"(Diff: { from: input: { type_: "checkbox", checked: false, title: "a" }, to: input: { type_: "checkbox", checked: true } }).changes"#),
        [
            Command::AttributeChange { at: vec![Place(0)], name: "checked".into(), value: Value::On },
            Command::AttributeChange { at: vec![Place(0)], name: "title".into(), value: Value::Off },
        ]
    );
    for (old, new, want) in [
        ("false", "true", vec![Command::AttributeChange { at: vec![Place(0)], name: "checked".into(), value: Value::On }]),
        ("true", "false", vec![Command::AttributeChange { at: vec![Place(0)], name: "checked".into(), value: Value::Off }]),
        ("true", "true", vec![]),
    ] {
        assert_eq!(commands_of(&p, &format!(r#"(attribute_change: {{ at: [{{ place: 0 }}], field: "checked", old: {old}, new: {new} }}).changes"#)), want);
    }
    // the field's name as HTML writes it, and a number as its text
    assert_eq!(
        commands_of(&p, r#"(attribute_change: { at: [{ place: 0 }], field: "data_count", old: 1, new: 2 }).changes"#),
        [Command::AttributeChange { at: vec![Place(0)], name: "data-count".into(), value: Value::Text("2".into()) }]
    );
}

#[test]
fn list_changes_are_what_was_added_removed_and_moved() {
    let show = |expr: &str| {
        let q = graph_compiler::Source::text(&format!("asked: {expr};")).evaluate().unwrap_or_else(|e| panic!("{e}"));
        q.show("asked").unwrap()
    };
    let c = r#"(ListChanges: { old: ["a", "b", "c", "d"], new: ["d", "a", "c", "e"] })"#;
    assert_eq!(show(&format!("[{c}.added, {c}.removed, {c}.moved]")), r#"[["e"], ["b"], ["d"]]"#);
    assert_eq!(show("(ListChanges: { old: [1, 2, 3], new: [1, 2, 3] }).moved"), "[]");
    // the last first is one move; the reverse moves all but one
    assert_eq!(show("(ListChanges: { old: [1, 2, 3], new: [3, 1, 2] }).moved"), "[3]");
    assert_eq!(show("(ListChanges: { old: [1, 2, 3, 4], new: [4, 3, 2, 1] }).moved"), "[4, 3, 2]");
    assert_eq!(show("(ListChanges: { old: [], new: [1, 2] }).added"), "[1, 2]");
}

#[test]
fn a_keyed_list_asks_for_insert_remove_and_move_by_key() {
    let p = program(
        r#"
        was_rows: OrderedMap: { pairs: [[1, li: { body: "milk" }], [2, li: { body: "eggs" }], [3, li: { body: "tea" }]] };
        now_rows: OrderedMap: { pairs: [[3, li: { body: "tea" }], [2, li: { body: "eggs" }], [4, li: { body: "jam" }]] };
        "#,
    );
    let at = || vec![Place(0)];
    let with = |s: Step| {
        let mut p = at();
        p.push(s);
        p
    };
    assert_eq!(
        commands_of(&p, "(keyed_changes: { at: [{ place: 0 }], before: 0, old: was_rows, new: now_rows }).changes"),
        [
            Command::Removal { at: with(Key("1".into())) },
            Command::Move { at: with(Key("3".into())), place: 0 },
            Command::Insertion { at: with(Place(2)), html: r#"<li data-key="4">jam</li>"#.into() },
        ]
    );
    // the same page as the whole page's `Diff`
    let old = nodes_of(&p, "ul: { body: (keyed_rows: { rows: was_rows }).shown }");
    let new = nodes_of(&p, "ul: { body: (keyed_rows: { rows: now_rows }).shown }");
    let parts = commands_of(&p, "(keyed_changes: { at: [{ place: 0 }], before: 0, old: was_rows, new: now_rows }).changes");
    let whole = commands_of(&p, "(Diff: { from: ul: { body: (keyed_rows: { rows: was_rows }).shown }, to: ul: { body: (keyed_rows: { rows: now_rows }).shown } }).changes");
    assert_eq!(carried_out(&old, &parts), Dom::page(&new).settled());
    assert_eq!(carried_out(&old, &whole), Dom::page(&new).settled());
}

#[test]
fn an_element_leaves_by_its_on_removed() {
    let p = program(
        r#"
        plain:  li: { key: 1, body: "a" };
        fading: li: { key: 2, on_removed: FadeOut: { ms: 200 }, body: "b" };
        styled: li: { key: 3, on_removed: [ClassAddition: { name: "leaving" }, DelayedRemoval: { ms: 300 }], body: "c" };
        "#,
    );
    let at = |k: &str| vec![Place(0), Key(k.into())];
    assert_eq!(commands_of(&p, "(removal: { node: plain, at: [{ place: 0 }, { key: 1 }] }).changes"), [Command::Removal { at: at("1") }]);
    assert_eq!(commands_of(&p, "(removal: { node: fading, at: [{ place: 0 }, { key: 2 }] }).changes"), [Command::FadeOut { at: at("2"), ms: 200 }]);
    assert_eq!(
        commands_of(&p, "(removal: { node: styled, at: [{ place: 0 }, { key: 3 }] }).changes"),
        [Command::ClassAddition { at: at("3"), name: "leaving".into() }, Command::DelayedRemoval { at: at("3"), ms: 300 }]
    );
    // `Diff` reads it too
    assert_eq!(
        commands_of(&p, "(Diff: { from: ul: { body: [plain, fading, styled] }, to: ul: { body: [plain] } }).changes"),
        [
            Command::FadeOut { at: at("2"), ms: 200 },
            Command::ClassAddition { at: at("3"), name: "leaving".into() },
            Command::DelayedRemoval { at: at("3"), ms: 300 },
        ]
    );
    // it is not an attribute: the element is written as it would be without it
    let html = p.eval_expr("fading.html", &[]).unwrap();
    assert!(matches!(p.look(&html).unwrap(), graph_compiler::book::data::Look::Text(t) if t == "<li>b</li>"));
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn an_on_removed_that_is_not_a_command_does_not_build() {
        for wrong in ["li: { on_removed: 3, body: \"x\" }", "li: { on_removed: [Removal, \"no\"], body: \"x\" }"] {
            let r = graph_compiler::Source::text(&format!("{HTML}\nasked: ({wrong}).html;")).evaluate();
            assert!(r.is_err(), "`{wrong}` builds");
        }
        for right in ["li: { on_removed: Removal, body: \"x\" }", "li: { on_removed: [ClassAddition: { name: \"x\" }, DelayedRemoval: { ms: 1 }] }", "img: { on_removed: FadeOut: { ms: 5 } }"] {
            let r = graph_compiler::Source::text(&format!("{HTML}\nasked: ({right}).html;")).evaluate();
            assert!(r.is_ok(), "`{right}` does not build: {:?}", r.err().map(|e| e.to_string()));
        }
    }

    /// The meaning of the page's commands: for pairs of pages, what each part asks for gives the
    /// same page as `Diff` of the whole page, and both give the new page.
    #[test]
    #[ignore = "slow: the full tier"]
    fn the_commands_of_the_parts_give_the_same_page_as_the_diff() {
        let p = program(TODO);
        let mut rng = Rng(11);
        let mut asked = 0;
        for _ in 0..24 {
            let ((old, was_keys), (new, now_keys)) = (todo_page(&mut rng), todo_page(&mut rng));
            let kept: Vec<u64> = now_keys.iter().copied().filter(|k| was_keys.contains(k)).collect();
            let (was, now) = (nodes_of(&p, &format!("({old}).view")), nodes_of(&p, &format!("({new}).view")));
            let parts = todo_parts(&p, &old, &new, &kept);
            let whole = commands_of(&p, &format!("(Diff: {{ from: ({old}).view, to: ({new}).view }}).changes"));
            let want = Dom::page(&now).settled();
            assert_eq!(carried_out(&was, &parts), want, "the parts' commands {parts:?}\nfrom {old}\nto {new}");
            assert_eq!(carried_out(&was, &whole), want, "the diff's commands {whole:?}\nfrom {old}\nto {new}");
            asked += parts.len();
        }
        assert!(asked > 24, "the pages hardly changed");
    }

    /// `graph_html::patch::diff` is `Diff` written again in Rust: for pairs of pages the two give
    /// the same commands, and the commands give the new page.
    #[test]
    #[ignore = "slow: the full tier"]
    fn rust_diff_gives_the_commands_diff_gives() {
        let p = program("");
        let mut rng = Rng(5);
        for _ in 0..60 {
            let (old, new) = (random_page(&mut rng), random_page(&mut rng));
            let (was, now) = (nodes_of(&p, &old), nodes_of(&p, &new));
            let language = commands_of(&p, &format!("(Diff: {{ from: {old}, to: {new} }}).changes"));
            assert_eq!(diff(&was, &now), language, "from {old}\nto {new}");
            assert_eq!(carried_out(&was, &language), Dom::page(&now).settled(), "from {old}\nto {new}");
        }
    }
}

/// A seeded stream of numbers.
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// A todo page made from a seed, written in the language, and the keys of its rows.
fn todo_page(rng: &mut Rng) -> (String, Vec<u64>) {
    const TITLES: [&str; 3] = ["", "Shopping", "Chores & more"];
    const TEXTS: [&str; 4] = ["", "milk", "eggs <fresh>", "tea \\\"green\\\""];
    let mut keys: Vec<u64> = (0..6).filter(|_| rng.next(3) > 0).collect();
    // shuffled
    for i in (1..keys.len()).rev() {
        let j = rng.next(i as u64 + 1) as usize;
        keys.swap(i, j);
    }
    let mut left = 0;
    let rows: Vec<String> = keys
        .iter()
        .map(|k| {
            let done = rng.next(2) == 0;
            left += usize::from(!done);
            format!("[{k}, TodoRow: {{ words: \"{}\", done: {done} }}]", TEXTS[rng.next(4) as usize])
        })
        .collect();
    let page = format!("TodoPage: {{ title: \"{}\", left: {left}, rows: OrderedMap: {{ pairs: [{}] }} }}", TITLES[rng.next(3) as usize], rows.join(", "));
    (page, keys)
}

/// What each part of the todo page asks for, from the page `old` to the page `new`: its
/// title, its count, its keyed rows, and in each row that stays its class, its box and its
/// text. (These are the parts whose watches `html.graph` is to put on the page.)
fn todo_parts(p: &BookProgram, old: &str, new: &str, kept: &[u64]) -> Vec<Command> {
    let mut asked = vec![
        format!("(text_changes: {{ at: [{{ place: 0 }}, {{ place: 0 }}, {{ place: 0 }}], old: ({old}).title, new: ({new}).title }}).changes"),
        format!("(text_changes: {{ at: [{{ place: 0 }}, {{ place: 1 }}, {{ place: 0 }}], old: ({old}).count, new: ({new}).count }}).changes"),
        format!("(keyed_changes: {{ at: [{{ place: 0 }}, {{ place: 2 }}], before: 0, old: ({old}).rows, new: ({new}).rows }}).changes"),
    ];
    for k in kept {
        let row = format!("[{{ place: 0 }}, {{ place: 2 }}, {{ key: {k} }}]");
        let (was, now) = (format!("({old}).rows.at[{k}]"), format!("({new}).rows.at[{k}]"));
        asked.push(format!("(attribute_change: {{ at: {row}, field: \"class\", old: {was}.view.class, new: {now}.view.class }}).changes"));
        asked.push(format!("(attribute_change: {{ at: [..{row}, {{ place: 0 }}], field: \"checked\", old: {was}.done, new: {now}.done }}).changes"));
        asked.push(format!("(text_changes: {{ at: [..{row}, {{ place: 1 }}, {{ place: 0 }}], old: {was}.words, new: {now}.words }}).changes"));
    }
    asked.iter().flat_map(|e| commands_of(p, e)).collect()
}

/// A page made from a seed, written in the language, with no `on_removed` (which Rust's
/// `diff` does not read).
fn random_page(rng: &mut Rng) -> String {
    const KINDS: [&str; 5] = ["div", "p", "li", "br", "span"];
    const KEYS: [&str; 6] = ["", "", "\"k1\"", "\"k2\"", "3", "4"];
    const WORDS: [&str; 5] = ["", "a", "b & c", "<d>", "e \\\"f\\\""];
    fn tree(rng: &mut Rng, depth: u32, key: &str, root: bool) -> String {
        let kind = if root { "div" } else { KINDS[rng.next(5) as usize] };
        let mut fields = Vec::new();
        if !key.is_empty() {
            fields.push(format!("key: {key}"));
        }
        for name in ["class", "title"] {
            if rng.next(2) == 0 {
                fields.push(format!("{name}: \"{}\"", WORDS[rng.next(5) as usize]));
            }
        }
        if rng.next(4) == 0 {
            fields.push("hidden: true".into());
        }
        let mut children = Vec::new();
        let mut used: Vec<&str> = Vec::new();
        for _ in 0..rng.next(5) {
            if depth == 0 || rng.next(3) == 0 {
                match rng.next(4) {
                    0 => children.push(format!("{}", rng.next(3))),
                    _ => children.push(format!("\"{}\"", WORDS[rng.next(5) as usize])),
                }
            } else {
                let k = KEYS[rng.next(6) as usize];
                let k = if used.contains(&k) { "" } else { k };
                if !k.is_empty() {
                    used.push(k);
                }
                children.push(tree(rng, depth - 1, k, false));
            }
        }
        if kind != "br" {
            fields.push(format!("body: [{}]", children.join(", ")));
        }
        format!("{kind}: {{ {} }}", fields.join(", "))
    }
    tree(rng, 2, "", true)
}

/// The ```graph blocks of a page of the book.
fn book_blocks(page: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../book/src").join(page);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{page}: {e}"));
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines() {
        match (&mut open, line.trim_start()) {
            (Some(b), "```") => {
                blocks.push(std::mem::take(b));
                open = None;
            }
            (Some(b), _) => {
                b.push_str(line);
                b.push('\n');
            }
            (None, "```graph") => open = Some(String::new()),
            (None, _) => {}
        }
    }
    blocks
}

/// The examples of the book's page "Changing the page in place" build, and give what the
/// page says; the library's lines it quotes are `html.graph`'s.
#[test]
fn the_book_page_on_changing_the_page_in_place_is_what_the_library_does() {
    let blocks = book_blocks("page/changing-the-page-in-place.md");
    assert_eq!(blocks.len(), 5, "the page's blocks");
    // the library's own lines
    for line in blocks[0].lines().filter(|l| !l.trim().is_empty()) {
        assert!(HTML.lines().any(|h| h == line), "`html.graph` has no line `{line}`");
    }
    let p = program(&blocks[1..].join("\n"));
    let at = |steps: &[Step]| steps.to_vec();
    let shown = |name: &str| commands_of(&p, name);
    assert_eq!(shown("first"), [Command::Insertion { at: at(&[Place(0)]), html: "<p>Hi</p>".into() }]);
    assert_eq!(shown("clicked"), [Command::TextChange { at: at(&[Place(0), Place(0)]), text: "Clicked 2".into() }]);
    assert_eq!(
        shown("reordered"),
        [
            Command::Move { at: at(&[Place(0), Key("2".into())]), place: 0 },
            Command::TextChange { at: at(&[Place(0), Key("1".into()), Place(0)]), text: "A".into() },
        ]
    );
    assert_eq!(shown("added"), [Command::Insertion { at: at(&[Place(0), Place(0)]), html: "<li>a</li>".into() }]);
    assert_eq!(shown("count_text"), [Command::TextChange { at: at(&[Place(0), Place(0)]), text: "Clicked 2".into() }]);
    assert_eq!(shown("ticked"), [Command::AttributeChange { at: at(&[Place(0)]), name: "checked".into(), value: Value::On }]);
    assert_eq!(
        shown("rows_changed"),
        [
            Command::Removal { at: at(&[Place(0), Key("1".into())]) },
            Command::Move { at: at(&[Place(0), Key("3".into())]), place: 0 },
            Command::Insertion { at: at(&[Place(0), Place(2)]), html: r#"<li data-key="4">jam</li>"#.into() },
        ]
    );
    assert_eq!(p.show("what_changed").unwrap(), r#"[["e"], ["b"], ["d"]]"#);
    assert_eq!(
        shown("leaving"),
        [
            Command::FadeOut { at: at(&[Place(0), Key("2".into())]), ms: 200 },
            Command::ClassAddition { at: at(&[Place(0), Key("3".into())]), name: "fading".into() },
            Command::DelayedRemoval { at: at(&[Place(0), Key("3".into())]), ms: 200 },
        ]
    );
}
