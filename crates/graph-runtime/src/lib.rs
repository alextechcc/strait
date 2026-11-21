//! What generated graphs call at run time (spec section 16): persistent collections with
//! cached identities, sources, the template store, and the failure and trap types.

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

// ---------------------------------------------------------------- identities

/// A 128-bit FNV-1a hasher. Identities are hashes of at least 128 bits (spec 16.2).
pub struct Hasher128(u128);

impl Default for Hasher128 {
    fn default() -> Self {
        Hasher128(0x6c62272e07bb014262b821756295c58d)
    }
}

impl Hasher128 {
    pub fn finish128(&self) -> u128 {
        // a final avalanche so that structured inputs spread over all bits
        let mut x = self.0;
        x ^= x >> 67;
        x = x.wrapping_mul(0x9e3779b97f4a7c15f39cc0605cedc835);
        x ^= x >> 59;
        x
    }
}

impl Hasher for Hasher128 {
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= *b as u128;
            self.0 = self.0.wrapping_mul(0x0000000001000000000000000000013b);
        }
    }
    fn finish(&self) -> u64 {
        self.finish128() as u64
    }
}

/// The identity of any `Hash` value.
pub fn id_of<T: Hash + ?Sized>(v: &T) -> u128 {
    let mut h = Hasher128::default();
    v.hash(&mut h);
    h.finish128()
}

/// Combine two identities, order-dependently.
pub fn mix(a: u128, b: u128) -> u128 {
    let mut h = Hasher128::default();
    h.write(&a.to_le_bytes());
    h.write(&b.to_le_bytes());
    h.finish128()
}

// ---------------------------------------------------------------- the graph trait

/// What every generated graph type implements: a pure function from `Inputs` to `Outputs`,
/// kept up to date incrementally.
///
/// The two error types say what can go wrong, in the type. A graph whose input types are
/// guaranteed by their Rust types has `InputError = Infallible`, and one that contains no
/// `!` and no run-time recursion has `Trap = Infallible`; for those, the inherent `new` and
/// `settle` return their values directly, with no `Result` to unwrap.
pub trait Graph: Sized {
    /// One field per value port.
    type Inputs;
    /// One field per output, owned.
    type Outputs;
    /// A borrowed view of the outputs of the last settle.
    type Settled<'a>
    where
        Self: 'a;
    /// `Mismatch` if an input is tested at the door, otherwise `Infallible`.
    type InputError;
    /// `Trap` if settling can stop at a failure, otherwise `Infallible`.
    type Trap;

    fn try_new(inputs: Self::Inputs) -> Result<Self, Self::InputError>;
    /// One propagation: bring the outputs up to date with the current inputs.
    fn try_settle(&mut self) -> Result<Self::Settled<'_>, Self::Trap>;
    /// The outputs of the last successful settle, if any.
    fn last_settled(&self) -> Option<Self::Settled<'_>>;
    /// Would settling do any work?
    fn needs_settle(&self) -> bool;
    /// Settle, and return the outputs by value.
    fn outputs(&mut self) -> Result<Self::Outputs, Self::Trap>;
    /// The function this graph computes, applied once.
    fn eval(inputs: Self::Inputs) -> Result<Self::Outputs, GraphError<Self::InputError, Self::Trap>> {
        let mut g = Self::try_new(inputs).map_err(GraphError::Input)?;
        g.outputs().map_err(GraphError::Trap)
    }
}

/// Why a one-shot evaluation of a graph produced no outputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError<I, T> {
    Input(I),
    Trap(T),
}

// ---------------------------------------------------------------- failures and traps

/// A source position recorded by a test (spec 9.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Site {
    pub line: u32,
    pub column: u32,
}

/// A value was not a member of the type it was tested against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mismatch {
    pub site: Site,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "value is not a member of the type tested at {}:{}", self.site.line, self.site.column)
    }
}
impl std::error::Error for Mismatch {}

/// A key was not found by `get`; it carries the key (spec 9.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Missing<K = ()> {
    pub key: K,
}

/// `settle` stopped at `!` on a failure value (spec 16.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trap {
    /// The failure value, as text.
    pub failure: String,
}

impl fmt::Display for Trap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "trap: {}", self.failure)
    }
}
impl std::error::Error for Trap {}

