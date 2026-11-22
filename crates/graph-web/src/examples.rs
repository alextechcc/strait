//! The examples the page can type into the REPL: the tour (`examples/tour/`), the book's
//! case studies and the Values view's inputs. They are part of the program, through
//! `include_str!` (no file is read while it runs).
//!
//! Loading one types its statements, one line each, as if the visitor had typed them: each
//! goes through `/api/line`, so it can be taken back with `:undo` or `:drop`, and the session
//! is the same as if it had been typed.

/// One example: a name for the menu, where it comes from, and its statements in order.
pub struct Example {
    pub id: &'static str,
    pub title: &'static str,
    /// Its program text; empty when it is put together from several files (`units`,
    /// `sensor`: see `example_cells`).
    pub source: &'static str,
    /// What was left out, and why (empty when nothing was).
    pub dropped: &'static str,
}

const UNITS_LIBRARY: &str = include_str!("../../graph/examples/units/units.graph");
const HTML_LIBRARY: &str = include_str!("../../graph-html/html.graph");
const SENSOR: &str = include_str!("../../graph/examples/sensor/sensor.graph");
const PLAIN_PAGE: &str = include_str!("../examples/plain_page.graph");
const PAGE: &str = include_str!("../../graph/examples/reactive_page/page.graph");

const INPUTS: &str = include_str!("../examples/inputs.graph");

// The tour (`examples/tour/` at the root): small programs graded from names up.
const HELLO: &str = include_str!("../../../examples/tour/01_hello.graph");
const STRUCTS: &str = include_str!("../../../examples/tour/02_structs.graph");
const NARROWING: &str = include_str!("../../../examples/tour/03_narrowing.graph");
const LISTS: &str = include_str!("../../../examples/tour/04_lists_for.graph");
const MATCH: &str = include_str!("../../../examples/tour/05_match.graph");
const SETS: &str = include_str!("../../../examples/tour/06_sets_regex.graph");
const OPERATORS: &str = include_str!("../../../examples/tour/07_operators.graph");
const TEXTS: &str = include_str!("../../../examples/tour/08_texts.graph");
const RUST: &str = include_str!("../../../examples/tour/09_rust.graph");

/// The examples, in the order of the menu.
pub const EXAMPLES: &[Example] = &[
    Example { id: "hello", title: "Tour 1: names (section 2)", source: HELLO, dropped: "" },
    Example { id: "room", title: "Tour 2: structs, Room and kitchen (sections 3 and 4)", source: STRUCTS, dropped: "" },
    Example { id: "narrowing", title: "Tour 3: narrowing, `&` and `|` (section 3)", source: NARROWING, dropped: "" },
    Example { id: "ranks", title: "Tour 4: lists and `for` (sections 4, 7 and 10)", source: LISTS, dropped: "" },
    Example { id: "shapes", title: "Tour 5: match, and a name that mentions itself (sections 5 and 8)", source: MATCH, dropped: "" },
    Example { id: "words", title: "Tour 6: sets, regexes and `is` (sections 2 and 5)", source: SETS, dropped: "" },
    Example { id: "vec2", title: "Tour 7: operators, Vec2 and `+` (section 9)", source: OPERATORS, dropped: "" },
    Example { id: "texts", title: "Tour 8: texts with holes, f\"…\" (sections 2 and 10)", source: TEXTS, dropped: "" },
    Example { id: "rust", title: "Tour 9: export to Rust (section 12)", source: RUST, dropped: "" },
    Example { id: "units", title: "Units (section 11)", source: "", dropped: "" },
    Example {
        id: "sensor",
        title: "A sensor (section 14)",
        source: "",
        dropped: "`include \"units.graph\"` (its units are typed first instead) and the `export … = graph_std::PoolVec<…>` lines, which name Rust stores and are for `graph!` only",
    },
    Example {
        id: "plain-page",
        title: "Plain reactive HTML (inputs and outputs)",
        source: PLAIN_PAGE,
        dropped: "`include \"html.graph\"` (what the page reads of the HTML library is typed in its first cell instead)",
    },
    Example { id: "page", title: "A reactive page (section 15)", source: PAGE, dropped: "" },
    Example { id: "inputs", title: "Inputs of many shapes (the Values view)", source: INPUTS, dropped: "" },
];

