//! `graph_std` and `graph_runtime` for the targets.
//!
//! graph-codegen does not depend on graph-std or graph-runtime, not even for its tests, and
//! these targets add no dependency. So the stores the targets use are graph-std's own source
//! files, included with `#[path]` (`PoolVec`, `VecList`, the list traits, the number
//! stores, `text::CharMap`), and the few items of `graph-std/src/lib.rs` and `graph-runtime/src/lib.rs` they
//! need are copied here verbatim, without their docs (`impl_graph!` names `Graph` through
//! `$crate::graph_runtime`, since here `$crate` is the test crate). With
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
#[path = "../../../graph-std/src/text.rs"]
pub mod text;
#[path = "../../../graph-std/src/vec_list.rs"]
mod vec_list;

pub mod graph_std {
    pub use super::list::{ListIter, ListParts, ListStore, ListView, Slice, SliceView};
    pub use super::pool::PoolVec;
    pub use super::text;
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

    pub use crate::impl_graph;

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

    impl Mismatch {
        pub const fn at(line: u32, column: u32) -> Mismatch {
            Mismatch {
                site: Site { line, column },
            }
        }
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

#[macro_export]
macro_rules! impl_graph {
    (@new ok, $g:ident, $i:expr) => { ::core::result::Result::Ok($g::new($i)) };
    (@new result, $g:ident, $i:expr) => { $g::new($i) };
    (@settle ok, $s:expr) => { ::core::result::Result::Ok($s.settle()) };
    (@settle result, $s:expr) => { $s.settle() };
    (@settled view, $s:expr) => { ::core::option::Option::Some($s.settled()) };
    (@settled option, $s:expr) => { $s.settled() };
    ($g:ident, $i:ident, $o:ident, $st:ident, $ie:ty, $new:ident, $te:ty, $settle:ident) => {
        $crate::impl_graph!($g, $i, $o, $st, $ie, $new, $te, $settle, option);
    };
    ($g:ident, $i:ident, $o:ident, $st:ident, $ie:ty, $new:ident, $te:ty, $settle:ident, $settled:ident) => {
        impl $crate::graph_runtime::Graph for $g {
            type Inputs = $i;
            type Outputs = $o;
            type Settled<'a> = $st<'a>;
            type InputError = $ie;
            type Trap = $te;
            fn try_new(inputs: $i) -> ::core::result::Result<Self, $ie> {
                $crate::impl_graph!(@new $new, $g, inputs)
            }
            fn try_settle(&mut self) -> ::core::result::Result<$st<'_>, $te> {
                $crate::impl_graph!(@settle $settle, self)
            }
            fn last_settled(&self) -> ::core::option::Option<$st<'_>> {
                $crate::impl_graph!(@settled $settled, self)
            }
            fn needs_settle(&self) -> bool {
                self.is_stale()
            }
            fn outputs(&mut self) -> ::core::result::Result<$o, $te> {
                $crate::graph_runtime::Graph::try_settle(self).map(|s| s.to_outputs())
            }
        }
    };
}
