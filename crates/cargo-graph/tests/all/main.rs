//! `cargo graph`, as one test binary: the generated Rust against the hand-written targets,
//! the error corpus, the layout of the examples, `cargo graph run` and the tree-sitter grammar
//! (`cargo graph tree-sitter`). The slow checks are in `slow` modules (the full tier: README,
//! "Tests").
mod error_corpus;
mod html_attributes;
mod examples;
mod layout;
mod run;
mod tree_sitter;
mod tuning;
mod targets_compare;
