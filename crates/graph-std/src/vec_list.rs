//! `VecList`: the library's default store of `List`.

use allocator_api2::alloc::{Allocator, Global};
use allocator_api2::vec::Vec;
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
///
/// The `Vec` takes its memory from the allocator `A` (the global one by default), as
/// `allocator-api2` writes allocators on stable Rust. A known list needs none: its members
/// are in fixed memory. A list made without being given an allocator (`cons`, `make`,
/// `from_members`, `collect`) uses `A::default()`, or, for `cons`, the allocator of the
/// `rest` it copies.
pub struct VecList<T: 'static, A: Allocator = Global>(Members<T, A>);

enum Members<T: 'static, A: Allocator> {
    Static(&'static [T]),
    Owned(Vec<T, A>),
}

impl<T> VecList<T> {
    /// The empty list, in `const` code.
    pub const EMPTY: Self = VecList(Members::Static(&[]));

    /// A list of these members, which stay where they are. This is a `const fn`, so a list
    /// known when the program is compiled is built in a `const {}` block.
    pub const fn from_static(members: &'static [T]) -> Self {
        VecList(Members::Static(members))
    }

    /// A list of these members, kept in the `Vec` they are in (nothing is copied).
    pub fn from_vec(members: alloc::vec::Vec<T>) -> Self {
        let mut members = core::mem::ManuallyDrop::new(members);
        let (ptr, len, cap) = (members.as_mut_ptr(), members.len(), members.capacity());
        // SAFETY: the parts are those of a `Vec` of the global allocator, which is the
        // memory `Global` gives, and `members` is not dropped.
        VecList(Members::Owned(unsafe { Vec::from_raw_parts(ptr, len, cap) }))
    }
}

impl<T, A: Allocator> VecList<T, A> {
    /// The empty list, whose members, once it has some, come from `alloc`. Nothing is
    /// taken from it until then.
    pub const fn new_in(alloc: A) -> Self {
        VecList(Members::Owned(Vec::new_in(alloc)))
    }

    /// A list of these members, in memory from their `Vec`'s allocator.
    pub fn from_vec_in(members: Vec<T, A>) -> Self {
        VecList(Members::Owned(members))
    }

    /// A list of these members, copied into memory from `alloc`.
    pub fn from_members_in<I: IntoIterator<Item = T>>(members: I, alloc: A) -> Self {
        let it = members.into_iter();
        let mut v = Vec::with_capacity_in(it.size_hint().0, alloc);
        v.extend(it);
        VecList(Members::Owned(v))
    }

    /// The allocator the members are kept with, or `None` for members in fixed memory.
    pub fn allocator(&self) -> Option<&A> {
        match &self.0 {
            Members::Static(_) => None,
            Members::Owned(v) => Some(v.allocator()),
        }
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
    pub fn into_vec(self) -> alloc::vec::Vec<T> {
        match self.0 {
            Members::Static(s) => s.to_vec(),
            Members::Owned(v) => {
                let (ptr, len, cap) = v.into_raw_parts();
                // SAFETY: the parts are those of a `Vec` of `Global`, the global allocator.
                unsafe { alloc::vec::Vec::from_raw_parts(ptr, len, cap) }
            }
        }
    }
}

impl<T, A: Allocator + Default> VecList<T, A> {
    /// The members of a list made without an allocator given: `A::default()`'s memory.
    fn owned_default<I: IntoIterator<Item = T>>(members: I) -> Self {
        Self::from_members_in(members, A::default())
    }
}

impl<T: Clone, A: Allocator + Clone> Clone for VecList<T, A> {
    fn clone(&self) -> Self {
        match &self.0 {
            Members::Static(s) => VecList(Members::Static(s)),
            Members::Owned(v) => VecList(Members::Owned(v.clone())),
        }
    }
}

impl<T: fmt::Debug, A: Allocator> fmt::Debug for VecList<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<T: PartialEq, A: Allocator> PartialEq for VecList<T, A> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq, A: Allocator> Eq for VecList<T, A> {}

impl<T: core::hash::Hash, A: Allocator> core::hash::Hash for VecList<T, A> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state)
    }
}

impl<T, A: Allocator> Default for VecList<T, A> {
    fn default() -> Self {
        VecList(Members::Static(&[]))
    }
}

impl<T> From<alloc::vec::Vec<T>> for VecList<T> {
    fn from(v: alloc::vec::Vec<T>) -> Self {
        Self::from_vec(v)
    }
}

impl<T: Store + Clone, A: Allocator + Default> FromIterator<T> for VecList<T, A> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::owned_default(iter)
    }
}

impl<T: Store + Clone + 'static, A: Allocator + Clone + Default + 'static> Store for VecList<T, A> {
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

impl<T: Store + Clone + 'static, A: Allocator + Clone + Default + 'static> ListStore
    for VecList<T, A>
{
    type Member = T;
    type View<'a> = SliceView<'a, T>;

    fn view(&self) -> SliceView<'_, T> {
        SliceView(self.as_slice())
    }

    fn empty() -> Self {
        VecList(Members::Static(&[]))
    }

    fn cons(first: T, rest: Self) -> Self {
        // the new list's memory comes from where the rest's came from
        let alloc = rest.allocator().cloned().unwrap_or_default();
        let mut v = Vec::with_capacity_in(rest.len() + 1, alloc);
        v.push(first);
        match rest.0 {
            Members::Static(s) => v.extend_from_slice(s),
            Members::Owned(r) => v.extend(r),
        }
        Self::from_vec_in(v)
    }

    fn from_members<I>(members: I) -> Self
    where
        I: IntoIterator<Item = T>,
        I::IntoIter: DoubleEndedIterator,
    {
        Self::owned_default(members)
    }

    fn from_view<'v, V>(view: V) -> Self
    where
        V: ListView<Item = T::Look<'v>>,
        T: 'v,
    {
        Self::owned_default(view.iter().map(T::from_look))
    }
}

/// A known list: its members are written out in a `&'static [T]`, and stay there. It takes
/// nothing from the allocator.
impl<T: 'static, A: Allocator, K: Known<Data = &'static [T]>> FromKnown<K> for VecList<T, A> {
    const VALUE: Self = VecList(Members::Static(K::DATA));
}