/// The value of a source key: provided, or not yet (spec 15.4).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sourced<V> {
    Ready(V),
    Pending,
}

impl<V> Sourced<V> {
    pub fn ready(self) -> Option<V> {
        match self {
            Sourced::Ready(v) => Some(v),
            Sourced::Pending => None,
        }
    }
    pub fn is_pending(&self) -> bool {
        matches!(self, Sourced::Pending)
    }
}

pub fn float_to_int(x: f64, site: Site) -> Result<i64, Mismatch> {
    let t = x.trunc();
    if t.is_finite() && t >= -9223372036854775808.0 && t < 9223372036854775808.0 {
        Ok(t as i64)
    } else {
        Err(Mismatch { site })
    }
}

// ---------------------------------------------------------------- persistent vector

const BITS: u32 = 5;
const WIDTH: usize = 1 << BITS;

enum Kids<T> {
    Leaf(Vec<T>),
    Branch(Vec<Arc<VNode<T>>>),
}

struct VNode<T> {
    kids: Kids<T>,
    id: OnceLock<u128>,
}

impl<T: Clone> Clone for VNode<T> {
    fn clone(&self) -> Self {
        VNode {
            kids: match &self.kids {
                Kids::Leaf(v) => Kids::Leaf(v.clone()),
                Kids::Branch(v) => Kids::Branch(v.clone()),
            },
            id: OnceLock::new(),
        }
    }
}

/// A persistent vector: a 32-way tree indexed by position. A changed version shares every
/// untouched subtree with the original, and each node caches its identity.
pub struct Vector<T> {
    root: Option<Arc<VNode<T>>>,
    len: usize,
    /// Levels of branches above the leaves.
    depth: u32,
}

impl<T> Clone for Vector<T> {
    fn clone(&self) -> Self {
        Vector { root: self.root.clone(), len: self.len, depth: self.depth }
    }
}

impl<T> Default for Vector<T> {
    fn default() -> Self {
        Vector { root: None, len: 0, depth: 0 }
    }
}

impl<T> Vector<T> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn get(&self, i: usize) -> Option<&T> {
        if i >= self.len {
            return None;
        }
        let mut node = self.root.as_ref()?;
        let mut level = self.depth;
        loop {
            match &node.kids {
                Kids::Leaf(v) => return v.get(i & (WIDTH - 1)),
                Kids::Branch(v) => {
                    node = &v[(i >> (level * BITS)) & (WIDTH - 1)];
                    level -= 1;
                }
            }
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        (0..self.len).map(move |i| self.get(i).unwrap())
    }
    /// The identity of the vector, given the identity of an element. Unchanged subtrees
    /// are not visited again.
    pub fn ident(&self, f: &dyn Fn(&T) -> u128) -> u128 {
        fn go<T>(n: &VNode<T>, f: &dyn Fn(&T) -> u128) -> u128 {
            *n.id.get_or_init(|| match &n.kids {
                Kids::Leaf(v) => v.iter().fold(1, |acc, x| mix(acc, f(x))),
                Kids::Branch(v) => v.iter().fold(2, |acc, x| mix(acc, go(x, f))),
            })
        }
        mix(self.len as u128, self.root.as_ref().map(|r| go(r, f)).unwrap_or(0))
    }
}

