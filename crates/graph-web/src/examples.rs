//! The examples the page can type into the REPL: the tour (`examples/tour/`), the book's
//! case studies and an example of the inputs Runtime gives. They are part of the program, through
//! `include_str!` (no file is read while it runs).
//!
//! Each is written as a literate notebook (`example_notebook`): its `//!` prose becomes
//! Markdown cells, and its statements, a few at a time, code cells between them, each
//! showing the value of its last statement (unless a `// quiet` comment follows its `;`).
//! `.graph` files stay programs: comments do not change what they mean, so `cargo graph lint`
//! reads them as they are. `.repl` examples may also contain REPL inspection commands.

/// One example: a name for the menu, where it comes from, and its statements in order.
pub struct Example {
    pub id: &'static str,
    pub title: &'static str,
    /// Its program text.
    pub source: &'static str,
    /// When specified, only these named results are shown; other cells keep their semicolons.
    pub show: Option<&'static [&'static str]>,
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
const TODOMVC: &str = include_str!("../examples/todomvc.graph");
const THERMOSTAT: &str = include_str!("../examples/thermostat.graph");
const ERROR_SETS: &str = include_str!("../examples/error_sets.repl");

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
        show: None,
        dir: TOUR,
    },
    Example {
        id: "narrowing",
        title: "Tour 2: sets and narrowing, `:`, `|`, `is` (sections 2 and 3)",
        source: NARROWING,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "room",
        title: "Tour 3: structs, Room and kitchen (sections 3 and 4)",
        source: STRUCTS,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "lists",
        title: "Tour 4: lists, ranges, `[items; n]`, sets of lists (section 4)",
        source: LISTS,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "ranks",
        title: "Tour 5: walking a list with `for` (sections 7 and 10)",
        source: FOR,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "match",
        title: "Tour 6: match (section 5)",
        source: MATCH,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "self",
        title: "Tour 7: names that mention themselves (section 8)",
        source: SELF,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "vec2",
        title: "Tour 8: operators, Vec2 and `+` (section 9)",
        source: OPERATORS,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "texts",
        title: "Tour 9: texts with holes, f\"…\", regexes, Html (sections 2 and 10)",
        source: TEXTS,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "rust",
        title: "Tour 10: export to Rust, scale and the counter (section 12)",
        source: RUST,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "trip",
        title: "Tour 11: a library included, the units (sections 11 and 12)",
        source: UNITS_TOUR,
        show: None,
        dir: TOUR,
    },
    Example {
        id: "units",
        title: "Units (section 11)",
        source: crate::UNITS,
        show: None,
        dir: "",
    },
    Example {
        id: "error-sets",
        title: "A parser: inferred error sets and type assertions",
        source: ERROR_SETS,
        show: Some(&["good", "empty_input", "bad_text", "too_large", "negative"]),
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "thermostat",
        title: "A thermostat: an application of inputs and outputs",
        source: THERMOSTAT,
        show: None,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "sensor",
        title: "A sensor (section 14)",
        source: SENSOR,
        show: None,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "plain-page",
        title: "Plain reactive HTML (inputs and outputs)",
        source: PLAIN_PAGE,
        show: None,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "page",
        title: "A reactive page (section 15)",
        source: PAGE,
        show: None,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "todomvc",
        title: "TodoMVC: a page that keeps state, with daisyUI (click it)",
        source: TODOMVC,
        show: None,
        dir: "crates/graph-web/examples",
    },
    Example {
        id: "inputs",
        title: "Inputs of many shapes (Runtime)",
        source: INPUTS,
        show: None,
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

/// The cells an example is typed into, written as a literate notebook:
///
/// - a run of `//!` lines (a file doc comment, which a program means the same without) is a
///   Markdown cell, the `//!` taken off; runs parted only by empty lines are one cell, so a
///   long piece of prose may have empty lines in it;
/// - every other block of the source (lines not parted by an empty line) is a code cell, as
///   written: its `///` doc comments stay on the statement they are about, and its `//`
///   comments are kept. A block of `//` comments alone is the note above the block after it;
/// - a code cell shows the value of its last statement, as IPython's rule has it: when that
///   statement defines names, it is written without its `;` (which the notebook reads as
///   the same statement, shown). A cell that ends with `tag`, `include`, `export` or
///   `extern` shows nothing, and so does one whose last `;` is followed by a `// quiet`
///   comment (`sidebar: Component: { … };  // quiet: a large struct`): the example keeps
///   its `;`, as a reader would type it to see nothing. A cell that ends with an input's
///   statement (a name written as a set and nothing more that the program takes as a
///   value: `alarm: Bool;`) shows nothing either: the input has its control at that cell,
///   and its value is the one given there.
///
/// An example may select which named results to show with `Example::show`. All other
/// cells retain their semicolons, without requiring a comment in the displayed source.
///
/// An `include` of a library names its file by its name alone: the tab it opens in
/// (`example_tabs`); an included file that is a part of the example is written in its place.
pub fn example_notebook(id: &str) -> Option<Vec<ExampleCell>> {
    let ex = EXAMPLES.iter().find(|e| e.id == id)?;
    Some(literate_cells(
        &crate::includes_by_name(&inlined(ex.dir, ex.source)),
        ex.show,
    ))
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

/// Whether a line is a line of a file doc comment, `//!`.
fn is_file_doc(line: &str) -> bool {
    line.trim_start().starts_with("//!")
}

/// The literate cells of a program's text (`example_notebook`).
fn literate_cells(source: &str, show: Option<&[&str]>) -> Vec<ExampleCell> {
    let inputs = inputs_of(source);
    let mut out: Vec<ExampleCell> = Vec::new();
    let mut note: Vec<String> = Vec::new();
    // the code cells made since the last Markdown cell
    let mut code: Vec<String> = Vec::new();
    // whether the last cell made is Markdown, and so takes the next run of `//!` lines
    let mut prose = false;
    let flush = |out: &mut Vec<ExampleCell>, code: &mut Vec<String>| {
        out.extend(code.drain(..).map(|c| ExampleCell {
            code: if show.is_some_and(|selected| {
                statements(&c).last().is_none_or(|(_, last)| {
                    !crate::values::defined_names(last).iter().any(|name| selected.contains(&name.as_str()))
                })
            }) {
                c
            } else {
                shown(&c, &inputs)
            },
            markdown: false,
        }));
    };
    for block in blocks(source) {
        // the block's runs: `//!` lines, and the lines between them
        let mut k = 0;
        while k < block.len() {
            let doc = is_file_doc(&block[k]);
            let run: Vec<String> = block[k..]
                .iter()
                .take_while(|l| is_file_doc(l) == doc)
                .cloned()
                .collect();
            k += run.len();
            if !doc {
                push_code(&mut code, &mut note, run);
                prose = false;
                continue;
            }
            let text: Vec<&str> = run
                .iter()
                .map(|l| {
                    let t = l.trim_start().trim_start_matches("//!");
                    t.strip_prefix(' ').unwrap_or(t)
                })
                .collect();
            let text = text.join("\n");
            flush(&mut out, &mut code);
            match out.last_mut() {
                Some(c) if prose && note.is_empty() => {
                    c.code.push_str("\n\n");
                    c.code.push_str(&text);
                }
                _ => out.push(ExampleCell {
                    code: text,
                    markdown: true,
                }),
            }
            prose = true;
        }
    }
    end_notes(&mut code, note);
    flush(&mut out, &mut code);
    out
}

/// A code cell that shows its last statement: written without its `;` when that statement
/// defines names (not `tag`, `include`, `export` or `extern`, which define no value to show).
/// A statement whose `;` is followed on its line by a `// quiet` comment keeps its `;`, and
/// the cell shows nothing: the example's way of not showing a value too large to explain
/// anything (a component, a big struct).
fn shown(cell: &str, inputs: &[String]) -> String {
    let Some((_, last)) = statements(cell).pop() else {
        return cell.to_string();
    };
    let names = crate::values::defined_names(&last);
    if !names.is_empty() && names.iter().all(|n| inputs.contains(n)) {
        return cell.to_string();
    }
    let word = last
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or("");
    if !last.ends_with(';') || ["tag", "include", "export", "extern"].contains(&word) {
        return cell.to_string();
    }
    // the last `;` outside texts, comments and brackets
    let cs: Vec<char> = cell.chars().collect();
    let (mut in_str, mut esc, mut depth, mut at) = (false, false, 0i32, None);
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
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
            continue;
        } else {
            match c {
                '"' => in_str = true,
                '{' | '[' | '(' => depth += 1,
                '}' | ']' | ')' => depth -= 1,
                ';' if depth == 0 => at = Some(i),
                _ => {}
            }
        }
        i += 1;
    }
    let Some(i) = at else {
        return cell.to_string();
    };
    // `; // quiet…`: the example asks for the cell to be typed as written, showing nothing
    let after: String = cs[i + 1..].iter().take_while(|c| **c != '\n').collect();
    if after.trim_start().starts_with("// quiet") {
        return cell.to_string();
    }
    cs[..i].iter().chain(&cs[i + 1..]).collect()
}

