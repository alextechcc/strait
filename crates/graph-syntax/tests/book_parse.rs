//! The parser of the book's notation (`graph_syntax::book`): every program of the book's
//! pages (`book/src`) parses, and the grouping, patterns and spans are as the book says.

use graph_syntax::book::*;

/// Blocks of the book that are not programs, found by a snippet of their text.
const NOT_PROGRAMS: &[(&str, &str)] = &[
    // operators/README.md shows what `a * b` stands for: prose ("is short for") and a bare expression.
    (
        "a * b    is short for",
        "an illustration in prose, not a program",
    ),
    // library/stores.md: `…` stands for fields left out.
    (
        "log:      { latest: Readings, … };",
        "`…` stands for fields left out",
    ),
    // library/values-that-may-be-missing.md: `…` stands for the rest of an arm.
    (
        "m             => …,",
        "`…` stands for an arm's result left out",
    ),
    // getting-started/doc-comments.md: an example inside a doc comment, all comments.
    ("/// kitchen: Room: { w: 3, h: 4 };", "only doc comments: an example as a doc writes it"),
    // left/a-repl.md: a REPL session, with prompts and answers.
    (
        "> Adult: Int: >= 18;",
        "a REPL session with prompts and answers",
    ),
];

/// A fence line: the run of three or more backticks or tildes it starts with, and what
/// follows it.
fn fence(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3).then(|| (&t[..n], t[n..].trim()))
}

/// Whether `line` closes the block `open` began: the same character, as many or more, and
/// nothing after it.
fn closes(open: &str, line: &str) -> bool {
    matches!(fence(line), Some((run, "")) if run.starts_with(&open[..1]) && run.len() >= open.len())
}

/// The fenced code blocks of the book's pages (`book/src`, in the order `SUMMARY.md` lists
/// them): (page and line of the opening fence, info string, text).
fn blocks() -> Vec<(String, String, String)> {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../book/src");
    let summary = std::fs::read_to_string(src.join("SUMMARY.md")).expect("SUMMARY.md is readable");
    let pages: Vec<String> = summary
        .lines()
        .filter_map(|l| {
            let rest = &l[l.find("](")? + 2..];
            Some(rest[..rest.find(')')?].to_string())
        })
        .filter(|p| !p.is_empty())
        .collect();
    assert!(pages.len() > 60, "only {} pages", pages.len());
    let mut out = Vec::new();
    for page in pages {
        let text = std::fs::read_to_string(src.join(&page))
            .unwrap_or_else(|e| panic!("the page {page}: {e}"));
        let mut open: Option<(String, String, String, String)> = None;
        for (i, line) in text.lines().enumerate() {
            match open.as_mut() {
                Some((run, _, _, _)) if closes(run, line) => {
                    let (_, at, info, text) = open.take().unwrap();
                    out.push((at, info, text));
                }
                Some((_, _, _, text)) => {
                    // mdBook's `{{#include path}}`: the file itself, as the book shows it
                    let inc = line
                        .trim()
                        .strip_prefix("{{#include ")
                        .and_then(|r| r.strip_suffix("}}"));
                    if let Some(path) = inc {
                        let dir = src.join(&page);
                        let file = dir.parent().unwrap().join(path.trim());
                        let body = std::fs::read_to_string(&file)
                            .unwrap_or_else(|e| panic!("{page} includes {path}: {e}"));
                        text.push_str(&body);
                        continue;
                    }
                    text.push_str(line);
                    text.push('\n');
                }
                None => {
                    if let Some((run, info)) = fence(line) {
                        let at = format!("{page}:{}", i + 1);
                        open = Some((run.to_string(), at, info.to_string(), String::new()));
                    }
                }
            }
        }
        assert!(open.is_none(), "a code block of {page} is not closed");
    }
    out
}

#[test]
fn every_program_of_the_book_parses() {
    let mut failures = Vec::new();
    let mut parsed = 0;
    let mut skipped = Vec::new();
    for (line, info, text) in blocks() {
        if info != "graph" {
            continue;
        }
        if let Some((snip, why)) = NOT_PROGRAMS.iter().find(|(s, _)| text.contains(s)) {
            skipped.push(format!("line {line}: {snip:?}: {why}"));
            continue;
        }
        match parse_program_str(&text) {
            Ok(p) => {
                assert!(
                    !p.items.is_empty(),
                    "the block at {line} gives no items"
                );
                parsed += 1;
            }
            Err(e) => failures.push(format!(
                "block at {line}, its line {}: {}",
                line_col(e.at).0,
                e.message
            )),
        }
    }
    assert!(
        failures.is_empty(),
        "blocks that do not parse:\n{}",
        failures.join("\n")
    );
    assert!(parsed > 40, "only {parsed} blocks were parsed");
    // Every snippet listed still names a block, so the list does not go stale unseen.
    for (snip, _) in NOT_PROGRAMS {
        assert!(
            skipped.iter().any(|s| s.contains(&format!("{snip:?}"))),
            "no block of the book contains {snip:?}"
        );
    }
}

fn ex(src: &str) -> String {
    match parse_expr_str(src) {
        Ok(e) => e.to_string(),
        Err(e) => panic!("{src:?} does not parse: {}", e.message),
    }
}

fn prog(src: &str) -> Program {
    match parse_program_str(src) {
        Ok(p) => p,
        Err(e) => panic!("{src:?} does not parse: {}", e.message),
    }
}

