//! `VecList`: the library's default store of `List`.

use alloc::vec::Vec;
use core::fmt;

use crate::{FromKnown, Known, ListParts, ListStore, ListView, SliceView, Store};

/// A list kept with its members side by side: in a `Vec`, or, for a list known when the
/// program is compiled, in fixed memory.
///
/// `first` is the member at the front and `rest` a view of the same members one position
/// on, so walking a list copies nothing. `len`, `xs[i]` and parts of a list are one step.
///
/// A known list is built in `const` code with [`VecList::from_static`] (or
/// [`FromKnown`]), and its members stay where Rust put them. Making a new list from one
/// (`cons`) copies its members into a `Vec`.
pub struct VecList<T: 'static>(Members<T>);

enum Members<T: 'static> {
    Static(&'static [T]),
    Owned(Vec<T>),
}

impl<T> VecList<T> {
    /// The empty list, in `const` code.
    pub const EMPTY: Self = VecList(Members::Static(&[]));

    /// A list of these members, which stay where they are. This is a `const fn`, so a list
    /// known when the program is compiled is built in a `const {}` block.
    pub const fn from_static(members: &'static [T]) -> Self {
        VecList(Members::Static(members))
    }

    /// A list of these members.
    pub fn from_vec(members: Vec<T>) -> Self {
        VecList(Members::Owned(members))
    }

    /// The members, side by side.
    pub fn as_slice(&self) -> &[T] {
        match &self.0 {
            Members::Static(s) => s,
            Members::Owned(v) => v,
        }
    }

    /// The members in order.
    pub fn iter(&self) -> core::slice::Iter<'_, T> {
        self.as_slice().iter()
    }

    /// `len`, in one step.
    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    /// Whether the list is empty.
    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    /// Whether the members are in fixed memory (built from a known list) rather than a `Vec`.
    pub fn is_static(&self) -> bool {
        matches!(self.0, Members::Static(_))
    }
}

impl<T: Clone> VecList<T> {
    /// The members, in a `Vec` of their own.
    pub fn into_vec(self) -> Vec<T> {
        match self.0 {
            Members::Static(s) => s.to_vec(),
            Members::Owned(v) => v,
        }
    }
}

impl<T: Clone> Clone for VecList<T> {
    fn clone(&self) -> Self {
        match &self.0 {
            Members::Static(s) => VecList(Members::Static(s)),
            Members::Owned(v) => VecList(Members::Owned(v.clone())),
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for VecList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<T: PartialEq> PartialEq for VecList<T> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq> Eq for VecList<T> {}

impl<T: core::hash::Hash> core::hash::Hash for VecList<T> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state)
    }
}

impl<T> Default for VecList<T> {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<T> From<Vec<T>> for VecList<T> {
    fn from(v: Vec<T>) -> Self {
        Self::from_vec(v)
    }
}

impl<T: Store + Clone> FromIterator<T> for VecList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::from_vec(iter.into_iter().collect())
    }
}

impl<T: Store + Clone + 'static> Store for VecList<T> {
    type Look<'a> = SliceView<'a, T>;
    type Parts = ListParts<T, Self>;

    fn look(&self) -> SliceView<'_, T> {
        SliceView(self.as_slice())
    }

    fn make(parts: Self::Parts) -> Self {
        Self::make_list(parts)
    }

    fn from_look(look: SliceView<'_, T>) -> Self {
        Self::from_view(look)
    }
}

impl<T: Store + Clone + 'static> ListStore for VecList<T> {
    type Member = T;
    type View<'a> = SliceView<'a, T>;

    fn view(&self) -> SliceView<'_, T> {
        SliceView(self.as_slice())
    }

    fn empty() -> Self {
        Self::EMPTY
    }

    fn cons(first: T, rest: Self) -> Self {
        let mut v = Vec::with_capacity(rest.len() + 1);
        v.push(first);
        match rest.0 {
            Members::Static(s) => v.extend_from_slice(s),
            Members::Owned(r) => v.extend(r),
        }
        Self::from_vec(v)
    }

    fn from_members<I>(members: I) -> Self
    where
        I: IntoIterator<Item = T>,
        I::IntoIter: DoubleEndedIterator,
    {
        Self::from_vec(members.into_iter().collect())
    }

    fn from_view<'v, V>(view: V) -> Self
    where
        V: ListView<Item = T::Look<'v>>,
        T: 'v,
    {
        Self::from_vec(view.iter().map(T::from_look).collect())
    }
}

/// A known list: its members are written out in a `&'static [T]`, and stay there.
impl<T: 'static, K: Known<Data = &'static [T]>> FromKnown<K> for VecList<T> {
    const VALUE: Self = VecList::from_static(K::DATA);
}