impl<T: Clone> Vector<T> {
    /// The vector with `x` at position `len`. Updates in place where this holds the only
    /// reference to a node (spec 16.5).
    pub fn push(&self, x: T) -> Self {
        let mut out = self.clone();
        out.push_mut(x);
        out
    }
    fn push_mut(&mut self, x: T) {
        let i = self.len;
        let capacity = WIDTH << (self.depth * BITS);
        match self.root.take() {
            None => {
                self.root = Some(Arc::new(VNode { kids: Kids::Leaf(vec![x]), id: OnceLock::new() }));
            }
            Some(root) if i == capacity => {
                let mut path = Arc::new(VNode { kids: Kids::Leaf(vec![x]), id: OnceLock::new() });
                for _ in 0..self.depth {
                    path = Arc::new(VNode { kids: Kids::Branch(vec![path]), id: OnceLock::new() });
                }
                self.root = Some(Arc::new(VNode { kids: Kids::Branch(vec![root, path]), id: OnceLock::new() }));
                self.depth += 1;
            }
            Some(mut root) => {
                let mut node = Arc::make_mut(&mut root);
                let mut level = self.depth;
                loop {
                    node.id = OnceLock::new();
                    match &mut node.kids {
                        Kids::Leaf(v) => {
                            v.push(x);
                            break;
                        }
                        Kids::Branch(v) => {
                            let idx = (i >> (level * BITS)) & (WIDTH - 1);
                            if idx == v.len() {
                                let mut path = Arc::new(VNode { kids: Kids::Leaf(vec![x]), id: OnceLock::new() });
                                for _ in 1..level {
                                    path = Arc::new(VNode { kids: Kids::Branch(vec![path]), id: OnceLock::new() });
                                }
                                v.push(path);
                                break;
                            }
                            node = Arc::make_mut(&mut v[idx]);
                            level -= 1;
                        }
                    }
                }
                self.root = Some(root);
            }
        }
        self.len += 1;
    }
    /// The vector with position `i` replaced.
    pub fn set(&self, i: usize, x: T) -> Self {
        assert!(i < self.len, "position out of range");
        let mut out = self.clone();
        let mut root = out.root.take().unwrap();
        let mut node = Arc::make_mut(&mut root);
        let mut level = out.depth;
        loop {
            node.id = OnceLock::new();
            match &mut node.kids {
                Kids::Leaf(v) => {
                    v[i & (WIDTH - 1)] = x;
                    break;
                }
                Kids::Branch(v) => {
                    node = Arc::make_mut(&mut v[(i >> (level * BITS)) & (WIDTH - 1)]);
                    level -= 1;
                }
            }
        }
        out.root = Some(root);
        out
    }
    pub fn concat(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for x in other.iter() {
            out.push_mut(x.clone());
        }
        out
    }
    /// Positions `i` up to but not including `j`.
    pub fn slice(&self, i: usize, j: usize) -> Self {
        self.iter().skip(i).take(j.saturating_sub(i)).cloned().collect()
    }
    pub fn to_vec(&self) -> Vec<T> {
        self.iter().cloned().collect()
    }
}

impl<T: Clone> FromIterator<T> for Vector<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut out = Vector::new();
        for x in iter {
            out.push_mut(x);
        }
        out
    }
}
impl<T: Clone> From<Vec<T>> for Vector<T> {
    fn from(v: Vec<T>) -> Self {
        v.into_iter().collect()
    }
}
impl<T: Clone> From<&[T]> for Vector<T> {
    fn from(v: &[T]) -> Self {
        v.iter().cloned().collect()
    }
}
impl<T: PartialEq> PartialEq for Vector<T> {
    fn eq(&self, o: &Self) -> bool {
        self.len == o.len && self.iter().zip(o.iter()).all(|(a, b)| a == b)
    }
}
impl<T: Eq> Eq for Vector<T> {}
impl<T: Hash> Hash for Vector<T> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.len.hash(h);
        self.iter().for_each(|x| x.hash(h));
    }
}
impl<T: fmt::Debug> fmt::Debug for Vector<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

// ---------------------------------------------------------------- persistent map

struct MNode<K, V> {
    key: K,
    val: V,
    pri: u64,
    left: Link<K, V>,
    right: Link<K, V>,
    size: usize,
    id: OnceLock<u128>,
}
type Link<K, V> = Option<Arc<MNode<K, V>>>;

fn size<K, V>(l: &Link<K, V>) -> usize {
    l.as_ref().map(|n| n.size).unwrap_or(0)
}

fn node<K, V>(key: K, val: V, pri: u64, left: Link<K, V>, right: Link<K, V>) -> Link<K, V> {
    let size = 1 + size(&left) + size(&right);
    Some(Arc::new(MNode { key, val, pri, left, right, size, id: OnceLock::new() }))
}

/// A persistent map ordered by key. It is a treap whose priorities come from the keys,
/// so its shape, and therefore its identity, does not depend on how it was built.
pub struct Map<K, V> {
    root: Link<K, V>,
}

impl<K, V> Clone for Map<K, V> {
    fn clone(&self) -> Self {
        Map { root: self.root.clone() }
    }
}
impl<K, V> Default for Map<K, V> {
    fn default() -> Self {
        Map { root: None }
    }
}

