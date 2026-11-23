//! What the model may call: the tools' JSON schemas, a check of each call against its
//! schema, the repair of arguments that are nearly JSON, and the read-only tools over the
//! book (the pages of `book/src`, built in by `build.rs`) and the library (the Library
//! pane's entries).
//!
//! None of these reaches a file, a shell or the network: the book is strings in the
//! program, the library a table, and the notebook what the browser sent.

use crate::library;
use serde_json::{json, Value};

/// The most text one tool result may give the model.
pub const MAX_RESULT: usize = 6000;

/// The tools, as the chat API takes them.
pub fn schemas() -> Value {
    let f = |name: &str, about: &str, params: Value| json!({ "type": "function", "function": { "name": name, "description": about, "parameters": params } });
    let obj = |props: Value, req: &[&str]| json!({ "type": "object", "properties": props, "required": req });
    let text = |about: &str, max: usize| json!({ "type": "string", "description": about, "maxLength": max });
    json!([
        f("read_cells", "The notebook's cells: each one's id, number and text, with what it gives when run.", obj(json!({}), &[])),
        f("read_cell", "One cell's text and what it gives when run.", obj(json!({ "cell_id": text("the cell's id (or its number)", 100) }), &["cell_id"])),
        f(
            "run_cells",
            "Runs the notebook with the changes you give here applied, without changing it, and gives what every cell gives (its value, or its error). Use it to check a change before you make it. With no changes it runs the notebook as it is.",
            obj(json!({
                "edits": { "type": "array", "maxItems": 50, "description": "cells whose text is replaced", "items": obj(json!({ "cell_id": text("the cell's id", 100), "new_text": text("the cell's whole new text", 40000) }), &["cell_id", "new_text"]) },
                "new_cells": { "type": "array", "maxItems": 20, "description": "cells added", "items": obj(json!({ "after_id": text("the cell it goes after; empty for the end", 100), "text": text("the new cell's text", 40000) }), &["text"]) },
                "deletes": { "type": "array", "maxItems": 50, "description": "ids of cells taken out", "items": text("a cell's id", 100) }
            }), &[]),
        ),
        f("search_book", "Searches the book (the language's reference) for words; gives the pages that mention them most, each with its name (chapter/page).", obj(json!({ "query": text("words to look for", 300) }), &["query"])),
        f("read_book", "Reads a chapter of the book (e.g. \"match\": its pages one after the other) or one page (e.g. \"match/arms-over-structs\"), by the name search_book gives. Long ones come in parts.", obj(json!({ "page": text("the chapter or page, e.g. match or set-operations/copying", 100), "part": { "type": "integer", "description": "which part, from 1" } }), &["page"])),
        f("list_library", "What the library gives, grouped: each entry's name, what you give it and what you read.", obj(json!({}), &[])),
        f("read_library_entry", "One library entry in full, with an example.", obj(json!({ "name": text("the entry's name, e.g. split", 100) }), &["name"])),
        f("propose_edit", "Replaces one cell's text, in the person's notebook, at once (no approval; the person sees the change and can undo it). Check it with run_cells first.", obj(json!({ "cell_id": text("the cell's id", 100), "new_text": text("the cell's whole new text", 40000), "why": text("one sentence: what the change does", 600) }), &["cell_id", "new_text", "why"])),
        f("propose_new_cell", "Adds a cell to the person's notebook, at once (no approval; the person sees it and can undo it). Check it with run_cells first.", obj(json!({ "after_id": text("the cell it goes after; empty for the end", 100), "text": text("the new cell's text", 40000), "why": text("one sentence: what it does", 600) }), &["text", "why"])),
        f("propose_delete", "Takes a cell out of the person's notebook, at once (no approval; the person sees it and can undo it).", obj(json!({ "cell_id": text("the cell's id", 100), "why": text("one sentence: why", 600) }), &["cell_id", "why"])),
    ])
}

