//! The library's stores (book, section 10, "Stores").
//!
//! Every value a program keeps is kept by a **store**: a Rust type that holds it. The
//! definition of a set is what a value means; the store is how it is kept. A store answers
//! what the definition lets you look at, may answer some fields faster, and must agree with
//! the definition.
//!
//! The traits:
//!
//! - [`Store`]: every store. Looking at a value ([`Store::look`]), making one from its parts
//!   ([`Store::make`]), and copying one in from a look at a value of the same set
//!   ([`Store::from_look`]).
//! - [`ListStore`] and [`ListView`]: the stores of `List`, with the definition-level
//!   operations (which shape, `first`, `rest`, making `{ first: x, rest: r }`) and the fast
//!   fields (`len`, `xs[i]`, parts of a list), which default to walking `rest`.
//! - [`MapStore`]: maps and sets held as data, read with `get`.
//! - [`Known`] and [`FromKnown`]: building a known value in `const` code.
//!
//! The stores: [`VecList`], [`PoolVec`] (no heap), [`Str`], [`HashMapStore`],
//! [`HashSetStore`]; and [`Lru`], a table of a definition's answers (`build.memoize: LRU`).
//! Those that use a heap take their memory from an [`Allocator`]
//! (`Global` unless another is given). [`check`] tests a list store against the definition on many values.
//!
//! See `DESIGN.md` beside this crate for how generated code uses these.

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(feature = "alloc")]
extern crate alloc;

mod list;
pub mod exact;
#[cfg(feature = "rational")]
pub mod ratio;
#[cfg(feature = "parallel")]
pub mod parallel;
mod pool;
mod scalar;

#[cfg(feature = "alloc")]
mod str_store;
#[cfg(feature = "alloc")]
mod vec_list;

#[cfg(feature = "std")]
mod map;
#[cfg(feature = "std")]
mod lru;

#[cfg(feature = "alloc")]
pub mod check;

#[cfg(feature = "alloc")]
pub mod text;

#[cfg(feature = "rational")]
pub use ratio::{Ratio, RationalFeature};
#[cfg(feature = "bigrational")]
pub use ratio::{BigInt, BigRational, BigRationalFeature};
#[cfg(feature = "parallel")]
pub use parallel::{rayon, ParallelFeature};

pub use list::{ListIter, ListParts, ListStore, ListView, Slice, SliceView};
pub use pool::PoolVec;

#[cfg(feature = "alloc")]
pub use str_store::{Str, StrView};
#[cfg(feature = "alloc")]
pub use vec_list::VecList;

#[cfg(feature = "std")]
pub use lru::Lru;
#[cfg(feature = "std")]
pub use map::{copy_map, Got, HashMapStore, HashSetStore, MapStore, OwnedMap, OwnedSet};

/// Where the stores that use a heap take their memory from (`allocator-api2`'s `Allocator`,
/// the standard library's own trait written for stable Rust). Every such store has a last
/// type parameter `A: Allocator = Global`, and `new_in` and other `…_in` constructors that
/// take one.
#[cfg(feature = "alloc")]
pub use allocator_api2::alloc::{AllocError, Allocator, Global};

/// The member of `xs` at position `i`, counted from the end when `i` is below 0 (`-1` is
/// the last member), or `None` past either end: the language's `xs[i]` (book, Data
/// structures: "Lists").
///
/// ```
/// assert_eq!(graph_std::at(&[5, 6, 7], -1), Some(&7));
/// assert_eq!(graph_std::at(&[5, 6, 7], 3), None);
/// ```
pub fn at<T>(xs: &[T], i: i64) -> Option<&T> {
    let k = if i < 0 {
        xs.len().checked_sub(usize::try_from(i.unsigned_abs()).ok()?)?
    } else {
        usize::try_from(i).ok()?
    };
    xs.get(k)
}

/// The library's tags (book, section 10, "Values that may be missing, maps and sets") that
/// the stores give. Each is a value equal only to itself, so its Rust form is a unit struct.
pub mod tag {
    /// The value of every member of a set held as data.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct None;

