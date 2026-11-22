//! `html.graph`, the graph side of the UI library, in the book's notation: what of it the
//! compiler builds today.

const HTML: &str = include_str!("../html.graph");

/// The primitives, without elements and the drawing of a graph.
fn primitives() -> &'static str {
    &HTML[..HTML.find("// ---- elements").expect("the marker")]
}

/// The primitives and the elements, without the drawing of a graph.
fn elements() -> &'static str {
    &HTML[..HTML
        .find("// ---- the graph of a definition")
        .expect("the marker")]
}

fn show(src: &str, path: &str) -> String {
    let p = graph_compiler::Source::text(src)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    p.show(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn an_element_is_its_opening_its_children_and_its_closing() {
    let src = format!(
        "{}\nview: (el & {{ kind: \"p\", attrs: [{{ name: \"id\", value: \"msg\" }}], children: [(txt & {{ of: \"hi\" }}).nodes] }}).nodes;\ncount: view.len;\nfirst_kind: view[0].kind;\nwords: view[1].words;\n",
        elements()
    );
    // (the program's names are `count` and not `n`: the elements are written into this
    // program, not included, so a top-level `n` would make `el`'s pattern `n` a test)
    assert_eq!(show(&src, "count"), "3");
    assert_eq!(show(&src, "first_kind"), "\"p\"");
    assert_eq!(show(&src, "words"), "\"hi\"");
}

#[test]
fn words_on_the_page() {
    let src = format!(
        "{}\nnodes: (txt & {{ of: \"hi\" }}).nodes;\nwords: nodes[0].words;\n",
        primitives()
    );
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
    let p = graph_compiler::Source::text(HTML)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    drop(p);
}

/// The escaping of `html.graph` (`esc`), written once in the language, agrees with the Rust
/// renderer's (`graph_html::escape`) on every character both escape.
#[test]
fn esc_writes_what_the_rust_renderer_writes() {
    for text in [
        "plain",
        "a & b",
        "<b>bold</b>",
        "say \"hi\"",
        "&amp;",
        "1 < 2 > 0",
    ] {
        let src = format!("{HTML}\nout: (esc & {{ of: {text:?} }}).html;\n");
        let mut rust = String::new();
        graph_html::escape(text, &mut rust);
        assert_eq!(show(&src, "out"), format!("{rust:?}"), "{text}");
    }
}

/// `render` writes a view out as the Rust renderer does.
#[test]
fn render_writes_what_the_rust_renderer_writes() {
    let src = format!(
        "{}\nview: (el & {{ kind: \"p\", attrs: [{{ name: \"id\", value: \"a<b\" }}], children: [(txt & {{ of: \"x & y\" }}).nodes] }}).nodes;\nout: (render & {{ nodes: view }}).html.value;\n",
        elements()
    );
    let rust = graph_html::render(&[
        graph_html::Node::Open(graph_html::Open {
            kind: "p".into(),
            attrs: vec![graph_html::Attr {
                name: "id".into(),
                value: "a<b".into(),
            }]
            .into(),
        }),
        graph_html::Node::Text(graph_html::Text("x & y".into())),
        graph_html::Node::Close(graph_html::Close),
    ]);
    assert_eq!(show(&src, "out"), format!("{rust:?}"));
}

/// `render` gives a value in the library's `Html`; an `Html` in a hole of another is written
/// as its `display`, its finished text, so the HTML in it is not escaped twice, and the
/// words of a text node are escaped once.
#[test]
fn render_gives_html_that_another_html_holds_as_it_is() {
    let src = format!(
        "{}\nview: (el & {{ kind: \"b\", attrs: [], children: [(txt & {{ of: \"<script>x</script>\" }}).nodes] }}).nodes;\ninner: (render & {{ nodes: view }}).html;\nis_html: inner is Html;\nouter: Html & t\"<p>{{inner}}</p>\";\nout: outer.value;\nshown: f\"[{{inner}}]\";\n",
        elements()
    );
    assert_eq!(show(&src, "is_html"), "true");
    assert_eq!(show(&src, "inner.display"), show(&src, "inner.value"));
    assert_eq!(
        show(&src, "out"),
        "\"<p><b>&lt;script&gt;x&lt;/script&gt;</b></p>\""
    );
    assert_eq!(
        show(&src, "shown"),
        "\"[<b>&lt;script&gt;x&lt;/script&gt;</b>]\""
    );
}
