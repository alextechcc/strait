//! A struct that reads names of the file inside `f"…"` templates, rather than through
//! fields of its own of those names, builds in the notebook cell by cell as it does whole
//! (the plain page example, with its `page` not listing `name` and `count`).

use graph_web::examples::example_cells;
use graph_web::notebook::{run, Cell};

#[test]
fn a_template_over_names_of_the_file_builds_in_a_notebook_cell() {
    let mut cells: Vec<Cell> = example_cells("plain-page")
        .expect("the example")
        .into_iter()
        .map(|code| {
            code.lines()
                .filter(|l| l.trim() != "name, count,                        // the page reads the two inputs above")
                .collect::<Vec<_>>()
                .join("\n")
        })
        .enumerate()
        .map(|(i, code)| Cell { id: format!("c{i}"), code })
        .collect();
    let r = run("", cells.clone());
    for res in &r.results {
        assert!(!res.error, "cell {}: {}", res.id, res.output);
    }
    // given the inputs, the page is worked out: the name escaped, the count and its double
    cells.push(Cell { id: "ask".into(), code: "name: \"Bo <b>\";\ncount: 2;\nview".into() });
    let r = run("", cells);
    for res in &r.results {
        assert!(!res.error, "cell {}: {}", res.id, res.output);
    }
    let html = r.results.last().unwrap().html.as_deref().expect("`view` previews as HTML");
    assert!(html.contains("<h1>Hello, <span id=\"name\">Bo &lt;b&gt;</span>!</h1>"), "{html}");
    assert!(html.contains("<output id=\"count\">2</output>"), "{html}");
    assert!(html.contains("<output id=\"twice\">4</output>"), "{html}");
}

