//! Doc comments reach the generated Rust (book section 12): the `///` lines of a name are the
//! doc of the Rust item it becomes, so rustdoc and rust-analyzer show them; an example in
//! the language is marked `graph`, so rustdoc does not take it for Rust to test.

fn expand(src: &str) -> String {
    let ts: proc_macro2::TokenStream = src.parse().unwrap();
    graph_codegen::expand(
        graph_compiler::Source::tokens(ts),
        graph_codegen::Tooling::Without,
    )
    .to_string()
}

#[test]
fn a_names_doc_is_its_items_doc() {
    let out = expand(
        "//! The file.\n\
         /// Twice the input.\n\
         ///\n\
         /// ```\n\
         /// (double: { n: 2 }).value\n\
         /// ```\n\
         double: { n: Int32, value: n * 2 };\n\
         /// The answer.\n\
         answer: 42;\n\
         double.build.visible: true;\n\
         answer.build.visible: true;\n",
    );
    let before = |doc: &str, item: &str| {
        let d = out.find(doc).unwrap_or_else(|| panic!("no doc {doc:?} in\n{out}"));
        let i = out.find(item).unwrap_or_else(|| panic!("no {item:?} in\n{out}"));
        assert!(d < i, "the doc {doc:?} comes before {item:?}:\n{out}");
    };
    before("\" Twice the input.", "pub struct Double");
    before("```graph", "pub struct Double");
    assert!(!out.contains("\" ```\\n"), "the example is not a Rust doctest:\n{out}");
    before("\" The answer.\"", "pub const answer");
}

#[test]
fn without_docs_the_expansion_is_as_before() {
    let plain = "double: { n: Int32, value: n * 2 };\ndouble.build.visible: true;\n";
    let documented = "/// Twice.\ndouble: { /// the input\n n: Int32, value: n * 2 };\ndouble.build.visible: true;\n";
    let a = expand(plain);
    let b = expand(documented).replace("# [doc = \" Twice.\"] ", "");
    assert_eq!(a, b);
}