/// The inputs of a program, as the notebook in runtime finds them from its text alone
/// (`values::roles`): the names written as a set and nothing more that it takes as values.
fn inputs_of(source: &str) -> Vec<String> {
    // (its prose, `//!` lines, taken out: a program reads them only at its start)
    let source: String = source.lines()
        .filter(|l| !is_file_doc(l) && !l.trim_start().starts_with(':'))
        .collect::<Vec<_>>().join("\n");
    let source = source.as_str();
    let roles = crate::values::roles(source, &[]);
    crate::values::defined_names(source)
        .into_iter()
        .filter(|n| roles.taken.contains(n) && !roles.computed.contains(n) && crate::flow::said_as_a_set(source, n))
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn md(code: &str) -> ExampleCell {
        ExampleCell {
            code: code.into(),
            markdown: true,
        }
    }
    fn code(code: &str) -> ExampleCell {
        ExampleCell {
            code: code.into(),
            markdown: false,
        }
    }

    #[test]
    fn file_doc_comments_become_markdown_cells() {
        let src = "\
//! # Rooms
//!
//! A room has an *area*:
//!
//! ```
//! kitchen.area
//! ```

//! It is worked out from `w` and `h`.

/// A room: its width and height.
Room: { w: Int32, h: Int32, area: w * h };   // a struct

// the kitchen
kitchen: Room: { w: 3, h: 4 };
//! ## Kinds
//! - a tag shows nothing
tag Odd;
";
        assert_eq!(
            literate_cells(src, None),
            [
                // two runs parted by an empty line are one cell
                md("# Rooms\n\nA room has an *area*:\n\n```\nkitchen.area\n```\n\nIt is worked out from `w` and `h`."),
                // `///` stays on its statement; the last statement shows its value
                code("/// A room: its width and height.\nRoom: { w: Int32, h: Int32, area: w * h }   // a struct"),
                // a note of `//` comments stays with the code after it
                code("// the kitchen\nkitchen: Room: { w: 3, h: 4 }"),
                // `//!` lines inside a block part it
                md("## Kinds\n- a tag shows nothing"),
                code("tag Odd;"),
            ]
        );
    }

    #[test]
    fn a_cell_shows_its_last_statement() {
        assert_eq!(shown("a: 1;\nb: a + 1;", &[]), "a: 1;\nb: a + 1");
        assert_eq!(shown("s: \"x;\"; // a; b;", &[]), "s: \"x;\" // a; b;");
        assert_eq!(
            shown("p: {\n  x: 1,\n};\n// after", &[]),
            "p: {\n  x: 1,\n}\n// after"
        );
        for quiet in [
            "tag Odd;",
            "export scale;",
            "include \"units.graph\";",
            "extern Order;",
        ] {
            assert_eq!(shown(quiet, &[]), quiet);
        }
        // a `// quiet` comment after the `;` keeps it: the cell shows nothing
        for quiet in [
            "a: 1;\nb: { x: a };  // quiet: a large struct",
            "b: {\n  x: 1,\n}; // quiet\n// after",
        ] {
            assert_eq!(shown(quiet, &[]), quiet);
        }
        // any other comment there does not
        assert_eq!(shown("b: 2; // two", &[]), "b: 2 // two");
        // an expression already shown is left as it is
        assert_eq!(shown("a: 1;\na + 1", &[]), "a: 1;\na + 1");
        // a cell that ends with an input's statement shows nothing: the input's control is there
        let ins = ["alarm".to_string()];
        assert_eq!(shown("avg: Float64;\nalarm: Bool;  // a comment", &ins), "avg: Float64;\nalarm: Bool;  // a comment");
    }

    #[test]
    fn only_selected_results_are_shown() {
        let cells = literate_cells(
            "Shape: { x: Int32 };\n\nanswer: (Shape: { x: 2 }).x;",
            Some(&["answer"]),
        );
        assert!(cells[0].code.ends_with(';'));
        assert!(!cells[1].code.ends_with(';'));
        let cells = cells.into_iter().enumerate().map(|(i, cell)| crate::notebook::Cell {
            id: format!("c{i}"),
            code: cell.code,
        }).collect();
        let r = crate::notebook::run("", cells);
        let outputs: Vec<_> = r.results.iter().map(|result| result.output.as_str()).collect();
        assert_eq!(outputs, ["", "2"]);
    }

    /// A set the program uses as the set of a field (a type) is no input: TodoMVC's `Id`,
    /// `Filter`, `Theme` and `Message`, the counter's `Count`. Given a value, it would narrow
    /// the set itself (every todo's id would be that one).
    #[test]
    fn a_set_used_as_a_type_is_no_input() {
        let ins = inputs_of(include_str!("../examples/todomvc.graph"));
        for set in ["Id", "Filter", "Theme", "Message", "Model", "Todo"] {
            assert!(!ins.iter().any(|n| n == set), "{set}: {ins:?}");
        }
        let counter = "Count: 0..=999;\ntag Inc;\ntag Reset;\nstep: { was: Count, message: Inc | Reset,\n    now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };\nexport step;\n";
        assert!(inputs_of(counter).is_empty(), "{:?}", inputs_of(counter));
        // a name the struct and the field are one value with (`{ celsius }`) is an input, and
        // so is one that narrows a field of a value the program reads (`user: author`)
        let thermo = "celsius: Float64;\nthermo: { celsius, hot: celsius > 25.0 };\n";
        assert_eq!(inputs_of(thermo), ["celsius"]);
        let comments = "author: Int;\ncomments: [{ user: author, text: Str }; _];\ncount: comments.len;\n";
        assert_eq!(inputs_of(comments), ["author"]);
        // `{ qty: amount }` in a struct nothing reads narrows `qty`; read, it takes `amount`
        assert!(inputs_of("amount: Int32;\norder: { qty: amount, twice: qty * 2 };\n").is_empty());
        assert_eq!(inputs_of("amount: Int32;\norder: { qty: amount, twice: qty * 2 };\ntotal: order.twice;\n"), ["amount"]);
    }

    /// The sensor's inputs, as the notebook finds them; its first code cell, which declares
    /// them, ends with `alarm: Bool;` kept (shown, it would be asked as a question), and
    /// `alarm` is one of the names it defines (its control is at that cell).
    #[test]
    fn a_cell_of_inputs_shows_no_question() {
        let cells = example_notebook("sensor").unwrap();
        let ins = inputs_of(SENSOR);
        for n in ["samples", "avg", "last", "alarm"] {
            assert!(ins.contains(&n.to_string()), "{n}: {ins:?}");
        }
        assert!(!ins.iter().any(|n| n == "Window" || n == "limit"), "{ins:?}");
        let decl = cells.iter().find(|c| !c.markdown && c.code.contains("alarm:")).unwrap();
        assert!(decl.code.contains("alarm:   Bool;"), "{}", decl.code);
        assert!(crate::values::defined_names(&decl.code).contains(&"alarm".to_string()));
        // a last statement written without its `;` is one of the names a cell defines
        assert_eq!(crate::values::defined_names("a: 1;\nb: Bool  // shown"), ["a", "b"]);
    }
}
