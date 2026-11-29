//! `PoolVec`: a list store with no heap, to show that the traits allow one.

use core::fmt;
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ptr;

use crate::{FromKnown, Known, ListParts, ListStore, ListView, SliceView, Store};

/// A list of at most `N` members, kept side by side in a fixed array inside the value
/// itself. It never touches a heap, so it works without `std` or `alloc`.
///
/// Its limit is part of its set (book, section 10): it is the store of a set that says
/// `len: <= N`, such as
///
/// ```text
/// Readings: [Reading; <= 64];
/// Readings.build.rust: "graph_std::PoolVec<Reading, 64>"; Readings.build.visible: true;
/// ```
///
/// so no longer list is ever made in it. Making one anyway is a broken contract, and
/// `cons` panics rather than fail quietly.
///
/// Like [`VecList`](crate::VecList), its view is a [`SliceView`]: `rest` is the same members
/// one position on, and `len` and `xs[i]` are one step.
pub struct PoolVec<T, const N: usize> {
    len: usize,
    buf: [MaybeUninit<T>; N],
}

impl<T, const N: usize> PoolVec<T, N> {
    /// The empty list, in `const` code.
    pub const fn new() -> Self {
        PoolVec { len: 0, buf: [const { MaybeUninit::uninit() }; N] }
    }

    /// A list of these members, moved into the pool, in `const` code. Rust refuses to
    /// compile a `const` that gives more than `N` members.
    pub const fn from_array<const K: usize>(members: [T; K]) -> Self {
        assert!(K <= N, "more members than the pool holds");
        let members = ManuallyDrop::new(members);
        let from = &members as *const ManuallyDrop<[T; K]> as *const T;
        let mut out = Self::new();
        let mut i = 0;
        while i < K {
            // SAFETY: `i < K`, and each member is read once; `members` is never dropped.
            out.buf[i] = MaybeUninit::new(unsafe { ptr::read(from.add(i)) });
            i += 1;
        }
        out.len = K;
        out
    }

    /// The members, side by side (in `const` code too).
    pub const fn as_slice(&self) -> &[T] {
        // SAFETY: the first `len` slots are initialised.
        unsafe { core::slice::from_raw_parts(self.buf.as_ptr() as *const T, self.len) }
    }

    /// The members in order, as a `Vec`'s `iter` gives them (and `VecList`'s).
    pub fn iter(&self) -> core::slice::Iter<'_, T> {
        self.as_slice().iter()
    }

    /// `len`, in one step.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether the list is empty.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Add a member at the end, or give it back when the pool is full.
    pub fn try_push(&mut self, x: T) -> Result<(), T> {
        if self.len == N {
            return Err(x);
        }
        self.buf[self.len] = MaybeUninit::new(x);
        self.len += 1;
        Ok(())
    }

    fn push(&mut self, x: T) {
        if self.try_push(x).is_err() {
            full::<N>()
        }
    }
}

impl<T: Copy, const N: usize> PoolVec<T, N> {
    /// A list of copies of these members, in `const` code.
    pub const fn from_slice(members: &[T]) -> Self {
        assert!(members.len() <= N, "more members than the pool holds");
        let mut out = Self::new();
        let mut i = 0;
        while i < members.len() {
            out.buf[i] = MaybeUninit::new(members[i]);
            i += 1;
        }
        out.len = members.len();
        out
    }
}

#[cold]
#[track_caller]
fn full<const N: usize>() -> ! {
    panic!(
        "a list longer than {N} was made in a PoolVec<_, {N}>: its set must say `len: <= {N}`"
    )
}

impl<T, const N: usize> Drop for PoolVec<T, N> {
    fn drop(&mut self) {
        // SAFETY: the first `len` slots are initialised, and dropped once.
        unsafe {
            ptr::drop_in_place(ptr::slice_from_raw_parts_mut(
                self.buf.as_mut_ptr() as *mut T,
                self.len,
            ))
        }
    }
}

impl<T, const N: usize> Default for PoolVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone, const N: usize> Clone for PoolVec<T, N> {
    fn clone(&self) -> Self {
        let mut out = Self::new();
        for x in self.as_slice() {
            out.push(x.clone());
        }
        out
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for PoolVec<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<T: PartialEq, const N: usize> PartialEq for PoolVec<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Store, const N: usize> Store for PoolVec<T, N> {
    type Look<'a>
        = SliceView<'a, T>
    where
        T: 'a;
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

impl<T: Store, const N: usize> ListStore for PoolVec<T, N> {
    type Member = T;
    type View<'a>
        = SliceView<'a, T>
    where
        T: 'a;

    const CAPACITY: usize = N;

    fn view(&self) -> SliceView<'_, T> {
        SliceView(self.as_slice())
    }

    fn empty() -> Self {
        Self::new()
    }

    /// Moves the members of `rest` one slot on and puts `first` in front. Panics when
    /// `rest` already holds `N` members (see the type's documentation).
    fn cons(first: T, rest: Self) -> Self {
        let mut out = rest;
        if out.len == N {
            full::<N>()
        }
        // SAFETY: slots `0..len` are initialised and `len < N`, so they move into
        // `1..len + 1`, and slot 0 is then written.
        unsafe {
            let p = out.buf.as_mut_ptr() as *mut T;
            ptr::copy(p, p.add(1), out.len);
            ptr::write(p, first);
        }
        out.len += 1;
        out
    }

    fn from_members<I>(members: I) -> Self
    where
        I: IntoIterator<Item = T>,
        I::IntoIter: DoubleEndedIterator,
    {
        let mut out = Self::new();
        for x in members {
            out.push(x);
        }
        out
    }

    fn from_view<'v, V>(view: V) -> Self
    where
        V: ListView<Item = T::Look<'v>>,
        T: 'v,
    {
        let mut out = Self::new();
        for x in view.iter() {
            out.push(T::from_look(x));
        }
        out
    }
}

/// A known list, copied into the pool in `const` code. The members must be `Copy` here,
/// since a `const fn` cannot clone; [`PoolVec::from_array`] moves members of any type.
impl<T: Copy + 'static, const N: usize, K: Known<Data = &'static [T]>> FromKnown<K>
    for PoolVec<T, N>
{
    const VALUE: Self = PoolVec::from_slice(K::DATA);
}
