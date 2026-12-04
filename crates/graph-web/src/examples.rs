//! The examples the page opens as notebooks: the tour (`examples/tour/`), the book's case
//! studies and an example of the inputs Runtime gives. They are part of the program, through
//! `include_str!` (no file is read while it runs).
//!
//! Each is stored as a notebook (`.notebook`, the format of `graph_syntax::notebook`): `//!`
//! prose is Markdown cells, and every other block is a code cell exactly as a reader types
//! it. A cell shows the value of its last declaration if, and only if, that declaration has
//! no `;`, here as in a cell typed into the page: the author decides by leaving the `;` off
//! or keeping it, and nothing else decides. The program each notebook stands for is written
//! beside it (`x.graph`, by `cargo graph program`) for the tools that read programs.

/// One example: a name for the menu, where it comes from, and its statements in order.
pub struct Example {
    pub id: &'static str,
    pub title: &'static str,
    /// Its notebook's text.
    pub source: &'static str,
    /// The directory of its file, from the repository's root: its `include`s are relative to
    /// it.
    pub dir: &'static str,
}

// the book's case studies, written as notebooks: their inputs are names in the first cell
// (the book's own files, which Rust runs, stay as they are)
const SENSOR: &str = include_str!("../examples/sensor.notebook");
const PLAIN_PAGE: &str = include_str!("../examples/plain_page.notebook");
const PAGE: &str = include_str!("../examples/page.notebook");

const INPUTS: &str = include_str!("../examples/inputs.notebook");
const TODOMVC: &str = include_str!("../examples/todomvc.notebook");
const THERMOSTAT: &str = include_str!("../examples/thermostat.notebook");
const ERROR_SETS: &str = include_str!("../examples/error_sets.notebook");

// The tour (`examples/tour/` at the root): small programs graded from names up, each one
// idea. `examples/WALKTHROUGH.md` reads them in order.
const HELLO: &str = include_str!("../../../examples/tour/01_hello.notebook");
const NARROWING: &str = include_str!("../../../examples/tour/02_narrowing.notebook");
const STRUCTS: &str = include_str!("../../../examples/tour/03_structs.notebook");
const LISTS: &str = include_str!("../../../examples/tour/04_lists.notebook");
const FOR: &str = include_str!("../../../examples/tour/05_for.notebook");
const MATCH: &str = include_str!("../../../examples/tour/06_match.notebook");
const SELF: &str = include_str!("../../../examples/tour/07_self.notebook");
const OPERATORS: &str = include_str!("../../../examples/tour/08_operators.notebook");
const TEXTS: &str = include_str!("../../../examples/tour/09_texts.notebook");
const RUST: &str = include_str!("../../../examples/tour/10_rust.notebook");
const UNITS_TOUR: &str = include_str!("../../../examples/tour/11_units.notebook");

const TOUR: &str = "examples/tour";

// Programs on events (`examples/events/`): one piece each, with a page to click.
const EV_INPUTS: &str = include_str!("../../../examples/events/01_inputs.notebook");
const EV_ON: &str = include_str!("../../../examples/events/02_on.notebook");
const EV_SERIES: &str = include_str!("../../../examples/events/03_series.notebook");
const EV_WATCHING: &str = include_str!("../../../examples/events/04_watching.notebook");
const EV_OUTSIDE: &str = include_str!("../../../examples/events/05_outside.notebook");
const EV_ROWS: &str = include_str!("../../../examples/events/06_rows.notebook");
const EV_THERMOSTAT: &str = include_str!("../../../examples/events/07_thermostat.notebook");
const EV_RATE: &str = include_str!("../../../examples/events/08_rate.notebook");

const EVENTS: &str = "examples/events";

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
        title: "Tour 2: sets and narrowing, `:`, `|`, `is` (sections 2 and 3)",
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
        title: "Tour 10: what Rust sees, scale and the counter (section 12)",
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
        id: "ev-inputs",
        title: "Events 1: things that handle events, and topics: a counter and a log (click it)",
        source: EV_INPUTS,
        dir: EVENTS,
    },
    Example {
        id: "ev-on",
        title: "Events 2: sending with send, back to itself, stepping over another list, choosing where",
        source: EV_ON,
        dir: EVENTS,
    },
    Example {
        id: "ev-series",
        title: "Events 3: a value step by step, a door and a smoothed reading",
        source: EV_SERIES,
        dir: EVENTS,
    },
    Example {
        id: "ev-watching",
        title: "Events 4: watching values with Changed",
        source: EV_WATCHING,
        dir: EVENTS,
    },
    Example {
        id: "ev-outside",
        title: "Events 5: the outside world, a file read and a timer",
        source: EV_OUTSIDE,
        dir: EVENTS,
    },
    Example {
        id: "ev-rows",
        title: "Events 6: a form, and rows of their own keyed by place",
        source: EV_ROWS,
        dir: EVENTS,
    },
    Example {
        id: "ev-thermostat",
        title: "Events 7: a thermostat with an alarm log",
        source: EV_THERMOSTAT,
        dir: EVENTS,
    },
    Example {
        id: "ev-rate",
        title: "Events 8: rates: a search box that waits, a pointer trail, readings in threes",
        source: EV_RATE,
        dir: EVENTS,
    },
    Example {
        id: "units",
        title: "Units (section 11)",
        source: crate::UNITS,
        dir: "",
    },
    Example {
        id: "error-sets",
        title: "A parser: inferred error sets and type assertions",
        source: ERROR_SETS,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "thermostat",
        title: "A thermostat: an application of inputs and outputs",
        source: THERMOSTAT,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "sensor",
        title: "A sensor (on events)",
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
        id: "todomvc",
        title: "TodoMVC: a page on events, with daisyUI (click it)",
        source: TODOMVC,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "inputs",
        title: "Inputs of many shapes (Runtime)",
        source: INPUTS,
        dir: "crates/graph-web/examples",
    },
];

