//! What crosses to Rust through `graph!`, in two test binaries: this one, and `rust` (the
//! book's Rust chapter, `tests/rust/main.rs`, whose modules are files of this folder). Each
//! `graph!` runs the compiler while the binary is built, so two binaries are built side by
//! side in half the time. A module per subject: `book_examples` builds the book's examples;
//! `target_rules` checks the Rust chapter's rules for generated types; `features`,
//! `library`, `list_helpers`, `fstrings` and `units` run programs from Rust; `events_agree` runs the programs on events
//! three ways (the generated `App`, its hand-written target and the evaluator's runtime); `sensor`, `reactive_page`, `page_stack` and
//! `examples` run the examples. The slow checks are in `slow` modules (the full tier: README,
//! "Tests").

// the book's helpers (`show` a value of a program), shared by the modules
#[path = "../../../graph-compiler/tests/sections/support.rs"]
mod book_support;
mod book_examples;
mod components;
mod demand;
mod event_examples;
mod events_agree;
mod examples;
mod features;
mod fstrings;
mod library;
mod list_fields_rust;
mod list_helpers;
mod no_warnings;
mod closed;
mod page_stack;
mod reactive_page;
mod sensor;
mod target_rules;
mod units;
mod optimizer;
mod tuning;
