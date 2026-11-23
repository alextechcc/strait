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
    /// Its program text.
    pub source: &'static str,
    /// The directory of its file, from the repository's root: its `include`s are relative to
    /// it.
    pub dir: &'static str,
}

const SENSOR: &str = include_str!("../../graph/examples/sensor/sensor.graph");
const PLAIN_PAGE: &str = include_str!("../examples/plain_page.graph");
const PAGE: &str = include_str!("../../graph/examples/reactive_page/page.graph");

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
        dir: "crates/graph/examples/sensor",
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
        dir: "crates/graph/examples/reactive_page",
    },
    Example {
        id: "inputs",
        title: "Inputs of many shapes (the Values view)",
        source: INPUTS,
        dir: "crates/graph-web/examples",
    },
];

/// The cells an example is typed into: one for each block of the source (statements not
/// parted by an empty line), each holding its statements as written, comments taken out.
/// An `include` names its file from the repository's root, where the programs typed here
/// are (`crate::FILES`): the path the file writes, from the file's directory.
pub fn example_cells(id: &str) -> Option<Vec<String>> {
    let ex = EXAMPLES.iter().find(|e| e.id == id)?;
    let mut cells: Vec<(usize, String)> = Vec::new();
    for (g, st) in statements(ex.source) {
        let st = from_root(ex.dir, &st);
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
