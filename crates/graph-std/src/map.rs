//! Maps and sets held as data (book, section 10, "Values that may be missing, maps and sets").
//!
//! A map is a struct whose field names arrive while the program runs. It is made from
//! `[name, value]` pairs, which gives the tag `NotUnique` when one name gets two different
//! values, and it is read with `get`, which gives the value or the tag `Missing`. A set held
//! as data is a map whose values are all `None`.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, RandomState};

use allocator_api2::alloc::{Allocator, Global};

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

    /// A map from `[name, value]` pairs, as a walk after a name makes it (`m[k for [k, v] in pairs]: v`). Two pairs with the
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

/// The hash map the map store keeps its pairs in: `hashbrown`'s, which takes its memory from
/// the allocator `A`.
pub type OwnedMap<K, V, A = Global> = hashbrown::HashMap<K, V, RandomState, A>;

/// The hash set the set store keeps its names in, with memory from the allocator `A`.
pub type OwnedSet<K, A = Global> = hashbrown::HashSet<K, RandomState, A>;

// ---------------------------------------------------------------- HashMapStore

/// The library's map store: a hash map whose memory comes from the allocator `A` (the global
/// one by default), or, for a map known when the program is compiled, its pairs in fixed
/// memory, sorted by name, which needs no allocator.
pub struct HashMapStore<K: 'static, V: 'static, A: Allocator = Global>(MapRepr<K, V, A>);

enum MapRepr<K: 'static, V: 'static, A: Allocator> {
    Static(&'static [(K, V)]),
    Owned(OwnedMap<K, V, A>),
}

impl<K, V> HashMapStore<K, V> {
    /// A known map, in `const` code. The pairs must be sorted by name, each name once:
    /// generated code writes them so, since the compiler knows them all. `get` searches
    /// them by halves.
    pub const fn from_static(pairs: &'static [(K, V)]) -> Self {
        HashMapStore(MapRepr::Static(pairs))
    }
}

impl<K, V, A: Allocator> HashMapStore<K, V, A> {
    /// The map with no names, whose pairs, once it has some, are kept in memory from
    /// `alloc`.
    pub fn new_in(alloc: A) -> Self {
        HashMapStore(MapRepr::Owned(OwnedMap::with_hasher_in(
            RandomState::new(),
            alloc,
        )))
    }

    /// A map kept in this hash map.
    pub fn from_map(map: OwnedMap<K, V, A>) -> Self {
        HashMapStore(MapRepr::Owned(map))
    }

