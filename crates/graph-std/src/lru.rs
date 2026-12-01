//! A table of the answers a definition has worked out for many givens, keeping the `capacity`
//! most recently used (book: "How a definition is made: `build`", `memoize: LRU: { capacity
//! }`; OPEN_QUESTIONS 114).
//!
//! Generated code keeps the answers of a definition that asks for its own answers as the
//! program runs (`fib: { n, value: … }` asking for `n - 1` and `n - 2`) in one of these when
//! the definition says `LRU`, keyed by its givens. Which answers are kept changes only what the
//! program costs, never what a value is: an answer forgotten is worked out again.
//!
//! The usual table: a map from each key to its slot, and the slots linked from the most to
//! the least recently used, so that reading, adding and forgetting are each a few steps.

use std::collections::HashMap;
use std::hash::Hash;

/// No slot (the end of the list of slots).
const NONE: usize = usize::MAX;

#[derive(Clone, Debug)]
struct Slot<K, V> {
    key: K,
    value: V,
    /// The slot used just more recently, or `NONE`.
    newer: usize,
    /// The slot used just less recently, or `NONE`.
    older: usize,
}

/// A map that keeps at most `capacity` entries, forgetting the least recently used (read or
/// added) when a new one comes.
#[derive(Clone, Debug)]
pub struct Lru<K, V> {
    at: HashMap<K, usize>,
    slots: Vec<Slot<K, V>>,
    /// The most recently used slot, or `NONE`.
    newest: usize,
    /// The least recently used slot, or `NONE`.
    oldest: usize,
    capacity: usize,
}

impl<K: Hash + Eq + Clone, V> Lru<K, V> {
    /// An empty table that keeps at most `capacity` entries (at least one).
    pub fn new(capacity: usize) -> Self {
        Lru { at: HashMap::new(), slots: Vec::new(), newest: NONE, oldest: NONE, capacity: capacity.max(1) }
    }

    /// How many entries it keeps at most.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// How many entries it keeps now.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether it keeps none.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Whether it keeps `key` (without counting as a use).
    pub fn contains_key(&self, key: &K) -> bool {
        self.at.contains_key(key)
    }

    /// The value kept for `key`, which becomes the most recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let i = *self.at.get(key)?;
        self.to_front(i);
        Some(&self.slots[i].value)
    }

    /// Keeps `value` for `key`, the most recently used; when the table is full and `key` is
    /// new, the least recently used entry is forgotten first.
    pub fn insert(&mut self, key: K, value: V) {
        if let Some(&i) = self.at.get(&key) {
            self.slots[i].value = value;
            self.to_front(i);
            return;
        }
        let i = if self.slots.len() < self.capacity {
            self.slots.push(Slot { key: key.clone(), value, newer: NONE, older: NONE });
            self.slots.len() - 1
        } else {
            // the oldest slot is taken for the new entry
            let i = self.oldest;
            self.unlink(i);
            let old = std::mem::replace(&mut self.slots[i], Slot { key: key.clone(), value, newer: NONE, older: NONE });
            self.at.remove(&old.key);
            i
        };
        self.at.insert(key, i);
        self.link_front(i);
    }

    fn to_front(&mut self, i: usize) {
        if self.newest != i {
            self.unlink(i);
            self.link_front(i);
        }
    }

    fn unlink(&mut self, i: usize) {
        let (newer, older) = (self.slots[i].newer, self.slots[i].older);
        match newer {
            NONE => self.newest = older,
            n => self.slots[n].older = older,
        }
        match older {
            NONE => self.oldest = newer,
            o => self.slots[o].newer = newer,
        }
        self.slots[i].newer = NONE;
        self.slots[i].older = NONE;
    }

    fn link_front(&mut self, i: usize) {
        self.slots[i].older = self.newest;
        self.slots[i].newer = NONE;
        match self.newest {
            NONE => self.oldest = i,
            n => self.slots[n].newer = i,
        }
        self.newest = i;
    }
}

#[cfg(test)]
mod tests {
    use super::Lru;

    #[test]
    fn it_forgets_the_least_recently_used() {
        let mut t: Lru<u8, u64> = Lru::new(2);
        t.insert(1, 10);
        t.insert(2, 20);
        assert_eq!(t.get(&1), Some(&10)); // 1 is now newer than 2
        t.insert(3, 30); // 2 goes
        assert!(!t.contains_key(&2));
        assert_eq!(t.get(&1), Some(&10));
        assert_eq!(t.get(&3), Some(&30));
        assert_eq!(t.len(), 2);
        t.insert(3, 31); // a key kept: its value replaced, nothing forgotten
        assert_eq!(t.len(), 2);
        assert_eq!(t.get(&3), Some(&31));
        assert_eq!(t.get(&1), Some(&10));
        t.insert(4, 40); // 3 is older than 1 now
        assert!(!t.contains_key(&3) && t.contains_key(&1) && t.contains_key(&4));
    }

    #[test]
    fn it_agrees_with_a_list_kept_in_order_of_use() {
        // a slow model: the keys from the least to the most recently used
        let mut t: Lru<u32, u32> = Lru::new(5);
        let mut model: Vec<(u32, u32)> = Vec::new();
        let mut x: u32 = 7;
        for step in 0..5000u32 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let k = (x >> 16) % 9;
            if x % 3 == 0 {
                let got = t.get(&k).copied();
                let want = model.iter().position(|e| e.0 == k).map(|i| {
                    let e = model.remove(i);
                    model.push(e);
                    e.1
                });
                assert_eq!(got, want, "step {step}");
            } else {
                t.insert(k, step);
                if let Some(i) = model.iter().position(|e| e.0 == k) {
                    model.remove(i);
                } else if model.len() == 5 {
                    model.remove(0);
                }
                model.push((k, step));
            }
            assert_eq!(t.len(), model.len());
            for (k, _) in &model {
                assert!(t.contains_key(k));
            }
        }
    }

    #[test]
    fn a_capacity_of_one() {
        let mut t: Lru<&str, i32> = Lru::new(1);
        t.insert("a", 1);
        t.insert("b", 2);
        assert_eq!(t.get(&"a"), None);
        assert_eq!(t.get(&"b"), Some(&2));
        assert_eq!(Lru::<u8, u8>::new(0).capacity(), 1);
    }
}
