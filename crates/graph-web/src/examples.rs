//! The examples the page can type into the REPL: the tour (`examples/tour/`), the book's
//! case studies and an example of the inputs Runtime gives. They are part of the program, through
//! `include_str!` (no file is read while it runs).
//!
//! Loading one types its statements, one line each, as if the visitor had typed them: each
//! goes through `/api/line`, so it can be taken back with `:undo` or `:drop`, and the session
//! is the same as if it had been typed.

/// One example: a name for the menu, where it comes from, and its statements in order.
pub struct Example {
    pub id: &'static str,
    pub title: &'static str,
    /// Its program text.
    pub source: &'static str,
    /// The directory of its file, from the repository's root: its `include`s are relative to
    /// it.
    pub dir: &'static str,
}

// the book's case studies, written as notebooks: their inputs are names in the first cell
// (the book's own files, which Rust runs, stay as they are)
const SENSOR: &str = include_str!("../examples/sensor_notebook.graph");
const PLAIN_PAGE: &str = include_str!("../examples/plain_page.graph");
const PAGE: &str = include_str!("../examples/page_notebook.graph");

const INPUTS: &str = include_str!("../examples/inputs.graph");

// The tour (`examples/tour/` at the root): small programs graded from names up, each one
// idea. `examples/WALKTHROUGH.md` reads them in order.
const HELLO: &str = include_str!("../../../examples/tour/01_hello.graph");
const NARROWING: &str = include_str!("../../../examples/tour/02_narrowing.graph");
const STRUCTS: &str = include_str!("../../../examples/tour/03_structs.graph");
const LISTS: &str = include_str!("../../../examples/tour/04_lists.graph");
const FOR: &str = include_str!("../../../examples/tour/05_for.graph");
const MATCH: &str = include_str!("../../../examples/tour/06_match.graph");
const SELF: &str = include_str!("../../../examples/tour/07_self.graph");
const OPERATORS: &str = include_str!("../../../examples/tour/08_operators.graph");
const TEXTS: &str = include_str!("../../../examples/tour/09_texts.graph");
const RUST: &str = include_str!("../../../examples/tour/10_rust.graph");
const UNITS_TOUR: &str = include_str!("../../../examples/tour/11_units.graph");

const TOUR: &str = "examples/tour";

/// The examples, in the order of the menu.
pub const EXAMPLES: &[Example] = &[
    Example {
        id: "hello",
        title: "Tour 1: names (sections 1 and 2)",
        source: HELLO,
        dir: TOUR,
    },
    Example {
        id: "narrowing",
        title: "Tour 2: sets and narrowing, `&`, `|`, `is` (sections 2 and 3)",
        source: NARROWING,
        dir: TOUR,
    },
    Example {
        id: "room",
        title: "Tour 3: structs, Room and kitchen (sections 3 and 4)",
        source: STRUCTS,
        dir: TOUR,
    },
    Example {
        id: "lists",
        title: "Tour 4: lists, ranges, `[items; n]`, sets of lists (section 4)",
        source: LISTS,
        dir: TOUR,
    },
    Example {
        id: "ranks",
        title: "Tour 5: walking a list with `for` (sections 7 and 10)",
        source: FOR,
        dir: TOUR,
    },
    Example {
        id: "match",
        title: "Tour 6: match (section 5)",
        source: MATCH,
        dir: TOUR,
    },
    Example {
        id: "self",
        title: "Tour 7: names that mention themselves (section 8)",
        source: SELF,
        dir: TOUR,
    },
    Example {
        id: "vec2",
        title: "Tour 8: operators, Vec2 and `+` (section 9)",
        source: OPERATORS,
        dir: TOUR,
    },
    Example {
        id: "texts",
        title: "Tour 9: texts with holes, f\"…\", regexes, Html (sections 2 and 10)",
        source: TEXTS,
        dir: TOUR,
    },
    Example {
        id: "rust",
        title: "Tour 10: export to Rust, scale and the counter (section 12)",
        source: RUST,
        dir: TOUR,
    },
    Example {
        id: "trip",
        title: "Tour 11: a library included, the units (sections 11 and 12)",
        source: UNITS_TOUR,
        dir: TOUR,
    },
    Example {
        id: "units",
        title: "Units (section 11)",
        source: crate::UNITS,
        dir: "",
    },
    Example {
        id: "sensor",
        title: "A sensor (section 14)",
        source: SENSOR,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "plain-page",
        title: "Plain reactive HTML (inputs and outputs)",
        source: PLAIN_PAGE,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "page",
        title: "A reactive page (section 15)",
        source: PAGE,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "inputs",
        title: "Inputs of many shapes (Runtime)",
        source: INPUTS,
        dir: "crates/graph-web/examples",
    },
];

