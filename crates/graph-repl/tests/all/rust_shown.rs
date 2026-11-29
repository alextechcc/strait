//! The Rust panes of the web REPL (`rust_split`): a program that exports nothing is shown as
//! if it exported each of its names that has a Rust form, with a comment saying so and
//! naming each name that has none; one that exports a name is shown as `graph!` writes it.

use graph_repl::repl::Files;
use graph_repl::repl::rust_split;

#[test]
fn a_program_that_exports_nothing_is_shown_as_if_it_exported_its_names() {
    let src = "Point: { x: Int32, y: Int32 };\norigin: Point: { x: 0, y: 0 };\nMany: Int32 | Str;\n";
    let (whole, types, _impls) = rust_split(src, Files::Refused);
    assert!(whole.starts_with("// This program exports nothing"), "{whole}");
    assert!(whole.contains("as if it exported `Point`"), "{whole}");
    assert!(types.contains("pub struct Point"), "{types}");
}

#[test]
fn a_name_without_a_rust_form_is_named_with_why() {
    // (an input that is a set of many values with nothing to give it: no Rust form)
    let src = "Point: { x: Int32, y: Int32 };\nodd: Int32 | Str;\nsum: odd;\n";
    let (whole, _, _) = rust_split(src, Files::Refused);
    assert!(whole.starts_with("// This program exports nothing"), "{whole}");
    assert!(whole.contains("pub struct Point"), "{whole}");
}

#[test]
fn a_program_that_exports_is_shown_as_it_is() {
    let src = "Point: { x: Int32, y: Int32 };\nPoint.build.visible: true;\n";
    let (whole, types, _) = rust_split(src, Files::Refused);
    assert!(!whole.contains("exports nothing"), "{whole}");
    assert!(types.contains("pub struct Point"), "{types}");
}
