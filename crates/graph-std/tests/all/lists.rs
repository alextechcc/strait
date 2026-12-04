//! The list stores agree with the definition of `List`:
//!
//! ```text
//! Empty: { len: 0 };
//! Cons:  { first: _, rest: List, len: rest.len + 1 };
//! List:  Empty | Cons;
//! ```

use graph_std::{
    check, copy_list, FromKnown, Known, ListParts, ListStore, ListView, PoolVec, SliceView, Store,
    Str, StrView, VecList,
};

/// `len` by the definition: walk `rest` until the empty list.
fn len_by_walking<V: ListView>(v: V) -> usize {
    let mut n = 0;
    let mut v = v;
    while let Some((_, rest)) = v.split() {
        n += 1;
        v = rest;
    }
    n
}

/// `xs[i]` by the definition: `rest` `i` times, then `first`.
fn at_by_walking<V: ListView>(v: V, i: usize) -> Option<V::Item> {
    let mut v = v;
    for _ in 0..i {
        v = v.split()?.1;
    }
    v.split().map(|(x, _)| x)
}

// ---------------------------------------------------------------- VecList

#[test]
fn veclist_len_and_index_agree_with_walking() {
    let xs: VecList<i32> = VecList::from_members([10, 20, 30, 40]);
    let v = xs.view();
    assert_eq!(v.len(), len_by_walking(v));
    assert_eq!(v.len(), 4);
    for i in 0..6 {
        assert_eq!(v.get(i), at_by_walking(v, i), "xs[{i}]");
    }
    assert_eq!(v.get(2), Some(30));
    assert_eq!(v.get(4), None);
}

#[test]
fn veclist_shapes() {
    let empty: VecList<i32> = VecList::empty();
    assert!(empty.view().split().is_none());
    assert_eq!(empty.view().len(), 0);

    // pair: [10, 20] is { first: 10, rest: { first: 20, rest: { len: 0 } } }
    let pair: VecList<i32> = VecList::cons(10, VecList::cons(20, VecList::empty()));
    let (first, rest) = pair.view().split().unwrap();
    assert_eq!(first, 10);
    let (second, rest2) = rest.split().unwrap();
    assert_eq!(second, 20);
    assert!(rest2.split().is_none());
    assert_eq!(pair, VecList::from_members([10, 20]));
}

#[test]
fn veclist_rest_is_a_view_not_a_copy() {
    let xs: VecList<i32> = VecList::from_members([1, 2, 3]);
    let (_, rest) = xs.view().split().unwrap();
    assert!(std::ptr::eq(rest.as_slice().as_ptr(), &xs.as_slice()[1]));
    let part = xs.view().slice(1, 3).unwrap();
    assert_eq!(part.len(), 2);
    assert_eq!(part.get(0), Some(2));
    assert_eq!(part.get(2), None);
}

#[test]
fn veclist_make_agrees_with_cons() {
    let made: VecList<i32> = VecList::make(ListParts::Cons {
        first: 1,
        rest: VecList::make(ListParts::Cons { first: 2, rest: VecList::make(ListParts::Empty) }),
    });
    assert_eq!(made, VecList::from_members([1, 2]));
}

#[test]
fn veclist_slices() {
    let xs: VecList<i32> = (0..10).collect();
    let v = xs.view();
    let mid: Vec<i32> = v.slice(2, 5).unwrap().iter().collect();
    assert_eq!(mid, [2, 3, 4]);
    let first3: Vec<i32> = v.slice(0, 3).unwrap().iter().collect();
    assert_eq!(first3, [0, 1, 2]);
    assert!(v.slice(5, 11).is_none());
    assert!(v.slice(5, 4).is_none());
    assert_eq!(v.slice(10, 10).unwrap().len(), 0);
    // a part of a part
    let inner: Vec<i32> = v.slice(2, 8).unwrap().slice(1, 3).unwrap().iter().collect();
    assert_eq!(inner, [3, 4]);
}