/// The cells an example is typed into: one for each block of the source (lines not parted
/// by an empty line), as written, its comments kept. A block of comments alone is the note
/// above the block after it. The list a tour ends with (`// What the REPL answers:`, then
/// `//   question => answer` lines) becomes question cells, one a question, each with the
/// answer to expect as a comment. An `include` names its file by its name alone: the tab it
/// opens in (`example_tabs`).
pub fn example_cells(id: &str) -> Option<Vec<String>> {
    let ex = EXAMPLES.iter().find(|e| e.id == id)?;
    Some(cells_of_text(&crate::includes_by_name(&inlined(ex.dir, ex.source))))
}

/// The files that are libraries: an example that includes one opens it as a tab. Any other
/// file an example includes (`pace.graph`, a part of the example) is put into the notebook
/// as cells in the place of its `include`.
pub const LIBRARIES: &[&str] = &["units.graph", "html.graph", "notebook.graph"];

/// The path (from the repository's root) and text of the file an `include` line names.
fn included(dir: &str, line: &str) -> Option<(String, &'static str)> {
    let t = line.trim_start();
    if !t.starts_with("include \"") {
        return None;
    }
    let at = from_root(dir, t);
    let path = at
        .strip_prefix("include \"")
        .and_then(|r| r.split_once('"'))
        .map(|(p, _)| p.to_string())?;
    let (_, text) = crate::FILES.iter().find(|(p, _)| *p == path)?;
    Some((path, text))
}

