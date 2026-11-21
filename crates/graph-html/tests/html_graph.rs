//! `html.graph`, the graph side of the UI library, in the book's notation: what of it the
//! compiler builds today.

use graph_compiler::book::compile_book;

const HTML: &str = include_str!("../html.graph");

/// The primitives, without elements and the drawing of a graph.
fn primitives() -> &'static str {
    &HTML[..HTML.find("// ---- elements").expect("the marker")]
}

/// The primitives and the elements, without the drawing of a graph.
fn elements() -> &'static str {
    &HTML[..HTML.find("// ---- the graph of a definition").expect("the marker")]
}

fn show(src: &str, path: &str) -> String {
    let p = compile_book(src).unwrap_or_else(|e| panic!("{e}"));
    p.show(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn an_element_is_its_opening_its_children_and_its_closing() {
    let src = format!(
        "{}\nview: (el & {{ element: \"p\", props: [{{ name: \"id\", value: \"msg\" }}], children: [(txt & {{ of: \"hi\" }}).nodes] }}).nodes;\nn: view.len;\nfirst_kind: view[0].kind;\nwords: view[1].words;\n",
        elements()
    );
    assert_eq!(show(&src, "n"), "3");
    assert_eq!(show(&src, "first_kind"), "\"p\"");
    assert_eq!(show(&src, "words"), "\"hi\"");
}

#[test]
fn words_on_the_page() {
    let src = format!("{}\nnodes: (txt & {{ of: \"hi\" }}).nodes;\nwords: nodes[0].words;\n", primitives());
    assert_eq!(show(&src, "words"), "\"hi\"");
}

#[test]
fn htmx_attributes() {
    let src = format!(
        "{}\nattrs: (on & {{ event: \"amount\", trigger: \"input\", target: \"answer\" }}).attrs;\nvals: attrs[1].value;\ntarget: attrs[3].value;\n",
        primitives()
    );
    assert_eq!(show(&src, "vals"), "\"{\\\"event\\\":\\\"amount\\\"}\"");
    assert_eq!(show(&src, "target"), "\"#answer\"");
}

#[test]
fn the_drawing_of_a_graph_builds() {
    let p = compile_book(HTML).unwrap_or_else(|e| panic!("{e}"));
    drop(p);
}
