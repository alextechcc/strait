//! The parser of the notation the book (`book/src`) writes, and its syntax tree.
//!
//! `parse_program` reads Rust tokens (the inside of `graph! { … }`) and gives a `Program`:
//! the items in source order, each node with the span of its text. Statements are kept as
//! written: several statements about one name stay separate, and nothing is rewritten.

pub mod ast;
pub mod data;
pub mod operators;
pub mod packed;
pub mod parse;
pub mod silence;
pub mod sym;
mod show;

pub use ast::*;
pub use parse::{parse_expr_str, parse_program, parse_program_str, RESERVED};
pub use silence::silences;
