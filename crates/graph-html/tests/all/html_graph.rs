//! `html.graph`, the HTML library in the book's notation: elements as structs, each `Html`
//! with its text in `html`, and the daisyUI components.

const HTML: &str = include_str!("../../html.graph");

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
    // the view writes a text as the language does: take the quotes and the escapes off
    let inner = &text[1..text.len() - 1];
    inner.replace("\\\"", "\"").replace("\\\\", "\\")
}

#[test]
fn an_element_is_a_struct_shaped_like_its_html() {
    assert_eq!(
        html("name: \"Ann\";", "p: { class: \"lead\", body: h1: { body: f\"Hello {name}\" } }"),
        "<p class=\"lead\"><h1>Hello Ann</h1></p>"
    );
}

#[test]
fn a_text_is_escaped_where_it_is_written_and_an_html_is_not() {
    // nobody who writes the page escapes anything
    assert_eq!(
        html("typed: \"<b>Tom & \\\"Jerry\\\"</b>\";", "p: { title: typed, body: typed }"),
        "<p title=\"&lt;b&gt;Tom &amp; &quot;Jerry&quot;&lt;/b&gt;\">&lt;b&gt;Tom &amp; &quot;Jerry&quot;&lt;/b&gt;</p>"
    );
    // an `Html` is finished text (book section 10)
    assert_eq!(
        html("part: Html: f\"<b>{1 + 1}</b>\";", "p: { body: [\"a < b \", part] }"),
        "<p>a &lt; b <b>2</b></p>"
    );
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn what_is_inside_is_a_text_a_number_an_element_or_a_list_of_them() {
        assert_eq!(
            html("", "ul: { body: [li: { body: w } for w in [\"a\", \"b\"]] }"),
            "<ul><li>a</li><li>b</li></ul>"
        );
        assert_eq!(
            html("", "p: { body: [\"n = \", 42, br, [\"nested \", b: { body: \"list\" }]] }"),
            "<p>n = 42<br>nested <b>list</b></p>"
        );
        // nothing inside, and the elements that never have anything inside
        assert_eq!(html("", "div: { id: \"empty\" }"), "<div id=\"empty\"></div>");
        assert_eq!(html("", "img: { src: \"/cat.png\", alt: \"A cat\" }"), "<img alt=\"A cat\" src=\"/cat.png\">");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_field_is_an_attribute_named_with_dashes() {
        // `_` is `-`; a name is the attribute's, a word of the language too (`for`)
        assert_eq!(
            html("", "input: { type: \"number\", min: 0, max: 10, data_user_id: \"u1\", hx_post: \"/save\" }"),
            "<input data-user-id=\"u1\" hx-post=\"/save\" max=\"10\" min=\"0\" type=\"number\">"
        );
        assert_eq!(html("", "label: { for: \"q\", body: \"Find\" }"), "<label for=\"q\">Find</label>");
        // a quoted name is written as it is
        assert_eq!(html("", "div: { \"data-row\": \"4\", \"x_y\": \"z\" }"), "<div data-row=\"4\" x-y=\"z\"></div>");
        // `true` is written alone, `false` is left out
        assert_eq!(
            html("", "input: { type: \"checkbox\", checked: true, disabled: false }"),
            "<input checked type=\"checkbox\">"
        );
        assert_eq!(show("", "(attr_name: { field: \"aria_label\" }).name"), "\"aria-label\"");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn an_attribute_with_a_set_refuses_what_is_outside_it() {
        assert_eq!(
            html("", "button: { hx_post: \"/x\", hx_swap: \"morph\", body: \"Go\" }"),
            "<button hx-post=\"/x\" hx-swap=\"morph\">Go</button>"
        );
        let wrong = program("asked: (button: { hx_swap: \"morf\", body: \"Go\" }).html;");
        assert!(wrong.is_err(), "`hx_swap: \"morf\"` builds");
        let wrong = program("asked: (form: { method: \"push\" }).html;");
        assert!(wrong.is_err(), "`method: \"push\"` builds");
    }

    /// HTML's attributes named by a pattern are typed by `html.graph`'s rules over names
    /// (`PatternAttributes`): `data_…` a text, `aria_…` the set ARIA gives it, else a text.
    #[test]
    #[ignore = "slow: the full tier"]
    fn attributes_named_by_a_pattern_are_typed_by_rules() {
        assert_eq!(
            html("", "div: { aria_hidden: true, aria_expanded: false, aria_label: \"Menu\", data_row: \"4\" }"),
            "<div aria-expanded=\"false\" aria-hidden=\"true\" aria-label=\"Menu\" data-row=\"4\"></div>"
        );
        assert_eq!(
            html("", "input: { aria_live: \"polite\", aria_level: 2, aria_checked: \"mixed\" }"),
            "<input aria-checked=\"mixed\" aria-level=\"2\" aria-live=\"polite\">"
        );
        for wrong in ["div: { aria_live: \"loud\" }", "div: { aria_hidden: \"yes\" }", "div: { aria_level: \"two\" }", "div: { data_row: 4 }", "div: { aria_label: true }"] {
            assert!(program(&format!("asked: ({wrong}).html;")).is_err(), "`{wrong}` builds");
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_body_holding_what_is_not_html_does_not_build() {
        for wrong in ["p: { body: true }", r#"p: { body: ["a", Missing] }"#, "div: { body: None }"] {
            assert!(program(&format!("asked: ({wrong}).html;")).is_err(), "`{wrong}` builds");
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_text_is_escaped_in_a_body_and_in_a_hole_and_html_is_not_escaped_twice() {
        let src = r#"evil: "<script>alert(1)</script>";"#;
        assert_eq!(html(src, "p: { body: evil }"), "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>");
        assert_eq!(html(src, r#"Html: f"<b>{evil}</b>""#), "<b>&lt;script&gt;alert(1)&lt;/script&gt;</b>");
        // an `Html` in a hole, or in a body, is put in as it is
        let src = r#"amp: "&"; bold: Html: f"<b>{amp}</b>"; item: li: { body: "<i>" };"#;
        assert_eq!(html(src, r#"Html: f"<p>{bold}</p>""#), "<p><b>&amp;</b></p>");
        assert_eq!(html(src, r#"Html: f"<ul>{item}</ul>""#), "<ul><li>&lt;i&gt;</li></ul>");
        assert_eq!(html(src, "p: { body: bold }"), "<p><b>&amp;</b></p>");
        // a number in a hole keeps its format
        assert_eq!(html("x: 2.25;", r#"Html: f"<i>{x:.1}</i>""#), "<i>2.2</i>");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn anything_with_a_view_goes_where_an_element_goes() {
        let src = "Shout: Component: { words: Str, view: strong: { body: words.upper } };";
        assert_eq!(html(src, r#"p: { body: ["He said ", Shout: { words: "hi" }] }"#), "<p>He said <strong>HI</strong></p>");
        assert_eq!(html(src, r#"Shout: { words: "hi" }"#), "<strong>HI</strong>");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn components_write_daisyui_classes() {
        assert_eq!(html("", "btn"), "<button class=\"btn\"></button>");
        assert_eq!(
            html("", "{ ..btn, color: \"primary\", size: \"lg\", look: \"outline\", class: \"w-full\", body: \"Save\" }"),
            "<button class=\"btn btn-primary btn-lg btn-outline w-full\">Save</button>"
        );
        assert_eq!(
            html("", "{ ..btn, body: \"Save\", attrs: { id: \"save\", hx_post: \"/save\", hx_swap: \"none\" } }"),
            "<button class=\"btn\" hx-post=\"/save\" hx-swap=\"none\" id=\"save\">Save</button>"
        );
        assert_eq!(html("", "{ ..badge, color: \"accent\", body: 3 }"), "<span class=\"badge badge-accent\">3</span>");
        assert_eq!(
            html("", "{ ..alert, color: \"warning\", look: \"soft\", body: \"Careful\" }"),
            "<div class=\"alert alert-warning alert-soft\" role=\"alert\">Careful</div>"
        );
        assert_eq!(
            html("", "{ ..card, title: \"Hi\", body: p: { body: \"there\" }, actions: [{ ..btn, body: \"OK\" }] }"),
            "<div class=\"card bg-base-100 shadow-sm\"><div class=\"card-body\"><h2 class=\"card-title\">Hi</h2><p>there</p>\
         <div class=\"card-actions justify-end\"><button class=\"btn\">OK</button></div></div></div>"
        );
        // a part left empty is not written
        assert_eq!(
            html("", "{ ..card, body: \"x\" }"),
            "<div class=\"card bg-base-100 shadow-sm\"><div class=\"card-body\">x</div></div>"
        );
        assert_eq!(
            html("", "{ ..menu, items: [[\"Home\", \"/\"], [\"About\", \"/about\"]], active: \"/about\", direction: \"horizontal\" }"),
            "<ul class=\"menu menu-horizontal\"><li><a href=\"/\">Home</a></li><li><a class=\"menu-active\" href=\"/about\">About</a></li></ul>"
        );
        assert_eq!(
            html("", "{ ..tabs, items: [[\"A\", \"/a\"], [\"B\", \"/b\"]], active: \"/a\", look: \"lift\" }"),
            "<div class=\"tabs tabs-lift\" role=\"tablist\"><a class=\"tab tab-active\" href=\"/a\" role=\"tab\">A</a><a class=\"tab\" href=\"/b\" role=\"tab\">B</a></div>"
        );
        assert_eq!(
            html("", "{ ..data_table, head: [\"n\", \"word\"], rows: [[1, \"one\"], [2, \"two\"]], zebra: true, size: \"sm\" }"),
            "<div class=\"overflow-x-auto\"><table class=\"table table-zebra table-sm\"><thead><tr><th>n</th><th>word</th></tr></thead>\
         <tbody><tr><td>1</td><td>one</td></tr><tr><td>2</td><td>two</td></tr></tbody></table></div>"
        );
        assert_eq!(
            html("", "{ ..text_input, name: \"q\", label: \"Find\", color: \"primary\" }"),
            "<label class=\"input input-primary\"><span class=\"label\">Find</span><input name=\"q\" placeholder=\"\" type=\"text\" value=\"\"></label>"
        );
        assert_eq!(
            html("", "{ ..select_input, name: \"unit\", options: [[\"m\", \"meters\"], [\"km\", \"kilometers\"]], selected: \"km\" }"),
            "<select class=\"select\" name=\"unit\"><option value=\"m\">meters</option><option selected value=\"km\">kilometers</option></select>"
        );
        assert_eq!(
            html("", "{ ..toggle, name: \"on\", checked: true, color: \"success\" }"),
            "<input checked class=\"toggle toggle-success\" name=\"on\" type=\"checkbox\">"
        );
        assert_eq!(html("", "{ ..checkbox, name: \"ok\", size: \"xs\" }"), "<input class=\"checkbox checkbox-xs\" name=\"ok\" type=\"checkbox\">");
        assert_eq!(
            html("", "{ ..modal, id: \"ask\", title: \"Sure?\", body: \"It cannot be undone.\" }"),
            "<dialog class=\"modal\" id=\"ask\"><div class=\"modal-box\"><h3 class=\"text-lg font-bold\">Sure?</h3>It cannot be undone.\
         <div class=\"modal-action\"><form method=\"dialog\"><button class=\"btn\">Close</button></form></div></div></dialog>"
        );
        assert_eq!(
            html("", "{ ..stats, body: [{ ..stat, title: \"Users\", value: 3, desc: \"today\" }] }"),
            "<div class=\"stats shadow\"><div class=\"stat\"><div class=\"stat-title\">Users</div><div class=\"stat-value\">3</div><div class=\"stat-desc\">today</div></div></div>"
        );
        assert_eq!(
            html("", "{ ..progress_bar, value: 30, color: \"accent\" }"),
            "<progress class=\"progress progress-accent\" max=\"100\" value=\"30\"></progress>"
        );
        assert_eq!(html("", "{ ..loading, look: \"dots\", size: \"lg\" }"), "<span class=\"loading loading-dots loading-lg\"></span>");
        assert_eq!(html("", "{ ..divider, body: \"or\" }"), "<div class=\"divider\">or</div>");
        assert_eq!(
            html("", "{ ..navbar, start: a: { href: \"/\", body: \"Home\" } }"),
            "<div class=\"navbar bg-base-100 shadow-sm\"><div class=\"navbar-start\"><a href=\"/\">Home</a></div>\
         <div class=\"navbar-center\"></div><div class=\"navbar-end\"></div></div>"
        );
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_wrong_variant_does_not_build() {
        for wrong in [
            "{ ..btn, color: \"prinary\" }",
            "{ ..btn, size: \"huge\" }",
            "{ ..badge, look: \"link\" }",
            "{ ..alert, color: \"primary\" }",
            "{ ..tabs, look: \"outline\" }",
            "{ ..text_input, kind: \"checkbox\" }",
            "{ ..toggle, checked: \"yes\" }",
        ] {
            assert!(program(&format!("asked: {wrong};")).is_err(), "`{wrong}` builds");
        }
        // the right ones do
        program("asked: [{ ..btn, color: \"primary\" }, { ..btn, size: \"xl\" }, { ..alert, color: \"error\" }];").unwrap_or_else(|e| panic!("{e}"));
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
    fn an_attribute_or_a_body_chosen_as_the_page_runs_builds() {
        // a Bool attribute that arrives (`checked: on`), and a `body` that is a `match` between
        // two lists of elements on a value that arrives: each is worked out when compiling for
        // a value not known, and written out for each value
        let src = "tick: { on: Bool, view: input: { type: \"checkbox\", checked: on } };\n\
               row: { editing: Bool, view: li: { body: match editing {\n\
                   true  => [p: { body: \"a\" }],\n\
                   false => [span: { body: \"b\" }, b: { body: \"c\" }],\n\
               } } };\n\
               both: { on: Bool, view: div: { body: [..match on { true => [], _ => [hr] }, br] } };";
        // (the set of each once its inputs are given, as the REPL's `:type` asks it: read in
        // the program, a field nobody narrows is its whole set, OPEN_QUESTIONS 95; a text with
        // holes is in the texts its written pieces say, here its tags)
        let p = graph_compiler::Source::text(&format!("{HTML}\n{src}"))
            .over_inputs()
            .evaluate()
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.type_of("tick.view.html").unwrap(), "r\"<input(?s:.*)>\"");
        for (path, tag) in [("row.view.html", "li"), ("both.view.html", "div")] {
            let t = p.type_of(path).unwrap();
            assert!(t.starts_with(&format!("r\"<{tag}>")) && t.ends_with(&format!("</{tag}>\"")), "{path}: {t}");
        }
        assert_eq!(html(src, "(tick: { on: true }).view"), "<input checked type=\"checkbox\">");
        assert_eq!(html(src, "(tick: { on: false }).view"), "<input type=\"checkbox\">");
        assert_eq!(html(src, "(row: { editing: true }).view"), "<li><p>a</p></li>");
        assert_eq!(html(src, "(row: { editing: false }).view"), "<li><span>b</span><b>c</b></li>");
        assert_eq!(html(src, "(both: { on: false }).view"), "<div><hr><br></div>");
    }
}

#[test]
fn an_element_is_html_and_its_html_is_made_from_what_is_inside_it() {
    // every element is in `Html`, and so is a text of HTML; a struct with a field `html` is not
    let src = r#"list: ul: { id: "list", body: [li: { key: "k7", body: "x" }, li: { body: "y" }] };"#;
    assert_eq!(show(src, r#"[list is Html, (Html: f"<br>") is Html, { html: "<br>" } is Html]"#), "[true, true, false]");
    // the top element's `html` is the whole tree, each child written as its own `html`;
    // `key` is not written out
    assert_eq!(html(src, "list"), r#"<ul id="list"><li>x</li><li>y</li></ul>"#);
    assert_eq!(show(src, "list.body[0].html"), r#""<li>x</li>""#);
}

#[test]
fn a_document_loads_the_vendored_styles_and_nothing_from_elsewhere() {
    let page = html_of_document("{ ..document, title: \"Tom & Jerry\", body: h1: { body: \"Hi\" } }");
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
    let plain = html_of_document("{ ..document, htmx: false, theme: \"dark\", assets: \"/static\" }");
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
