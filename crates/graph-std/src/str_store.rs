//! `Str`: the store of texts.

use alloc::string::String;
use allocator_api2::alloc::{Allocator, Global};
use allocator_api2::vec::Vec;
use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};

use crate::{FromKnown, Known, ListParts, ListStore, ListView, Store};

/// A text, kept as UTF-8 in a `Vec` whose memory comes from the allocator `A` (the global
/// one by default), or, for a text known when the program is compiled, in fixed memory,
/// which needs no allocator.
///
/// A text is also seen as a list of characters ([`StrView`]), without copying: `first` is
/// its first character and `rest` the text after it. Its `len` as a list is its number of
/// characters. That takes a walk over the text, since it is kept as UTF-8.
pub struct Str<A: Allocator = Global>(Text<A>);

enum Text<A: Allocator> {
    Static(&'static str),
    /// Always UTF-8.
    Owned(Vec<u8, A>),
}

impl Str {
    /// A known text, in `const` code.
    pub const fn from_static(s: &'static str) -> Self {
        Str(Text::Static(s))
    }

    /// The text, as a `String` of its own.
    pub fn into_string(self) -> String {
        match self.0 {
            Text::Static(s) => s.into(),
            Text::Owned(v) => {
                let (ptr, len, cap) = v.into_raw_parts();
                // SAFETY: the parts are those of a `Vec` of `Global`, the global allocator,
                // and they hold UTF-8.
                unsafe { String::from_raw_parts(ptr, len, cap) }
            }
        }
    }
}

impl<A: Allocator> Str<A> {
    /// The empty text, whose characters, once it has some, come from `alloc`.
    pub const fn new_in(alloc: A) -> Self {
        Str(Text::Owned(Vec::new_in(alloc)))
    }

    /// This text, copied into memory from `alloc`.
    pub fn from_str_in(s: &str, alloc: A) -> Self {
        let mut v = Vec::with_capacity_in(s.len(), alloc);
        v.extend_from_slice(s.as_bytes());
        Str(Text::Owned(v))
    }

    /// A text of these characters, in memory from `alloc`.
    pub fn from_chars_in<I: IntoIterator<Item = char>>(chars: I, alloc: A) -> Self {
        let it = chars.into_iter();
        let mut v = Vec::with_capacity_in(it.size_hint().0, alloc);
        let mut buf = [0u8; 4];
        for c in it {
            v.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
        Str(Text::Owned(v))
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Text::Static(s) => s,
            // SAFETY: an owned text is always UTF-8.
            Text::Owned(v) => unsafe { core::str::from_utf8_unchecked(v) },
        }
    }

    /// The allocator the text is kept with, or `None` for a text in fixed memory.
    pub fn allocator(&self) -> Option<&A> {
        match &self.0 {
            Text::Static(_) => None,
            Text::Owned(v) => Some(v.allocator()),
        }
    }
}

impl<A: Allocator + Default> Str<A> {
    /// A text made without an allocator given: `A::default()`'s memory.
    fn owned_default(s: &str) -> Self {
        Self::from_str_in(s, A::default())
    }
}

impl From<String> for Str {
    /// The text, kept in the `String`'s memory (nothing is copied).
    fn from(s: String) -> Self {
        let mut s = core::mem::ManuallyDrop::new(s.into_bytes());
        let (ptr, len, cap) = (s.as_mut_ptr(), s.len(), s.capacity());
        // SAFETY: the parts are those of a `Vec` of the global allocator, which is the memory
        // `Global` gives, and `s` is not dropped.
        Str(Text::Owned(unsafe { Vec::from_raw_parts(ptr, len, cap) }))
    }
}

impl From<&str> for Str {
    fn from(s: &str) -> Self {
        Self::owned_default(s)
    }
}

impl<A: Allocator + Clone> Clone for Str<A> {
    fn clone(&self) -> Self {
        match &self.0 {
            Text::Static(s) => Str(Text::Static(s)),
            Text::Owned(v) => Str(Text::Owned(v.clone())),
        }
    }
}

impl<A: Allocator> Default for Str<A> {
    fn default() -> Self {
        Str(Text::Static(""))
    }
}

impl<A: Allocator> PartialEq for Str<A> {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<A: Allocator> Eq for Str<A> {}

impl<A: Allocator> PartialOrd for Str<A> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<A: Allocator> Ord for Str<A> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl<A: Allocator> Hash for Str<A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state)
    }
}

impl<A: Allocator> fmt::Debug for Str<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl<A: Allocator> fmt::Display for Str<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A text seen as a list of characters. Nothing is copied: `rest` is the same text, one
/// character on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrView<'a>(pub &'a str);

impl<'a> StrView<'a> {
    /// The text.
    pub fn as_str(self) -> &'a str {
        self.0
    }
}

impl<'a> ListView for StrView<'a> {
    type Item = char;

    fn split(self) -> Option<(char, Self)> {
        let first = self.0.chars().next()?;
        Some((first, StrView(&self.0[first.len_utf8()..])))
    }

    fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    fn len(self) -> usize {
        self.0.chars().count()
    }

    fn get(self, i: usize) -> Option<char> {
        self.0.chars().nth(i)
    }

    fn skip(self, n: usize) -> Option<Self> {
        if n == 0 {
            return Some(self);
        }
        match self.0.char_indices().nth(n) {
            Some((at, _)) => Some(StrView(&self.0[at..])),
            None if self.0.chars().count() == n => Some(StrView("")),
            None => None,
        }
    }
}

impl<A: Allocator + Clone + Default + 'static> Store for Str<A> {
    type Look<'a> = StrView<'a>;
    type Parts = ListParts<char, Self>;

    fn look(&self) -> StrView<'_> {
        StrView(self.as_str())
    }

    fn make(parts: Self::Parts) -> Self {
        Self::make_list(parts)
    }

    fn from_look(look: StrView<'_>) -> Self {
        Self::owned_default(look.0)
    }
}

impl<A: Allocator + Clone + Default + 'static> ListStore for Str<A> {
    type Member = char;
    type View<'a> = StrView<'a>;

    fn view(&self) -> StrView<'_> {
        StrView(self.as_str())
    }

    fn empty() -> Self {
        Str(Text::Static(""))
    }

    fn cons(first: char, rest: Self) -> Self {
        // the new text's memory comes from where the rest's came from
        let alloc = rest.allocator().cloned().unwrap_or_default();
        let r = rest.as_str();
        let mut v = Vec::with_capacity_in(first.len_utf8() + r.len(), alloc);
        let mut buf = [0u8; 4];
        v.extend_from_slice(first.encode_utf8(&mut buf).as_bytes());
        v.extend_from_slice(r.as_bytes());
        Str(Text::Owned(v))
    }

    fn from_members<I>(members: I) -> Self
    where
        I: IntoIterator<Item = char>,
        I::IntoIter: DoubleEndedIterator,
    {
        Self::from_chars_in(members, A::default())
    }

    fn from_view<'v, V>(view: V) -> Self
    where
        V: ListView<Item = <char as Store>::Look<'v>>,
        char: 'v,
    {
        Self::from_chars_in(view.iter(), A::default())
    }
}

/// A known text, which stays where Rust put it. It takes nothing from the allocator.
impl<A: Allocator, K: Known<Data = &'static str>> FromKnown<K> for Str<A> {
    const VALUE: Self = Str(Text::Static(K::DATA));
}
