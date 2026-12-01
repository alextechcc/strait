//! What the Rust `graph!` writes uses as it runs: persistent collections with cached
//! identities, the memo of template instances, and the input and trap errors; and what
//! every library with a Rust side shares ([`host`]: paths through ids and `Listen`).

pub mod host;

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

// ---------------------------------------------------------------- identities

/// A 128-bit FNV-1a hasher. Identities are hashes of at least 128 bits.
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

/// What every struct Rust runs implements (book, "Structs Rust runs"): made from its
/// `Inputs`, it gives its `Outputs`, each worked out when it is read.
///
/// The two error types say what can go wrong, in the type. A struct with no condition over
/// its inputs (a set narrower than its Rust type is the input's own type) has
/// `InputError = Infallible`, and one with no run-time recursion has `Trap = Infallible`;
/// for those, the inherent `new` returns the struct directly.
pub trait Graph: Sized {
    /// One field for each input.
    type Inputs;
    /// One field per output, owned.
    type Outputs;
    /// `Refusal` if the struct has conditions over its inputs, otherwise `Infallible`.
    type InputError;
    /// `Trap` if working an output out can stop at a failure, otherwise `Infallible`.
    type Trap;

    fn try_new(inputs: Self::Inputs) -> Result<Self, Self::InputError>;
    /// Every output, by value (each worked out if it is not yet).
    fn outputs(&mut self) -> Result<Self::Outputs, Self::Trap>;
    /// Each step the struct keeps in a cell, by name, with whether the cell holds its value
    /// now. Only looks at the cells: no getter runs, and nothing is paid for it unless it is
    /// asked. A struct with no cell (each output a few operations, worked out where it is
    /// read) has none.
    fn cells(&self, each: &mut dyn FnMut(&'static str, bool)) {
        let _ = each;
    }
    /// The outputs for these inputs, worked out once.
    fn eval(
        inputs: Self::Inputs,
    ) -> Result<Self::Outputs, GraphError<Self::InputError, Self::Trap>> {
        let mut g = Self::try_new(inputs).map_err(GraphError::Input)?;
        g.outputs().map_err(GraphError::Trap)
    }
}

/// Reads `g` with `read`, and says which of its cells `read` worked out: those empty before
/// and holding a value after, in the order the struct keeps them. What a runner reports as a
/// run's work (a cell kept from an earlier read, and not forgotten by `update`, is not
/// listed).
pub fn worked_out<G: Graph, R>(g: &mut G, read: impl FnOnce(&mut G) -> R) -> (R, Vec<&'static str>) {
    let mut empty = Vec::new();
    g.cells(&mut |name, full| {
        if !full {
            empty.push(name);
        }
    });
    let r = read(g);
    let mut ran = Vec::new();
    if !empty.is_empty() {
        g.cells(&mut |name, full| {
            if full && empty.contains(&name) {
                ran.push(name);
            }
        });
    }
    (r, ran)
}

/// Why a one-shot evaluation of a graph produced no outputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError<I, T> {
    Input(I),
    Trap(T),
}

impl<I: fmt::Display, T: fmt::Display> fmt::Display for GraphError<I, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphError::Input(e) => e.fmt(f),
            GraphError::Trap(t) => t.fmt(f),
        }
    }
}
impl<I: fmt::Debug + fmt::Display, T: fmt::Debug + fmt::Display> std::error::Error for GraphError<I, T> {}

// ---------------------------------------------------------------- failures and traps

/// Where in the program the statement a test comes from is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Site {
    pub line: u32,
    pub column: u32,
}

/// A value refused: by a set's own type (`Count::new(1000)`: not in `Count`), or by a struct
/// Rust runs, whose conditions over its inputs do not hold for the inputs given (`lo <= hi`,
/// or a field such as `small: Int8: n` that would have no value). It names the set or the
/// struct, the inputs the failing test reads (none for a set's own type), why, and where
/// the test is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Refusal {
    /// The set (`Count`) or the struct (`Span`) that refuses.
    pub set: &'static str,
    /// The inputs the failing test reads (`lo, hi`), or `""` for a set's own type.
    pub inputs: &'static str,
    /// Why, as the program says it: `` `lo <= hi: true` does not hold ``.
    pub reason: &'static str,
    /// Where the test is written.
    pub site: Site,
}

