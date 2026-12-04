//! `html.graph`, the HTML library in the book's notation: elements as structs, each `Html`
//! with its text in `html`, the attributes HTML knows at the top level (a table generated from
//! the standard), and the daisyUI components, each the element it styles.

const HTML: &str = include_str!("../../html.graph");
const HTMX: &str = include_str!("../../htmx.graph");

fn program(src: &str) -> Result<graph_compiler::book::BookProgram, String> {
    graph_compiler::Source::text(&format!("{HTML}\n{src}"))
        .evaluate()
        .map_err(|e| e.to_string())
}

/// The value of `expr`, written in full.
fn show(src: &str, expr: &str) -> String {
    let p = program(&format!("{src}\nasked: {expr};")).unwrap_or_else(|e| panic!("{e}"));
    p.show("asked").unwrap_or_else(|e| panic!("{expr}: {e}"))
}

/// The HTML of the element `expr`.
fn html(src: &str, expr: &str) -> String {
    let text = show(src, &format!("({expr}).html"));
    // the value is written as the language writes a text: take the quotes and the escapes off
    let inner = &text[1..text.len() - 1];
    inner.replace("\\\"", "\"").replace("\\\\", "\\")
}

/// `htmx.graph`'s statements, for a program that is `html.graph` and it in one text.
fn htmx() -> String {
    HTMX.replace("include \"html.graph\";", "")
}

#[test]
fn an_element_is_a_struct_shaped_like_its_html() {
    assert_eq!(
        html("name: \"Ann\";", "P: { class: \"lead\", inner: H1: { inner: f\"Hello {name}\" } }"),
        "<p class=\"lead\"><h1>Hello Ann</h1></p>"
    );
}

#[test]
fn a_text_is_escaped_where_it_is_written_and_an_html_is_not() {
    // nobody who writes the page escapes anything
    assert_eq!(
        html("typed: \"<b>Tom & \\\"Jerry\\\"</b>\";", "P: { title: typed, inner: typed }"),
        "<p title=\"&lt;b&gt;Tom &amp; &quot;Jerry&quot;&lt;/b&gt;\">&lt;b&gt;Tom &amp; &quot;Jerry&quot;&lt;/b&gt;</p>"
    );
    // an `Html` is finished text (book section 10)
    assert_eq!(
        html("part: Html: f\"<b>{1 + 1}</b>\";", "P: { inner: [\"a < b \", part] }"),
        "<p>a &lt; b <b>2</b></p>"
    );
}

