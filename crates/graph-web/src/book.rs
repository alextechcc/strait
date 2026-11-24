//! The book (`book/src`, an mdBook) as the program has it: its pages, built in by `build.rs`
//! in `SUMMARY.md`'s order, for the assistant's `search_book`/`read_book` and the page's
//! **Book** panel (`/api/book/summary`, `/api/book/page`, `/api/book/search`).
//!
//! Nothing is read from disk while the server runs: a page, `SUMMARY.md` and every file a
//! page's `{{#include …}}` names are copied into the program when it is built (and built
//! again when one of them changes), so what the panel shows is the book as it was then.

use serde_json::{json, Value};

/// One page of the book: its path under `book/src` (`match/arms-over-structs.md`), its title
/// as `SUMMARY.md` gives it, and its text as written (`{{#include …}}` not yet resolved).
pub struct Page {
    pub path: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

// `PAGES`, `INCLUDED` (page, path as written, the file's text) and `SUMMARY`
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

    /// The page's text with each `{{#include path}}` replaced by what it names, as mdBook
    /// does: the whole file, lines (`path:3`, `path:3:10`, `path:3:`, `path::10`, counted
    /// from 1), or the lines between `ANCHOR: name` and `ANCHOR_END: name` (`path:name`).
    pub fn resolved(&self) -> String {
        let mut out = String::new();
        let mut rest = self.text;
        while let Some(i) = rest.find("{{#include ") {
            let after = &rest[i + "{{#include ".len()..];
            let Some(end) = after.find("}}") else { break };
            out.push_str(&rest[..i]);
            out.push_str(&include(self.path, after[..end].trim()));
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        out
    }
}

/// What one `{{#include spec}}` of a page gives (the build put every one of them in).
fn include(page: &str, spec: &str) -> String {
    let mut parts = spec.splitn(2, ':');
    let file = parts.next().unwrap_or("");
    let range = parts.next();
    let Some((_, _, text)) = INCLUDED.iter().find(|(p, f, _)| *p == page && *f == file) else {
        return format!("{{{{#include {spec}}}}}");
    };
    let lines: Vec<&str> = text.lines().collect();
    let num = |s: &str| s.trim().parse::<usize>().ok();
    let picked: Vec<&str> = match range {
        None => return text.trim_end_matches('\n').to_string(),
        Some(r) => match r.split_once(':') {
            Some((a, b)) => {
                let from = num(a).unwrap_or(1).max(1) - 1;
                let to = num(b).unwrap_or(lines.len()).min(lines.len());
                lines.get(from..to.max(from)).unwrap_or(&[]).to_vec()
            }
            None => match num(r) {
                Some(n) => lines.get(n.max(1) - 1..n).unwrap_or(&[]).to_vec(),
                None => {
                    let name = r.trim();
                    let start = lines.iter().position(|l| l.contains(&format!("ANCHOR: {name}")));
                    let end = lines.iter().position(|l| l.contains(&format!("ANCHOR_END: {name}")));
                    match (start, end) {
                        (Some(s), Some(e)) if e > s => lines[s + 1..e]
                            .iter()
                            .filter(|l| !l.contains("ANCHOR:") && !l.contains("ANCHOR_END:"))
                            .copied()
                            .collect(),
                        _ => Vec::new(),
                    }
                }
            },
        },
    };
    picked.join("\n")
}

/// The page a path names: `match/arms-over-structs.md`, or without `.md`, or a chapter by
/// its directory (`match`, its `README.md`).
pub fn page(path: &str) -> Option<&'static Page> {
    let p = path.trim().trim_start_matches("./").trim_matches('/');
    if p.is_empty() {
        return PAGES.first();
    }
    PAGES
        .iter()
        .find(|x| x.path == p)
        .or_else(|| PAGES.iter().find(|x| x.path.trim_end_matches(".md") == p))
        .or_else(|| PAGES.iter().find(|x| x.path == format!("{p}/README.md")))
}

/// `SUMMARY.md` as a list of entries in its order: `{ kind: "page", title, path, depth }`
/// (`path` is null for a draft: a page listed with no file), `{ kind: "part", title }` for a
/// `# Part` heading, `{ kind: "separator" }` for `---`. `depth` is 0 for a chapter (or a
/// page written before or after the numbered ones), 1 for a page in a chapter, and so on.
pub fn summary() -> Value {
    let mut items = Vec::new();
    // the indents of the list items open, outermost first
    let mut indents: Vec<usize> = Vec::new();
    let mut first_heading = true;
    for line in SUMMARY.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(h) = t.strip_prefix('#') {
            // the first `# Summary` is the file's title, not a part of the book
            if !first_heading {
                items.push(json!({ "kind": "part", "title": h.trim_start_matches('#').trim() }));
            }
            first_heading = false;
            indents.clear();
            continue;
        }
        if t.chars().all(|c| c == '-') && t.len() >= 3 {
            items.push(json!({ "kind": "separator" }));
            indents.clear();
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let bulleted = t.starts_with("- ") || t.starts_with("* ");
        let Some(open) = t.find('[') else { continue };
        let Some(mid) = t[open..].find("](").map(|i| i + open) else { continue };
        let Some(close) = t[mid..].find(')').map(|i| i + mid) else { continue };
        let (title, path) = (&t[open + 1..mid], &t[mid + 2..close]);
        let depth = if bulleted {
            while indents.last().is_some_and(|&i| i > indent) {
                indents.pop();
            }
            if indents.last() == Some(&indent) {
                indents.pop();
            }
            indents.push(indent);
            indents.len() - 1
        } else {
            indents.clear();
            0
        };
        let known = page(path).filter(|p| !path.is_empty() && p.path == path);
        items.push(json!({
            "kind": "page", "title": title, "depth": depth,
            "path": known.map(|p| p.path),
        }));
    }
    json!({
        "title": PAGES.first().map(|p| p.title).unwrap_or("The book"),
        "items": items,
    })
}