#[test]
fn veclist_against_the_definition() {
    check::list_store::<VecList<i32>, _>([vec![], vec![1], vec![1, 2], vec![3, 1, 2]]).unwrap();
    check::list_store_random::<VecList<i32>>(1, 300, 25, |r| r.below(1000) as i32).unwrap();
    // lists of lists: a member's look is its own view
    check::list_store_random::<VecList<VecList<u8>>>(2, 60, 8, |r| {
        let n = r.below(4) as usize;
        VecList::from_vec((0..n).map(|_| r.below(5) as u8).collect())
    })
    .unwrap();
}

// ---------------------------------------------------------------- known lists in `const`

/// What generated code writes for `primes: [2, 3, 5, 7];`.
#[allow(non_camel_case_types)]
struct __known_primes;
impl Known for __known_primes {
    type Data = &'static [u32];
    const DATA: &'static [u32] = &[2, 3, 5, 7];
}

const PRIMES: VecList<u32> = <VecList<u32> as FromKnown<__known_primes>>::VALUE;

#[test]
fn known_list_built_in_const_and_read_back() {
    let primes = PRIMES;
    assert!(primes.is_static());
    assert_eq!(primes.view().len(), 4);
    assert_eq!(primes.view().get(3), Some(7));
    let walked: Vec<u32> = primes.view().iter().collect();
    assert_eq!(walked, [2, 3, 5, 7]);

    // In a `const {}` block, as generated code writes it inside an expression.
    let again = const { <VecList<u32> as FromKnown<__known_primes>>::VALUE };
    assert_eq!(again, primes);

    // Making a new list from a known one copies its members into a Vec.
    let more = VecList::cons(1, primes);
    assert!(!more.is_static());
    assert_eq!(more.view().iter().collect::<Vec<_>>(), [1, 2, 3, 5, 7]);
}

/// `[[1, 2], [3]]`: each member is itself a known list.
#[allow(non_camel_case_types)]
struct __known_nested;
impl Known for __known_nested {
    type Data = &'static [VecList<i64>];
    const DATA: &'static [VecList<i64>] =
        &[VecList::from_static(&[1, 2]), VecList::from_static(&[3])];
}

