//! The notebook file (`.notebook`): how a notebook of the REPL is stored, and the program it
//! stands for.
//!
//! A notebook is plain text, read a line at a time:
//!
//! - a run of `//!` lines is a **Markdown cell**, each line's `//!` (and one space after it)
//!   taken off; runs parted only by empty lines are one cell, so prose may have empty lines;
//! - every other block of lines (blocks are parted by an empty line outside brackets) is a
//!   **code cell**, written exactly as it is typed into the notebook. A block of `//` comments
//!   alone is the note at the top of the code cell after it.
//!
//! A code cell shows the value of its last declaration if, and only if, that declaration has
//! no `;` after it (`x: 3` shows 3, `x: 3;` nothing), as a cell typed into the notebook does.
//! A line that starts with `:` is a command of the REPL (`:type parse_port.value`), which shows
//! its answer.
//!
//! The program a notebook stands for (`program`) is its text with a `;` put after each code
//! cell's last declaration that has none, and each command line made a comment
//! (`// :type x`): line for line the notebook, so an error's line is the notebook's line.

/// One cell of a notebook: Markdown, or code as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub markdown: bool,
    pub text: String,
}

/// A run of lines of one block (`start..end`), all `//!` lines or none.
#[derive(Clone, Copy, Debug)]
struct Run {
    doc: bool,
    start: usize,
    end: usize,
}

/// Whether a line is a line of prose, `//!`.
fn is_doc(line: &str) -> bool {
    line.trim_start().starts_with("//!")
}

/// Whether a line is a command of the REPL (`:type x`).
fn is_command(line: &str) -> bool {
    line.trim_start().starts_with(':')
}

/// Scans a line's code: calls `code(i, c)` for each character outside a comment, with the
/// texts' state (`in_str`, `esc`) carried from line to line. Returns where its `//` comment
/// starts (or its length).
fn scan(line: &str, in_str: &mut bool, esc: &mut bool, mut code: impl FnMut(usize, char)) -> usize {
    let cs: Vec<(usize, char)> = line.char_indices().collect();
    let mut k = 0;
    while k < cs.len() {
        let (i, c) = cs[k];
        if *in_str {
            if *esc {
                *esc = false;
            } else if c == '\\' {
                *esc = true;
            } else if c == '"' {
                *in_str = false;
            }
        } else if c == '/' && cs.get(k + 1).is_some_and(|(_, d)| *d == '/') {
            return i;
        } else if c == '"' {
            *in_str = true;
        }
        code(i, c);
        k += 1;
    }
    line.len()
}

/// The runs of a notebook's lines, in order, each with the number of its block.
fn runs(lines: &[&str]) -> Vec<(usize, Run)> {
    let mut out: Vec<(usize, Run)> = Vec::new();
    let (mut depth, mut block, mut in_block) = (0i32, 0usize, false);
    let (mut in_str, mut esc) = (false, false);
    for (n, line) in lines.iter().enumerate() {
        if line.trim().is_empty() && depth <= 0 && !in_str {
            if in_block {
                block += 1;
                in_block = false;
            }
            continue;
        }
        in_block = true;
        let doc = is_doc(line);
        match out.last_mut() {
            Some((b, r)) if *b == block && r.doc == doc && r.end == n => r.end = n + 1,
            // an empty line inside brackets is part of the run it is in
            Some((b, r)) if *b == block && r.doc == doc && lines[r.end..n].iter().all(|l| l.trim().is_empty()) => r.end = n + 1,
            _ => out.push((block, Run { doc, start: n, end: n + 1 })),
        }
        if !doc {
            scan(line, &mut in_str, &mut esc, |_, c| match c {
                '{' | '[' | '(' => depth += 1,
                '}' | ']' | ')' => depth -= 1,
                _ => {}
            });
            // (a bracket inside a text is counted only outside texts)
        }
    }
    out
}

