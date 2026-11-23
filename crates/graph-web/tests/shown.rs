//! What a cell shows follows IPython's rule: only what its last line leaves without a `;`.
//! A statement without its `;` is a statement all the same (the notebook puts the `;` back;
//! the language is not changed) and shows the value of the names it defines.

use graph_web::notebook::{run, Cell};

fn outputs(cells: &[&str]) -> Vec<String> {
    let cs = cells
        .iter()
        .enumerate()
        .map(|(i, c)| Cell { id: format!("c{i}"), code: c.to_string() })
        .collect();
    run("", cs).results.into_iter().map(|r| r.output).collect()
}

#[test]
fn a_semicolon_keeps_a_cell_quiet() {
    assert_eq!(
        outputs(&["x: 3;", "y: x + 1", "x + 10", "x + 100;", "n: Int32 & >= 0", "// a comment\nz: y * 2;\nz"]),
        ["", "4", "13", "", "Int32 & >= 0", "8"]
    );
}

#[test]
fn a_statement_without_its_semicolon_is_part_of_the_program() {
    let r = run(
        "",
        vec![
            Cell { id: "a".into(), code: "x: 3".into() },
            Cell { id: "b".into(), code: "x * 2".into() },
        ],
    );
    assert_eq!(r.typed, ["x: 3;"]);
    assert_eq!(r.results[1].output, "6");
}