impl<K: Ord + Hash + Clone, V: Clone> Map<K, V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        size(&self.root)
    }
    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }
    pub fn get(&self, k: &K) -> Option<&V> {
        let mut cur = &self.root;
        while let Some(n) = cur {
            match k.cmp(&n.key) {
                std::cmp::Ordering::Less => cur = &n.left,
                std::cmp::Ordering::Greater => cur = &n.right,
                std::cmp::Ordering::Equal => return Some(&n.val),
            }
        }
        None
    }
    pub fn contains_key(&self, k: &K) -> bool {
        self.get(k).is_some()
    }
    /// Split into keys below `k`, the entry at `k`, and keys above.
    fn split(l: &Link<K, V>, k: &K) -> (Link<K, V>, Option<V>, Link<K, V>) {
        match l {
            None => (None, None, None),
            Some(n) => match k.cmp(&n.key) {
                std::cmp::Ordering::Equal => (n.left.clone(), Some(n.val.clone()), n.right.clone()),
                std::cmp::Ordering::Less => {
                    let (a, m, b) = Self::split(&n.left, k);
                    (a, m, node(n.key.clone(), n.val.clone(), n.pri, b, n.right.clone()))
                }
                std::cmp::Ordering::Greater => {
                    let (a, m, b) = Self::split(&n.right, k);
                    (node(n.key.clone(), n.val.clone(), n.pri, n.left.clone(), a), m, b)
                }
            },
        }
    }
    fn merge(a: Link<K, V>, b: Link<K, V>) -> Link<K, V> {
        match (a, b) {
            (None, x) | (x, None) => x,
            (Some(x), Some(y)) => {
                if x.pri >= y.pri {
                    node(x.key.clone(), x.val.clone(), x.pri, x.left.clone(), Self::merge(x.right.clone(), Some(y)))
                } else {
                    node(y.key.clone(), y.val.clone(), y.pri, Self::merge(Some(x), y.left.clone()), y.right.clone())
                }
            }
        }
    }
    /// The map with `k` leading to `v`.
    pub fn insert(&self, k: K, v: V) -> Self {
        let (a, _, b) = Self::split(&self.root, &k);
        let pri = id_of(&k) as u64;
        let mid = node(k, v, pri, None, None);
        Map { root: Self::merge(Self::merge(a, mid), b) }
    }
    /// The map without `k`.
    pub fn remove(&self, k: &K) -> Self {
        let (a, _, b) = Self::split(&self.root, k);
        Map { root: Self::merge(a, b) }
    }
    /// Entries in key order (spec 5.7).
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> + '_ {
        let mut stack: Vec<&MNode<K, V>> = Vec::new();
        let mut cur = self.root.as_deref();
        std::iter::from_fn(move || {
            while let Some(n) = cur {
                stack.push(n);
                cur = n.left.as_deref();
            }
            let n = stack.pop()?;
            cur = n.right.as_deref();
            Some((&n.key, &n.val))
        })
    }
    pub fn keys(&self) -> Vector<K> {
        self.iter().map(|e| e.0.clone()).collect()
    }
    pub fn values(&self) -> Vector<V> {
        self.iter().map(|e| e.1.clone()).collect()
    }
    pub fn ident(&self, fk: &dyn Fn(&K) -> u128, fv: &dyn Fn(&V) -> u128) -> u128 {
        fn go<K, V>(l: &Link<K, V>, fk: &dyn Fn(&K) -> u128, fv: &dyn Fn(&V) -> u128) -> u128 {
            match l {
                None => 3,
                Some(n) => *n.id.get_or_init(|| mix(mix(go(&n.left, fk, fv), mix(fk(&n.key), fv(&n.val))), go(&n.right, fk, fv))),
            }
        }
        go(&self.root, fk, fv)
    }
}

