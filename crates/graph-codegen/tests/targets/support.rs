//! `graph_std` and `graph_runtime` for the targets.
//!
//! graph-codegen does not depend on graph-std or graph-runtime, not even for its tests, and
//! these targets add no dependency. So the stores the targets use are graph-std's own source
//! files, included with `#[path]` (`PoolVec`, `VecList`, the list traits, the number
//! stores), and the few items of `graph-std/src/lib.rs` and `graph-runtime/src/lib.rs` they
//! need are copied here verbatim, without their docs. With
//! `[dev-dependencies] graph-std, graph-runtime` in graph-codegen's `Cargo.toml`, this file
//! and the `use crate::{graph_runtime, graph_std};` line of each target go away, and nothing
//! else changes.

#![allow(dead_code, unused_imports)]

#[path = "../../../graph-std/src/list.rs"]
mod list;
#[path = "../../../graph-std/src/pool.rs"]
mod pool;
#[path = "../../../graph-std/src/scalar.rs"]
mod scalar;
#[path = "../../../graph-std/src/vec_list.rs"]
mod vec_list;

pub mod graph_std {
    pub use super::list::{ListIter, ListParts, ListStore, ListView, Slice, SliceView};
    pub use super::pool::PoolVec;
    pub use super::vec_list::VecList;

    pub mod tag {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct None;
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct Missing;
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct NotUnique;
    }

    pub trait Store: Sized {
        type Look<'a>
        where
            Self: 'a;
        type Parts;
        fn look(&self) -> Self::Look<'_>;
        fn make(parts: Self::Parts) -> Self;
        fn from_look(look: Self::Look<'_>) -> Self;
    }

    pub trait Known: 'static {
        type Data: 'static;
        const DATA: Self::Data;
    }

    pub trait FromKnown<K: Known>: Sized {
        const VALUE: Self;
    }
}

pub mod graph_runtime {
    use std::fmt;

    pub trait Graph: Sized {
        type Inputs;
        type Outputs;
        type Settled<'a>
        where
            Self: 'a;
        type InputError;
        type Trap;

        fn try_new(inputs: Self::Inputs) -> Result<Self, Self::InputError>;
        fn try_settle(&mut self) -> Result<Self::Settled<'_>, Self::Trap>;
        fn last_settled(&self) -> Option<Self::Settled<'_>>;
        fn needs_settle(&self) -> bool;
        fn outputs(&mut self) -> Result<Self::Outputs, Self::Trap>;
        fn eval(
            inputs: Self::Inputs,
        ) -> Result<Self::Outputs, GraphError<Self::InputError, Self::Trap>> {
            let mut g = Self::try_new(inputs).map_err(GraphError::Input)?;
            g.outputs().map_err(GraphError::Trap)
        }
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum GraphError<I, T> {
        Input(I),
        Trap(T),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Site {
        pub line: u32,
        pub column: u32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Mismatch {
        pub site: Site,
    }

    impl fmt::Display for Mismatch {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                f,
                "the input is not in the set said at line {}, column {}",
                self.site.line, self.site.column
            )
        }
    }
    impl std::error::Error for Mismatch {}
}
