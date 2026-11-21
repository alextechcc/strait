//! The stores of `List`.
//!
//! ```text
//! Empty: { len: 0 };
//! Cons:  { first: _, rest: List, len: rest.len + 1 };
//! List:  Empty | Cons;
//! ```
//!
//! What this definition lets you look at is which of the two shapes a list is, and, for the
//! second, its `first` and its `rest`. That is [`ListView::split`]. Everything else, `len`,
//! `xs[i]` and parts of a list, is defined from it, and has a default here that walks
//! `rest`. A store may answer them faster, and must give the same answers.

use crate::Store;

/// The parts of a list, for making one: `{ len: 0 }` or `{ first: x, rest: r }`.
///
/// `R` is the store that keeps the rest, which is the list's own store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListParts<M, R> {
    /// `{ len: 0 }`
    Empty,
    /// `{ first: first, rest: rest }`
    Cons { first: M, rest: R },
}

/// A look at a list, borrowed from its store. Nothing is copied to make one, and `rest` is
/// another view of the same kind.
///
/// Only [`split`](ListView::split) is required. The other methods are the fields the
/// definition derives from it, with defaults that walk `rest`; a view may answer them faster.
/// A field that would walk forever on a list that does not end (`len`) does so here too: the
/// definition needs the list to be `Finite` for it.
pub trait ListView: Copy + Sized {
    /// A look at one member: the member store's [`Store::Look`].
    type Item;

    /// Which shape the list is: `None` for `{ len: 0 }`, and `first` and `rest` otherwise.
    fn split(self) -> Option<(Self::Item, Self)>;

    /// Whether the list is `{ len: 0 }`.
    fn is_empty(self) -> bool {
        self.split().is_none()
    }

    /// `len`: `0` for the empty list, else `rest.len + 1`.
    fn len(self) -> usize {
        let mut n = 0;
        let mut v = self;
        while let Some((_, rest)) = v.split() {
            n += 1;
            v = rest;
        }
        n
    }

    /// `xs[i]`: `rest` `i` times, then `first`. `None` when the list has no position `i`.
    fn get(self, i: usize) -> Option<Self::Item> {
        self.skip(i)?.split().map(|(first, _)| first)
    }

    /// `xs[n..]`: `rest` `n` times. `None` when the list has fewer than `n` members.
    fn skip(self, n: usize) -> Option<Self> {
        let mut v = self;
        for _ in 0..n {
            v = v.split()?.1;
        }
        Some(v)
    }

    /// `xs[from..to]`: the members at positions `from` up to, not including, `to`, seen
    /// without copying. `None` when `from > to` or the list has fewer than `to` members.
    fn slice(self, from: usize, to: usize) -> Option<Slice<Self>> {
        if from > to {
            return None;
        }
        let v = self.skip(from)?;
        v.skip(to - from)?;
        Some(Slice { view: v, len: to - from })
    }

    /// The members in order, walking `rest`.
    fn iter(self) -> ListIter<Self> {
        ListIter(self)
    }
}

/// The members of a list in order: `first`, then the `first` of `rest`, and so on.
#[derive(Clone, Copy, Debug)]
pub struct ListIter<V>(pub V);

impl<V: ListView> Iterator for ListIter<V> {
    type Item = V::Item;
    fn next(&mut self) -> Option<V::Item> {
        let (first, rest) = self.0.split()?;
        self.0 = rest;
        Some(first)
    }
}

/// The first `len` members of a view: what `xs[from..to]` gives. Nothing is copied, and a
/// view whose own `get` and `skip` are quick stays quick.
#[derive(Clone, Copy, Debug)]
pub struct Slice<V> {
    view: V,
    len: usize,
}

impl<V: ListView> ListView for Slice<V> {
    type Item = V::Item;

    fn split(self) -> Option<(V::Item, Self)> {
        if self.len == 0 {
            return None;
        }
        let (first, rest) = self.view.split()?;
        Some((first, Slice { view: rest, len: self.len - 1 }))
    }

    fn len(self) -> usize {
        self.len
    }

    fn get(self, i: usize) -> Option<V::Item> {
        if i < self.len {
            self.view.get(i)
        } else {
            None
        }
    }