impl<K: Ord + Hash + Clone, V: Clone> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        iter.into_iter().fold(Map::new(), |m, (k, v)| m.insert(k, v))
    }
}
impl<K: Ord + Hash + Clone, V: Clone> From<BTreeMap<K, V>> for Map<K, V> {
    fn from(m: BTreeMap<K, V>) -> Self {
        m.into_iter().collect()
    }
}
impl<K: Ord + Hash + Clone, V: Clone> From<HashMap<K, V>> for Map<K, V> {
    fn from(m: HashMap<K, V>) -> Self {
        m.into_iter().collect()
    }
}
impl<K: Ord + Hash + Clone, V: Clone + PartialEq> PartialEq for Map<K, V> {
    fn eq(&self, o: &Self) -> bool {
        self.len() == o.len() && self.iter().zip(o.iter()).all(|(a, b)| a == b)
    }
}
impl<K: Ord + Hash + Clone + fmt::Debug, V: Clone + fmt::Debug> fmt::Debug for Map<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

// ---------------------------------------------------------------- sources

/// The host side of a source port: what was provided, and what changed since the last settle.
pub struct SourcePort<K, V> {
    entries: HashMap<K, V>,
    dirty: Vec<K>,
    demands: Vec<K>,
    /// Keys read by template instances since the log was last taken.
    log: std::cell::RefCell<Vec<K>>,
}

impl<K: Hash + Eq + Clone, V: Clone> Default for SourcePort<K, V> {
    fn default() -> Self {
        SourcePort { entries: HashMap::new(), dirty: Vec::new(), demands: Vec::new(), log: Default::default() }
    }
}

impl<K: Hash + Eq + Clone, V: Clone> SourcePort<K, V> {
    pub fn provide(&mut self, k: K, v: V, same: impl Fn(&V, &V) -> bool) {
        if self.entries.get(&k).is_some_and(|old| same(old, &v)) {
            return;
        }
        self.entries.insert(k.clone(), v);
        self.dirty.push(k);
    }
    pub fn retract(&mut self, k: &K) {
        if self.entries.remove(k).is_some() {
            self.dirty.push(k.clone());
        }
    }
    pub fn get(&self, k: &K) -> Sourced<V> {
        match self.entries.get(k) {
            Some(v) => Sourced::Ready(v.clone()),
            None => Sourced::Pending,
        }
    }
    pub fn is_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }
    /// Record a key read from inside a template instance.
    pub fn note(&self, k: &K) {
        self.log.borrow_mut().push(k.clone());
    }
    pub fn log_len(&self) -> usize {
        self.log.borrow().len()
    }
    /// The keys noted since the log had the given length.
    pub fn log_since(&self, mark: usize) -> Vec<K> {
        self.log.borrow()[mark..].to_vec()
    }
    pub fn take_log(&self) -> Vec<K> {
        std::mem::take(&mut *self.log.borrow_mut())
    }
    pub fn dirty_contains(&self, k: &K) -> bool {
        self.dirty.contains(k)
    }
    pub fn clear_dirty(&mut self) {
        self.dirty.clear();
    }
    pub fn set_demands(&mut self, d: Vec<K>) {
        self.demands = d;
    }
    pub fn demands(&self) -> impl Iterator<Item = &K> + '_ {
        self.demands.iter()
    }
}

// ---------------------------------------------------------------- the store

/// Instances of templates, keyed by template and argument identities (spec 16.4).
/// When full, the least recently used entries are dropped; that never changes a result.
pub struct Store {
    entries: HashMap<u128, (Box<dyn Any + Send>, u64)>,
    in_progress: Vec<u128>,
    capacity: usize,
    clock: u64,
    /// Number of template bodies evaluated; for tests and tuning.
    pub evaluations: u64,
}