/// One cell of an example: Markdown (from its `//!` lines) or code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExampleCell {
    pub code: String,
    pub markdown: bool,
}

impl ExampleCell {
    /// The cell as a code cell: a Markdown cell as `//!` lines, which code reads as comments.
    pub fn as_written(&self) -> String {
        if !self.markdown {
            return self.code.clone();
        }
        self.code
            .lines()
            .map(|l| {
                if l.is_empty() {
                    "//!".to_string()
                } else {
                    format!("//! {l}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The cells of an example: its notebook's (`graph_syntax::notebook::cells`), as written.
///
/// An `include` of a library names its file by its name alone: the tab it opens in
/// (`example_tabs`); an included file that is a part of the example is written in its place
/// (a program's text, read as a notebook: its statements end with `;`, and show nothing).
pub fn example_notebook(id: &str) -> Option<Vec<ExampleCell>> {
    let ex = EXAMPLES.iter().find(|e| e.id == id)?;
    let text = crate::includes_by_name(&inlined(ex.dir, ex.source));
    Some(
        graph_syntax::notebook::cells(&text)
            .into_iter()
            .map(|c| ExampleCell { code: c.text, markdown: c.markdown })
            .collect(),
    )
}

/// The code cells of an example (`example_notebook`), in order: what the program is made of
/// (a Markdown cell is empty to the program).
pub fn example_cells(id: &str) -> Option<Vec<String>> {
    Some(
        example_notebook(id)?
            .into_iter()
            .filter(|c| !c.markdown)
            .map(|c| c.code)
            .collect(),
    )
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

/// The tabs a notebook file opens beside its cells: each library it includes by name
/// (`include "units.graph";`, as a notebook saved from an example has it), with the files that
/// library includes, once.
pub fn included_libraries(src: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in src.lines() {
        let Some(path) = line.trim_start().strip_prefix("include \"").and_then(|r| r.split_once('"')).map(|(p, _)| p) else {
            continue;
        };
        let name = crate::file_name(path);
        if !LIBRARIES.contains(&name) {
            continue;
        }
        for (n, cells) in library_tabs(name).unwrap_or_default() {
            if !out.iter().any(|(m, _)| *m == n) {
                out.push((n, cells));
            }
        }
    }
    out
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

/// The cells of a file opened as a tab: one for each block of its text, as written (its
/// doc comments too: the tab is the file).
fn cells_of_text(source: &str) -> Vec<String> {
    let mut cells: Vec<String> = Vec::new();
    // comments waiting for the block they are about
    let mut note: Vec<String> = Vec::new();
    for code in blocks(source) {
        push_code(&mut cells, &mut note, code);
    }
    end_notes(&mut cells, note);
    cells
}

/// Adds a block of code to `cells`: a block of comments alone waits in `note` for the block
/// after it, parted from it by an empty line.
fn push_code(cells: &mut Vec<String>, note: &mut Vec<String>, mut code: Vec<String>) {
    let has_code = code.iter().any(|l| !l.trim_start().starts_with("//"));
    note.append(&mut code);
    if has_code {
        cells.push(note.join("\n"));
        note.clear();
    } else {
        note.push(String::new());
    }
}

/// Comments with nothing after them go with the last cell.
fn end_notes(cells: &mut Vec<String>, mut note: Vec<String>) {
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
/// brackets and texts. A `// silence: W-…` comment means something to the compiler, and is
/// kept at the end of the line it ends.
pub fn statements(src: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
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
        let mut ended_here = false;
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
                let comment: String = cs[i..].iter().collect();
                if comment[2..].trim_start().starts_with("silence:") {
                    match out.last_mut() {
                        // after the `;` of a statement ended on this line: it ends that one
                        Some((_, last)) if ended_here && kept.trim().is_empty() => {
                            last.push_str("  ");
                            last.push_str(comment.trim_end());
                        }
                        _ if !kept.trim().is_empty() || !cur.is_empty() => kept.push_str(comment.trim_end()),
                        _ => {}
                    }
                }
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
                    ended_here = true;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A notebook's cells as written: a cell shows its value only when its last declaration
    /// has no `;`, and the loader changes no cell.
    #[test]
    fn an_example_is_its_notebook_as_written() {
        for ex in EXAMPLES {
            let cells = example_notebook(ex.id).unwrap();
            assert!(!cells.is_empty(), "{}", ex.id);
            if ex.dir.is_empty() {
                continue;
            }
            // every code cell is in the notebook's text as it is
            for c in cells.iter().filter(|c| !c.markdown) {
                if !c.code.starts_with("include ") {
                    assert!(ex.source.contains(&c.code), "{}: {}", ex.id, c.code);
                }
            }
        }
        let hello = example_notebook("hello").unwrap();
        assert!(hello.iter().any(|c| !c.markdown && c.code.ends_with("answer: 42")));
    }

    /// The sensor's first code cell declares its window and ends with `;`: kept, it shows
    /// nothing.
    #[test]
    fn a_cell_of_inputs_keeps_its_semicolon() {
        let cells = example_notebook("sensor").unwrap();
        let decl = cells.iter().find(|c| !c.markdown && c.code.contains("Window:")).unwrap();
        assert!(decl.code.contains("Window: [UInt16; <= 8];"), "{}", decl.code);
        assert!(crate::values::defined_names(&decl.code).contains(&"Window".to_string()));
        assert_eq!(crate::values::defined_names("a: 1;\nb: Bool  // shown"), ["a", "b"]);
    }
}