    fn skip(self, n: usize) -> Option<Self> {
        if n > self.len {
            return None;
        }
        Some(Slice { view: self.view.skip(n)?, len: self.len - n })
    }
}

/// Members kept side by side, seen as a list: `first` is the member at the front, and
/// `rest` the same members one position on. `len`, `xs[i]` and parts of a list are one step.
///
/// This is the view of [`VecList`](crate::VecList) and [`PoolVec`](crate::PoolVec), and of
/// any store of your own that keeps its members in a Rust slice.
pub struct SliceView<'a, T>(pub &'a [T]);

impl<T> Clone for SliceView<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SliceView<'_, T> {}

impl<T: core::fmt::Debug> core::fmt::Debug for SliceView<'_, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.0).finish()
    }
}

impl<'a, T> SliceView<'a, T> {
    /// The members, side by side.
    pub fn as_slice(self) -> &'a [T] {
        self.0
    }
}

impl<'a, T: Store> ListView for SliceView<'a, T> {
    type Item = T::Look<'a>;

    fn split(self) -> Option<(T::Look<'a>, Self)> {
        let (first, rest) = self.0.split_first()?;
        Some((first.look(), SliceView(rest)))
    }

    fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    fn len(self) -> usize {
        self.0.len()
    }

    fn get(self, i: usize) -> Option<T::Look<'a>> {
        self.0.get(i).map(Store::look)
    }

    fn skip(self, n: usize) -> Option<Self> {
        self.0.get(n..).map(SliceView)
    }
}

/// A store of `List`, or of a set of lists such as `[Reading for _ in Finite] & { len: <= 64 }`.
///
/// Its [`Store::Look`] is its [`View`](ListStore::View), its [`Store::Parts`] is
/// [`ListParts<Self::Member, Self>`], and its `make` is [`empty`](ListStore::empty) and
/// [`cons`](ListStore::cons).
pub trait ListStore: Store {
    /// The store of the members: the store of the set the members are said to be in.
    type Member: Store;

    /// How the store lets a list be looked at. `rest` is a view of the same kind, so
    /// walking a list copies nothing.
    type View<'a>: ListView<Item = <Self::Member as Store>::Look<'a>>
    where
        Self: 'a;

    /// The most members a value of this store can hold. The store's set must say so
    /// (`len: <= CAPACITY`), so no list longer than this is ever made in it: making one is a
    /// broken contract, and the store may panic. Generated code checks, when Rust compiles
    /// it, that the set's bound is within `CAPACITY` (`DESIGN.md`).
    const CAPACITY: usize = usize::MAX;

    /// Look at the list.
    fn view(&self) -> Self::View<'_>;

    /// `{ len: 0 }`.
    fn empty() -> Self;

    /// `{ first: first, rest: rest }`.
    fn cons(first: Self::Member, rest: Self) -> Self;

    /// The list of these members in order. Defined as `cons` from the back; a store may
    /// make it faster.
    fn from_members<I>(members: I) -> Self
    where
        I: IntoIterator<Item = Self::Member>,
        I::IntoIter: DoubleEndedIterator,
    {
        members.into_iter().rev().fold(Self::empty(), |rest, first| Self::cons(first, rest))
    }

    /// Copy a list in from a view of any list store whose members are kept the same way.
    /// Defined from `split`, `empty` and `cons`, one `cons` per member, each a nested step;
    /// a store should do it faster, and without nesting for long lists.
    fn from_view<'v, V>(view: V) -> Self
    where
        V: ListView<Item = <Self::Member as Store>::Look<'v>>,
        Self::Member: 'v,
    {
        match view.split() {
            None => Self::empty(),
            Some((first, rest)) => Self::cons(Self::Member::from_look(first), Self::from_view(rest)),
        }
    }

    /// `make` for a list store: `{ len: 0 }` is `empty`, the other shape is `cons`.
    fn make_list(parts: ListParts<Self::Member, Self>) -> Self {
        match parts {
            ListParts::Empty => Self::empty(),
            ListParts::Cons { first, rest } => Self::cons(first, rest),
        }
    }
}