/// The cells of a notebook, in order.
pub fn cells(src: &str) -> Vec<Cell> {
    let lines: Vec<&str> = src.lines().collect();
    let mut out: Vec<Cell> = Vec::new();
    // `//` comments alone, waiting for the code after them
    let mut note: Vec<String> = Vec::new();
    // whether the last cell made is Markdown, and so takes the next run of `//!` lines
    let mut prose = false;
    for (_, run) in runs(&lines) {
        let text: Vec<&str> = lines[run.start..run.end].iter().map(|l| l.trim_end()).collect();
        if !run.doc {
            prose = false;
            let has_code = text.iter().any(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//"));
            note.extend(text.iter().map(|l| l.to_string()));
            if has_code {
                out.push(Cell { markdown: false, text: note.join("\n") });
                note.clear();
            } else {
                note.push(String::new());
            }
            continue;
        }
        let md: Vec<&str> = text
            .iter()
            .map(|l| {
                let t = l.trim_start().trim_start_matches("//!");
                t.strip_prefix(' ').unwrap_or(t)
            })
            .collect();
        let md = md.join("\n");
        match out.last_mut() {
            Some(c) if prose && note.is_empty() => {
                c.text.push_str("\n\n");
                c.text.push_str(&md);
            }
            _ => out.push(Cell { markdown: true, text: md }),
        }
        prose = true;
    }
    // comments with nothing after them go with the last cell
    while note.last().is_some_and(|l| l.is_empty()) {
        note.pop();
    }
    if !note.is_empty() {
        match out.last_mut() {
            Some(c) if !c.markdown => {
                c.text.push('\n');
                c.text.push_str(&note.join("\n"));
            }
            _ => out.push(Cell { markdown: false, text: note.join("\n") }),
        }
    }
    out
}

/// A notebook written from its cells: each Markdown cell as `//!` lines, cells parted by an
/// empty line. (`cells(&text(cs)) == cs` for cells that `cells` gives.)
pub fn text(cells: &[Cell]) -> String {
    let mut parts = Vec::new();
    for c in cells {
        if c.markdown {
            parts.push(c.text.lines().map(|l| if l.is_empty() { "//!".to_string() } else { format!("//! {l}") }).collect::<Vec<_>>().join("\n"));
        } else {
            parts.push(c.text.clone());
        }
    }
    let mut out = parts.join("\n\n");
    out.push('\n');
    out
}

/// The program a notebook stands for: its text, line for line, with a `;` after each code
/// cell's last declaration that has none, and each command line made a comment.
pub fn program(src: &str) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut out: Vec<String> = lines
        .iter()
        .map(|l| if is_command(l) && !is_doc(l) { format!("// {}", l.trim_start()) } else { l.to_string() })
        .collect();
    for (_, run) in runs(&lines) {
        if run.doc {
            continue;
        }
        // where the code of each line ends (before its comment), the texts' state carried
        let (mut in_str, mut esc) = (false, false);
        let mut last: Option<(usize, usize)> = None;
        for n in run.start..run.end {
            let line = out[n].clone();
            let mut end = None;
            scan(&line, &mut in_str, &mut esc, |i, c| {
                if !c.is_whitespace() {
                    end = Some(i + c.len_utf8());
                }
            });
            if let Some(e) = end {
                last = Some((n, e));
            }
        }
        if let Some((n, e)) = last {
            if !out[n][..e].ends_with(';') {
                out[n].insert(e, ';');
            }
        }
    }
    let mut text = out.join("\n");
    if src.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Whether a code cell reads as code: its statements (each `;` that is missing put back, its
/// commands left out) make a program, or the statements before its last make one and its last
/// is a question (an expression, `x + 1`).
pub fn reads(cell: &str) -> bool {
    let p = program(cell);
    if crate::book::parse_program_str(&p).is_ok() {
        return true;
    }
    // the last `;` outside brackets, texts and comments before the one at the end
    let code: Vec<(usize, char)> = {
        let mut out = Vec::new();
        let (mut in_str, mut esc) = (false, false);
        let mut at = 0;
        for line in p.split_inclusive('\n') {
            scan(line, &mut in_str, &mut esc, |i, c| out.push((at + i, c)));
            at += line.len();
        }
        out
    };
    let mut depth = 0i32;
    let mut semis = Vec::new();
    for &(i, c) in &code {
        match c {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            ';' if depth == 0 => semis.push(i),
            _ => {}
        }
    }
    let Some(&end) = semis.last() else { return false };
    let start = semis.len().checked_sub(2).map_or(0, |k| semis[k] + 1);
    let (before, last) = (&p[..start], &p[start..end]);
    (before.trim().is_empty() || crate::book::parse_program_str(before).is_ok()) && crate::book::parse_expr_str(last.trim()).is_ok()
}

/// The program file written beside a notebook (`name` is the notebook's file name) for the
/// tools that read programs (`cargo graph program` writes it): a line that says where it comes
/// from, then `program`.
pub fn program_file(name: &str, src: &str) -> String {
    format!("// Generated from `{name}` by `cargo graph program`: edit the notebook, not this file.\n{}", program(src))
}

/// A notebook laid out: each block of code (`format::format`), the prose and the empty lines
/// between blocks as they are. `Err` names a block whose layout would change what it means.
pub fn format(src: &str) -> Result<String, String> {
    let lines: Vec<&str> = src.split_inclusive('\n').collect();
    let bare: Vec<&str> = src.lines().collect();
    let rs = runs(&bare);
    // the blocks: from the first line of a block's first run to the last line of its last
    let mut blocks: Vec<(usize, usize, usize, bool)> = Vec::new();
    for (b, r) in &rs {
        match blocks.last_mut() {
            Some((b0, _, e, code)) if b0 == b => {
                *e = r.end;
                *code |= !r.doc;
            }
            _ => blocks.push((*b, r.start, r.end, !r.doc)),
        }
    }
    let mut out = String::new();
    let mut at = 0;
    for (_, s, e, code) in blocks {
        out.extend(lines[at..s].iter().copied());
        if !code {
            out.extend(lines[s..e].iter().copied());
            at = e;
            continue;
        }
        // the code between the block's command lines, each part laid out (a command, as it is)
        let mut k = s;
        while k < e {
            if is_command(lines[k]) {
                out.push_str(lines[k]);
                k += 1;
                continue;
            }
            let to = (k..e).find(|j| is_command(lines[*j])).unwrap_or(e);
            let part: String = lines[k..to].concat();
            let had_end = part.ends_with('\n');
            let mut laid = crate::format::format(&part);
            if !had_end {
                laid = laid.trim_end_matches('\n').to_string();
            } else if !laid.ends_with('\n') {
                laid.push('\n');
            }
            crate::format::same_meaning(&part, &laid).map_err(|why| format!("line {}: {why}", k + 1))?;
            out.push_str(&laid);
            k = to;
        }
        at = e;
    }
    out.extend(lines[at..].iter().copied());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(t: &str) -> Cell {
        Cell { markdown: true, text: t.into() }
    }
    fn code(t: &str) -> Cell {
        Cell { markdown: false, text: t.into() }
    }

    const NB: &str = "\
//! # Rooms
//!
//! A room has an *area*:

//! It is worked out from `w` and `h`.

/// A room: its width and height.
Room: { w: Int32, h: Int32, area: w * h };   // a struct

// the kitchen
kitchen: Room: { w: 3, h: 4 }
//! ## Kinds
Odd: tag;

p: {
    x: 1,

    y: 2,
}
:type p
";

    #[test]
    fn prose_and_code_cells() {
        assert_eq!(
            cells(NB),
            [
                md("# Rooms\n\nA room has an *area*:\n\nIt is worked out from `w` and `h`."),
                code("/// A room: its width and height.\nRoom: { w: Int32, h: Int32, area: w * h };   // a struct"),
                code("// the kitchen\nkitchen: Room: { w: 3, h: 4 }"),
                md("## Kinds"),
                code("Odd: tag;"),
                code("p: {\n    x: 1,\n\n    y: 2,\n}\n:type p"),
            ]
        );
        assert_eq!(cells(&text(&cells(NB))), cells(NB));
    }

    #[test]
    fn the_program_ends_each_cell_and_keeps_the_lines() {
        let p = program(NB);
        assert_eq!(p.lines().count(), NB.lines().count());
        assert!(p.contains("kitchen: Room: { w: 3, h: 4 };\n"), "{p}");
        assert!(p.contains("    y: 2,\n};\n// :type p\n"), "{p}");
        assert!(p.contains("area: w * h };   // a struct"), "{p}");
        assert_eq!(program("b: 2 // two; three\n"), "b: 2; // two; three\n");
        assert_eq!(program("s: \"a // b\"\n"), "s: \"a // b\";\n");
        assert_eq!(program("a: 1;\n"), "a: 1;\n");
    }

    #[test]
    fn a_cell_reads_or_not() {
        for ok in ["x: 3", "x: 3;", "a: 1;\na + 1", "a: 1;\n:type a", "// a note\nb: { c: 1 }  // shown"] {
            assert!(reads(ok), "{ok}");
        }
        for bad in ["x: {", "x: 3 +", "a: 1;\n)("] {
            assert!(!reads(bad), "{bad}");
        }
    }

    #[test]
    fn a_notebook_is_laid_out_a_block_at_a_time() {
        let laid = format("//! # A\n\nx:   3\n\np: { a:1,\n  b: 2 };\n").unwrap();
        assert_eq!(laid, "//! # A\n\nx: 3\n\np: { a: 1, b: 2 };\n");
        assert_eq!(format(&laid).unwrap(), laid);
        // a command is left as it is, the code around it laid out
        assert_eq!(format("a:  1;\n:type a\nb:  2\n").unwrap(), "a: 1;\n:type a\nb: 2\n");
    }
}