fn stmt(src: &str) -> Statement {
    let p = prog(src);
    assert_eq!(p.items.len(), 1, "{src:?}");
    match p.items.into_iter().next().unwrap() {
        Item::Statement(s) => s,
        other => panic!("{src:?} is not a statement: {other}"),
    }
}

fn parse_error(src: &str) -> String {
    match parse_program_str(src) {
        Ok(p) => panic!("{src:?} parses, as {p}"),
        Err(e) => {
            let text = e.one_line();
            for w in ["function", "call"] {
                assert!(
                    !text.contains(w),
                    "message for {src:?} says {w:?}: {text}"
                );
            }
            text
        }
    }
}

#[test]
fn ranks_as_section_2_says() {
    // `.` most tightly, then `* / %`, then `+ -`, then comparisons, `not`, `and`, `or`, `:`, `|`
    assert_eq!(ex("a + b * c"), "(a + (b * c))");
    assert_eq!(ex("(a + b) * c"), "((a + b) * c)");
    assert_eq!(ex("a * b.c"), "(a * b.c)");
    assert_eq!(ex("a.b.c * 2"), "(a.b.c * 2)");
    assert_eq!(ex("a - b - c"), "((a - b) - c)");
    assert_eq!(ex("a / b * c % d"), "(((a / b) * c) % d)");
    assert_eq!(ex("a + 1 < b * 2"), "((a + 1) < (b * 2))");
    assert_eq!(ex("not a == b"), "(not (a == b))");
    assert_eq!(ex("not a and b"), "((not a) and b)");
    assert_eq!(ex("a or b and c"), "(a or (b and c))");
    assert_eq!(ex("a and b or c"), "((a and b) or c)");
    assert_eq!(ex("a == 0 and b == 0"), "((a == 0) and (b == 0))");
    assert_eq!(ex("a or b: c"), "((a or b): c)");
    assert_eq!(ex("(a: b) | (c: d)"), "((a: b) | (c: d))");
    assert_eq!(ex("a | b | c"), "((a | b) | c)");
    assert_eq!(ex("Int: >= 13: < 20"), "((Int: (>= 13)): (< 20))");
    assert_eq!(ex("1 | 2 | 3"), "((1 | 2) | 3)");
    assert_eq!(
        ex("gap.amount.abs <= (c: { x: 1 }).value.amount"),
        "(gap.amount.abs <= (c: { x: 1 }).value.amount)"
    );
    assert_eq!(ex("Room: { w: 3 }.area"), "(Room: { w: 3 }.area)");
    assert_eq!(ex("a != b"), "(a != b)");
    assert_eq!(ex("a >= b"), "(a >= b)");
}

#[test]
fn minus_signs() {
    // a minus straight before a number is part of it
    assert_eq!(ex("-128"), "-128");
    assert_eq!(ex("-5.abs"), "-5.abs");
    assert!(matches!(
        parse_expr_str("-5.abs").unwrap().kind,
        ExprKind::Field { .. }
    ));
    assert_eq!(ex("- 5.abs"), "(-5.abs)");
    assert!(matches!(
        parse_expr_str("- 5.abs").unwrap().kind,
        ExprKind::Neg(_)
    ));
    // before anything else, a minus is `-x`, tighter than `*`, looser than `.`
    assert_eq!(ex("-x * y"), "((-x) * y)");
    assert_eq!(ex("-x.abs"), "(-x.abs)");
    // between two values it subtracts
    assert_eq!(ex("a -1"), "(a - 1)");
    assert_eq!(ex("a - -1"), "(a - -1)");
    assert_eq!(ex("F64: >= -273.15"), "(F64: (>= -273.15))");
}

#[test]
fn numbers_keep_what_was_written() {
    // the parser reads the shape only; the value is made by a literal maker (book, "Literals")
    let n = |s: &str| match parse_expr_str(s).unwrap().kind {
        ExprKind::Number(n) => (n.text, n.suffix.map(|s| s.name)),
        k => panic!("{s}: {k:?}"),
    };
    assert_eq!(n("1609.344"), ("1609.344".into(), None));
    assert_eq!(n("-128"), ("-128".into(), None));
    assert_eq!(n("1_000"), ("1_000".into(), None));
    assert_eq!(n("5km"), ("5".into(), Some("km".into())));
    assert_eq!(n("-2.5h"), ("-2.5".into(), Some("h".into())));
    assert_eq!(n("1.5f64"), ("1.5".into(), Some("f64".into())));
    assert_eq!(n("3em"), ("3".into(), Some("em".into())));
    assert_eq!(ex("1f64"), "1f64");
    assert_eq!(ex("12.5f64"), "12.5f64");
    assert_eq!(ex("0.25f32"), "0.25f32");
    assert_eq!(ex("5km.amount"), "5km.amount");
    // exponents and other bases are not numbers here, and a text takes no suffix
    for s in ["1e5", "2.5E-3", "1e5km", "0x1F", "0b101", "0o17", r#""abc"sql"#] {
        assert!(parse_expr_str(s).is_err(), "{s}");
    }
}