/// A page for the panel: `{ path, title, chapter, text, prev, next }`, its text with its
/// includes resolved, `prev`/`next` the pages before and after it in the book's order
/// (`{ path, title }`, or null). `None` when the book has no such page.
pub fn page_json(path: &str) -> Option<Value> {
    let p = page(path)?;
    let k = PAGES.iter().position(|x| x.path == p.path)?;
    let link = |x: Option<&Page>| x.map(|x| json!({ "path": x.path, "title": x.title }));
    let chapter = PAGES
        .iter()
        .find(|x| x.path == format!("{}/README.md", p.chapter()))
        .map(|x| x.title);
    Some(json!({
        "path": p.path,
        "title": p.title,
        "chapter": chapter,
        "text": p.resolved(),
        "prev": link(k.checked_sub(1).and_then(|i| PAGES.get(i))),
        "next": link(PAGES.get(k + 1)),
    }))
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| w.len() >= 2)
        .map(String::from)
        .collect()
}

/// One page found by `search`: the page, and the lines around the first that has a word
/// of the query (empty when only its title has one).
pub struct Hit {
    pub page: &'static Page,
    pub snippet: String,
}

/// The book's pages that mention the query's words most, best first (at most `limit`):
/// each word counts once for each time the page's text has it and 8 when its title has it,
/// and a page that has more of the query's words comes first.
pub fn search(query: &str, limit: usize) -> Vec<Hit> {
    let q = words(query);
    if q.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, &'static Page)> = PAGES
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
    scored
        .into_iter()
        .take(limit)
        .map(|(_, page)| {
            let lines: Vec<&str> = page.text.lines().skip(1).collect();
            let hit = lines.iter().position(|l| {
                let l = l.to_lowercase();
                q.iter().any(|w| l.contains(w.as_str()))
            });
            let snippet = hit
                .map(|h| lines[h.saturating_sub(1)..(h + 3).min(lines.len())].join("\n"))
                .unwrap_or_default();
            Hit { page, snippet }
        })
        .collect()
}

/// `search` for the panel: `{ query, hits: [{ path, title, snippet }] }`.
pub fn search_json(query: &str) -> Value {
    let hits: Vec<Value> = search(query, 30)
        .into_iter()
        .map(|h| {
            let snippet: String = h.snippet.chars().take(400).collect();
            json!({ "path": h.page.path, "title": h.page.title, "snippet": snippet })
        })
        .collect();
    json!({ "query": query, "hits": hits })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// What the program has is the book as it is on disk (the build copies it again when a
    /// page changes).
    #[test]
    fn the_pages_are_the_books_files() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../book/src");
        assert_eq!(SUMMARY, std::fs::read_to_string(src.join("SUMMARY.md")).unwrap());
        for p in PAGES {
            assert_eq!(p.text, std::fs::read_to_string(src.join(p.path)).unwrap(), "{}", p.path);
        }
        for (page, file, text) in INCLUDED {
            let dir = src.join(page).parent().unwrap().to_path_buf();
            assert_eq!(*text, std::fs::read_to_string(dir.join(file)).unwrap(), "{page}: {file}");
        }
    }

    #[test]
    fn includes_take_lines_and_anchors() {
        let p = page("library/prelude.md").unwrap();
        let (_, file, text) = INCLUDED.iter().find(|(x, ..)| *x == p.path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(include(p.path, &format!("{file}:2:3")), lines[1..3].join("\n"));
        assert_eq!(include(p.path, &format!("{file}:2")), lines[1]);
        assert_eq!(include(p.path, &format!("{file}::1")), lines[0]);
        assert_eq!(include(p.path, &format!("{file}:no-such-anchor")), "");
        assert!(include(p.path, "nothing.graph").starts_with("{{#include"));
        assert!(!p.resolved().contains("{{#include"));
    }

    #[test]
    fn the_summary_nests_pages_in_chapters() {
        let s = summary();
        let items = s["items"].as_array().unwrap();
        let at = |path: &str| items.iter().find(|i| i["path"] == path).unwrap_or_else(|| panic!("{path}"));
        assert_eq!(at("README.md")["depth"], 0);
        assert_eq!(at("match/README.md")["depth"], 0);
        assert_eq!(at("match/arms-over-structs.md")["depth"], 1);
        assert_eq!(at("style.md")["depth"], 0);
        assert!(items.iter().any(|i| i["kind"] == "separator"));
        assert!(!items.iter().any(|i| i["kind"] == "part"), "# Summary is the file's title");
        let listed = items.iter().filter(|i| i["path"].is_string()).count();
        assert_eq!(listed, PAGES.len());
    }
}
