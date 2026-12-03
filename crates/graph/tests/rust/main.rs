//! The book's Rust chapter through `graph!`: `book_rust`, `book_lists_rust`, `rust_behaviour`,
//! `door_checks` and `module_paths` check what it says; the `*_rust` modules
//! and `worked_examples_rust` run programs from Rust; `export_fields` and `export_errors` check
//! what a struct Rust sees gives. A second test binary beside `all` (its modules are files of
//! `tests/all`): each `graph!` runs the compiler while the binary is built, and two binaries
//! are built side by side. The slow checks are in `slow` modules (README, "Tests").

// the book's helpers (`show` a value of a program), shared by the modules
#[path = "../../../graph-compiler/tests/sections/support.rs"]
mod book_support;
#[path = "../all/book_lists_rust.rs"]
mod book_lists_rust;
#[path = "../all/book_rust.rs"]
mod book_rust;
#[path = "../all/door_checks.rs"]
mod door_checks;
#[path = "../all/export_errors.rs"]
mod export_errors;
#[path = "../all/export_fields.rs"]
mod export_fields;
#[path = "../all/fields_by_name_rust.rs"]
mod fields_by_name_rust;
#[path = "../all/known_outputs_rust.rs"]
mod known_outputs_rust;
#[path = "../all/list_forms_rust.rs"]
mod list_forms_rust;
#[path = "../all/lists_and_rules_rust.rs"]
mod lists_and_rules_rust;
#[path = "../all/many_expansions.rs"]
mod many_expansions;
#[path = "../all/mixed_result.rs"]
mod mixed_result;
#[path = "../all/module_paths.rs"]
mod module_paths;
#[path = "../all/ordered_map_rust.rs"]
mod ordered_map_rust;
#[path = "../all/positions_rust.rs"]
mod positions_rust;
#[path = "../all/ranges_rust.rs"]
mod ranges_rust;
#[path = "../all/rationals_rust.rs"]
mod rationals_rust;
#[path = "../all/round5_rust.rs"]
mod round5_rust;
#[path = "../all/reversed_rust.rs"]
mod reversed_rust;
#[path = "../all/rust_behaviour.rs"]
mod rust_behaviour;
#[path = "../all/tag_structs_rust.rs"]
mod tag_structs_rust;
#[path = "../all/unique_rust.rs"]
mod unique_rust;
#[path = "../all/worked_examples_rust.rs"]
mod worked_examples_rust;