/// `src` (in `dir`) with each `include` of a file that is no library replaced by that file's
/// text (its own includes made relative to `dir`'s root, and the same done to them).
fn inlined(dir: &str, src: &str) -> String {
    let mut out = String::new();
    for line in src.split_inclusive('\n') {
        match included(dir, line) {
            Some((path, text)) if !LIBRARIES.contains(&crate::file_name(&path)) => {
                let sub = path.rsplit_once('/').map_or("", |(d, _)| d);
                // its includes, from the root, so that they read the same here
                let rooted: String = text
                    .split_inclusive('\n')
                    .map(|l| {
                        if l.trim_start().starts_with("include \"") {
                            from_root(sub, l.trim_start())
                        } else {
                            l.to_string()
                        }
                    })
                    .collect();
                out.push_str(&inlined("", &rooted));
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            _ => out.push_str(line),
        }
    }
    out
}

/// The tabs an example opens beside its cells: each file it includes, and each file those
/// include, once, in the order first included: (its name, its cells).
pub fn example_tabs(id: &str) -> Option<Vec<(String, Vec<String>)>> {
    let ex = EXAMPLES.iter().find(|e| e.id == id)?;
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    walk(ex.dir, ex.source, &mut out);
    Some(out)
}

/// The tabs a library of `FILES` opens when it is included (the include-library picker):
/// the file itself (by its name or path), then each file it includes, once.
pub fn library_tabs(name: &str) -> Option<Vec<(String, Vec<String>)>> {
    let (path, text) = crate::FILES
        .iter()
        .find(|(p, _)| crate::file_name(p) == name || *p == name)?;
    let mut out = vec![(
        crate::file_name(path).to_string(),
        cells_of_text(&crate::includes_by_name(text)),
    )];
    walk(path.rsplit_once('/').map_or("", |(d, _)| d), text, &mut out);
    Some(out)
}

/// Each file `src` (in `dir`) includes, and each file those include, once, as tabs.
fn walk(dir: &str, src: &str, out: &mut Vec<(String, Vec<String>)>) {
    for line in src.lines() {
        let t = line.trim_start();
        if !t.starts_with("include \"") {
            continue;
        }
        let at = from_root(dir, t);
        let Some(path) = at
            .strip_prefix("include \"")
            .and_then(|r| r.split_once('"'))
            .map(|(p, _)| p.to_string())
        else {
            continue;
        };
        let Some((_, text)) = crate::FILES.iter().find(|(p, _)| *p == path) else {
            continue;
        };
        let name = crate::file_name(&path).to_string();
        if out.iter().any(|(n, _)| *n == name) {
            continue;
        }
        // a file that is no library is in the notebook's cells, not a tab (`inlined`)
        if LIBRARIES.contains(&name.as_str()) {
            out.push((name, cells_of_text(&crate::includes_by_name(text))));
        }
        let sub = path.rsplit_once('/').map_or("", |(d, _)| d).to_string();
        walk(&sub, text, out);
    }
}

/// The cells of a program's text (`example_cells`).
fn cells_of_text(source: &str) -> Vec<String> {
    let mut cells: Vec<String> = Vec::new();
    // comments waiting for the block they are about
    let mut note: Vec<String> = Vec::new();
    for block in blocks(source) {
        let mut code: Vec<String> = Vec::new();
        let mut answers = false;
        for line in block {
            let t = line.trim_start();
            if t.starts_with("//")
                && t.trim_start_matches('/')
                    .trim()
                    .starts_with("What the REPL answers")
            {
                answers = true;
                if !code.is_empty() {
                    note.append(&mut code);
                }
                note.push(line);
                continue;
            }
            if answers {
                // `//   question => answer`
                let q = t.trim_start_matches('/').trim();
                if let Some((question, answer)) = q.rsplit_once(" => ") {
                    note.push(format!("{question}   // the answer: {answer}"));
                    cells.push(note.join("\n"));
                    note.clear();
                    continue;
                }
                note.push(line);
                continue;
            }
            code.push(line);
        }
        let has_code = code.iter().any(|l| !l.trim_start().starts_with("//"));
        if !has_code {
            // a note of its own, parted from what it is above by an empty line
            note.append(&mut code);
            note.push(String::new());
            continue;
        }
        note.append(&mut code);
        cells.push(note.join("\n"));
        note.clear();
    }
    // comments with nothing after them go with the last cell
    while note.last().is_some_and(|l| l.is_empty()) {
        note.pop();
    }
    if !note.is_empty() {
        match cells.last_mut() {
            Some(c) => {
                c.push('\n');
                c.push_str(&note.join("\n"));
            }
            None => cells.push(note.join("\n")),
        }
    }
    cells
}

/// A program's blocks: its lines, parted at each empty line outside brackets.
fn blocks(src: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut depth: i32 = 0;
    for line in src.lines() {
        if line.trim().is_empty() {
            if depth == 0 {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                continue;
            }
        }
        // the brackets the line opens and closes, outside texts and comments
        let (mut in_str, mut esc) = (false, false);
        let cs: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            if in_str {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
            } else if c == '/' && cs.get(i + 1) == Some(&'/') {
                break;
            } else {
                match c {
                    '"' => in_str = true,
                    '{' | '[' | '(' => depth += 1,
                    '}' | ']' | ')' => depth -= 1,
                    _ => {}
                }
            }
            i += 1;
        }
        cur.push(line.trim_end().to_string());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The statement, an `include "path"…;` written from `dir` written from the root instead.
fn from_root(dir: &str, st: &str) -> String {
    let Some(rest) = st.strip_prefix("include \"") else {
        return st.to_string();
    };
    let Some((path, after)) = rest.split_once('"') else {
        return st.to_string();
    };
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for p in path.split('/') {
        match p {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    format!("include \"{}\"{after}", parts.join("/"))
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