    /// The allocator the pairs are kept with, or `None` for pairs in fixed memory.
    pub fn allocator(&self) -> Option<&A> {
        match &self.0 {
            MapRepr::Static(_) => None,
            MapRepr::Owned(m) => Some(m.allocator()),
        }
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
        Self::from_entries_in(pairs, Global)
    }
}

impl<K: Eq + Hash + Ord, V, A: Allocator> HashMapStore<K, V, A> {
    /// A map of these pairs, each name once, kept in memory from `alloc`.
    pub fn from_entries_in<I: IntoIterator<Item = (K, V)>>(pairs: I, alloc: A) -> Self {
        let mut m = OwnedMap::with_hasher_in(RandomState::new(), alloc);
        m.extend(pairs);
        HashMapStore(MapRepr::Owned(m))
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

    /// Whether `f` holds for every pair (nothing is allocated).
    fn each_pair(&self, mut f: impl FnMut(&K, &V) -> bool) -> bool {
        match &self.0 {
            MapRepr::Static(s) => s.iter().all(|(k, v)| f(k, v)),
            MapRepr::Owned(m) => m.iter().all(|(k, v)| f(k, v)),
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

impl<K: Ord, V, A: Allocator> HashMapStore<K, V, A> {
    /// Whether a known map's pairs are sorted by name with each name once, as
    /// [`from_static`](Self::from_static) needs. Always true for a `HashMap`.
    pub fn is_well_formed(&self) -> bool {
        match &self.0 {
            MapRepr::Static(s) => s.windows(2).all(|w| w[0].0 < w[1].0),
            MapRepr::Owned(_) => true,
        }
    }
}

impl<K: Clone, V: Clone, A: Allocator + Clone> Clone for HashMapStore<K, V, A> {
    fn clone(&self) -> Self {
        match &self.0 {
            MapRepr::Static(s) => HashMapStore(MapRepr::Static(s)),
            MapRepr::Owned(m) => HashMapStore(MapRepr::Owned(m.clone())),
        }
    }
}

impl<K, V, A> Store for HashMapStore<K, V, A>
where
    K: Store + Eq + Hash + Ord + Clone + 'static,
    V: Store + 'static,
    A: Allocator + Clone + Default + 'static,
{
    /// A map is looked at through `get`, so its look is the store itself.
    type Look<'a> = &'a Self;
    /// The pairs, in a hash map with memory from `A`, which the store keeps.
    type Parts = OwnedMap<K, V, A>;

    fn look(&self) -> &Self {
        self
    }

    fn make(parts: OwnedMap<K, V, A>) -> Self {
        HashMapStore(MapRepr::Owned(parts))
    }

    fn from_look(look: &Self) -> Self {
        copy_map(look)
    }
}

impl<K, V, A> MapStore for HashMapStore<K, V, A>
where
    K: Store + Eq + Hash + Ord + Clone + 'static,
    V: Store + 'static,
    A: Allocator + Clone + Default + 'static,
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
        Self::from_entries_in(pairs, A::default())
    }

    /// As the trait says, with the pairs gathered straight into memory from `A`.
    fn from_pairs<I>(pairs: I) -> Result<Self, NotUnique>
    where
        I: IntoIterator<Item = (K, V)>,
        V: PartialEq,
    {
        let mut m = OwnedMap::with_hasher_in(RandomState::new(), A::default());
        for (k, v) in pairs {
            match m.get(&k) {
                Some(old) if *old != v => return Err(NotUnique),
                Some(_) => {}
                None => {
                    m.insert(k, v);
                }
            }
        }
        Ok(HashMapStore(MapRepr::Owned(m)))
    }
}

/// The map with no names (Rust's `Default`, where an input starts): it takes nothing from
/// the allocator.
impl<K: 'static, V: 'static, A: Allocator> Default for HashMapStore<K, V, A> {
    fn default() -> Self {
        HashMapStore(MapRepr::Static(&[]))
    }
}

/// The set with no names (Rust's `Default`): it takes nothing from the allocator.
impl<K: 'static, A: Allocator> Default for HashSetStore<K, A> {
    fn default() -> Self {
        HashSetStore(SetRepr::Static(&[]))
    }
}

/// A known map: its pairs written out, sorted by name. It takes nothing from the allocator.
impl<K: 'static, V: 'static, A: Allocator, Kn: Known<Data = &'static [(K, V)]>> FromKnown<Kn>
    for HashMapStore<K, V, A>
{
    const VALUE: Self = HashMapStore(MapRepr::Static(Kn::DATA));
}

// ---------------------------------------------------------------- HashSetStore

/// The library's store of a set held as data: a map whose values are all `None`. A value
/// known to be one thing is not stored (book, section 6), so only the names are kept: in a
/// hash set whose memory comes from the allocator `A` (the global one by default), or, for a
/// set known when the program is compiled, sorted in fixed memory, which needs no allocator.
pub struct HashSetStore<K: 'static, A: Allocator = Global>(SetRepr<K, A>);

enum SetRepr<K: 'static, A: Allocator> {
    Static(&'static [K]),
    Owned(OwnedSet<K, A>),
}

impl<K> HashSetStore<K> {
    /// A known set, in `const` code. The names must be sorted, each once.
    pub const fn from_static(names: &'static [K]) -> Self {
        HashSetStore(SetRepr::Static(names))
    }
}

impl<K, A: Allocator> HashSetStore<K, A> {
    /// The set with no names, whose names, once it has some, are kept in memory from
    /// `alloc`.
    pub fn new_in(alloc: A) -> Self {
        HashSetStore(SetRepr::Owned(OwnedSet::with_hasher_in(
            RandomState::new(),
            alloc,
        )))
    }