/// The cells an example is typed into: one for each block of the source (statements not
/// parted by an empty line), each holding its statements as written, comments taken out.
pub fn example_cells(id: &str) -> Option<Vec<String>> {
    let ex = EXAMPLES.iter().find(|e| e.id == id)?;
    let groups = match id {
        // the units library and `pace`, as one text (`crate::units`)
        "units" => statements(crate::units()),
        // the sensor's units, then its own statements, without what only `graph!` reads
        "sensor" => after(statements(UNITS_LIBRARY), SENSOR, true),
        // what the page reads of the HTML library, in the cell of its first statements
        "plain-page" => {
            let library = needed(HTML_LIBRARY, ex.source)
                .into_iter()
                .map(|s| (0, s))
                .collect();
            let mut v = after(library, ex.source, false);
            let first = v.iter().map(|x| x.0).find(|g| *g > 0).unwrap_or(0);
            for x in v.iter_mut().filter(|x| x.0 == first) {
                x.0 = 0;
            }
            v
        }
        _ => statements(ex.source),
    };
    let mut cells: Vec<(usize, String)> = Vec::new();
    for (g, st) in groups {
        match cells.last_mut() {
            Some((lg, c)) if *lg == g => {
                c.push('\n');
                c.push_str(&st);
            }
            _ => cells.push((g, st)),
        }
    }
    Some(cells.into_iter().map(|(_, c)| c).collect())
}

/// The statements typed first (`first`, for what `src` includes), then those of `src` after
/// them, in blocks of their own: without its `include` lines, and without its `export` lines
/// when `drop_exports`.
fn after(mut first: Vec<(usize, String)>, src: &str, drop_exports: bool) -> Vec<(usize, String)> {
    let k = first.last().map_or(0, |x| x.0 + 1);
    first.extend(
        statements(src)
            .into_iter()
            .filter(|(_, s)| {
                !s.starts_with("include ") && !(drop_exports && s.starts_with("export "))
            })
            .map(|(g, s)| (g + k, s)),
    );
    first
}

/// The statements of `library` that `program` reads: those defining a name it writes, those
/// their statements read in turn, and those made only of names kept (`Node: Open | Text |
/// Close`, the choice the Rust form of a list of nodes is named by), in the library's order.
fn needed(library: &str, program: &str) -> Vec<String> {
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let lib: Vec<(String, String)> = statements(library)
        .into_iter()
        .map(|(_, s)| (s.split(':').next().unwrap_or("").trim().to_string(), s))
        .collect();
    let mut want: Vec<String> = words(program);
    let mut keep = vec![false; lib.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (k, (name, st)) in lib.iter().enumerate() {
            let kept = |w: &String| lib.iter().zip(&keep).any(|((n, _), k)| n == w && *k);
            let reads: Vec<String> = words(st)
                .into_iter()
                .filter(|w| w != name && lib.iter().any(|(n, _)| n == w))
                .collect();
            if !keep[k] && (want.contains(name) || (!reads.is_empty() && reads.iter().all(kept))) {
                keep[k] = true;
                want.extend(words(st));
                changed = true;
            }
        }
    }
    lib.into_iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|((_, s), _)| s)
        .collect()
}

/// A program's statements, in order, each with the number of its block (blocks are parted by
/// an empty line): `//` comments taken out (outside texts), split at each `;` outside
/// brackets and texts.
pub fn statements(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth: i32 = 0;
    let mut group = 0;
    let mut blank = false;
    for line in src.lines() {
        if line.trim().is_empty() {
            if depth == 0 && cur.trim().is_empty() {
                blank = true;
            }
            continue;
        }
        let mut in_str = false;
        let mut esc = false;
        let cs: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut kept = String::new();
        while i < cs.len() {
            let c = cs[i];
            if in_str {
                kept.push(c);
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
                i += 1;
                continue;
            }
            if c == '/' && cs.get(i + 1) == Some(&'/') {
                break;
            }
            match c {
                '"' => in_str = true,
                '{' | '[' | '(' => depth += 1,
                '}' | ']' | ')' => depth -= 1,
                _ => {}
            }
            kept.push(c);
            if c == ';' && depth == 0 {
                let s = if cur.is_empty() {
                    kept.trim().to_string()
                } else {
                    format!("{cur}\n{}", kept.trim_end())
                };
                if !s.trim().is_empty() {
                    if blank && !out.is_empty() {
                        group += 1;
                    }
                    blank = false;
                    out.push((group, s.trim().to_string()));
                }
                cur.clear();
                kept.clear();
            }
            i += 1;
        }
        if !kept.trim().is_empty() {
            if !cur.is_empty() {
                cur.push('\n');
            }
            cur.push_str(kept.trim_end());
        }
    }
    let s = cur.trim();
    if !s.is_empty() {
        if blank && !out.is_empty() {
            group += 1;
        }
        out.push((group, s.to_string()));
    }
    out
}
