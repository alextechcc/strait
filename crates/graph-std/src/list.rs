//! The stores of `List`.
//!
//! ```text
//! List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..] };
//! ```
//!
//! A list is a record whose entries are at its positions (OPEN_QUESTIONS 159): what this
//! definition lets you look at is its `len` and the member at each position below it, and
//! the part of it from a position on (`self[1..]`, its `rest`). Those are
//! [`ListView::len`], [`ListView::get`] and [`ListView::skip`]. Everything else, `first`
//! and `rest` together ([`ListView::split`]), walking the members and parts of a list, is
//! defined from them and has a default here. A store may answer those faster, and must give
//! the same answers.

use crate::Store;

/// The parts of a list, for making one: the empty list `[]` (`{ len: 0 }`), or a member
/// before a list, `[first, ..rest]`.
///
/// `R` is the store that keeps the rest, which is the list's own store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListParts<M, R> {
    /// `[]`: `{ len: 0 }`
    Empty,
    /// `[first, ..rest]`
    Cons { first: M, rest: R },
}

/// A look at a list, borrowed from its store. Nothing is copied to make one, and a part of
/// it (`skip`) is another view of the same kind.
///
/// [`len`](ListView::len), [`get`](ListView::get) and [`skip`](ListView::skip) are required:
/// they are what the definition holds, its length, its entries and a part of it. The other
/// methods are the fields the definition writes from them, with defaults; a view may answer
/// them faster. A view has a member at every position below its `len` and at no other
/// (no holes).
pub trait ListView: Copy + Sized {
    /// A look at one member: the member store's [`Store::Look`].
    type Item;

    /// `len`: how many members the list has.
    fn len(self) -> usize;

    /// `xs[i]`: the entry at position `i`, a member when `i < len`, else `None`.
    fn get(self, i: usize) -> Option<Self::Item>;

    /// `xs[n..]`: the members from position `n` on, seen without copying. `None` when the
    /// list has fewer than `n` members.
    fn skip(self, n: usize) -> Option<Self>;

    /// `first` and `rest` (`self[0]` and `self[1..]`): `None` for `{ len: 0 }`.
    fn split(self) -> Option<(Self::Item, Self)> {
        Some((self.get(0)?, self.skip(1)?))
    }

    /// Whether the list is `{ len: 0 }`.
    fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// `xs[from..to]`: the members at positions `from` up to, not including, `to`, seen
    /// without copying. `None` when `from > to` or the list has fewer than `to` members.
    fn slice(self, from: usize, to: usize) -> Option<Slice<Self>> {
        if from > to || to > self.len() {
            return None;
        }
        let v = self.skip(from)?;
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

/// Members kept side by side, seen as a list: the entry at `i` is the member kept there, and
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

/// A store of `List`, or of a set of lists such as `[Reading; <= 64]`.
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

    /// `[]`, `{ len: 0 }`.
    fn empty() -> Self;

    /// `[first, ..rest]`: `first` at position 0, and the members of `rest` after it.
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
    /// Defined from `split` (`first` and `rest`), `empty` and `cons`, one `cons` per member,
    /// each a nested step;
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

    /// `make` for a list store: `[]` is `empty`, `[first, ..rest]` is `cons`.
    fn make_list(parts: ListParts<Self::Member, Self>) -> Self {
        match parts {
            ListParts::Empty => Self::empty(),
            ListParts::Cons { first, rest } => Self::cons(first, rest),
        }
    }
}
