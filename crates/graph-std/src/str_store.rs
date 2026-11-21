//! `Str`: the store of texts.

use alloc::borrow::Cow;
use alloc::string::String;
use core::fmt;

use crate::{FromKnown, Known, ListParts, ListStore, ListView, Store};

/// A text, kept as a `String`, or, for a text known when the program is compiled, in fixed
/// memory.
///
/// A text is also seen as a list of characters ([`StrView`]), without copying: `first` is
/// its first character and `rest` the text after it. Its `len` as a list is its number of
/// characters. That takes a walk over the text, since a `String` keeps UTF-8.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Str(Cow<'static, str>);

impl Str {
    /// A known text, in `const` code.
    pub const fn from_static(s: &'static str) -> Self {
        Str(Cow::Borrowed(s))
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text, as a `String` of its own.
    pub fn into_string(self) -> String {
        self.0.into_owned()
    }
}

impl From<String> for Str {
    fn from(s: String) -> Self {
        Str(Cow::Owned(s))
    }
}

impl From<&str> for Str {
    fn from(s: &str) -> Self {
        Str(Cow::Owned(s.into()))
    }
}

impl fmt::Debug for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Str {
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

impl Store for Str {
    type Look<'a> = StrView<'a>;
    type Parts = ListParts<char, Str>;

    fn look(&self) -> StrView<'_> {
        StrView(self.as_str())
    }

    fn make(parts: Self::Parts) -> Self {
        Self::make_list(parts)
    }

    fn from_look(look: StrView<'_>) -> Self {
        Str::from(look.0)
    }
}

impl ListStore for Str {
    type Member = char;
    type View<'a> = StrView<'a>;

    fn view(&self) -> StrView<'_> {
        StrView(self.as_str())
    }

    fn empty() -> Self {
        Str::from_static("")
    }

    fn cons(first: char, rest: Self) -> Self {
        let mut s = String::with_capacity(first.len_utf8() + rest.0.len());
        s.push(first);
        s.push_str(rest.as_str());
        Str::from(s)
    }

    fn from_members<I>(members: I) -> Self
    where
        I: IntoIterator<Item = char>,
        I::IntoIter: DoubleEndedIterator,
    {
        Str::from(members.into_iter().collect::<String>())
    }

    fn from_view<'v, V>(view: V) -> Self
    where
        V: ListView<Item = <char as Store>::Look<'v>>,
        char: 'v,
    {
        Str::from(view.iter().collect::<String>())
    }
}

/// A known text, which stays where Rust put it.
impl<K: Known<Data = &'static str>> FromKnown<K> for Str {
    const VALUE: Self = Str::from_static(K::DATA);
}