    /// The allocator the names are kept with, or `None` for names in fixed memory.
    pub fn allocator(&self) -> Option<&A> {
        match &self.0 {
            SetRepr::Static(_) => None,
            SetRepr::Owned(m) => Some(m.allocator()),
        }
    }
}

impl<K: Eq + Hash + Ord> HashSetStore<K> {
    /// A set of these names (any names, `Store`s or not).
    pub fn from_names<I: IntoIterator<Item = K>>(names: I) -> Self {
        Self::from_names_in(names, Global)
    }
}

impl<K: Eq + Hash + Ord, A: Allocator> HashSetStore<K, A> {
    /// A set of these names, kept in memory from `alloc`.
    pub fn from_names_in<I: IntoIterator<Item = K>>(names: I, alloc: A) -> Self {
        let mut m = OwnedSet::with_hasher_in(RandomState::new(), alloc);
        m.extend(names);
        HashSetStore(SetRepr::Owned(m))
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

impl<K: Clone, A: Allocator + Clone> Clone for HashSetStore<K, A> {
    fn clone(&self) -> Self {
        match &self.0 {
            SetRepr::Static(s) => HashSetStore(SetRepr::Static(s)),
            SetRepr::Owned(m) => HashSetStore(SetRepr::Owned(m.clone())),
        }
    }
}

impl<K: Ord + fmt::Debug, A: Allocator> fmt::Debug for HashSetStore<K, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names: Vec<&K> = match &self.0 {
            SetRepr::Static(s) => s.iter().collect(),
            SetRepr::Owned(m) => m.iter().collect(),
        };
        names.sort();
        f.debug_set().entries(names).finish()
    }
}

impl<K, A> Store for HashSetStore<K, A>
where
    K: Store + Eq + Hash + Ord + Clone + 'static,
    A: Allocator + Clone + Default + 'static,
{
    type Look<'a> = &'a Self;
    /// The names, in a hash set with memory from `A`, which the store keeps.
    type Parts = OwnedSet<K, A>;

    fn look(&self) -> &Self {
        self
    }

    fn make(parts: OwnedSet<K, A>) -> Self {
        HashSetStore(SetRepr::Owned(parts))
    }

    fn from_look(look: &Self) -> Self {
        copy_map(look)
    }
}

impl<K, A> MapStore for HashSetStore<K, A>
where
    K: Store + Eq + Hash + Ord + Clone + 'static,
    A: Allocator + Clone + Default + 'static,
{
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
        Self::from_names_in(pairs.into_iter().map(|(k, _)| k), A::default())
    }

    /// All values are `None`, so names never conflict.
    fn from_pairs<I>(pairs: I) -> Result<Self, NotUnique>
    where
        I: IntoIterator<Item = (K, tag::None)>,
    {
        Ok(Self::from_unique_pairs(pairs))
    }
}

/// A known set: its names written out, sorted. It takes nothing from the allocator.
impl<K: 'static, A: Allocator, Kn: Known<Data = &'static [K]>> FromKnown<Kn>
    for HashSetStore<K, A>
{
    const VALUE: Self = HashSetStore(SetRepr::Static(Kn::DATA));
}

impl<K: Eq + Hash + Ord + fmt::Debug, V: fmt::Debug, A: Allocator> fmt::Debug
    for HashMapStore<K, V, A>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.entries()).finish()
    }
}

/// Two maps are the same when they have the same names, each with the same value.
impl<K: Eq + Hash + Ord, V: PartialEq, A: Allocator> PartialEq for HashMapStore<K, V, A> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.each_pair(|k, v| other.value(k) == Some(v))
    }
}

/// Two sets are the same when they have the same names.
impl<K: Eq + Hash + Ord, A: Allocator> PartialEq for HashSetStore<K, A> {
    fn eq(&self, other: &Self) -> bool {
        let n = |s: &Self| match &s.0 {
            SetRepr::Static(x) => x.len(),
            SetRepr::Owned(m) => m.len(),
        };
        let all = match &self.0 {
            SetRepr::Static(x) => x.iter().all(|k| other.contains(k)),
            SetRepr::Owned(m) => m.iter().all(|k| other.contains(k)),
        };
        n(self) == n(other) && all
    }
}