    /// What `get` gives for a name the map does not have.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Missing;

    /// What making a map from pairs gives when one name gets two different values.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct NotUnique;
}

/// A Rust type that keeps the values of one set.
///
/// The definition of the set says what a value has. A store gives that in three ways:
///
/// - [`look`](Store::look): what the definition lets you look at, borrowed. For a struct
///   this is a value holding each stored field's own look; for a choice, which alternative
///   it is and a look at it; for a list, a [`ListView`]; for a number, the number.
/// - [`make`](Store::make): a value from its parts, owned. For a struct, its given fields;
///   for a list, [`ListParts`]: `{ len: 0 }` or `{ first: x, rest: r }`.
/// - [`from_look`](Store::from_look): a value copied in from a look at a value of the same
///   set, whichever store keeps that one. This is how a value moved from a field of one set
///   to a field of another is copied (book: "copied from one store to the other").
///
/// Two stores of one set (say, the compiler's default struct for `Reading` and your own
/// `crate::Reading`) have the same `Look` and `Parts` types, because those are made from the
/// definition, not from the store. So copying between them is the one generic [`copy`].
/// List stores look at their values through different views, so they are copied with
/// [`copy_list`], which works through [`ListView`] instead.
///
/// A store is closed: its `Parts` and `Look` have exactly the fields of the definition.
pub trait Store: Sized {
    /// A look at one value, borrowed from the store.
    type Look<'a>
    where
        Self: 'a;

    /// What it takes to make one value.
    type Parts;

    /// Look at the value.
    fn look(&self) -> Self::Look<'_>;

    /// Make a value from its parts.
    fn make(parts: Self::Parts) -> Self;

    /// Make a value of this store from a look at a value of the same set.
    fn from_look(look: Self::Look<'_>) -> Self;
}

/// Copy a value from one store to another store of the same set.
///
/// "Same set" is said in the types: both stores look at their values the same way. This
/// holds for the stores of a struct or a choice, whose look is made from the definition.
/// For lists, use [`copy_list`].
pub fn copy<'a, A, B>(from: &'a A) -> B
where
    A: Store + 'a,
    B: Store<Look<'a> = A::Look<'a>> + 'a,
{
    B::from_look(from.look())
}

/// Copy a list from one list store to another whose members are kept the same way.
///
/// The members are copied one by one with the member store's [`Store::from_look`]; the
/// target store chooses how to keep them ([`ListStore::from_view`]).
pub fn copy_list<A, B>(from: &A) -> B
where
    A: ListStore,
    B: ListStore<Member = A::Member>,
{
    B::from_view(from.view())
}

/// A value known when the program is compiled, written out by generated code so a store
/// can build it in `const` code.
///
/// Generated code makes one zero-sized type per known value and implements this trait for
/// it. What `Data` is depends on the set:
///
/// | Set | `Data` |
/// | --- | --- |
/// | a list | `&'static [M]`, the members in order, each built the same way |
/// | a text | `&'static str` |
/// | a map | `&'static [(K, V)]`, sorted by name, each name once |
/// | a set held as data | `&'static [K]`, sorted, each name once |
/// | a struct | its store's `Parts` |
pub trait Known: 'static {
    /// The value, written out.
    type Data: 'static;
    /// The value, written out.
    const DATA: Self::Data;
}

/// A store that can build a known value in `const` code.
///
/// Stable Rust has no `const fn` in traits, but an associated constant of a generic impl is
/// worked out in `const` code for each type it is used at. So a store implements this for
/// every [`Known`] whose data it can take, and its `VALUE` names one of the store's own
/// inherent `const fn` constructors. Generated code then writes, for any store, named or
/// given with `extern`:
///
/// ```ignore
/// const { <firmware::PoolVec<Reading, 64> as graph_std::FromKnown<__known_7>>::VALUE }
/// ```
///
/// and a store that cannot build its values in `const` code is refused by the Rust
/// compiler at that line.
pub trait FromKnown<K: Known>: Sized {
    /// The known value, kept by this store.
    const VALUE: Self;
}
