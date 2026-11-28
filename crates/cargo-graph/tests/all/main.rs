//! `cargo graph`, as one test binary: the generated Rust against the hand-written targets,
//! the error corpus, the layout of the examples, and `cargo graph run`. The slow checks are
//! in `slow` modules (the full tier: README, "Tests").
mod error_corpus;
mod examples;
mod layout;
mod run;
mod tuning;
mod targets_compare;