#[test]
fn lists_ranges_and_positions() {
    assert_eq!(ex("[1, 2, ..pair]"), "[1, 2, ..pair]");
    assert_eq!(ex("[]"), "[]");
    assert_eq!(ex("0..5"), "(0..5)");
    assert_eq!(ex("1.."), "(1..)");
    assert_eq!(ex("0..xs.len"), "(0..xs.len)");
    assert_eq!(ex("0..n + 1"), "(0..(n + 1))");
    assert_eq!(ex("0..3 == r"), "((0..3) == r)");
    assert_eq!(ex("xs[i]"), "xs[i]");
    assert_eq!(ex("facts[n - 1] * n"), "(facts[(n - 1)] * n)");
    assert!(matches!(
        parse_expr_str("xs[2..5]").unwrap().kind,
        ExprKind::Slice {
            from: Some(_),
            to: Some(_),
            ..
        }
    ));
    assert!(matches!(
        parse_expr_str("xs[..3]").unwrap().kind,
        ExprKind::Slice {
            from: None,
            to: Some(_),
            ..
        }
    ));
    assert!(matches!(
        parse_expr_str("xs[2..]").unwrap().kind,
        ExprKind::Slice {
            from: Some(_),
            to: None,
            ..
        }
    ));
    // `a..=b` is short for `a..b + 1`
    assert_eq!(ex("1..=10"), "(1..(10 + 1))");
    assert_eq!(ex("0..=n"), "(0..(n + 1))");
    assert_eq!(ex("0..=n - 1"), "(0..((n - 1) + 1))");
    assert_eq!(ex("xs[..=2]"), "xs[..(2 + 1)]");
    assert_eq!(ex("xs[1..=i]"), "xs[1..(i + 1)]");
    assert_eq!(ex("in 1..=16"), "(in (1..(16 + 1)))");
    assert_eq!(ex("[x for x in 1..=3]"), "[x for x in (1..(3 + 1))]");
    assert!(parse_expr_str("1..=").is_err());
    assert_eq!(ex("in powers[..64]"), "(in powers[..64])");
    assert_eq!(ex("in xs: > 3"), "((in xs): (> 3))");
    assert_eq!(ex("[x * x for x in 1..10]"), "[(x * x) for x in (1..10)]");
    assert_eq!(
        ex("[1, ..[p * 2 for p in powers]]"),
        "[1, ..[(p * 2) for p in powers]]"
    );
    assert_eq!(
        ex("[facts[n - 1] * n for n in 1..]"),
        "[(facts[(n - 1)] * n) for n in (1..)]"
    );
    // (was refused: "comes last") `..xs` may stand anywhere in brackets (Q7): the members
    // of each part in turn, short for a `for` over the parts
    assert_eq!(ex("[..a, 1]"), "[..a, 1]");
    match parse_expr_str("[..a, 1]").unwrap().kind {
        ExprKind::Concat { walk, .. } => assert_eq!(
            walk.to_string(),
            "[·member for ·part in [a, [1]] for ·member in ·part]"
        ),
        other => panic!("not a list of parts: {other:?}"),
    }
    // `[items; n]` (section 4): the members written out `n` times over
    assert_eq!(ex("[0; 4]"), "[0; 4]");
    assert_eq!(ex("[Int32, Str; _]"), "[Int32, Str; _]");
    assert_eq!(ex("[Int32; >= 1: <= 16]"), "[Int32; ((>= 1): (<= 16))]");
    assert_eq!(
        ex("[Header, ..[Int32, Int64, Int8; _], Checksum]"),
        "[Header, ..[Int32, Int64, Int8; _], Checksum]"
    );
    assert!(parse_expr_str("[; 3]").is_err());
    assert!(parse_expr_str("[1; ]").is_err());
    assert!(parse_expr_str("[1; 2, 3]").is_err());
    assert!(parse_expr_str("pair.1").is_err());
}

#[test]
fn structs_and_copies() {
    let e = parse_expr_str("{ ..Shape, width: number_type, lo <= hi: true, ..more }").unwrap();
    let ExprKind::Struct { entries } = e.kind else {
        panic!()
    };
    assert_eq!(entries.len(), 4);
    assert!(
        matches!(&entries[0], Entry::Copy { from: Expr { kind: ExprKind::Name(n), .. }, .. } if n.name == "Shape")
    );
    assert!(
        matches!(&entries[1], Entry::Statement(s) if s.left.as_name().unwrap().name == "width")
    );
    assert!(matches!(&entries[2], Entry::Statement(s) if matches!(s.left, Left::Condition(_))));
    assert!(matches!(&entries[3], Entry::Copy { .. }));
    assert_eq!(ex("{}"), "{}");
    assert_eq!(ex(".x"), ".x");
    assert_eq!(ex("{ len: <= 64 }"), "{ len: (<= 64) }");
}

