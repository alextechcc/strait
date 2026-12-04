//! `notebook.graph`: what a notebook shows besides HTML. A value says how it is shown with
//! `content_type` and `value`; a plot is a Vega-Lite spec, data and nothing else.

const NOTEBOOK: &str = include_str!("../../notebook.graph");
const HTML: &str = include_str!("../../html.graph");

fn show_in(lib: &str, src: &str, expr: &str) -> String {
    let p = graph_compiler::Source::text(&format!("{lib}\n{src}\nasked: {expr};"))
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    p.show("asked").unwrap_or_else(|e| panic!("{expr}: {e}"))
}

/// The text `expr` gives, without the quotes and escapes the view writes it with.
fn text(src: &str, expr: &str) -> String {
    let shown = show_in(NOTEBOOK, src, expr);
    let mut out = String::new();
    let mut chars = shown[1..shown.len() - 1].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

#[test]
fn json_writes_data() {
    assert_eq!(
        text("", "(json: { written: { name: \"Ann\", ages: [3, 4.5, 1 / 4], ok: true, inner: { type: \"t\" } } }).text"),
        r#"{"ages":[3,4.5,0.25],"inner":{"type":"t"},"name":"Ann","ok":true}"#
    );
    // a text is escaped as JSON asks, and `<` so that it can stand in a `<script>`
    assert_eq!(
        text("", "(json: { written: [\"say \\\"hi\\\"\", \"a\\\\b\", \"two\\nlines\", \"</script>\"] }).text"),
        r#"["say \"hi\"","a\\b","two\nlines","LT/script>"]"#.replace("LT", &format!("{}u003c", '\\'))
    );
    assert_eq!(text("", "(json: { written: [] }).text"), "[]");
    assert_eq!(text("", "(json: { written: [Missing, 1.5f64] }).text"), "[null,1.5]");
}

#[test]
fn a_line_plot_is_a_vega_lite_spec() {
    // the book's example (section 10)
    let src = "hours: [0, 1, 2, 3];\nkm: [0, 42, 95, 130];\n\
               trip: { ..line_plot, x: hours, y: km, title: \"Distance\", x_title: \"h\", y_title: \"km\" };";
    assert_eq!(show_in(NOTEBOOK, src, "trip.content_type"), "\"application/vnd.vegalite.v5+json\"");
    assert_eq!(
        text(src, "trip.value"),
        r#"{"data":{"values":[{"x":0,"y":0},{"x":1,"y":42},{"x":2,"y":95},{"x":3,"y":130}]},"encoding":{"x":{"field":"x","title":"h","type":"quantitative"},"y":{"field":"y","title":"km","type":"quantitative"}},"height":280,"mark":"line","title":"Distance","width":480}"#
    );
    // the spec is a struct, to read or to change
    assert_eq!(show_in(NOTEBOOK, src, "trip.spec.mark"), "\"line\"");
    assert_eq!(show_in(NOTEBOOK, src, "trip.spec.data.values[2]"), "{ x: 2, y: 95 }");
    assert_eq!(show_in(NOTEBOOK, src, "{ ..trip.spec, mark: \"area\" }.mark"), "\"area\"");
    assert_eq!(show_in(NOTEBOOK, src, "trip is Plot"), "true");
}

#[test]
fn bars_points_and_a_histogram() {
    // names along `x` are nominal
    assert_eq!(
        text("", "{ ..bar_plot, x: [\"a\", \"b\"], y: [3, 5], width: 200, height: 100 }.value"),
        r#"{"data":{"values":[{"x":"a","y":3},{"x":"b","y":5}]},"encoding":{"x":{"field":"x","title":"x","type":"nominal"},"y":{"field":"y","title":"y","type":"quantitative"}},"height":100,"mark":"bar","title":"","width":200}"#
    );
    assert_eq!(show_in(NOTEBOOK, "", "{ ..scatter_plot, x: [1, 2], y: [2, 1] }.spec.mark"), "\"point\"");
    assert_eq!(
        text("", "{ ..histogram, values: [1, 2, 2, 3], bins: 3, title: \"Sizes\" }.value"),
        r#"{"data":{"values":[{"x":1},{"x":2},{"x":2},{"x":3}]},"encoding":{"x":{"bin":{"maxbins":3},"field":"x","title":"value","type":"quantitative"},"y":{"aggregate":"count","title":"count","type":"quantitative"}},"height":280,"mark":"bar","title":"Sizes","width":480}"#
    );
}

#[test]
fn a_plot_that_makes_no_sense_does_not_build() {
    for wrong in [
        "{ ..line_plot, x: [1, 2, 3], y: [1, 2] }",
        "{ ..line_plot, x: [1], y: [1], mark: \"pie\" }",
    ] {
        let r = graph_compiler::Source::text(&format!("{NOTEBOOK}\nasked: {wrong};")).evaluate();
        assert!(r.is_err(), "`{wrong}` builds");
    }
}

#[test]
fn markdown_and_svg_say_their_type() {
    let src = "count: 3;\nnote: Markdown: { value: f\"**{count}** readings\" };";
    assert_eq!(show_in(NOTEBOOK, src, "[note.content_type, note.value]"), "[\"text/markdown\", \"**3** readings\"]");
    // a drawing made of the HTML library's elements
    let both = format!("{HTML}\n{NOTEBOOK}");
    let src = "dot: SvgImage: { value: (Svg: { x_attrs[\"viewBox\"]: \"0 0 10 10\", inner: Circle: { x_attrs[\"cx\"]: 5, x_attrs[\"cy\"]: 5, x_attrs[\"r\"]: 4 } }).html };";
    assert_eq!(
        show_in(&both, src, "[dot.content_type, dot.value]"),
        "[\"image/svg+xml\", \"<svg viewBox=\\\"0 0 10 10\\\"><circle cx=\\\"5\\\" cy=\\\"5\\\" r=\\\"4\\\"></circle></svg>\"]"
    );
    // the library's `Html` says its type the same way
    assert_eq!(show_in(NOTEBOOK, "page: Html: f\"<p>{1 + 1}</p>\";", "[page.content_type, page.html]"), "[\"text/html\", \"<p>2</p>\"]");
}

/// The book's component example (section 15) builds, and is a page.
#[test]
fn the_books_sign_in_card() {
    let src = "sign_in: { ..Card, heading: \"Sign in\", content: [\n\
               { ..TextInput, name: \"email\", words: \"Email\", kind: \"email\" },\n\
               { ..Alert, color: \"warning\", inner: \"Caps lock is on\" },\n\
               ], actions: [{ ..Btn, color: \"primary\", inner: \"Go\", x_attrs[\"hx_post\"]: \"/login\" }] };";
    let out = show_in(HTML, src, "sign_in.html");
    assert!(out.contains("card-title") && out.contains("alert alert-warning") && out.contains("hx-post=\\\"/login\\\""), "{out}");
}
