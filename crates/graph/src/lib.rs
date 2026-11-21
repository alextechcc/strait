//! A pure, lazy, reactive language embedded in Rust. `graph!` compiles a program written as
//! `Language.md` describes it into Rust items: every name it defines becomes an item of the
//! same name, and a struct with fields still to give becomes a type that implements
//! [`Graph`]. `graph_runtime` is what the generated code uses, and its stores are those of
//! `graph_std`. (`graph_book!` is the earlier name of `graph!`, kept for now.)

pub use graph_macros::{graph, graph_book};
pub use graph_runtime::{Graph, GraphError, Map, Mismatch, Missing, Site, Sourced, Trap, Vector};
pub use graph_std;
