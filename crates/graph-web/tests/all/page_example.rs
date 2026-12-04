//! The reactive page (book section 15) in the notebook: loaded from the examples and given
//! users and comments, `page` works out to its HTML. The page reads the inputs `users`,
//! `comments` and `selected` of the file; a later cell gives them, as statements about the
//! same names (pieces of one definition, book/src/names/where-a-name-is-looked-for.md).

use graph_web::examples::example_cells;
use graph_web::notebook::{run, Cell};

#[test]
fn the_reactive_page_renders_in_the_notebook() {
    let mut cells: Vec<Cell> = example_cells("page")
        .expect("the example")
        .into_iter()
        .enumerate()
        .map(|(i, code)| Cell {
            id: format!("c{i}"),
            code,
        })
        .collect();
    cells.push(Cell {
        id: "ask".into(),
        code: "users: { self[\"u1\"]: \"Ann\", self[\"u2\"]: \"Bo\" };\ncomments: [{ author: \"u2\", words: \"Nice <b>page</b>!\" }, { author: \"u1\", words: \"Who?\" }];\nselected: \"u1\";\npage.shown"
            .into(),
    });
    let r = run("", cells);
    for res in &r.results {
        assert!(!res.error, "cell {}: {}", res.id, res.output);
    }
    let last = r.results.last().unwrap();
    assert!(
        last.output.contains("<main><header>Signed in as"),
        "{}",
        last.output
    );
    let html = last.html.as_deref().expect("`page.shown` previews");
    assert!(html.contains("<li><span class=\"user\">Ann</span>Who?</li>"), "{html}");
    assert!(html.contains("<li><span class=\"user\">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>"), "{html}");
    // every cell of the example builds, `page` itself included
    assert!(r.typed.iter().any(|t| t.starts_with("page:")));
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    /// An author or a selected user is one of the users' ids: an id nobody has is refused, and
    /// the reason given is that (the Runtime and Application editors say where: `tests/flow.rs`).
    #[test]
    #[ignore = "slow: the full tier"]
    fn an_id_nobody_has_is_refused() {
        for given in ["comments: [{ author: \"u9\", words: \"Who?\" }];\nselected: \"u1\";", "comments: [];\nselected: \"u9\";"] {
            let mut cells: Vec<Cell> = example_cells("page")
                .expect("the example")
                .into_iter()
                .enumerate()
                .map(|(i, code)| Cell { id: format!("c{i}"), code })
                .collect();
            cells.push(Cell { id: "ask".into(), code: format!("users: {{ self[\"u1\"]: \"Ann\", self[\"u2\"]: \"Bo\" }};\n{given}\npage.shown") });
            let r = run("", cells);
            let last = r.results.last().unwrap();
            assert!(last.error, "{given}");
            // the reason given is the id and the set, not the page that reads them
            assert!(last.output.contains("\"u9\"") && last.output.contains("in [k for [k, _] in users]"), "{}", last.output);
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_page_and_each_view_preview_as_html_with_names_escaped() {
        let page = ask("page.shown");
        let html = page
            .html
            .as_deref()
            .expect("`page.shown` is an element, so `Html`, and it previews");
        assert!(
            html.starts_with("<main><header>Signed in as <span class=\"user\">"),
            "{html}"
        );
        // a hostile name and the comment's words are escaped; the views' HTML is not escaped again
        assert!(!html.contains("<script>"), "{html}");
        assert!(
            html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
            "{html}"
        );
        assert!(html.contains("Nice &lt;b&gt;page&lt;/b&gt;!"), "{html}");
        assert!(!html.contains("&amp;lt;"), "{html}");
        assert!(
            html.contains("<div class=\"body\"><aside class=\"profile\">"),
            "{html}"
        );
        assert!(html.ends_with("</ul></div></main>"), "{html}");
        // each view's `html` previews on its own, and the page holds it as it is
        for (q, start) in [
            ("page.top", "<header>"),
            ("page.side", "<aside class=\"profile\">"),
            ("page.talk", "<ul class=\"comments\">"),
            (
                "(banner: { show_user: page.profile, current: \"u1\" })",
                "<header>",
            ),
        ] {
            let v = ask(q);
            let h = v
                .html
                .as_deref()
                .unwrap_or_else(|| panic!("{q} previews: {}", v.output));
            assert!(h.starts_with(start), "{q}: {h}");
            assert!(html.contains(h), "{q}: {h}");
            assert!(!h.contains("<script>"), "{q}: {h}");
        }
    }
}

/// The example's cells, then one cell giving the inputs (a hostile name among the users)
/// and asking a question about the page.
fn ask(question: &str) -> graph_web::notebook::CellResult {
    let mut cells: Vec<Cell> = example_cells("page")
        .expect("the example")
        .into_iter()
        .enumerate()
        .map(|(i, code)| Cell {
            id: format!("c{i}"),
            code,
        })
        .collect();
    cells.push(Cell {
        id: "ask".into(),
        code: format!(
            "users: {{ self[\"u1\"]: \"<script>alert(1)</script>\", self[\"u2\"]: \"Bo\" }};\ncomments: [{{ author: \"u2\", words: \"Nice <b>page</b>!\" }}, {{ author: \"u1\", words: \"Hi\" }}];\nselected: \"u1\";\n{question}"
        ),
    });
    let r = run("", cells);
    for res in &r.results {
        assert!(!res.error, "cell {}: {}", res.id, res.output);
    }
    r.results.last().unwrap().clone()
}
