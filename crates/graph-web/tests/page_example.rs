//! The reactive page (book section 15) in the notebook: loaded from the examples and given
//! users and comments, `page` works out to its HTML.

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
        code: "p: page & { users: [[\"u1\", \"Ann\"], [\"u2\", \"Bo\"]], comments: [[\"u2\", \"Nice <b>page</b>!\"], [\"u9\", \"Who?\"]], selected: \"u1\" };\np.html"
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
    // every cell of the example builds, `page` itself included
    assert!(r.typed.iter().any(|t| t.starts_with("page:")));
}

/// The example's cells, then one cell asking a question about the page given these users.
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
            "p: page & {{ users: [[\"u1\", \"<script>alert(1)</script>\"], [\"u2\", \"Bo\"]], comments: [[\"u2\", \"Nice <b>page</b>!\"], [\"u1\", \"Hi\"]], selected: \"u1\" }};\n{question}"
        ),
    });
    let r = run("", cells);
    for res in &r.results {
        assert!(!res.error, "cell {}: {}", res.id, res.output);
    }
    r.results.last().unwrap().clone()
}

#[test]
fn the_page_and_each_view_preview_as_html_with_names_escaped() {
    let page = ask("p.html");
    let html = page
        .html
        .as_deref()
        .expect("`page.html` is in `Html`, so it previews");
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
        ("p.top", "<header>"),
        ("p.side", "<aside class=\"profile\">"),
        ("p.talk", "<ul class=\"comments\">"),
        (
            "(render & { of: banner & { show_user: p.profile, current: \"u1\" } }).html",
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
