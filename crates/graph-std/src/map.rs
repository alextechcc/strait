//! Maps and sets held as data (book, section 10, "Values that may be missing, maps and sets").
//!
//! A map is a struct whose field names arrive while the program runs. It is made from
//! `[name, value]` pairs, which gives the tag `NotUnique` when one name gets two different
//! values, and it is read with `get`, which gives the value or the tag `Missing`. A set held
//! as data is a map whose values are all `None`.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;

use crate::tag::{self, NotUnique};
use crate::{FromKnown, Known, Store};

/// What `get` gives: the value, or the tag `Missing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Got<V> {
    /// The map has the name, and this is its value.
    Value(V),
    /// The tag `Missing`: the map does not have the name.
    Missing,
}

impl<V> Got<V> {
    /// The value, if the name was there.
    pub fn value(self) -> Option<V> {
        match self {
            Got::Value(v) => Some(v),
            Got::Missing => None,
        }
    }

    /// Whether this is the tag `Missing`.
    pub fn is_missing(&self) -> bool {
        matches!(self, Got::Missing)
    }

    /// The tag, when the name was not there.
    pub fn missing(&self) -> Option<tag::Missing> {
        self.is_missing().then_some(tag::Missing)
    }
}

/// A store of maps whose names are kept by `Name` and whose values by `Value`.
pub trait MapStore: Store {
    /// The store of the names (usually [`Str`](crate::Str)).
    type Name: Store + Eq + Hash;
    /// The store of the values.
    type Value: Store;

    /// `get`: the value for this name, or `Missing`.
    fn get(&self, name: &Self::Name) -> Got<<Self::Value as Store>::Look<'_>>;

    /// How many names the map has.
    fn len(&self) -> usize;

    /// Whether the map has no names.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every name and a look at its value, in no particular order.
    fn pairs(&self) -> impl Iterator<Item = (&Self::Name, <Self::Value as Store>::Look<'_>)>;

    /// A map from pairs known to give each name one value. A name given twice keeps one of
    /// its pairs; whoever makes the map has made sure they agree.
    fn from_unique_pairs<I>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (Self::Name, Self::Value)>;

    /// A map from `[name, value]` pairs, as a `for` in braces makes it. Two pairs with the
    /// same name and the same value give one field; a name with two different values gives
    /// `NotUnique`.
    fn from_pairs<I>(pairs: I) -> Result<Self, NotUnique>
    where
        I: IntoIterator<Item = (Self::Name, Self::Value)>,
        Self::Value: PartialEq,
    {
        let mut seen: HashMap<Self::Name, Self::Value> = HashMap::new();
        for (k, v) in pairs {
            match seen.get(&k) {
                Some(old) if *old != v => return Err(NotUnique),
                Some(_) => {}
                None => {
                    seen.insert(k, v);
                }
            }
        }
        Ok(Self::from_unique_pairs(seen))
    }
}

/// Copy a map from one map store to another that keeps names and values the same way.
pub fn copy_map<A, B>(from: &A) -> B
where
    A: MapStore,
    A::Name: Clone,
    B: MapStore<Name = A::Name, Value = A::Value>,
{
    B::from_unique_pairs(
        from.pairs()
            .map(|(k, v)| (k.clone(), A::Value::from_look(v))),
    )
}

// ---------------------------------------------------------------- HashMapStore

/// The library's map store: a `HashMap`, or, for a map known when the program is compiled,
/// its pairs in fixed memory, sorted by name.
pub struct HashMapStore<K: 'static, V: 'static>(MapRepr<K, V>);

enum MapRepr<K: 'static, V: 'static> {
    Static(&'static [(K, V)]),
    Owned(HashMap<K, V>),
}

impl<K, V> HashMapStore<K, V> {
    /// A known map, in `const` code. The pairs must be sorted by name, each name once:
    /// generated code writes them so, since the compiler knows them all. `get` searches
    /// them by halves.
    pub const fn from_static(pairs: &'static [(K, V)]) -> Self {
        HashMapStore(MapRepr::Static(pairs))
    }

    /// Whether the pairs are in fixed memory (built from a known map) rather than a
    /// `HashMap`.
    pub fn is_static(&self) -> bool {
        matches!(self.0, MapRepr::Static(_))
    }
}

impl<K: Eq + Hash + Ord, V> HashMapStore<K, V> {
    /// A map of these pairs, each name once (the program has checked: a map made from pairs
    /// that is not `NotUnique`). Any names and values, `Store`s or not (a `String`).
    pub fn from_entries<I: IntoIterator<Item = (K, V)>>(pairs: I) -> Self {
        HashMapStore(MapRepr::Owned(pairs.into_iter().collect()))
    }