/// The names of the tools.
pub fn names() -> Vec<String> {
    schemas()
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| t["function"]["name"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Checks `args` against the named tool's parameters: what is wrong, if anything.
pub fn check(name: &str, args: &Value) -> Result<(), String> {
    let all = schemas();
    let Some(t) = all
        .as_array()
        .and_then(|a| a.iter().find(|t| t["function"]["name"] == name))
    else {
        return Err(format!(
            "there is no tool named {name:?}; the tools are {}",
            names().join(", ")
        ));
    };
    fits(&t["function"]["parameters"], args, "arguments")
}

fn fits(schema: &Value, v: &Value, at: &str) -> Result<(), String> {
    match schema["type"].as_str().unwrap_or("") {
        "object" => {
            let Some(o) = v.as_object() else {
                return Err(format!("{at} must be an object"));
            };
            for r in schema["required"].as_array().into_iter().flatten() {
                let r = r.as_str().unwrap_or("");
                if !o.contains_key(r) || o[r].is_null() {
                    return Err(format!("{at} needs `{r}`"));
                }
            }
            if let Some(props) = schema["properties"].as_object() {
                for (k, s) in props {
                    if let Some(x) = o.get(k) {
                        if !x.is_null() {
                            fits(s, x, &format!("`{k}`"))?;
                        }
                    }
                }
            }
            Ok(())
        }
        "string" => {
            let Some(s) = v.as_str() else {
                return Err(format!("{at} must be a text"));
            };
            if let Some(m) = schema["maxLength"].as_u64() {
                if s.chars().count() as u64 > m {
                    return Err(format!("{at} is longer than {m} characters"));
                }
            }
            Ok(())
        }
        "integer" => match v.as_i64() {
            Some(_) => Ok(()),
            None => Err(format!("{at} must be a whole number")),
        },
        "array" => {
            let Some(a) = v.as_array() else {
                return Err(format!("{at} must be a list"));
            };
            if let Some(m) = schema["maxItems"].as_u64() {
                if a.len() as u64 > m {
                    return Err(format!("{at} has more than {m} items"));
                }
            }
            for (k, x) in a.iter().enumerate() {
                fits(&schema["items"], x, &format!("{at}[{k}]"))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Reads a call's arguments, repairing what small models get wrong: code fences around
/// them, text before or after the object, raw line ends inside texts, trailing commas,
/// missing closing braces. `None` when they still are not an object.
pub fn parse_args(raw: &str) -> Option<Value> {
    let t = raw.trim();
    if t.is_empty() {
        return Some(json!({}));
    }
    let object = |s: &str| {
        serde_json::from_str::<Value>(s)
            .ok()
            .filter(Value::is_object)
    };
    if let Some(v) = object(t) {
        return Some(v);
    }
    // a JSON text holding the object
    if let Some(v) = serde_json::from_str::<Value>(t)
        .ok()
        .and_then(|v| v.as_str().and_then(object))
    {
        return Some(v);
    }
    let mut s = t
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim()
        .to_string();
    if let (Some(a), Some(b)) = (s.find('{'), s.rfind('}')) {
        if a < b {
            s = s[a..=b].to_string();
        }
    } else if let Some(a) = s.find('{') {
        s = s[a..].to_string();
    }
    let s = escape_raw_controls(&s);
    let s = drop_trailing_commas(&s);
    if let Some(v) = object(&s) {
        return Some(v);
    }
    let closed = close_open(&s);
    object(&closed)
}

/// Line ends and tabs written raw inside texts, escaped.
fn escape_raw_controls(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let (mut inside, mut esc) = (false, false);
    for c in s.chars() {
        if inside {
            if esc {
                esc = false;
                out.push(c);
                continue;
            }
            match c {
                '\\' => {
                    esc = true;
                    out.push(c);
                }
                '"' => {
                    inside = false;
                    out.push(c);
                }
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        } else {
            if c == '"' {
                inside = true;
            }
            out.push(c);
        }
    }
    out
}

/// `,` just before `}` or `]` (outside texts) taken out.
fn drop_trailing_commas(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let (mut inside, mut esc) = (false, false);
    for (i, &c) in cs.iter().enumerate() {
        if inside {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                inside = false;
            }
            continue;
        }
        if c == '"' {
            inside = true;
        }
        if c == ',' {
            let next = cs[i + 1..].iter().find(|x| !x.is_whitespace());
            if matches!(next, Some('}') | Some(']') | None) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// A text left open closed, then each open `[` and `{` closed.
fn close_open(s: &str) -> String {
    let mut stack = Vec::new();
    let (mut inside, mut esc) = (false, false);
    for c in s.chars() {
        if inside {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                inside = false;
            }
            continue;
        }
        match c {
            '"' => inside = true,
            '{' => stack.push('}'),
            '[' => stack.push(']'),
            '}' | ']' => {
                stack.pop();
            }
            _ => {}
        }
    }
    let mut out = s.to_string();
    if inside {
        out.push('"');
    }
    while let Some(c) = stack.pop() {
        out.push(c);
    }
    out
}

/// Text cut to at most `max` characters, saying how much was left out.
pub fn cap(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let kept: String = s.chars().take(max).collect();
    format!("{kept}\n… ({} more characters left out)", n - max)
}

// ---------------------------------------------------------------- the book

/// One page of the book: its path under `book/src` (`match/arms-over-structs.md`), its title
/// as `SUMMARY.md` gives it, and its text.
pub struct Page {
    pub path: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/book_pages.rs"));

impl Page {
    /// The chapter the page is in: the directory of its path (`match`), empty for the
    /// book's first page.
    pub fn chapter(&self) -> &'static str {
        self.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
    }

    /// What the model writes to read it: `match` for a chapter's first page,
    /// `match/arms-over-structs` for another.
    pub fn name(&self) -> String {
        let p = self.path.trim_end_matches(".md");
        p.strip_suffix("/README").unwrap_or(p).to_string()
    }
}

/// The book's chapters: each one's name and title, in the book's order.
fn chapters() -> Vec<(String, &'static str)> {
    PAGES
        .iter()
        .filter(|p| p.path.ends_with("README.md") && !p.chapter().is_empty())
        .map(|p| (p.name(), p.title))
        .collect()
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| w.len() >= 2)
        .map(String::from)
        .collect()
}

/// The book's pages that mention the query's words most.
pub fn search_book(query: &str) -> String {
    let q = words(query);
    if q.is_empty() {
        return "give one or more words to look for".into();
    }
    let mut scored: Vec<(usize, &Page)> = PAGES
        .iter()
        .map(|s| {
            let title = s.title.to_lowercase();
            let body = words(s.text);
            let score: usize = q
                .iter()
                .map(|w| {
                    body.iter().filter(|b| *b == w).count()
                        + if title.contains(w.as_str()) { 8 } else { 0 }
                })
                .sum();
            let covered = q
                .iter()
                .filter(|w| title.contains(w.as_str()) || body.contains(w))
                .count();
            (score * covered, s)
        })
        .filter(|(n, _)| *n > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    if scored.is_empty() {
        return format!("nothing in the book mentions {query:?}");
    }
    let mut out = String::new();
    for (_, s) in scored.iter().take(6) {
        out.push_str(&format!("{}: {}\n", s.name(), s.title));
        let lines: Vec<&str> = s.text.lines().skip(1).collect();
        let hit = lines.iter().position(|l| {
            let l = l.to_lowercase();
            q.iter().any(|w| l.contains(w.as_str()))
        });
        if let Some(h) = hit {
            let from = h.saturating_sub(1);
            let snippet: Vec<&str> = lines[from..(h + 3).min(lines.len())].to_vec();
            out.push_str(&cap(&snippet.join("\n"), 400));
            out.push_str("\n\n");
        }
    }
    out.push_str("(read one with read_book)");
    out
}

/// The text `read_book` gives for a name: a page, or a whole chapter (its first page, then
/// each of its other pages).
pub fn book_text(name: &str) -> Option<(String, String)> {
    let name = name.trim().trim_matches('/').trim_end_matches(".md");
    let name = name.strip_suffix("/README").unwrap_or(name);
    if let Some(p) = PAGES.iter().find(|p| p.name() == name && !p.path.ends_with("README.md")) {
        return Some((p.title.to_string(), p.text.to_string()));
    }
    let first = PAGES
        .iter()
        .find(|p| p.chapter() == name && p.path.ends_with("README.md"))?;
    let mut text = first.text.to_string();
    for p in PAGES
        .iter()
        .filter(|p| p.chapter() == name && !p.path.ends_with("README.md"))
    {
        text.push_str(&format!("\n\n(page {})\n{}", p.name(), p.text));
    }
    Some((first.title.to_string(), text))
}

/// A chapter or a page of the book, a part at a time.
pub fn read_book(name: &str, part: usize) -> String {
    let Some((title, text)) = book_text(name) else {
        let list: Vec<String> = chapters()
            .iter()
            .map(|(n, t)| format!("{n}: {t}"))
            .collect();
        return format!(
            "the book has no chapter or page {name:?}; the chapters are:\n{}\n(a page is \
             `chapter/page`, as search_book names it)",
            list.join("\n")
        );
    };
    let chars: Vec<char> = text.chars().collect();
    let size = MAX_RESULT - 200;
    let parts = chars.len().div_ceil(size).max(1);
    let part = part.clamp(1, parts);
    let piece: String = chars[(part - 1) * size..(part * size).min(chars.len())]
        .iter()
        .collect();
    let more = if part < parts {
        format!(
            "\n(part {part} of {parts}; ask for part {} for more)",
            part + 1
        )
    } else if parts > 1 {
        format!("\n(part {part} of {parts})")
    } else {
        String::new()
    };
    format!("{} ({title})\n{piece}{more}", name.trim())
}

/// The book's first chapter (the idea, the basic syntax, numbers and patterns), for the
/// system prompt.
pub fn book_basics() -> String {
    PAGES
        .iter()
        .filter(|p| p.chapter() == "getting-started")
        .map(|p| p.text.trim())
        .collect::<Vec<_>>()
        .join("\n\n")
}

// ---------------------------------------------------------------- the library

pub fn list_library() -> String {
    let mut out = String::new();
    for (id, title) in library::GROUPS {
        out.push_str(&format!("{title}:\n"));
        for e in library::ENTRIES.iter().filter(|e| e.group == *id) {
            let give = if e.give.is_empty() {
                String::new()
            } else {
                format!(" — give {}", e.give)
            };
            out.push_str(&format!("  {}{give} → {}\n", e.name, e.read));
        }
    }
    cap(&out, MAX_RESULT)
}

pub fn read_library_entry(name: &str) -> String {
    let n = name.trim().to_lowercase();
    let hits: Vec<_> = library::ENTRIES
        .iter()
        .filter(|e| {
            let en = e.name.to_lowercase();
            en == n
                || en
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .any(|p| p == n)
        })
        .collect();
    let hits = if hits.is_empty() {
        library::ENTRIES
            .iter()
            .filter(|e| e.name.to_lowercase().contains(&n) || e.about.to_lowercase().contains(&n))
            .take(5)
            .collect()
    } else {
        hits
    };
    if hits.is_empty() {
        return format!("no library entry is named {name:?} (list_library lists them)");
    }
    hits.iter()
        .map(|e| {
            format!(
                "{} (group {})\ngive: {}\nread: {}\n{}\nexample: {}",
                e.name,
                e.group,
                if e.give.is_empty() { "-" } else { e.give },
                e.read,
                e.about,
                if e.example.is_empty() { "-" } else { e.example }
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_nearly_json_are_repaired() {
        assert_eq!(parse_args(r#"{"a": 1}"#), Some(json!({"a": 1})));
        assert_eq!(
            parse_args("```json\n{\"a\": 1,}\n```"),
            Some(json!({"a": 1}))
        );
        assert_eq!(
            parse_args("{\"t\": \"x: 1;\ny: 2;\"}"),
            Some(json!({"t": "x: 1;\ny: 2;"}))
        );
        assert_eq!(parse_args("{\"t\": \"x\""), Some(json!({"t": "x"})));
        assert_eq!(parse_args(""), Some(json!({})));
        assert_eq!(parse_args("\"{\\\"a\\\":2}\""), Some(json!({"a": 2})));
        assert_eq!(parse_args("not json at all"), None);
    }

    #[test]
    fn calls_are_checked_against_their_schemas() {
        assert!(check("read_cell", &json!({"cell_id": "c1"})).is_ok());
        assert!(check("read_cell", &json!({})).is_err());
        assert!(check("read_cell", &json!({"cell_id": 3})).is_err());
        assert!(check("run_cells", &json!({"edits": [{"cell_id": "c1"}]})).is_err());
        assert!(check("run_cells", &json!({})).is_ok());
        assert!(check("rm_rf", &json!({})).is_err());
    }

    #[test]
    fn the_book_is_found_and_read() {
        assert!(PAGES.len() > 60, "{} pages", PAGES.len());
        assert!(chapters().iter().any(|(n, t)| n == "match" && *t == "Match"));
        assert!(search_book("match arms").contains("match/arms-over-structs: Arms over structs"));
        assert!(read_book("match", 1).starts_with("match (Match)"));
        assert!(read_book("match", 1).contains("(page match/failures-are-values)"));
        assert!(read_book("set-operations/copying", 1).starts_with("set-operations/copying (Copying)"));
        assert!(read_book("getting-started/basic-syntax.md", 1).contains("Comments are `//`"));
        assert!(read_book("99", 1).contains("the book has no chapter or page"));
        assert!(book_basics().contains("The idea") && book_basics().contains("Patterns"));
        assert!(read_library_entry("split").contains("parts"));
    }
}
