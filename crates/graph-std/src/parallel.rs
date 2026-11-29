//! Independent work run at once (book: "What the compiler makes", `build.parallel`;
//! DESIGN_OPTIMIZER.md section 6): rayon, which generated code names through this crate.
//!
//! The language has no order: the members of a walk whose work does not read each other may
//! be worked out at once. Where a definition's `build.parallel` says `Parallel` (or the
//! postlude's pass chooses it), the generated code walks the list with rayon's `par_iter`,
//! which splits the work over a pool of threads only where it pays. The sequential form is
//! the meaning: tests check the two agree.
//!
//! rayon comes behind this crate's `parallel` feature: a program that runs nothing at once
//! depends on no thread pool. Generated code that runs something at once names
//! [`ParallelFeature`] too, so that a missing feature is an error that says which to switch on.

pub use rayon;

/// Named by generated code that walks a list at once (rayon's `par_iter`): if this is not
/// found, switch on `graph-std`'s feature `parallel` (or the `graph` crate's).
pub struct ParallelFeature;
