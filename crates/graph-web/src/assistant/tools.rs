//! What the model may call: the tools' JSON schemas, a check of each call against its
//! schema, the repair of arguments that are nearly JSON, and the read-only tools over the
//! book (`Language.md`, built in) and the library (the Library pane's entries).
//!
//! None of these reaches a file, a shell or the network: the book is a string in the
//! program, the library a table, and the notebook what the browser sent.

use crate::library;
use serde_json::{json, Value};

/// The book, built in.
pub const BOOK: &str = include_str!("../../../../Language.md");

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
            "Runs the notebook with your changes applied, without changing it, and gives what every cell gives (its value, or its error). Use it to check a change before you propose it. With no changes it runs the notebook as it is.",
            obj(json!({
                "edits": { "type": "array", "maxItems": 50, "description": "cells whose text is replaced", "items": obj(json!({ "cell_id": text("the cell's id", 100), "new_text": text("the cell's whole new text", 40000) }), &["cell_id", "new_text"]) },
                "new_cells": { "type": "array", "maxItems": 20, "description": "cells added", "items": obj(json!({ "after_id": text("the cell it goes after; empty for the end", 100), "text": text("the new cell's text", 40000) }), &["text"]) },
                "deletes": { "type": "array", "maxItems": 50, "description": "ids of cells taken out", "items": text("a cell's id", 100) }
            }), &[]),
        ),
        f("search_book", "Searches the book (the language's reference) for words; gives the sections that mention them most, with their numbers.", obj(json!({ "query": text("words to look for", 300) }), &["query"])),
        f("read_book_section", "Reads a section of the book by its number, e.g. \"5\" or \"3.4\". Long sections come in pages.", obj(json!({ "section": text("the section's number", 20), "page": { "type": "integer", "description": "which page, from 1" } }), &["section"])),
        f("list_library", "What the library gives, grouped: each entry's name, what you give it and what you read.", obj(json!({}), &[])),
        f("read_library_entry", "One library entry in full, with an example.", obj(json!({ "name": text("the entry's name, e.g. split", 100) }), &["name"])),
        f("propose_edit", "Proposes replacing one cell's text. Nothing changes until the person accepts it.", obj(json!({ "cell_id": text("the cell's id", 100), "new_text": text("the cell's whole new text", 40000), "why": text("one sentence: what the change does", 600) }), &["cell_id", "new_text", "why"])),
        f("propose_new_cell", "Proposes adding a cell. Nothing changes until the person accepts it.", obj(json!({ "after_id": text("the cell it goes after; empty for the end", 100), "text": text("the new cell's text", 40000), "why": text("one sentence: what it does", 600) }), &["text", "why"])),
        f("propose_delete", "Proposes taking a cell out. Nothing changes until the person accepts it.", obj(json!({ "cell_id": text("the cell's id", 100), "why": text("one sentence: why", 600) }), &["cell_id", "why"])),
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

/// One section of the book: `5` or `5.2`, its title and text.
pub struct Section {
    pub number: String,
    pub title: String,
    pub text: String,
}

/// The book's sections (`## N. Title`) and their parts (`### Title`, numbered N.1, N.2…).
pub fn sections() -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let (mut top, mut sub) = (String::new(), 0usize);
    let mut in_code = false;
    for line in BOOK.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        if !in_code {
            if let Some(h) = line.strip_prefix("## ") {
                if let Some((n, title)) = h.split_once(". ") {
                    if n.chars().all(|c| c.is_ascii_digit()) {
                        top = n.to_string();
                        sub = 0;
                        out.push(Section {
                            number: top.clone(),
                            title: title.trim().into(),
                            text: String::new(),
                        });
                        continue;
                    }
                }
            } else if let Some(h) = line.strip_prefix("### ") {
                if !top.is_empty() {
                    sub += 1;
                    out.push(Section {
                        number: format!("{top}.{sub}"),
                        title: h.trim().into(),
                        text: String::new(),
                    });
                    continue;
                }
            }
        }
        if let Some(s) = out.last_mut() {
            s.text.push_str(line);
            s.text.push('\n');
        }
    }
    out
}

/// The section's whole text: a top section takes in its parts.
pub fn section_text(number: &str) -> Option<(String, String)> {
    let all = sections();
    let s = all.iter().find(|s| s.number == number)?;
    let mut text = s.text.clone();
    if !number.contains('.') {
        for p in all
            .iter()
            .filter(|p| p.number.starts_with(&format!("{number}.")))
        {
            text.push_str(&format!("\n### {} {}\n{}", p.number, p.title, p.text));
        }
    }
    Some((s.title.clone(), text))
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| w.len() >= 2)
        .map(String::from)
        .collect()
}

/// The book's parts that mention the query's words most.
pub fn search_book(query: &str) -> String {
    let q = words(query);
    if q.is_empty() {
        return "give one or more words to look for".into();
    }
    let all = sections();
    let mut scored: Vec<(usize, &Section)> = all
        .iter()
        .map(|s| {
            let title = s.title.to_lowercase();
            let body = words(&s.text);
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
        out.push_str(&format!("§{} {}\n", s.number, s.title));
        let lines: Vec<&str> = s.text.lines().collect();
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
    out.push_str("(read one with read_book_section)");
    out
}

/// A section of the book, a page at a time.
pub fn read_book_section(number: &str, page: usize) -> String {
    let n = number
        .trim()
        .trim_start_matches('§')
        .trim()
        .trim_end_matches('.');
    let Some((title, text)) = section_text(n) else {
        let list: Vec<String> = sections()
            .iter()
            .filter(|s| !s.number.contains('.'))
            .map(|s| format!("§{} {}", s.number, s.title))
            .collect();
        return format!(
            "there is no section {number:?}; the sections are:\n{}",
            list.join("\n")
        );
    };
    let chars: Vec<char> = text.chars().collect();
    let size = MAX_RESULT - 200;
    let pages = chars.len().div_ceil(size).max(1);
    let page = page.clamp(1, pages);
    let part: String = chars[(page - 1) * size..(page * size).min(chars.len())]
        .iter()
        .collect();
    let more = if page < pages {
        format!(
            "\n(page {page} of {pages}; ask for page {} for more)",
            page + 1
        )
    } else if pages > 1 {
        format!("\n(page {page} of {pages})")
    } else {
        String::new()
    };
    format!("§{n} {title}\n{part}{more}")
}

/// The book's §1 and §2 (the idea and the basic syntax), for the system prompt.
pub fn book_basics() -> String {
    let a = BOOK.find("## 1. ").unwrap_or(0);
    let b = BOOK.find("## 3. ").unwrap_or(BOOK.len());
    BOOK[a..b].trim().to_string()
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
        let s = sections();
        assert!(s.iter().any(|s| s.number == "5" && s.title == "Match"));
        assert!(search_book("match arms").contains("§5"));
        assert!(read_book_section("2", 1).starts_with("§2 Basic syntax"));
        assert!(read_book_section("99", 1).contains("there is no section"));
        assert!(book_basics().contains("The idea"));
        assert!(read_library_entry("split").contains("parts"));
    }
}