impl Refusal {
    /// The refusal of a test written at this line and column of the program.
    pub const fn new(
        set: &'static str,
        inputs: &'static str,
        reason: &'static str,
        line: u32,
        column: u32,
    ) -> Refusal {
        Refusal {
            set,
            inputs,
            reason,
            site: Site { line, column },
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.inputs.is_empty() {
            write!(f, "not in `{}`: {}", self.set, self.reason)?;
        } else {
            write!(f, "`{}` refuses `{}`: {}", self.set, self.inputs, self.reason)?;
        }
        write!(f, " (line {}, column {})", self.site.line, self.site.column)
    }
}
impl std::error::Error for Refusal {}

/// How many events one event handed to a program on events may cause before `handle` stops
/// (the evaluator's runtime has the same): `App::set_limit` changes it.
pub const EVENT_LIMIT: usize = 500;

/// One event handed in caused more events than the limit: a cascade that does not end (an
/// event that answers itself, or two things that answer each other), a bug in the program
/// rather than an event a program handles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cascade {
    /// The event handed in, as Rust shows it.
    pub event: String,
    /// The limit it went past.
    pub limit: usize,
}

impl fmt::Display for Cascade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the event handed in as `{}` caused more than {} events: a cascade that does not end",
            self.event, self.limit
        )
    }
}
impl std::error::Error for Cascade {}

/// Why `handle` gave no answer, for a program that can both have a value with none and a
/// cascade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Refused(Refusal),
    Cascade(Cascade),
}

impl From<Refusal> for Stop {
    fn from(r: Refusal) -> Stop {
        Stop::Refused(r)
    }
}
impl From<Cascade> for Stop {
    fn from(c: Cascade) -> Stop {
        Stop::Cascade(c)
    }
}
impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stop::Refused(r) => r.fmt(f),
            Stop::Cascade(c) => c.fmt(f),
        }
    }
}
impl std::error::Error for Stop {}

/// `settle` stopped: a value demanded its own result.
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
        Vector {
            root: self.root.clone(),
            len: self.len,
            depth: self.depth,
        }
    }
}