/// A field is an attribute when the table of the standard's attributes in `html.graph` names it
/// for every element or for that one (the table is what `cargo graph html-attributes` writes
/// from `standard/`: `cargo-graph`'s test of the command checks it); every other field is the
/// element's own and never written, so a component's fields cannot leak into the page.
#[test]
fn only_the_attributes_html_knows_for_an_element_are_written() {
    assert_eq!(
        html("", "Div: { placeholder: \"no\", colour: \"red\", done: true, title: \"tip\", inner: \"x\" }"),
        "<div title=\"tip\">x</div>"
    );
    assert_eq!(html("", "Input: { placeholder: \"name\", required: true, done: true }"), "<input placeholder=\"name\" required>");
    assert_eq!(show("", "(is_attribute: { element: \"input\", field: \"placeholder\" }).value"), "true");
    assert_eq!(show("", "(is_attribute: { element: \"div\", field: \"placeholder\" }).value"), "false");
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn what_is_inside_is_a_text_a_number_an_element_or_a_list_of_them() {
        assert_eq!(
            html("", "Ul: { inner: [Li: { inner: w } for w in [\"a\", \"b\"]] }"),
            "<ul><li>a</li><li>b</li></ul>"
        );
        assert_eq!(
            html("", "P: { inner: [\"n = \", 42, Br, [\"nested \", B: { inner: \"list\" }]] }"),
            "<p>n = 42<br>nested <b>list</b></p>"
        );
        // nothing inside, and the elements that never have anything inside
        assert_eq!(html("", "Div: { id: \"empty\" }"), "<div id=\"empty\"></div>");
        assert_eq!(html("", "Img: { src: \"/cat.png\", alt: \"A cat\" }"), "<img alt=\"A cat\" src=\"/cat.png\">");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_field_is_an_attribute_named_with_dashes() {
        // `_` is `-`; a name is the attribute's, a word of the language too (`for`, `type`)
        assert_eq!(
            html("", "Input: { type: \"number\", min: 0, max: 10, data_user_id: \"u1\" }"),
            "<input data-user-id=\"u1\" max=\"10\" min=\"0\" type=\"number\">"
        );
        assert_eq!(html("", "Label: { for: \"q\", inner: \"Find\" }"), "<label for=\"q\">Find</label>");
        assert_eq!(html("", "Form: { accept_charset: \"UTF-8\" }"), "<form accept-charset=\"UTF-8\"></form>");
        // a quoted name is written as it is; one no library knows goes in `x_attrs`
        assert_eq!(html("", "Div: { \"data-row\": \"4\", x_attrs[\"x_y\"]: \"z\" }"), "<div data-row=\"4\" x-y=\"z\"></div>");
        // `true` is written alone, `false` is left out
        assert_eq!(
            html("", "Input: { type: \"checkbox\", checked: true, disabled: false }"),
            "<input checked type=\"checkbox\">"
        );
        assert_eq!(show("", "(attr_name: { field: \"aria_label\" }).name"), "\"aria-label\"");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn classes_and_attributes_no_library_knows() {
        // a list of class names, with a space between each two and the empty ones left out
        assert_eq!(html("", "P: { class: [\"a\", \"\", \"b\"] }"), "<p class=\"a b\"></p>");
        assert_eq!(html("", "P: { class: [] }"), "<p></p>");
        // what no library knows, written after the rest, as given
        assert_eq!(
            html("", "Button: { type: \"button\", x_attrs[\"my-flag\"]: true, x_attrs[\"data_x\"]: 3, inner: \"Go\" }"),
            "<button type=\"button\" data-x=\"3\" my-flag>Go</button>"
        );
        // event handler attributes are none of the table's: no `onclick`
        assert_eq!(html("", "Button: { onclick: \"alert(1)\", inner: \"Go\" }"), "<button>Go</button>");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn an_attribute_with_a_set_refuses_what_is_outside_it() {
        for wrong in [
            "Form: { method: \"push\" }",
            "Img: { loading: \"soon\" }",
            "Input: { checked: \"yes\" }",
            "Td: { colspan: \"two\" }",
            "Div: { dir: \"up\" }",
        ] {
            assert!(program(&format!("asked: ({wrong}).html;")).is_err(), "`{wrong}` builds");
        }
        assert_eq!(html("", "Img: { loading: \"lazy\", src: \"/a.png\" }"), "<img loading=\"lazy\" src=\"/a.png\">");
        assert_eq!(html("", "Td: { colspan: 2 }"), "<td colspan=\"2\"></td>");
        // a keyword set with the empty string takes `true`: the attribute written alone
        assert_eq!(html("", "Div: { hidden: true }"), "<div hidden></div>");
        assert_eq!(html("", "Div: { hidden: \"until-found\" }"), "<div hidden=\"until-found\"></div>");
    }

    /// `htmx.graph` adds htmx's attributes to the table, so that a program that includes it
    /// writes them at the top level, checked as HTML's are.
    #[test]
    #[ignore = "slow: the full tier"]
    fn htmx_graph_adds_its_attributes_to_the_table() {
        let src = format!("{}\nasked: (Button: {{ hx_post: \"/x\", hx_swap: \"morph\", inner: \"Go\" }}).html;", htmx());
        let p = program(&src).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.show("asked").unwrap(), "\"<button hx-post=\\\"/x\\\" hx-swap=\\\"morph\\\">Go</button>\"");
        let wrong = format!("{}\nasked: (Button: {{ hx_swap: \"morf\" }}).html;", htmx());
        assert!(program(&wrong).is_err(), "`hx_swap: \"morf\"` builds");
        // without it, `hx_post` is no attribute HTML knows: it goes in `x_attrs`
        assert_eq!(html("", "Button: { hx_post: \"/x\" }"), "<button></button>");
        assert_eq!(html("", "Button: { x_attrs[\"hx_post\"]: \"/x\" }"), "<button hx-post=\"/x\"></button>");
    }

    /// A file checked clean once in a thread is not checked again in the same thread (`CHECKED`,
    /// `book/mod.rs`), but a statement of another file can narrow one of its names: htmx.graph's
    /// `added_attributes.hx_get: Str;`. A program that narrows that field to nothing
    /// (`Int32` and `Str` share no value) is refused whether or not html.graph was checked
    /// alone first in the same thread (strict checks, OPEN_QUESTIONS 151 and 160). The
    /// program's own statement is a condition, checked where it is written whatever was kept;
    /// and html.graph's kept answer does not apply here, since what narrows its names is part of
    /// its key (`Ev::scope_keys`; `include::a_file_narrowed_from_outside_is_checked_again` in
    /// graph-compiler is the case only the key catches).
    #[test]
    #[ignore = "slow: the full tier"]
    fn a_name_narrowed_from_another_file_is_checked_after_its_file_was_checked_alone() {
        fn evaluate(src: &str) -> Result<(), String> {
            graph_compiler::Source::text(src)
                .relative_to(Some(env!("CARGO_MANIFEST_DIR").into()))
                .evaluate()
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        const NARROWED: &str = "include \"htmx.graph\";\nadded_attributes.hx_get: Int32;\n";
        // each in a thread of its own, so that nothing was checked in it before
        let alone = std::thread::spawn(|| evaluate(NARROWED)).join().unwrap();
        let after = std::thread::spawn(|| {
            evaluate("include \"html.graph\";\nx: 1 + 2;\n").unwrap_or_else(|e| panic!("{e}"));
            evaluate(NARROWED)
        })
        .join()
        .unwrap();
        assert!(alone.is_err(), "`added_attributes.hx_get: Int32;` builds");
        assert_eq!(after, alone, "html.graph checked alone first changes the answer");
    }

    /// HTML's attributes named by a pattern are typed by `html.graph`'s rules over names
    /// (`PatternAttributes`): `data_…` a text or a number, `aria_…` the set ARIA gives it.
    #[test]
    #[ignore = "slow: the full tier"]
    fn attributes_named_by_a_pattern_are_typed_by_rules() {
        assert_eq!(
            html("", "Div: { aria_hidden: true, aria_expanded: false, aria_label: \"Menu\", data_row: \"4\" }"),
            "<div aria-expanded=\"false\" aria-hidden=\"true\" aria-label=\"Menu\" data-row=\"4\"></div>"
        );
        assert_eq!(
            html("", "Input: { aria_live: \"polite\", aria_level: 2, aria_checked: \"mixed\" }"),
            "<input aria-checked=\"mixed\" aria-level=\"2\" aria-live=\"polite\">"
        );
        for wrong in ["Div: { aria_live: \"loud\" }", "Div: { aria_hidden: \"yes\" }", "Div: { aria_level: \"two\" }", "Div: { aria_label: true }"] {
            assert!(program(&format!("asked: ({wrong}).html;")).is_err(), "`{wrong}` builds");
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn an_inner_holding_what_is_not_html_does_not_build() {
        for wrong in ["P: { inner: true }", r#"P: { inner: ["a", Missing] }"#, "Div: { inner: None }"] {
            assert!(program(&format!("asked: ({wrong}).html;")).is_err(), "`{wrong}` builds");
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_text_is_escaped_in_an_inner_and_in_a_hole_and_html_is_not_escaped_twice() {
        let src = r#"evil: "<script>alert(1)</script>";"#;
        assert_eq!(html(src, "P: { inner: evil }"), "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>");
        assert_eq!(html(src, r#"Html: f"<b>{evil}</b>""#), "<b>&lt;script&gt;alert(1)&lt;/script&gt;</b>");
        // an `Html` in a hole, or in an `inner`, is put in as it is
        let src = r#"amp: "&"; bold: Html: f"<b>{amp}</b>"; item: Li: { inner: "<i>" };"#;
        assert_eq!(html(src, r#"Html: f"<p>{bold}</p>""#), "<p><b>&amp;</b></p>");
        assert_eq!(html(src, r#"Html: f"<ul>{item}</ul>""#), "<ul><li>&lt;i&gt;</li></ul>");
        assert_eq!(html(src, "P: { inner: bold }"), "<p><b>&amp;</b></p>");
        // a number in a hole keeps its format
        assert_eq!(html("x: 2.25;", r#"Html: f"<i>{x:.1}</i>""#), "<i>2.2</i>");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_component_is_the_element_it_narrows() {
        // its own fields are in no table, so they are never written: only what it shows is
        let src = "Shout: Strong: { words: Str, inner: words.upper };";
        assert_eq!(html(src, r#"P: { inner: ["He said ", Shout: { words: "hi" }] }"#), "<p>He said <strong>HI</strong></p>");
        assert_eq!(html(src, r#"Shout: { words: "hi", title: "loud" }"#), "<strong title=\"loud\">HI</strong>");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn components_write_daisyui_classes() {
        assert_eq!(html("", "Btn"), "<button class=\"btn\"></button>");
        assert_eq!(
            html("", "{ ..Btn, color: \"primary\", scale: \"lg\", look: \"outline\", more_classes: [\"w-full\"], inner: \"Save\" }"),
            "<button class=\"btn btn-primary btn-lg btn-outline w-full\">Save</button>"
        );
        // the attributes HTML knows are written on the copy as on any element
        assert_eq!(
            html("", "{ ..Btn, inner: \"Save\", id: \"save\", type: \"submit\", x_attrs[\"hx_post\"]: \"/save\" }"),
            "<button class=\"btn\" id=\"save\" type=\"submit\" hx-post=\"/save\">Save</button>"
        );
        assert_eq!(html("", "{ ..Badge, color: \"accent\", inner: 3 }"), "<span class=\"badge badge-accent\">3</span>");
        assert_eq!(
            html("", "{ ..Alert, color: \"warning\", look: \"soft\", inner: \"Careful\" }"),
            "<div class=\"alert alert-warning alert-soft\" role=\"alert\">Careful</div>"
        );
        assert_eq!(
            html("", "{ ..Card, heading: \"Hi\", content: P: { inner: \"there\" }, actions: [{ ..Btn, inner: \"OK\" }] }"),
            "<div class=\"card bg-base-100 shadow-sm\"><div class=\"card-body\"><h2 class=\"card-title\">Hi</h2><p>there</p>\
         <div class=\"card-actions justify-end\"><button class=\"btn\">OK</button></div></div></div>"
        );
        // a part left empty is not written
        assert_eq!(
            html("", "{ ..Card, content: \"x\" }"),
            "<div class=\"card bg-base-100 shadow-sm\"><div class=\"card-body\">x</div></div>"
        );
        assert_eq!(
            html("", "{ ..Menu, items: [[\"Home\", \"/\"], [\"About\", \"/about\"]], active: \"/about\", direction: \"horizontal\" }"),
            "<ul class=\"menu menu-horizontal\"><li><a href=\"/\">Home</a></li><li><a class=\"menu-active\" href=\"/about\">About</a></li></ul>"
        );
        assert_eq!(
            html("", "{ ..Tabs, items: [[\"A\", \"/a\"], [\"B\", \"/b\"]], active: \"/a\", look: \"lift\" }"),
            "<div class=\"tabs tabs-lift\" role=\"tablist\"><a class=\"tab tab-active\" href=\"/a\" role=\"tab\">A</a><a class=\"tab\" href=\"/b\" role=\"tab\">B</a></div>"
        );
        assert_eq!(
            html("", "{ ..DataTable, head: [\"n\", \"word\"], rows: [[1, \"one\"], [2, \"two\"]], zebra: true, scale: \"sm\" }"),
            "<div class=\"overflow-x-auto\"><table class=\"table table-zebra table-sm\"><thead><tr><th>n</th><th>word</th></tr></thead>\
         <tbody><tr><td>1</td><td>one</td></tr><tr><td>2</td><td>two</td></tr></tbody></table></div>"
        );
        assert_eq!(
            html("", "{ ..TextInput, name: \"q\", words: \"Find\", color: \"primary\" }"),
            "<label class=\"input input-primary\"><span class=\"label\">Find</span><input name=\"q\" placeholder=\"\" type=\"text\" value=\"\"></label>"
        );
        assert_eq!(
            html("", "{ ..SelectInput, name: \"unit\", options: [[\"m\", \"meters\"], [\"km\", \"kilometers\"]], selected: \"km\" }"),
            "<select class=\"select\" name=\"unit\"><option value=\"m\">meters</option><option selected value=\"km\">kilometers</option></select>"
        );
        assert_eq!(
            html("", "{ ..Switch, name: \"on\", checked: true, color: \"success\" }"),
            "<input checked class=\"toggle toggle-success\" name=\"on\" type=\"checkbox\">"
        );
        assert_eq!(html("", "{ ..Checkbox, name: \"ok\", scale: \"xs\" }"), "<input class=\"checkbox checkbox-xs\" name=\"ok\" type=\"checkbox\">");
        assert_eq!(
            html("", "{ ..Modal, id: \"ask\", heading: \"Sure?\", content: \"It cannot be undone.\" }"),
            "<dialog class=\"modal\" id=\"ask\"><div class=\"modal-box\"><h3 class=\"text-lg font-bold\">Sure?</h3>It cannot be undone.\
         <div class=\"modal-action\"><form method=\"dialog\"><button class=\"btn\">Close</button></form></div></div></dialog>"
        );
        // a modal is opened by HTML's invoker commands, no script
        assert_eq!(
            html("", "Button: { command: \"show-modal\", commandfor: \"ask\", inner: \"Open\" }"),
            "<button command=\"show-modal\" commandfor=\"ask\">Open</button>"
        );
        assert_eq!(
            html("", "{ ..Stats, inner: [{ ..Stat, heading: \"Users\", amount: 3, note: \"today\" }] }"),
            "<div class=\"stats shadow\"><div class=\"stat\"><div class=\"stat-title\">Users</div><div class=\"stat-value\">3</div><div class=\"stat-desc\">today</div></div></div>"
        );
        assert_eq!(
            html("", "{ ..ProgressBar, value: 30, color: \"accent\" }"),
            "<progress class=\"progress progress-accent\" max=\"100\" value=\"30\"></progress>"
        );
        assert_eq!(html("", "{ ..Loading, look: \"dots\", scale: \"lg\" }"), "<span class=\"loading loading-dots loading-lg\"></span>");
        assert_eq!(html("", "{ ..Divider, inner: \"or\" }"), "<div class=\"divider\">or</div>");
        assert_eq!(
            html("", "{ ..Navbar, start: A: { href: \"/\", inner: \"Home\" } }"),
            "<div class=\"navbar bg-base-100 shadow-sm\"><div class=\"navbar-start\"><a href=\"/\">Home</a></div>\
         <div class=\"navbar-center\"></div><div class=\"navbar-end\"></div></div>"
        );
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_wrong_variant_does_not_build() {
        for wrong in [
            "{ ..Btn, color: \"prinary\" }",
            "{ ..Btn, scale: \"huge\" }",
            "{ ..Badge, look: \"link\" }",
            "{ ..Alert, color: \"primary\" }",
            "{ ..Tabs, look: \"outline\" }",
            "{ ..TextInput, kind: \"checkbox\" }",
            "{ ..Switch, checked: \"yes\" }",
        ] {
            assert!(program(&format!("asked: {wrong};")).is_err(), "`{wrong}` builds");
        }
        // the right ones do
        program("asked: [{ ..Btn, color: \"primary\" }, { ..Btn, scale: \"xl\" }, { ..Alert, color: \"error\" }];").unwrap_or_else(|e| panic!("{e}"));
    }

    /// The escaping of `html.graph` (`esc`), written once in the language, agrees with the Rust
    /// side's (`graph_html::patch::Escaped`, and `graph_html::escape` on every character both
    /// escape).
    #[test]
    #[ignore = "slow: the full tier"]
    fn esc_writes_what_the_rust_side_writes() {
        for text in ["plain", "a: b", "<b>bold</b>", "say \"hi\"", "&amp;", "1 < 2 > 0"] {
            let out = show("", &format!("(esc: {{ text: {text:?} }}).html"));
            let mut rust = String::new();
            graph_html::escape(text, &mut rust);
            assert_eq!(out, format!("{rust:?}"), "{text}");
            assert_eq!(out, format!("{:?}", graph_html::patch::Escaped(text).to_string()), "{text}");
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn an_attribute_or_an_inner_chosen_as_the_page_runs_builds() {
        // a Bool attribute that arrives (`checked: on`), and an `inner` that is a `match` between
        // two lists of elements on a value that arrives: each is worked out when compiling for
        // a value not known, and written out for each value
        let src = "tick: Input: { on: Bool, type: \"checkbox\", checked: on };\n\
               row: Li: { editing: Bool, inner: match editing {\n\
                   true  => [P: { inner: \"a\" }],\n\
                   false => [Span: { inner: \"b\" }, B: { inner: \"c\" }],\n\
               } };\n\
               both: Div: { on: Bool, inner: [..match on { true => [], _ => [Hr] }, Br] };";
        // (the set of each once its inputs are given, as the REPL's `:type` asks it: read in
        // the program, a field nobody narrows is its whole set, OPEN_QUESTIONS 95; a text with
        // holes is in the texts its written pieces say, here its tags)
        let p = graph_compiler::Source::text(&format!("{HTML}\n{src}"))
            .over_inputs()
            .evaluate()
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.type_of("tick.html").unwrap(), "r\"<input(?s:.*)>\"");
        for (path, tag) in [("row.html", "li"), ("both.html", "div")] {
            let t = p.type_of(path).unwrap();
            assert!(t.starts_with(&format!("r\"<{tag}>")) && t.ends_with(&format!("</{tag}>\"")), "{path}: {t}");
        }
        assert_eq!(html(src, "(tick: { on: true })"), "<input checked type=\"checkbox\">");
        assert_eq!(html(src, "(tick: { on: false })"), "<input type=\"checkbox\">");
        assert_eq!(html(src, "(row: { editing: true })"), "<li><p>a</p></li>");
        assert_eq!(html(src, "(row: { editing: false })"), "<li><span>b</span><b>c</b></li>");
        assert_eq!(html(src, "(both: { on: false })"), "<div><hr><br></div>");
    }
}

#[test]
fn an_element_is_html_and_its_html_is_made_from_what_is_inside_it() {
    // every element is in `Html`, and so is a text of HTML; a struct with a field `html` is not
    let src = r#"list: Ul: { id: "list", inner: [Li: { key: "k7", inner: "x" }, Li: { inner: "y" }] };"#;
    assert_eq!(show(src, r#"[list is Html, (Html: f"<br>") is Html, { html: "<br>" } is Html]"#), "[true, true, false]");
    // the top element's `html` is the whole tree, each child written as its own `html`;
    // `key` is not written out
    assert_eq!(html(src, "list"), r#"<ul id="list"><li>x</li><li>y</li></ul>"#);
    assert_eq!(show(src, "list.inner[0].html"), r#""<li>x</li>""#);
}

#[test]
fn a_document_loads_the_vendored_styles_and_nothing_from_elsewhere() {
    let page = html_of_document("{ ..Document, title: \"Tom & Jerry\", content: H1: { inner: \"Hi\" } }");
    assert!(page.starts_with("<!doctype html><html data-theme=\"light\" lang=\"en\"><head><meta charset=\"utf-8\">"), "{page}");
    assert!(page.contains("<title>Tom &amp; Jerry</title>"), "{page}");
    assert!(page.contains("<link href=\"/assets/daisyui.css\" rel=\"stylesheet\">"), "{page}");
    assert!(page.contains("<script src=\"/assets/tailwind-browser.js\"></script>"), "{page}");
    assert!(page.contains("<script src=\"/assets/htmx.min.js\"></script><script src=\"/assets/idiomorph-ext.min.js\"></script>"), "{page}");
    assert!(page.ends_with("<body hx-ext=\"morph\"><h1>Hi</h1></body></html>"), "{page}");
    assert!(!page.contains("http"), "{page}");
    // every file it names is vendored
    for name in ["daisyui.css", "tailwind-browser.js", "htmx.min.js", "idiomorph-ext.min.js", "graph-patch.js"] {
        assert!(graph_html::assets::get(name).is_some(), "{name}");
    }
    let plain = html_of_document("{ ..Document, htmx: false, theme: \"dark\", assets: \"/static\" }");
    assert!(!plain.contains("htmx.min.js") && plain.contains("data-theme=\"dark\"") && plain.contains("/static/daisyui.css"), "{plain}");
}

fn html_of_document(expr: &str) -> String {
    let text = show("", &format!("{expr}.html"));
    text[1..text.len() - 1].replace("\\\"", "\"")
}

#[test]
fn the_vendored_files_are_the_ones_recorded() {
    // `vendor/SHA256SUMS` names every file `assets` serves, and no file is empty
    let sums = include_str!("../../vendor/SHA256SUMS");
    for a in graph_html::assets::ALL {
        assert!(sums.lines().any(|l| l.ends_with(&format!("  {}", a.name))), "{} is not in SHA256SUMS", a.name);
        assert!(a.bytes.len() > 500, "{}", a.name);
    }
}

#[test]
fn the_drawing_of_a_graph_builds() {
    program("").unwrap_or_else(|e| panic!("{e}"));
}
