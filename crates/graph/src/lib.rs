//! A pure, lazy, reactive language embedded in Rust. `graph!` compiles a program written as
//! the book (`book/src`) describes it into Rust items: every name it defines becomes an item of the
//! same name, and a struct with fields still to give becomes a type that implements
//! [`Graph`]. `graph_runtime` is what the generated code uses, and its stores are those of
//! `graph_std`.

pub use graph_macros::graph;
pub use graph_runtime::{Cascade, Graph, GraphError, Map, Refusal, Site, Stop, Trap, Vector, EVENT_LIMIT};
pub use graph_std;

/// The library's definitions (book section 10), one Rust item for each name, documented with
/// its statement. Go-to-definition on a library name in a program (`List`, `split`) lands
/// here; the statements are those the compiler reads (`prelude.graph` in `graph-compiler`).
pub mod library {
    graph_macros::library_anchors!();
}