    /// The value of a name, or `None` for `Missing`.
    pub fn value(&self, name: &K) -> Option<&V> {
        match &self.0 {
            MapRepr::Static(s) => s
                .binary_search_by(|(k, _)| k.cmp(name))
                .ok()
                .map(|i| &s[i].1),
            MapRepr::Owned(m) => m.get(name),
        }
    }

    /// How many names.
    pub fn len(&self) -> usize {
        match &self.0 {
            MapRepr::Static(s) => s.len(),
            MapRepr::Owned(m) => m.len(),
        }
    }

    /// Whether it has no names.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The pairs, sorted by name (section 10: a map's `fields` are in name order).
    pub fn entries(&self) -> std::vec::Vec<(&K, &V)> {
        let mut v: std::vec::Vec<(&K, &V)> = match &self.0 {
            MapRepr::Static(s) => s.iter().map(|(k, v)| (k, v)).collect(),
            MapRepr::Owned(m) => m.iter().collect(),
        };
        v.sort_by(|a, b| a.0.cmp(b.0));
        v
    }
}

impl<K: Ord, V> HashMapStore<K, V> {
    /// Whether a known map's pairs are sorted by name with each name once, as
    /// [`from_static`](Self::from_static) needs. Always true for a `HashMap`.
    pub fn is_well_formed(&self) -> bool {
        match &self.0 {
            MapRepr::Static(s) => s.windows(2).all(|w| w[0].0 < w[1].0),
            MapRepr::Owned(_) => true,
        }
    }
}

impl<K: Clone, V: Clone> Clone for HashMapStore<K, V> {
    fn clone(&self) -> Self {
        match &self.0 {
            MapRepr::Static(s) => HashMapStore(MapRepr::Static(s)),
            MapRepr::Owned(m) => HashMapStore(MapRepr::Owned(m.clone())),
        }
    }
}

impl<K, V> Store for HashMapStore<K, V>
where
    K: Store + Eq + Hash + Ord + Clone + 'static,
    V: Store + 'static,
{
    /// A map is looked at through `get`, so its look is the store itself.
    type Look<'a> = &'a Self;
    type Parts = HashMap<K, V>;

    fn look(&self) -> &Self {
        self
    }

    fn make(parts: HashMap<K, V>) -> Self {
        HashMapStore(MapRepr::Owned(parts))
    }

    fn from_look(look: &Self) -> Self {
        copy_map(look)
    }
}

impl<K, V> MapStore for HashMapStore<K, V>
where
    K: Store + Eq + Hash + Ord + Clone + 'static,
    V: Store + 'static,
{
    type Name = K;
    type Value = V;

    fn get(&self, name: &K) -> Got<V::Look<'_>> {
        let found = match &self.0 {
            MapRepr::Static(s) => s
                .binary_search_by(|(k, _)| k.cmp(name))
                .ok()
                .map(|i| &s[i].1),
            MapRepr::Owned(m) => m.get(name),
        };
        match found {
            Some(v) => Got::Value(v.look()),
            None => Got::Missing,
        }
    }

    fn len(&self) -> usize {
        match &self.0 {
            MapRepr::Static(s) => s.len(),
            MapRepr::Owned(m) => m.len(),
        }
    }

    fn pairs(&self) -> impl Iterator<Item = (&K, V::Look<'_>)> {
        let (a, b) = match &self.0 {
            MapRepr::Static(s) => (Some(s.iter().map(|(k, v)| (k, v.look()))), None),
            MapRepr::Owned(m) => (None, Some(m.iter().map(|(k, v)| (k, v.look())))),
        };
        a.into_iter().flatten().chain(b.into_iter().flatten())
    }

    fn from_unique_pairs<I: IntoIterator<Item = (K, V)>>(pairs: I) -> Self {
        HashMapStore(MapRepr::Owned(pairs.into_iter().collect()))
    }
}

/// A known map: its pairs written out, sorted by name.
impl<K: 'static, V: 'static, Kn: Known<Data = &'static [(K, V)]>> FromKnown<Kn>
    for HashMapStore<K, V>
{
    const VALUE: Self = HashMapStore::from_static(Kn::DATA);
}

// ---------------------------------------------------------------- HashSetStore

/// The library's store of a set held as data: a map whose values are all `None`. A value
/// known to be one thing is not stored (book, section 6), so only the names are kept: in a
/// `HashSet`, or, for a set known when the program is compiled, sorted in fixed memory.
pub struct HashSetStore<K: 'static>(SetRepr<K>);

enum SetRepr<K: 'static> {
    Static(&'static [K]),
    Owned(HashSet<K>),
}

impl<K> HashSetStore<K> {
    /// A known set, in `const` code. The names must be sorted, each once.
    pub const fn from_static(names: &'static [K]) -> Self {
        HashSetStore(SetRepr::Static(names))
    }
}

impl<K: Eq + Hash + Ord> HashSetStore<K> {
    /// A set of these names (any names, `Store`s or not).
    pub fn from_names<I: IntoIterator<Item = K>>(names: I) -> Self {
        HashSetStore(SetRepr::Owned(names.into_iter().collect()))
    }

