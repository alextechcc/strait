//! What crosses to Rust through `graph!`, as one test binary (one link rather than one per
//! file): a module per subject. `book_examples` builds the book's examples; `book_rust`,
//! `book_lists_rust`, `rust_behaviour`, `door_checks`, `target_rules` and `module_paths` check
//! the book's Rust chapter; `worked_examples_rust`, `features`, `library`, `list_helpers`,
//! `fstrings` and `units` run programs from Rust; `events_agree` runs the programs on events
//! three ways (the generated `App`, its hand-written target and the evaluator's runtime); `sensor`, `reactive_page`, `page_stack` and
//! `examples` run the examples. The slow checks are in `slow` modules (the full tier: README,
//! "Tests").

// the book's helpers (`show` a value of a program), shared by the modules
#[path = "../../../graph-compiler/tests/sections/support.rs"]
mod book_support;
mod book_examples;
mod book_lists_rust;
mod book_rust;
mod components;
mod demand;
mod door_checks;
mod event_examples;
mod events_agree;
mod examples;
mod export_errors;
mod export_fields;
mod features;
mod fields_by_name_rust;
mod fstrings;
mod known_outputs_rust;
mod library;
mod list_forms_rust;
mod list_helpers;
mod lists_and_rules_rust;
mod many_expansions;
mod mixed_result;
mod module_paths;
mod no_warnings;
mod only;
mod ordered_map_rust;
mod page_stack;
mod positions_rust;
mod ranges_rust;
mod rationals_rust;
mod reactive_page;
mod round5_rust;
mod rust_behaviour;
mod sensor;
mod tag_structs_rust;
mod target_rules;
mod unique_rust;
mod units;
mod worked_examples_rust;
mod optimizer;
mod tuning;
