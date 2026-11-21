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
