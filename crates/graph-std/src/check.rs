//! Testing a list store against the definition of `List` on many values.
//!
//! The compiler trusts a store as it trusts an `extern` Rust function (book, section 10),
//! but it "can test the store against the definition on many values". This is that test,
//! for list stores. Run it on a store of your own:
//!
//! ```
//! use graph_std::{check, VecList};
//! check::list_store_random::<VecList<i32>>(7, 200, 30, |r| r.below(100) as i32).unwrap();
//! ```
//!
//! Each list is made twice, by the definition (`cons` from `empty`, one member at a time)
//! and by the store's quick way (`from_members`), and every answer the store gives quickly
//! is compared with the definition's: which shape, `first` and `rest` walked to the end,
//! `len` (walking `rest` until empty), `xs[i]` (`rest` `i` times, then `first`), `xs[n..]`,
//! `xs[a..b]`, `make`, `look` and `from_look`, and copying in from a view of another store.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Debug;

use crate::{ListParts, ListStore, ListView, SliceView, Store};

/// The members, walking `rest` with `split` only: the definition, with no quick answers.
fn walk<V: ListView>(v: V) -> Vec<V::Item> {
    let mut out = Vec::new();
    let mut v = v;
    while let Some((first, rest)) = v.split() {
        out.push(first);
        v = rest;
    }
    out
}

/// `rest` `n` times using `split` only.
fn rest_n<V: ListView>(v: V, n: usize) -> Option<V> {
    let mut v = v;
    for _ in 0..n {
        v = v.split()?.1;
    }
    Some(v)
}

fn owned<M: Store>(xs: Vec<M::Look<'_>>) -> Vec<M> {
    xs.into_iter().map(M::from_look).collect()
}

/// Test the store `S` against the definition of `List` on one list of members.
///
/// The list must fit the store's set: no more than [`ListStore::CAPACITY`] members.
pub fn list_store_one<S>(members: &[S::Member]) -> Result<(), String>
where
    S: ListStore,
    S::Member: Clone + PartialEq + Debug,
{
    let n = members.len();
    if n > S::CAPACITY {
        return Err(format!("{n} members do not fit a store of capacity {}", S::CAPACITY));
    }
    let fail = |what: &str, got: &dyn Debug, want: &dyn Debug| {
        Err(format!("{what} for the list {members:?}: the store gives {got:?}, the definition {want:?}"))
    };

    // Made by the definition: `cons` from `empty`.
    let by_def = members.iter().rev().cloned().fold(S::empty(), |rest, x| S::cons(x, rest));
    // Made the store's quick way.
    let quick = S::from_members(members.to_vec());
    // Made with `make`.
    let by_make = members
        .iter()
        .rev()
        .cloned()
        .fold(S::make_list(ListParts::Empty), |rest, x| S::make_list(ListParts::Cons { first: x, rest }));
    // Copied in from another store's view.
    let copied = S::from_view(SliceView(members));

    for (how, list) in [("cons", &by_def), ("from_members", &quick), ("make", &by_make), ("from_view", &copied)] {
        let v = list.view();
        let walked: Vec<S::Member> = owned::<S::Member>(walk(v));
        if walked != members {
            return fail(&format!("walking first and rest of a list made by {how}"), &walked, &members);
        }
        if v.is_empty() != (n == 0) {
            return fail(&format!("is_empty ({how})"), &v.is_empty(), &(n == 0));
        }
        if v.len() != n {
            return fail(&format!("len ({how})"), &v.len(), &n);
        }
        // `Store::look` and `from_look` agree with the list view.
        let again = S::from_look(list.look());
        let walked_again: Vec<S::Member> = owned::<S::Member>(walk(again.view()));
        if walked_again != members {
            return fail(&format!("from_look of look ({how})"), &walked_again, &members);
        }
        for i in 0..=n + 1 {
            // xs[i]: `rest` i times, then `first`.
            let want = rest_n(v, i).and_then(|r| r.split()).map(|(x, _)| S::Member::from_look(x));
            let got = v.get(i).map(S::Member::from_look);
            if got != want {
                return fail(&format!("xs[{i}] ({how})"), &got, &want);
            }
            // xs[i..]: `rest` i times.
            let want = rest_n(v, i).map(|r| owned::<S::Member>(walk(r)));
            let got = v.skip(i).map(|r| owned::<S::Member>(walk(r)));
            if got != want {
                return fail(&format!("xs[{i}..] ({how})"), &got, &want);
            }
            if let Some(r) = v.skip(i) {
                if r.len() != n - i {
                    return fail(&format!("xs[{i}..].len ({how})"), &r.len(), &(n - i));
                }
            }
            // xs[i..j]: the members at positions i up to j.
            for j in 0..=n + 1 {
                let want = (i <= j && j <= n).then(|| members[i..j].to_vec());
                let got = v.slice(i, j).map(|s| owned::<S::Member>(walk(s)));
                if got != want {
                    return fail(&format!("xs[{i}..{j}] ({how})"), &got, &want);
                }
                if let Some(s) = v.slice(i, j) {
                    if s.len() != j - i {
                        return fail(&format!("xs[{i}..{j}].len ({how})"), &s.len(), &(j - i));
                    }
                    for k in 0..=j - i {
                        let got = s.get(k).map(S::Member::from_look);
                        let want = members[i..j].get(k).cloned();
                        if got != want {
                            return fail(&format!("xs[{i}..{j}][{k}] ({how})"), &got, &want);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Test the store `S` against the definition of `List` on each of these lists.
pub fn list_store<S, L>(lists: L) -> Result<(), String>
where
    S: ListStore,
    S::Member: Clone + PartialEq + Debug,
    L: IntoIterator,
    L::Item: AsRef<[S::Member]>,
{
    for members in lists {
        list_store_one::<S>(members.as_ref())?;
    }
    Ok(())
}

/// A small, seeded source of numbers for making test values (xorshift).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A source started from `seed`.
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// The next number.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A number in `0..n` (`n` above 0).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

/// Test the store `S` against the definition on `count` lists made from `seed`, each with
/// up to `max_len` members (and no more than the store's capacity), each member made by
/// `member`. The empty list and a list at the store's capacity, when it has one within
/// `max_len`, are always among them.
pub fn list_store_random<S>(
    seed: u64,
    count: usize,
    max_len: usize,
    mut member: impl FnMut(&mut Rng) -> S::Member,
) -> Result<(), String>
where
    S: ListStore,
    S::Member: Clone + PartialEq + Debug,
{
    let max_len = max_len.min(S::CAPACITY);
    let mut rng = Rng::new(seed);
    let mut lens: Vec<usize> = Vec::from([0, max_len]);
    while lens.len() < count {
        lens.push(rng.below(max_len as u64 + 1) as usize);
    }
    for len in lens {
        let members: Vec<S::Member> = (0..len).map(|_| member(&mut rng)).collect();
        list_store_one::<S>(&members)?;
    }
    Ok(())
}
