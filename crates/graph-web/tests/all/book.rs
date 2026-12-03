//! The book in the page's Book panel: its contents (`/api/book/summary`), a page with its
//! `{{#include …}}` resolved and its neighbours (`/api/book/page`), a search
//! (`/api/book/search`), and a page the book does not have.

use graph_web::{App, Limits, Request};
use serde_json::Value;

fn app() -> App {
    App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"))
}

fn get(app: &App, path: &str, query: &str) -> (u16, Value) {
    let r = app.handle(&Request {
        method: "GET".into(),
        path: path.into(),
        query: query.into(),
        body: String::new(),
        session: None,
        client: None,
    });
    assert!(r.content_type.starts_with("application/json"), "{path}: {}", r.content_type);
    (r.status, serde_json::from_str(&r.body).unwrap())
}

#[test]
fn the_contents_are_the_summary() {
    let (status, v) = get(&app(), "/api/book/summary", "");
    assert_eq!(status, 200);
    assert_eq!(v["title"], "The language");
    let items = v["items"].as_array().unwrap();
    assert_eq!(items[0]["path"], "README.md");
    let k = items.iter().position(|i| i["path"] == "match/README.md").unwrap();
    assert_eq!(items[k]["title"], "Match");
    assert_eq!(items[k]["depth"], 0);
    assert_eq!(items[k + 1]["path"], "match/arms-over-structs.md");
    assert_eq!(items[k + 1]["depth"], 1);
    assert!(items.iter().any(|i| i["kind"] == "separator"), "{v:#}");
}

#[test]
fn a_page_with_its_neighbours() {
    let (status, v) = get(&app(), "/api/book/page", "path=match%2Farms-over-structs.md");
    assert_eq!(status, 200);
    assert_eq!(v["title"], "Arms over structs");
    assert_eq!(v["chapter"], "Match");
    assert!(v["text"].as_str().unwrap().contains("```graph"), "{v:#}");
    assert_eq!(v["prev"]["path"], "match/README.md");
    assert_eq!(v["next"]["path"], "match/failures-are-values.md");
    // a chapter by its directory, a page without .md
    assert_eq!(get(&app(), "/api/book/page", "path=match").1["path"], "match/README.md");
    assert_eq!(get(&app(), "/api/book/page", "path=data/lists").1["path"], "data/lists.md");
    // the first page has none before it
    let first = get(&app(), "/api/book/page", "path=README.md").1;
    assert!(first["prev"].is_null() && first["next"]["path"] == "getting-started/README.md", "{first:#}");
}

#[test]
fn an_include_is_resolved() {
    let (status, v) = get(&app(), "/api/book/page", "path=library%2Fprelude.md");
    assert_eq!(status, 200);
    let text = v["text"].as_str().unwrap();
    assert!(!text.contains("{{#include"), "the include is replaced");
    // the library is the root, the prelude's files, the postlude and the event system, each
    // whole on the page
    for (name, file) in graph_compiler::book::library::LIBRARY_FILES {
        if matches!(name, "parse.graph" | "tooling.graph") {
            continue;
        }
        assert!(text.contains(file.trim()), "the library's whole text is in the page: {name}");
    }
}

#[test]
fn a_page_the_book_does_not_have() {
    for q in ["path=no-such-page.md", "path=..%2F..%2FCargo.toml", "path=%2Fetc%2Fpasswd"] {
        let (status, v) = get(&app(), "/api/book/page", q);
        assert_eq!(status, 404, "{q}");
        assert!(v["error"].as_str().unwrap().contains("no such page"), "{v:#}");
    }
}

#[test]
fn a_search_finds_pages() {
    let (status, v) = get(&app(), "/api/book/search", "q=match+arms");
    assert_eq!(status, 200);
    let hits = v["hits"].as_array().unwrap();
    assert!(hits.iter().any(|h| h["path"] == "match/arms-over-structs.md"), "{v:#}");
    assert!(hits.iter().all(|h| h["title"].is_string() && h["snippet"].is_string()));
    assert!(get(&app(), "/api/book/search", "q=").1["hits"].as_array().unwrap().is_empty());
}