/// A quoted name is the plain name with the same text, in a struct, as a file's statement and
/// after `.`; a word of the language straight before a statement's `:` is a name.
#[test]
fn quoted_names_and_words_before_a_colon() {
    let field = |src: &str, k: usize| {
        let ExprKind::Struct { entries } = parse_expr_str(src).unwrap().kind else { panic!("{src}") };
        match &entries[k] {
            Entry::Statement(s) => s.left.as_name().unwrap_or_else(|| panic!("{src}: {}", s.left)).name.clone(),
            _ => panic!("{src}"),
        }
    };
    assert_eq!(field(r#"{ "data-row": "4" }"#, 0), "data-row");
    assert_eq!(field(r#"{ "title": "x" }"#, 0), "title");
    assert_eq!(field(r#"{ "say \"hi\"": 1 }"#, 0), "say \"hi\"");
    for w in ["for", "type", "match", "in", "is", "not", "as", "include", "extern", "if", "never"] {
        assert_eq!(field(&format!("{{ x: 1, {w}: 2 }}"), 1), w);
        assert_eq!(stmt(&format!("{w}: 3;")).left.as_name().unwrap().name, w);
    }
    // `id` stays the field `id`; a quoted name is shown quoted
    assert_eq!(field("{ id: Str }", 0), "id");
    assert_eq!(stmt(r#""data-row": 4;"#).left.as_name().unwrap().name, "data-row");
    assert_eq!(ex(r#"row."data-row""#), r#"row."data-row""#);
    assert_eq!(ex(r#"row."title""#), "row.title");
    assert_eq!(ex(r#"."data-row""#), r#"."data-row""#);
    // a `for` in a key is still a walk; a text in a pattern is still a text
    assert!(matches!(stmt("m[k for k in xs]: 1;").right.kind, ExprKind::StructFor(_)));
    assert!(ex(r#"match x { "a" => 1, _ => 2 }"#).contains(r#""a""#));
    // anywhere else a word of the language is no name
    assert!(parse_error("x: for + 1;").contains("`for` is a word of the language"));
    assert!(parse_error("x: { for };").contains("`for` is a word of the language"));
}

#[test]
fn walks() {
    let e = parse_expr_str("[x for x: > 1 in xs for y in ys]").unwrap();
    let ExprKind::ListFor(f) = e.kind else {
        panic!()
    };
    assert_eq!(f.clauses.len(), 2);
    let Clause { pattern, list, member, .. } = &f.clauses[0];
    // `x: > 1` is a field's name and value over a struct, the member narrowed over a list
    assert_eq!(pattern.to_string(), "[x, (> 1)]");
    assert_eq!(member.as_ref().unwrap().to_string(), "(x: (> 1))");
    assert_eq!(list.to_string(), "xs");
    assert_eq!(
        pattern
            .names()
            .iter()
            .map(|n| n.name.as_str())
            .collect::<Vec<_>>(),
        ["x"]
    );
    // members are chosen by the pattern only: a condition after the `in` parts is refused,
    // and the help writes it as a pattern
    for (src, help) in [
        ("[x for x in xs for x % 2: 0]", "`for x: % 2 == 0 in xs`"),
        ("[x for x in xs for x > 2: false]", "`for x: <= 2 in xs`"),
        ("[p for p in parts for p.len > 2: true]", "`for p: .len > 2 in parts`"),
        ("[a for a in xs for b in ys for a < b: true]", "`for a in xs for b: > a in ys`"),
        // (a condition after a `,`, as the walks of today were joined, is told as a condition)
        ("[x for x in xs, x % 2: 0]", "`for x: % 2 == 0 in xs`"),
    ] {
        let e = parse_expr_str(src).err().expect(src);
        assert!(e.message.contains("takes no condition"), "{src}: {}", e.message);
        assert!(e.help.as_deref().unwrap_or("").contains(help), "{src}: {:?}", e.help);
    }
    let e = stmt("cost[k for [k, p] in prices for [k, c] in counts]: p * c;").right;
    let ExprKind::StructFor(f) = &e.kind else {
        panic!()
    };
    assert_eq!(f.to_string(), "[k, (p * c)] for [k, p] in prices for [k, c] in counts");
    assert_eq!(e.to_string(), "{ self[k for [k, p] in prices for [k, c] in counts]: (p * c) }");
    assert_eq!(ex("[Int32; _]"), "[Int32; _]");
}

/// The forms OPEN_QUESTIONS 145 replaced are refused, each with the form to write in its
/// help: a walk in braces, walks joined by a comma; and a walk in a key read as a value
/// (question 153).
#[test]
fn the_old_walks_are_refused() {
    for (src, message, help) in [
        ("twice: { k: v * 2 for [k, v] in pairs };", "after the struct's name, not in braces", "`name[k for …]: v * 2`"),
        ("m: { k for k in xs };", "after the struct's name, not in braces", "`{ self[k for …]: v }`"),
        ("grid: [[x, y] for x in xs, y in ys];", "repeats `for`", "`[m for part in parts for m in part]`"),
        ("cost[k for [k, p] in ps, [k, c] in cs]: p * c;", "repeats `for`", "write `for` in place of the `,`"),
        ("v: m[k for k in xs];", "is read nowhere else", "`x[[k for p in xs]]`"),
        ("v: m[k for k in xs].len;", "is read nowhere else", "`x[[k for p in xs]]`"),
    ] {
        let e = parse_program_str(src).expect_err(src);
        assert_eq!(e.code, "E-SYNTAX", "{src}");
        assert!(e.message.contains(message), "{src}: {}", e.message);
        assert!(e.help.as_deref().unwrap_or("").contains(help), "{src}: {:?}", e.help);
    }
    // a `,` after the last part is no join; a key that is a list a walk makes is one value
    assert!(parse_program_str("xs: [x for x in ys,];").is_ok());
    assert!(parse_program_str("v: m[[k for k in xs]];").is_ok());
    // and on a statement's left, a rule at that list key, not the keys of a walk
    assert!(matches!(stmt("m[[k for k in xs]]: 1;").right.kind, ExprKind::Struct { .. }));
}

#[test]
fn matches() {
    let e = parse_expr_str(
        "match n { 0 => \"zero\", > 0 => \"positive\", m: Int8 => m, [p, ..q] => p, { x: a } => a, 0 | 1 => 1, _: Str => 2, == Odd => Odd, _ => -128 }",
    )
    .unwrap();
    let ExprKind::Match { subject, arms } = e.kind else {
        panic!()
    };
    assert_eq!(subject.to_string(), "n");
    let shown: Vec<String> = arms.iter().map(|a| a.pattern.to_string()).collect();
    assert_eq!(
        shown,
        [
            "0",
            "(> 0)",
            "(m: Int8)",
            "[p, ..q]",
            "{ x: a }",
            "(0 | 1)",
            "(_: Str)",
            "(== Odd)",
            "_"
        ]
    );
    assert!(matches!(arms[0].pattern.kind, PatternKind::Test(_)));
    assert!(matches!(arms[2].pattern.kind, PatternKind::Within { .. }));
    assert!(matches!(arms[5].pattern.kind, PatternKind::Test(_)));
    assert!(matches!(arms[8].pattern.kind, PatternKind::Any));
    // trailing comma optional; the value looked at may be any expression but a bare struct
    assert_eq!(
        ex("match (a - b).amount { < 0 => Less, _ => Same }"),
        "match (a - b).amount { (< 0) => Less, _ => Same }"
    );
    assert_eq!(
        ex("match [left, right] { [a, b] => a, }"),
        "match [left, right] { [a, b] => a }"
    );
    assert_eq!(
        ex("Int8: match n { m => m }"),
        "(Int8: match n { m => m })"
    );
    assert!(parse_error("x: match a: { y: 1 } { _ => 1 };").contains("parentheses"));
}

#[test]
fn left_sides() {
    // a name, a pattern that takes apart, or a condition
    assert!(stmt("a: 3;").left.as_name().is_some());
    let s = stmt("[head, ..tail]: longer;");
    let Left::Pattern(p) = &s.left else { panic!() };
    assert_eq!(
        p.names()
            .iter()
            .map(|n| n.name.as_str())
            .collect::<Vec<_>>(),
        ["head", "tail"]
    );
    let s = stmt("[[a, b], { y: c }]: [pair, point];");
    let Left::Pattern(p) = &s.left else { panic!() };
    assert_eq!(
        p.names()
            .iter()
            .map(|n| n.name.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    assert!(matches!(
        stmt("{ x: across }: point;").left,
        Left::Pattern(Pattern {
            kind: PatternKind::Struct { .. },
            ..
        })
    ));
    assert!(matches!(stmt("lo <= hi: true;").left, Left::Condition(_)));
    assert!(matches!(stmt("b + 1: 10;").left, Left::Condition(_)));
    // `value -> name` and `&` are gone: the help writes them with `:`
    let e = parse_program_str("answer + 1 -> after;").err().expect("refused");
    assert!(e.message.contains("`->` is not part of the language"), "{}", e.message);
    assert_eq!(e.help.as_deref(), Some("write `after: answer + 1`"));
    let e = parse_program_str("k: Room & { w: 3 };").err().expect("refused");
    assert!(e.message.contains("`&` is not part of the language"), "{}", e.message);
    assert!(e.help.as_deref().unwrap_or("").contains("`Room: { w: 3 }`"), "{:?}", e.help);
    // a chain narrows from left to right, and is looser than `|`
    assert_eq!(stmt("x: Int32: >= 0;").right.to_string(), "(Int32: (>= 0))");
    assert_eq!(ex("(Int: >= 0) | Str"), "((Int: (>= 0)) | Str)");
    assert_eq!(ex("A: B | C"), "(A: (B | C))");
    // several statements about one name stay separate, in order
    let p = prog("a: Int32; a: > 0; b: a; a: 3;");
    let names: Vec<_> = p
        .statements()
        .map(|s| s.left.as_name().unwrap().name.clone())
        .collect();
    assert_eq!(names, ["a", "a", "b", "a"]);
}

#[test]
fn items() {
    let p = prog(
        "Leaf: id;\ninclude \"geo.graph\";\ninclude \"geo.graph\" as geo;\nextern List = graph_std::VecList;\nextern Readings = firmware::PoolVec<Reading, 64>;\nextern Thing;\nextern hypot: fn (F64, F64) => F64 = libm::hypot;\nextern clock: fn () => Int64;\n",
    );
    let shown: Vec<String> = p.items.iter().map(|i| i.to_string()).collect();
    assert_eq!(
        shown,
        [
            "Leaf: id;",
            "include \"geo.graph\";",
            "include \"geo.graph\" as geo;",
            "extern List = graph_std :: VecList;",
            "extern Readings = firmware :: PoolVec < Reading , 64 >;",
            "extern Thing;",
            "extern hypot: fn (F64, F64) => F64 = libm :: hypot;",
            "extern clock: fn () => Int64;",
        ]
    );
    // the words of the language are not names (but straight before a statement's `:`);
    // `store` is not a word of the book, `export` is (section 12)
    assert!(parse_error("x: match;").contains("word of the language"));
    assert!(parse_error("x: 1 + for;").contains("word of the language"));
    // `type` is a name like any other
    assert_eq!(ex("type"), "type");
    assert_eq!(ex("v.type"), "v.type");
    assert!(prog("store: 1;").items.len() == 1);
    assert!(parse_error("export x: 2;").contains("`export` is not part of the language"));
    assert_eq!(stmt("export: 2;").left.as_name().unwrap().name, "export");
    // what Rust sees is a setting: `x.build.visible: true;` is a statement like any other
    let p = prog("x: 1; x.build.visible: true; Reading.build.rust: \"crate::Reading\";");
    assert_eq!(p.items.len(), 3);
    assert_eq!(p.items[1].to_string(), "x.build.visible: true;");
}

#[test]
fn spans_give_lines() {
    let p = prog("a: 1;\n\nroom: { w: 3,\n  area: w * h };\n");
    let Item::Statement(s) = &p.items[1] else {
        panic!()
    };
    assert_eq!(line(s.span), 3);
    assert_eq!(line(s.left.span()), 3);
    let ExprKind::Struct { entries } = &s.right.kind else {
        panic!()
    };
    let Entry::Statement(area) = &entries[1] else {
        panic!()
    };
    assert_eq!(line_col(area.span), (4, 3));
    let ExprKind::Binary {
        op, op_span, right, ..
    } = &area.right.kind
    else {
        panic!()
    };
    assert_eq!(*op, BinOp::Mul);
    assert_eq!(line_col(*op_span), (4, 11));
    assert_eq!(line_col(right.span), (4, 13));
    // an error names where it is
    let e = parse_program_str("a: 1;\nb: (1 + ;\n").unwrap_err();
    assert_eq!(line(e.at), 2);
}

#[test]
fn errors_are_plain() {
    assert!(parse_error("a: 1").contains("`;`"));
    assert!(parse_error("a 1;").contains("`:`"));
    assert!(parse_error("a: f(x);").contains("`;`"));
    assert!(parse_error("a: b || c;").contains("`||`"));
    assert!(parse_error("a: match x { 1 2 };").contains("`=>`"));
    assert!(parse_error("a: { x: 1 y: 2 };").contains("`,`"));
}

#[test]
#[ignore = "prints every book program as parsed, for reading"]
fn dump_book() {
    for (line, info, text) in blocks() {
        if info != "graph" || NOT_PROGRAMS.iter().any(|(s, _)| text.contains(s)) {
            continue;
        }
        println!("--- line {line}\n{}", parse_program_str(&text).unwrap());
    }
}

// ---------------------------------------------------------------- texts with holes

#[test]
fn f_texts_are_short_for_template() {
    assert_eq!(
        ex(r#"f"{a} of {b:?}""#),
        r#"(Template: { template: "{} of {:?}", values: [a, b] })"#
    );
    assert_eq!(
        ex(r#"Html: f"<p>{name}</p>""#),
        r#"(Html: (Template: { template: "<p>{}</p>", values: [name] }))"#
    );
    // any expression in a hole; `{{` and `}}` are braces
    assert_eq!(
        ex(r#"f"{{{c.kind}}} {a * 2 + 1} {xs.len} {(c: { x: 1 }).y} {[x for x in xs]:?}""#),
        r#"(Template: { template: "{{{}}} {} {} {} {:?}", values: [c.kind, ((a * 2) + 1), xs.len, (c: { x: 1 }).y, [x for x in xs]] })"#
    );
    // a text inside a hole, its quotes escaped as in any text
    assert_eq!(
        ex(r#"f"{(join: { parts: xs, by: \", \" }).text}!""#),
        r#"(Template: { template: "{}!", values: [(join: { parts: xs, by: ", " }).text] })"#
    );
    // an f text inside a hole
    assert_eq!(
        ex(r#"f"<{f\"{a}\"}>""#),
        r#"(Template: { template: "<{}>", values: [(Template: { template: "{}", values: [a] })] })"#
    );
    // Rust's whole spec, after the first `:` outside brackets and texts
    assert_eq!(
        ex(r#"f"{a:+05} {b:#x} {c:*^9.3} {d:#?} {e:.2e} {g:<8}""#),
        r#"(Template: { template: "{:+05} {:#x} {:*^9.3} {:#?} {:.2e} {:<8}", values: [a, b, c, d, e, g] })"#
    );
    assert_eq!(
        ex(r#"f"{({ x: 1 }).x:>3}""#),
        r#"(Template: { template: "{:>3}", values: [{ x: 1 }.x] })"#
    );
    // `name$`: a position of a value put after the holes' values, once for each name
    assert_eq!(
        ex(r#"f"{x:>w$.p$} {y:w$}""#),
        r#"(Template: { template: "{:>2$.3$} {:2$}", values: [x, y, w, p] })"#
    );
    // the same escapes as any text, read before the holes are (as Rust's `format!` reads them)
    assert_eq!(
        ex(r#"f"\t{a}\n\u{7b}\u{7b}""#),
        r#"(Template: { template: "\t{}\n{{", values: [a] })"#
    );
    // a text with no holes, and `f` and `t` as names (`t"…"` is no more: a name and a text)
    assert_eq!(
        ex(r#"f"plain""#),
        r#"(Template: { template: "plain", values: [] })"#
    );
    assert_eq!(ex("f + t"), "(f + t)");
    // the parts are read where they are: `.len` of the text
    assert_eq!(
        ex(r#"f"{a}".len"#),
        r#"(Template: { template: "{}", values: [a] }).len"#
    );
}

#[test]
fn names_in_a_hole_are_those_where_the_text_is() {
    // `template` and `values` are not the fields of the struct `f"…"` is short for
    assert_eq!(
        ex(r#"f"{template} {values} {^template} {[template for template in xs]} {({ template }).template}""#),
        r#"(Template: { template: "{} {} {} {} {}", values: [^template, ^values, ^^template, [template for template in xs], { template: ^^template }.template] })"#
    );
    // so is `text`, the template's own text; `with` is a name like any other there
    assert_eq!(
        ex(r#"f"{text} {with}""#),
        r#"(Template: { template: "{} {}", values: [^text, with] })"#
    );
}

#[test]
fn hole_errors() {
    let e = parse_error(r#"x: f"{}";"#);
    assert!(e.contains("empty hole"), "{e}");
    let e = parse_error(r#"x: f"{0} {1:?}";"#);
    assert!(e.contains("position of `values`"), "{e}");
    let e = parse_error(r#"x: f"{a";"#);
    assert!(e.contains("not closed"), "{e}");
    let e = parse_error(r#"x: f"a }";"#);
    assert!(e.contains("closes no hole"), "{e}");
    let e = parse_error(r#"x: f"{a:q}";"#);
    assert!(e.contains("not a spec Rust knows"), "{e}");
    let e = parse_error(r#"x: f"{a:5.}";"#);
    assert!(e.contains("precision"), "{e}");
    let e = parse_error(r#"x: f"{a:.*}";"#);
    assert!(e.contains("`.p$`"), "{e}");
    let e = parse_error(r#"x: f"{a:1$}";"#);
    assert!(e.contains("`w$`"), "{e}");
    let e = parse_error(r#"x: f"{a:70000}";"#);
    assert!(e.contains("65535"), "{e}");
    let e = parse_error(r#"x: f"{a b}";"#);
    assert!(e.contains("in the hole"), "{e}");
}

#[test]
fn errors_in_a_hole_point_at_its_code() {
    // the `+` has nothing after it: the error is at the end of the hole's code
    let src = "a: 1;\nb:  f\"ab {a + } c {d:q}\";";
    let e = parse_program_str(src).unwrap_err();
    assert_eq!(line_col(e.at), (2, 15), "{}", e.message);
    // a name that is a word of the language, at its place
    let e = parse_program_str("a: 1;\nb: f\"{a} {a + match}\";").unwrap_err();
    assert_eq!(line_col(e.at).0, 2, "{}", e.message);
    // the code of a hole keeps its places, escaped quotes before it included
    let p = prog("a: 1;\nb: f\"{\\\"x\\\"} {a.len}\";");
    let Item::Statement(s) = &p.items[1] else {
        panic!()
    };
    let ExprKind::Binary { right, .. } = &s.right.kind else {
        panic!()
    };
    let ExprKind::Struct { entries } = &right.kind else {
        panic!()
    };
    let Entry::Statement(w) = &entries[1] else {
        panic!()
    };
    let ExprKind::List { items, .. } = &w.right.kind else {
        panic!()
    };
    assert_eq!(line_col(items[0].span), (2, 7));
    assert_eq!(line_col(items[1].span), (2, 15));
    // a bad spec points at the spec
    let e = parse_program_str("b: f\"{a:q}\";").unwrap_err();
    assert_eq!(line_col(e.at), (1, 9), "{}", e.message);
}

// ---------------------------------------------------------------- doc comments (section 2)

const DOCUMENTED: &str = r#"//! Rooms and what they cost.
//!
//! A second paragraph of the file's doc.

/// A room: its width and height, and the area they make.
///
/// ```
/// (Room: { w: 3, h: 4 }).area
/// ```
Room: {
    /// The width, in metres.
    w: Int32,
    h: Int32, // a plain comment is not kept
    /// Worked out from the other two.
    area: w * h,
};
//// four slashes: a plain comment
plain: 1;
/// An id of its own.
Closed: id;
sizes: [
    /// a doc comment inside a list documents nothing, and changes nothing
    1, 2,
];
/// dangling at the end of the file
"#;

#[test]
fn doc_comments_attach_to_the_statement_or_field_after_them() {
    let p = prog(DOCUMENTED);
    assert_eq!(
        p.doc.as_deref(),
        Some("Rooms and what they cost.\n\nA second paragraph of the file's doc.")
    );
    let room = p.statements().next().unwrap();
    assert_eq!(room.left.as_name().unwrap().name, "Room");
    let doc = room.doc.as_deref().unwrap();
    assert!(doc.starts_with("A room: its width and height"), "{doc}");
    assert!(doc.contains("```\n(Room: { w: 3, h: 4 }).area\n```"), "{doc}");
    let ExprKind::Struct { entries } = &room.right.kind else {
        panic!("a struct")
    };
    let docs: Vec<(String, Option<String>)> = entries
        .iter()
        .map(|e| match e {
            Entry::Statement(s) => (s.left.to_string(), s.doc.clone()),
            Entry::Copy { .. } | Entry::Rule(_) => panic!("no copies"),
        })
        .collect();
    assert_eq!(
        docs,
        vec![
            ("w".into(), Some("The width, in metres.".into())),
            ("h".into(), None),
            ("area".into(), Some("Worked out from the other two.".into())),
        ]
    );
    let plain = p.statements().nth(1).unwrap();
    assert_eq!(plain.left.to_string(), "plain");
    assert_eq!(plain.doc, None, "`////` is a plain comment");
    let tag = p.statements().find(|s| s.tag_name().is_some()).unwrap();
    assert_eq!(tag.doc.as_deref(), Some("An id of its own."));
}

#[test]
fn doc_comments_change_no_meaning() {
    // the same program with every comment taken out reads as the same tree
    let bare: String = DOCUMENTED
        .lines()
        .map(|l| l.split("//").next().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    let with = prog(DOCUMENTED);
    let without = prog(&bare);
    assert_eq!(with.to_string(), without.to_string());
    assert_eq!(without.doc, None);
    assert!(without.statements().all(|s| s.doc.is_none()));
}

#[test]
fn a_block_doc_comment_is_a_doc_too() {
    let s = stmt("/** Several\n lines. */\nx: 1;");
    assert_eq!(s.doc.as_deref(), Some("Several\nlines. "));
}

#[test]
fn tests_with_their_subject_left_out() {
    // an operator or a field read at the start: the subject is left out
    for src in ["x: Int: % 2 == 0;", "x: Str: .len <= 80;", "x: Int: * 2 + 1 > 10;"] {
        let p = prog(src);
        assert_eq!(p.items.len(), 1, "{src}");
    }
    // it ends in a comparison
    assert!(parse_error("x: Int: % 2;").contains("ends in a comparison"));
    // `.x` alone is a field name
    assert_eq!(ex(".x"), ".x");
}

/// `export` is gone (OPEN_QUESTIONS 79): Rust sees a name whose `build` says so, and the Rust
/// type that keeps a set's values is its `build.rust`. The parser says what to write instead.
#[test]
fn export_is_refused_with_what_to_write() {
    let e = graph_syntax::book::parse_program_str("x: 1;\nexport x;").unwrap_err();
    assert!(e.message.contains("`x.build.visible: true;`"), "{}", e.message);
    assert_eq!(e.fix.as_ref().map(|f| f.text.as_str()), Some("x.build.visible: true;"));
    let e = graph_syntax::book::parse_program_str("export Window = graph_std::PoolVec<u16, 8>;").unwrap_err();
    assert!(e.message.contains("`Window.build.rust: \"graph_std::PoolVec<u16, 8>\";`"), "{}", e.message);
    assert_eq!(
        e.fix.as_ref().map(|f| f.text.as_str()),
        Some("Window.build.rust: \"graph_std::PoolVec<u16, 8>\"; Window.build.visible: true;")
    );
    let e = graph_syntax::book::parse_program_str("export App: { db, page: db.len };").unwrap_err();
    assert!(e.message.contains("`App.build.visible: true;`"), "{}", e.message);
    assert!(e.help.as_deref().is_some_and(|h| h.contains("`App: …;`")), "{:?}", e.help);
}

/// `id` is a value unique to where it is written, given to a name as any value is; `{ id }`
/// is the field `id` with such a value (book, "Identity").
#[test]
fn id_is_a_value_and_a_field() {
    let p = prog("Odd: id;\nOnKey: { id, target: Str, key: Str };\nShout: Str: { id };");
    assert_eq!(p.items[0].to_string(), "Odd: id;");
    assert_eq!(p.statements().next().unwrap().tag_name().unwrap().name, "Odd");
    // `{ id }` is `{ id: id }`, by the ordinary shorthand
    assert_eq!(p.items[1].to_string(), "OnKey: { id: id, target: Str, key: Str };");
    assert_eq!(p.items[2].to_string(), "Shout: (Str: { id: id });");
    // the field may be written out, read with `.`, and named in a pattern
    assert_eq!(stmt("k: { id: Str };").to_string(), "k: { id: Str }");
    assert_eq!(stmt("k: e.id;").to_string(), "k: e.id");
    let arm = stmt("k: match e { { id: t } => t, _ => 0 };");
    assert!(arm.to_string().contains("{ id: t }"), "{arm}");
    // an `id` is shown by the name of the outermost statement it is written in, and by
    // the field of it it is written in
    let shown = |src: &str| {
        let mut out = Vec::new();
        for s in prog(src).statements() {
            s.each_expr(&mut |e| {
                if let ExprKind::Id { shown, field } = &e.kind {
                    out.push((shown.clone(), field.clone()));
                }
            });
        }
        out
    };
    assert_eq!(shown("Odd: id;"), [(Some("Odd".to_string()), None)]);
    assert_eq!(shown("OnKey: { id, key: Str };"), [(Some("OnKey".to_string()), None)]);
    assert_eq!(shown("[a, b]: [id, id];"), [(None, None), (None, None)]);
    assert_eq!(
        shown("Todos: { n: Int32, rows: [{ id: id[k] } for k in 0..n] };"),
        [(Some("Todos".to_string()), Some("rows".to_string()))]
    );
}

/// `id[k]`: one id per key `k` (book, "Identity"). Inside a `for`, an `id` with no key would
/// be one id for every member, so it does not build.
#[test]
fn an_id_in_a_for_has_a_key() {
    assert_eq!(stmt("rows: [{ id: id[n] } for n in 0..3];").to_string(), "rows: [{ id: id[n] } for n in (0..3)]");
    // `{ k: v for … }` too, and an `id[k]` anywhere in the member
    assert!(parse_program_str("m[k for k in [\"a\"]]: { id: id[k] };").is_ok());
    assert!(parse_program_str("rows: [[{ id: id[n] }, id[n + 1]] for n in 0..3];").is_ok());
    for src in [
        "rows: [{ id } for n in 0..3];",
        "rows: [{ id: id } for n in 0..3];",
        "rows: [[id[n], id] for n in 0..3];",
        "m[k for k in [\"a\"]]: { id };",
    ] {
        let e = parse_program_str(src).expect_err(src);
        assert_eq!(e.code, "E-ID-KEY", "{src}");
        assert!(e.message.contains("give each member a key of its own with `id[k]`"), "{}", e.message);
    }
    // outside a `for`, a bare `id` is one per place written
    assert!(parse_program_str("Kind: { id };\nthing: Kind: { id: id[0] };").is_ok());
    // `tag` is a name like any other now
    assert!(parse_program_str("tag: 3;").is_ok());
}