impl Store {
    pub fn new(capacity: usize) -> Self {
        Store { entries: HashMap::new(), in_progress: Vec::new(), capacity: capacity.max(1), clock: 0, evaluations: 0 }
    }
    pub fn get<T: Clone + 'static>(&mut self, key: u128) -> Option<T> {
        self.clock += 1;
        let clock = self.clock;
        let e = self.entries.get_mut(&key)?;
        e.1 = clock;
        e.0.downcast_ref::<T>().cloned()
    }
    pub fn put<T: Clone + Send + 'static>(&mut self, key: u128, v: T) {
        if self.entries.len() >= self.capacity {
            // drop the least recently used eighth
            let mut ages: Vec<u64> = self.entries.values().map(|e| e.1).collect();
            ages.sort_unstable();
            let cut = ages[ages.len() / 8];
            self.entries.retain(|_, e| e.1 > cut);
        }
        self.clock += 1;
        self.entries.insert(key, (Box::new(v), self.clock));
    }
    /// Mark an instance as being evaluated; `false` if it already is (a recursion that
    /// would not terminate).
    pub fn enter(&mut self, key: u128) -> bool {
        if self.in_progress.contains(&key) {
            return false;
        }
        self.in_progress.push(key);
        self.evaluations += 1;
        true
    }
    pub fn leave(&mut self, key: u128) {
        self.in_progress.retain(|k| *k != key);
    }
    /// Forget instances left in progress by a trap or a panic.
    pub fn reset_progress(&mut self) {
        self.in_progress.clear();
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub const DEFAULT_STORE_CAPACITY: usize = 65_536;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_persistent_and_identity() {
        let id = |x: &u32| *x as u128;
        let a: Vector<u32> = (0..5000).collect();
        assert_eq!(a.len(), 5000);
        assert!(a.iter().copied().eq(0..5000));
        let b = a.push(5000);
        assert_eq!(a.len(), 5000);
        assert_eq!(b.get(5000), Some(&5000));
        let c: Vector<u32> = (0..5001).collect();
        assert_eq!(b.ident(&id), c.ident(&id));
        assert_ne!(a.ident(&id), b.ident(&id));
        let d = c.set(17, 99);
        assert_eq!(c.get(17), Some(&17));
        assert_eq!(d.get(17), Some(&99));
        assert_ne!(c.ident(&id), d.ident(&id));
        assert_eq!(d.set(17, 17).ident(&id), c.ident(&id));
    }

    #[test]
    fn map_identity_is_history_independent() {
        let idk = |x: &u32| *x as u128;
        let a: Map<u32, u32> = (0..500).map(|i| (i, i * 2)).collect();
        let b: Map<u32, u32> = (0..500).rev().map(|i| (i, i * 2)).collect();
        assert_eq!(a.ident(&idk, &idk), b.ident(&idk, &idk));
        assert!(a.iter().map(|e| *e.0).eq(0..500));
        let c = a.insert(7, 0);
        assert_eq!(a.get(&7), Some(&14));
        assert_eq!(c.get(&7), Some(&0));
        assert_ne!(a.ident(&idk, &idk), c.ident(&idk, &idk));
        assert_eq!(c.remove(&7).len(), 499);
        assert_eq!(c.insert(7, 14).ident(&idk, &idk), a.ident(&idk, &idk));
    }
}

/// The text functions of the prelude. The compiler calls these same functions when the
/// inputs are known, so a result does not depend on when it was computed.
pub mod text {
    /// The position, counted in characters, of the first occurrence of `part`.
    pub fn find(s: &str, part: &str) -> Option<i64> {
        s.find(part).map(|b| s[..b].chars().count() as i64)
    }
    /// The characters at positions `from` up to, not including, `to`; positions past the
    /// end are cut off.
    pub fn substring(s: &str, from: usize, to: usize) -> String {
        s.chars().skip(from).take(to.saturating_sub(from)).collect()
    }
    /// The pieces between occurrences of `sep`; an empty `sep` gives the characters.
    pub fn split(s: &str, sep: &str) -> Vec<String> {
        if sep.is_empty() {
            return chars(s);
        }
        s.split(sep).map(str::to_string).collect()
    }
    /// Whether the whole text matches the regex (Rust's `regex` syntax). Each pattern is
    /// compiled once per thread.
    pub fn matches(s: &str, pattern: &str) -> bool {
        thread_local! {
            static CACHE: std::cell::RefCell<std::collections::HashMap<String, regex::Regex>> =
                std::cell::RefCell::new(std::collections::HashMap::new());
        }
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            let re = c.entry(pattern.to_string()).or_insert_with(|| {
                regex::Regex::new(&format!("^(?:{pattern})$")).expect("a regex checked when compiling")
            });
            re.is_match(s)
        })
    }
    pub fn chars(s: &str) -> Vec<String> {
        s.chars().map(String::from).collect()
    }
    pub fn join<'a>(parts: impl Iterator<Item = &'a String>, sep: &str) -> String {
        parts.map(String::as_str).collect::<Vec<_>>().join(sep)
    }
    pub fn parse_int(s: &str) -> Option<i64> {
        s.parse().ok()
    }
    pub fn parse_float(s: &str) -> Option<f64> {
        s.parse().ok()
    }
}