#[test]
fn known_nested_list_in_const() {
    let xs = const { <VecList<VecList<i64>> as FromKnown<__known_nested>>::VALUE };
    assert_eq!(xs.view().len(), 2);
    let inner = xs.view().get(0).unwrap();
    assert_eq!(inner.iter().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(xs.view().get(1).unwrap().get(0), Some(3));
}

// ---------------------------------------------------------------- PoolVec

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reading {
    x: i32,
    y: i32,
}

/// The store a compiler would derive for `Reading: { x: Int32, y: Int32 }`, enough for a
/// member of a list (see `structs.rs` for the full picture).
impl Store for Reading {
    type Look<'a> = Reading;
    type Parts = Reading;
    fn look(&self) -> Reading {
        *self
    }
    fn make(parts: Reading) -> Reading {
        parts
    }
    fn from_look(look: Reading) -> Reading {
        look
    }
}

type Readings = PoolVec<Reading, 4>;

#[test]
fn pool_against_the_definition() {
    check::list_store_random::<PoolVec<i32, 8>>(3, 300, 100, |r| r.below(50) as i32).unwrap();
    check::list_store_random::<Readings>(4, 100, 100, |r| Reading {
        x: r.below(10) as i32,
        y: r.below(10) as i32,
    })
    .unwrap();
    // A pool of non-Copy members that need dropping.
    check::list_store_random::<PoolVec<VecList<i32>, 5>>(5, 50, 5, |r| {
        VecList::from_vec((0..r.below(3)).map(|i| i as i32).collect())
    })
    .unwrap();
}

#[test]
fn pool_at_capacity() {
    let full: Readings = Readings::from_members((0..4).map(|i| Reading { x: i, y: -i }));
    assert_eq!(full.view().len(), 4);
    assert_eq!(Readings::CAPACITY, 4);
    assert_eq!(full.view().get(3), Some(Reading { x: 3, y: -3 }));
    let mut also_full = full.clone();
    assert!(also_full.try_push(Reading { x: 9, y: 9 }).is_err());
    // A store never fails on its own: its set says `len: <= 4`, so a fifth member is a
    // broken contract, and the pool says so loudly.
    let fifth = std::panic::catch_unwind(|| Readings::cons(Reading { x: 9, y: 9 }, full));
    assert!(fifth.is_err());
}

#[allow(non_camel_case_types)]
struct __known_readings;
impl Known for __known_readings {
    type Data = &'static [Reading];
    const DATA: &'static [Reading] = &[Reading { x: 1, y: 2 }, Reading { x: 3, y: 4 }];
}

/// A known list for a small machine: in a `static`, built by `const` code, no heap.
static LOG: Readings = <Readings as FromKnown<__known_readings>>::VALUE;

#[test]
fn pool_known_list_in_const() {
    assert_eq!(LOG.view().len(), 2);
    assert_eq!(LOG.view().get(1), Some(Reading { x: 3, y: 4 }));
    const MOVED: PoolVec<VecList<i32>, 3> =
        PoolVec::from_array([VecList::from_static(&[1]), VecList::EMPTY]);
    let moved = MOVED;
    assert_eq!(moved.view().len(), 2);
    assert_eq!(moved.view().get(0).unwrap().get(0), Some(1));
}

// ---------------------------------------------------------------- copying between stores

#[test]
fn copy_between_list_stores() {
    let xs: VecList<Reading> =
        VecList::from_members([Reading { x: 1, y: 1 }, Reading { x: 2, y: 2 }]);
    let pooled: Readings = copy_list(&xs);
    assert_eq!(pooled.as_slice(), xs.as_slice());
    let back: VecList<Reading> = copy_list(&pooled);
    assert_eq!(back, xs);
    // A view of a part of one store is copied into another as a list of its own.
    let part: Readings = Readings::from_view(xs.view().slice(1, 2).unwrap());
    assert_eq!(part.as_slice(), &[Reading { x: 2, y: 2 }]);
}

// ---------------------------------------------------------------- Str

#[test]
fn str_is_a_list_of_characters_without_copying() {
    let s = Str::from("añb");
    let v = s.look();
    assert_eq!(v.len(), 3);
    assert_eq!(v.len(), len_by_walking(v));
    for i in 0..5 {
        assert_eq!(v.get(i), at_by_walking(v, i));
    }
    let (first, rest) = v.split().unwrap();
    assert_eq!(first, 'a');
    assert_eq!(rest.as_str(), "ñb");
    assert!(std::ptr::eq(rest.as_str().as_ptr(), &s.as_str().as_bytes()[1]));
    assert_eq!(v.skip(2).unwrap().as_str(), "b");
    assert_eq!(v.skip(3).unwrap().as_str(), "");
    assert!(v.skip(4).is_none());
    assert_eq!(Str::cons('x', s.clone()).as_str(), "xañb");
}

#[test]
fn str_against_the_definition() {
    let letters = ['a', 'ß', '中', '🦀', 'z'];
    check::list_store_random::<Str>(6, 200, 12, |r| letters[r.below(5) as usize]).unwrap();
}

#[allow(non_camel_case_types)]
struct __known_greeting;
impl Known for __known_greeting {
    type Data = &'static str;
    const DATA: &'static str = "hello";
}

#[test]
fn known_text_in_const() {
    let s = const { <Str as FromKnown<__known_greeting>>::VALUE };
    assert_eq!(s.as_str(), "hello");
    assert_eq!(StrView(s.as_str()).get(1), Some('e'));
}

// ---------------------------------------------------------------- the checker

/// A store of your own that keeps a list as a chain of nodes, giving only what the
/// definition requires. `len`, `xs[i]` and parts of a list come from the defaults.
mod chain {
    use super::*;
    use std::rc::Rc;

    pub struct Node<T> {
        first: T,
        rest: Chain<T>,
    }

    #[derive(Clone)]
    pub struct Chain<T>(Option<Rc<Node<T>>>);

    pub struct ChainView<'a, T>(Option<&'a Node<T>>);
    impl<T> Clone for ChainView<'_, T> {
        fn clone(&self) -> Self {
            *self
        }
    }
    impl<T> Copy for ChainView<'_, T> {}

    impl<'a, T: Store> ListView for ChainView<'a, T> {
        type Item = T::Look<'a>;
        // only what the definition holds, each found by following the chain
        fn len(self) -> usize {
            let mut n = 0;
            let mut v = self.0;
            while let Some(node) = v {
                n += 1;
                v = node.rest.0.as_deref();
            }
            n
        }
        fn get(self, i: usize) -> Option<T::Look<'a>> {
            self.skip(i)?.0.map(|node| node.first.look())
        }
        fn skip(self, n: usize) -> Option<Self> {
            let mut v = self.0;
            for _ in 0..n {
                v = v?.rest.0.as_deref();
            }
            Some(ChainView(v))
        }
    }

    impl<T: Store> Store for Chain<T> {
        type Look<'a>
            = ChainView<'a, T>
        where
            T: 'a;
        type Parts = ListParts<T, Self>;
        fn look(&self) -> ChainView<'_, T> {
            ChainView(self.0.as_deref())
        }
        fn make(parts: Self::Parts) -> Self {
            Self::make_list(parts)
        }
        fn from_look(look: ChainView<'_, T>) -> Self {
            Self::from_view(look)
        }
    }

    impl<T: Store> ListStore for Chain<T> {
        type Member = T;
        type View<'a>
            = ChainView<'a, T>
        where
            T: 'a;
        fn view(&self) -> ChainView<'_, T> {
            ChainView(self.0.as_deref())
        }
        fn empty() -> Self {
            Chain(None)
        }
        fn cons(first: T, rest: Self) -> Self {
            Chain(Some(Rc::new(Node { first, rest })))
        }
    }

    /// The same, but with a quick `len` that is wrong: the checker must catch it.
    #[derive(Clone)]
    pub struct Wrong(pub Chain<i32>);
    #[derive(Clone, Copy)]
    pub struct WrongView<'a>(pub ChainView<'a, i32>);
    impl ListView for WrongView<'_> {
        type Item = i32;
        fn len(self) -> usize {
            if self.0.split().is_some() {
                1
            } else {
                0
            }
        }
        fn get(self, i: usize) -> Option<i32> {
            self.0.get(i)
        }
        fn skip(self, n: usize) -> Option<Self> {
            self.0.skip(n).map(WrongView)
        }
    }
    impl Store for Wrong {
        type Look<'a> = WrongView<'a>;
        type Parts = ListParts<i32, Self>;
        fn look(&self) -> WrongView<'_> {
            WrongView(self.0.view())
        }
        fn make(parts: Self::Parts) -> Self {
            Self::make_list(parts)
        }
        fn from_look(look: WrongView<'_>) -> Self {
            Self::from_view(look)
        }
    }
    impl ListStore for Wrong {
        type Member = i32;
        type View<'a> = WrongView<'a>;
        fn view(&self) -> WrongView<'_> {
            WrongView(self.0.view())
        }
        fn empty() -> Self {
            Wrong(Chain::empty())
        }
        fn cons(first: i32, rest: Self) -> Self {
            Wrong(Chain::cons(first, rest.0))
        }
    }
}

