//! The book's claims (`book/src`), chapter by chapter, checked on the evaluator: each
//! module compiles small programs with `compile_book` and asks for values with `show`, or
//! checks that a program does not build. What crosses to Rust through `graph!` is tested in
//! `crates/graph/tests`.
//!
//! The modules are named by the old section of the book they follow (`s05_match` is section
//! 5, the chapter Match; `book/src/section-numbers.md` maps each old number to its pages); a module
//! after a section's name and a subject (`s03_names`) checks one subject of it in depth.

mod support;

mod s02_number_sets;
mod s02_syntax;
mod s03_every_name_has_a_value;
mod s03_name_patterns;
mod s03_naming_the_value;
mod s03_closed;
mod s03_names;
mod s03_narrowing;
mod s03_direction;
mod s03_either_and_both;
mod s04_data;
mod s04_events_core;
mod s04_lists;
mod s04_bare_rest_and_silence;
mod s04_list_narrowing;
mod s04_ranges;
mod s05_match;
mod s05_regex_and_is;
mod s06_compile_and_run_time;
mod s07_for;
mod s07_sets_of_lists;
mod s07_rules;
mod s07_members;
mod s08_lists_with_no_end;
mod s08_sets_and_self;
mod s09_literals;
mod s09_operator_families;
mod s09_operators;
mod s10_library;
mod s10_library_edge_cases;
mod tuning;
mod s10_list_shapes;
mod s10_view;
mod s11_units;
mod s12_extern;
mod s13_left;

// not a section: what an error says
mod messages;
mod s04_fields_by_name;
mod s04_members_at_a_key;
mod dependent_in;
mod errors_and_left;
mod events;
mod include;
mod run;
mod speed;
mod syntax_data;
mod parse_graph;
mod tooling;