impl<T> Default for Vector<T> {
    fn default() -> Self {
        Vector {
            root: None,
            len: 0,
            depth: 0,
        }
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
    /// Whether a member is equal to `x`, as a slice's `contains` answers.
    pub fn contains(&self, x: &T) -> bool
    where
        T: PartialEq,
    {
        self.iter().any(|m| m == x)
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
        mix(
            self.len as u128,
            self.root.as_ref().map(|r| go(r, f)).unwrap_or(0),
        )
    }
}

impl<T: Clone> Vector<T> {
    /// The vector with `x` at position `len`. Updates in place where this holds the only
    /// reference to a node.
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
                self.root = Some(Arc::new(VNode {
                    kids: Kids::Leaf(vec![x]),
                    id: OnceLock::new(),
                }));
            }
            Some(root) if i == capacity => {
                let mut path = Arc::new(VNode {
                    kids: Kids::Leaf(vec![x]),
                    id: OnceLock::new(),
                });
                for _ in 0..self.depth {
                    path = Arc::new(VNode {
                        kids: Kids::Branch(vec![path]),
                        id: OnceLock::new(),
                    });
                }
                self.root = Some(Arc::new(VNode {
                    kids: Kids::Branch(vec![root, path]),
                    id: OnceLock::new(),
                }));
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
                                let mut path = Arc::new(VNode {
                                    kids: Kids::Leaf(vec![x]),
                                    id: OnceLock::new(),
                                });
                                for _ in 1..level {
                                    path = Arc::new(VNode {
                                        kids: Kids::Branch(vec![path]),
                                        id: OnceLock::new(),
                                    });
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
    pub fn concat(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for x in other.iter() {
            out.push_mut(x.clone());
        }
        out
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
    Some(Arc::new(MNode {
        key,
        val,
        pri,
        left,
        right,
        size,
        id: OnceLock::new(),
    }))
}

/// A persistent map ordered by key. It is a treap whose priorities come from the keys,
/// so its shape, and therefore its identity, does not depend on how it was built.
pub struct Map<K, V> {
    root: Link<K, V>,
}

impl<K, V> Clone for Map<K, V> {
    fn clone(&self) -> Self {
        Map {
            root: self.root.clone(),
        }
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
    /// The value at `k`, looked up by anything the keys borrow as (`&str` for `String`).
    pub fn get<Q: ?Sized + Ord>(&self, k: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        let mut cur = &self.root;
        while let Some(n) = cur {
            match k.cmp(std::borrow::Borrow::borrow(&n.key)) {
                std::cmp::Ordering::Less => cur = &n.left,
                std::cmp::Ordering::Greater => cur = &n.right,
                std::cmp::Ordering::Equal => return Some(&n.val),
            }
        }
        None
    }
    pub fn contains_key<Q: ?Sized + Ord>(&self, k: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
    {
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
                    (
                        a,
                        m,
                        node(n.key.clone(), n.val.clone(), n.pri, b, n.right.clone()),
                    )
                }
                std::cmp::Ordering::Greater => {
                    let (a, m, b) = Self::split(&n.right, k);
                    (
                        node(n.key.clone(), n.val.clone(), n.pri, n.left.clone(), a),
                        m,
                        b,
                    )
                }
            },
        }
    }
    fn merge(a: Link<K, V>, b: Link<K, V>) -> Link<K, V> {
        match (a, b) {
            (None, x) | (x, None) => x,
            (Some(x), Some(y)) => {
                if x.pri >= y.pri {
                    node(
                        x.key.clone(),
                        x.val.clone(),
                        x.pri,
                        x.left.clone(),
                        Self::merge(x.right.clone(), Some(y)),
                    )
                } else {
                    node(
                        y.key.clone(),
                        y.val.clone(),
                        y.pri,
                        Self::merge(Some(x), y.left.clone()),
                        y.right.clone(),
                    )
                }
            }
        }
    }
    /// The map with `k` leading to `v`.
    pub fn insert(&self, k: K, v: V) -> Self {
        let (a, _, b) = Self::split(&self.root, &k);
        let pri = id_of(&k) as u64;
        let mid = node(k, v, pri, None, None);
        Map {
            root: Self::merge(Self::merge(a, mid), b),
        }
    }
    /// Entries in key order.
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
    pub fn ident(&self, fk: &dyn Fn(&K) -> u128, fv: &dyn Fn(&V) -> u128) -> u128 {
        fn go<K, V>(l: &Link<K, V>, fk: &dyn Fn(&K) -> u128, fv: &dyn Fn(&V) -> u128) -> u128 {
            match l {
                None => 3,
                Some(n) => *n.id.get_or_init(|| {
                    mix(
                        mix(go(&n.left, fk, fv), mix(fk(&n.key), fv(&n.val))),
                        go(&n.right, fk, fv),
                    )
                }),
            }
        }
        go(&self.root, fk, fv)
    }
}

impl<K: Ord + Hash + Clone, V: Clone> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        iter.into_iter()
            .fold(Map::new(), |m, (k, v)| m.insert(k, v))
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

// ---------------------------------------------------------------- the memo of templates

/// Instances of templates, keyed by template and argument identities.
/// When full, the least recently used entries are dropped; that never changes a result.
pub struct TemplateMemo {
    entries: HashMap<u128, (Box<dyn Any + Send>, u64)>,
    in_progress: Vec<u128>,
    capacity: usize,
    clock: u64,
    /// Number of template bodies evaluated; for tests and tuning.
    pub evaluations: u64,
}

impl TemplateMemo {
    pub fn new(capacity: usize) -> Self {
        TemplateMemo {
            entries: HashMap::new(),
            in_progress: Vec::new(),
            capacity: capacity.max(1),
            clock: 0,
            evaluations: 0,
        }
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

pub const DEFAULT_MEMO_CAPACITY: usize = 65_536;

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
        assert_eq!(c.insert(7, 14).ident(&idk, &idk), a.ident(&idk, &idk));
    }
}

/// What the library does with texts as the program runs (book section 10). The compiler's
/// own tests compare its reading of known texts with these.
pub mod text {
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
                regex::Regex::new(&format!("^(?:{pattern})$"))
                    .expect("a regex checked when compiling")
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
}

/// The `Graph` impl of a struct Rust runs, in one line: its name, its inputs and outputs, the
/// error type of `new` and whether the inherent `new` returns a `Result` already (`result`)
/// or the struct (`ok`). A struct that may trap is settled before its outputs are read
/// (`settle`: its view, the trap type and whether `settle` returns a `Result`). A struct
/// that keeps steps in cells names them last (`cells [sensor, smooth]`), for
/// [`Graph::cells`].
#[macro_export]
macro_rules! impl_graph {
    (@new ok, $g:ident, $i:expr) => { ::core::result::Result::Ok($g::new($i)) };
    (@new result, $g:ident, $i:expr) => { $g::new($i) };
    (@settle ok, $s:expr) => { ::core::result::Result::Ok($s.settle()) };
    (@settle result, $s:expr) => { $s.settle() };
    ($g:ident, $i:ident, $o:ident, $ie:ty, $new:ident) => {
        impl $crate::Graph for $g {
            type Inputs = $i;
            type Outputs = $o;
            type InputError = $ie;
            type Trap = ::core::convert::Infallible;
            fn try_new(inputs: $i) -> ::core::result::Result<Self, $ie> {
                $crate::impl_graph!(@new $new, $g, inputs)
            }
            fn outputs(&mut self) -> ::core::result::Result<$o, ::core::convert::Infallible> {
                ::core::result::Result::Ok(self.to_outputs())
            }
        }
    };
    ($g:ident, $i:ident, $o:ident, $ie:ty, $new:ident, cells [$($c:ident),+ $(,)?]) => {
        impl $crate::Graph for $g {
            type Inputs = $i;
            type Outputs = $o;
            type InputError = $ie;
            type Trap = ::core::convert::Infallible;
            fn try_new(inputs: $i) -> ::core::result::Result<Self, $ie> {
                $crate::impl_graph!(@new $new, $g, inputs)
            }
            fn outputs(&mut self) -> ::core::result::Result<$o, ::core::convert::Infallible> {
                ::core::result::Result::Ok(self.to_outputs())
            }
            fn cells(&self, each: &mut dyn FnMut(&'static str, bool)) {
                $(each(::core::stringify!($c), self.$c.get().is_some());)+
            }
        }
    };
    // a struct written demand-driven whose outputs may need themselves (`to_outputs` is a
    // `Result`: an answer asked for while it is being worked out has no value)
    ($g:ident, $i:ident, $o:ident, $ie:ty, $new:ident, trap $te:ty $(, cells [$($c:ident),+ $(,)?])?) => {
        impl $crate::Graph for $g {
            type Inputs = $i;
            type Outputs = $o;
            type InputError = $ie;
            type Trap = $te;
            fn try_new(inputs: $i) -> ::core::result::Result<Self, $ie> {
                $crate::impl_graph!(@new $new, $g, inputs)
            }
            fn outputs(&mut self) -> ::core::result::Result<$o, $te> {
                self.to_outputs()
            }
            $(
                fn cells(&self, each: &mut dyn FnMut(&'static str, bool)) {
                    $(each(::core::stringify!($c), self.$c.get().is_some());)+
                }
            )?
        }
    };
    ($g:ident, $i:ident, $o:ident, $ie:ty, $new:ident, settle $te:ty, $settle:ident) => {
        impl $crate::Graph for $g {
            type Inputs = $i;
            type Outputs = $o;
            type InputError = $ie;
            type Trap = $te;
            fn try_new(inputs: $i) -> ::core::result::Result<Self, $ie> {
                $crate::impl_graph!(@new $new, $g, inputs)
            }
            fn outputs(&mut self) -> ::core::result::Result<$o, $te> {
                $crate::impl_graph!(@settle $settle, self).map(|s| s.to_outputs())
            }
        }
    };
}
