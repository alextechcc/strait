//! A pure, reactive sublanguage embedded in Rust. `graph!` compiles a unit into graph
//! types that implement [`Graph`]; `graph_runtime` is what they call.

pub use graph_macros::graph;
pub use graph_runtime::{Graph, GraphError, Map, Mismatch, Missing, Site, Sourced, Trap, Vector};