#[test]
fn checker_passes_a_store_that_gives_only_the_definition() {
    check::list_store_random::<chain::Chain<i32>>(7, 200, 20, |r| r.below(9) as i32).unwrap();
    // copied into and out of the side-by-side stores
    let c: chain::Chain<i32> = chain::Chain::from_members([4, 5, 6]);
    let v: VecList<i32> = copy_list(&c);
    assert_eq!(v.as_slice(), &[4, 5, 6]);
    let c2: chain::Chain<i32> = copy_list(&v);
    assert_eq!(c2.view().iter().collect::<Vec<_>>(), [4, 5, 6]);
    assert_eq!(c2.view().get(2), Some(6));
    assert_eq!(c2.view().slice(1, 3).unwrap().iter().collect::<Vec<_>>(), [5, 6]);
}

#[test]
fn checker_catches_a_store_that_disagrees() {
    let err = check::list_store_random::<chain::Wrong>(8, 50, 10, |r| r.below(9) as i32)
        .unwrap_err();
    assert!(err.contains("len"), "{err}");
}

#[test]
fn slice_view_is_the_view_of_a_plain_slice() {
    let members = [1u8, 2, 3];
    let v = SliceView(&members[..]);
    assert_eq!(v.len(), len_by_walking(v));
    let copied: VecList<u8> = VecList::from_view(v);
    assert_eq!(copied.as_slice(), &members);
}