    /// The names, sorted.
    pub fn names(&self) -> std::vec::Vec<&K> {
        let mut v: std::vec::Vec<&K> = match &self.0 {
            SetRepr::Static(s) => s.iter().collect(),
            SetRepr::Owned(m) => m.iter().collect(),
        };
        v.sort();
        v
    }

    /// Whether the set has this name: whether `get` gives `None` rather than `Missing`.
    pub fn contains(&self, name: &K) -> bool {
        match &self.0 {
            SetRepr::Static(s) => s.binary_search(name).is_ok(),
            SetRepr::Owned(m) => m.contains(name),
        }
    }

    /// Whether a known set's names are sorted, each once.
    pub fn is_well_formed(&self) -> bool {
        match &self.0 {
            SetRepr::Static(s) => s.windows(2).all(|w| w[0] < w[1]),
            SetRepr::Owned(_) => true,
        }
    }
}

impl<K: Clone> Clone for HashSetStore<K> {
    fn clone(&self) -> Self {
        match &self.0 {
            SetRepr::Static(s) => HashSetStore(SetRepr::Static(s)),
            SetRepr::Owned(m) => HashSetStore(SetRepr::Owned(m.clone())),
        }
    }
}

impl<K: Ord + fmt::Debug> fmt::Debug for HashSetStore<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names: Vec<&K> = match &self.0 {
            SetRepr::Static(s) => s.iter().collect(),
            SetRepr::Owned(m) => m.iter().collect(),
        };
        names.sort();
        f.debug_set().entries(names).finish()
    }
}

impl<K: Store + Eq + Hash + Ord + Clone + 'static> Store for HashSetStore<K> {
    type Look<'a> = &'a Self;
    type Parts = HashSet<K>;

    fn look(&self) -> &Self {
        self
    }

    fn make(parts: HashSet<K>) -> Self {
        HashSetStore(SetRepr::Owned(parts))
    }

    fn from_look(look: &Self) -> Self {
        copy_map(look)
    }
}

impl<K: Store + Eq + Hash + Ord + Clone + 'static> MapStore for HashSetStore<K> {
    type Name = K;
    type Value = tag::None;

    fn get(&self, name: &K) -> Got<tag::None> {
        if self.contains(name) {
            Got::Value(tag::None)
        } else {
            Got::Missing
        }
    }

    fn len(&self) -> usize {
        match &self.0 {
            SetRepr::Static(s) => s.len(),
            SetRepr::Owned(m) => m.len(),
        }
    }

    fn pairs(&self) -> impl Iterator<Item = (&K, tag::None)> {
        let (a, b) = match &self.0 {
            SetRepr::Static(s) => (Some(s.iter()), None),
            SetRepr::Owned(m) => (None, Some(m.iter())),
        };
        a.into_iter()
            .flatten()
            .chain(b.into_iter().flatten())
            .map(|k| (k, tag::None))
    }

    fn from_unique_pairs<I: IntoIterator<Item = (K, tag::None)>>(pairs: I) -> Self {
        HashSetStore(SetRepr::Owned(pairs.into_iter().map(|(k, _)| k).collect()))
    }

    /// All values are `None`, so names never conflict.
    fn from_pairs<I>(pairs: I) -> Result<Self, NotUnique>
    where
        I: IntoIterator<Item = (K, tag::None)>,
    {
        Ok(Self::from_unique_pairs(pairs))
    }
}

/// A known set: its names written out, sorted.
impl<K: 'static, Kn: Known<Data = &'static [K]>> FromKnown<Kn> for HashSetStore<K> {
    const VALUE: Self = HashSetStore::from_static(Kn::DATA);
}

impl<K: Eq + Hash + Ord + fmt::Debug, V: fmt::Debug> fmt::Debug for HashMapStore<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.entries()).finish()
    }
}

/// Two maps are the same when they have the same names, each with the same value.
impl<K: Eq + Hash + Ord, V: PartialEq> PartialEq for HashMapStore<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.entries() == other.entries()
    }
}

/// Two sets are the same when they have the same names.
impl<K: Eq + Hash + Ord> PartialEq for HashSetStore<K> {
    fn eq(&self, other: &Self) -> bool {
        self.names() == other.names()
    }
}
