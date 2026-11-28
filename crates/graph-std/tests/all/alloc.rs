//! The stores that use a heap take their memory from the allocator they are given
//! (`A: Allocator = Global`), and a known value takes none.

use std::alloc::Layout;
use std::cell::Cell;
use std::ptr::NonNull;

use graph_std::{
    AllocError, Allocator, FromKnown, Global, HashMapStore, HashSetStore, Known, ListStore,
    MapStore, Store, Str,
};

thread_local! {
    static TAKEN: Cell<usize> = const { Cell::new(0) };
    static GIVEN_BACK: Cell<usize> = const { Cell::new(0) };
}

/// The global allocator, counting what it hands out and takes back on this thread (each test
/// runs on a thread of its own).
#[derive(Clone, Copy, Default, Debug)]
struct Counting;

unsafe impl Allocator for Counting {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        TAKEN.with(|c| c.set(c.get() + 1));
        Global.allocate(layout)
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        GIVEN_BACK.with(|c| c.set(c.get() + 1));
        unsafe { Global.deallocate(ptr, layout) }
    }
}

fn taken() -> usize {
    TAKEN.with(|c| c.get())
}

fn given_back() -> usize {
    GIVEN_BACK.with(|c| c.get())
}

// ---------------------------------------------------------------- Str

#[test]
fn str_takes_its_memory_from_the_allocator() {
    let empty = Str::new_in(Counting);
    assert_eq!(taken(), 0, "an empty text takes nothing");
    let ab = Str::cons('a', Str::cons('b', empty));
    assert_eq!(ab.as_str(), "ab");
    assert!(
        taken() >= 1,
        "cons takes memory from the allocator of its rest"
    );
    let t = Str::from_str_in("añb", Counting);
    let before = taken();
    let copy = t.clone();
    assert_eq!(copy.as_str(), "añb");
    assert_eq!(
        taken(),
        before + 1,
        "a copy takes its memory from the same allocator"
    );
    let made: Str<Counting> = Str::from_chars_in("xyz".chars(), Counting);
    assert_eq!(made.as_str(), "xyz");
    let out = given_back();
    drop((ab, t, copy, made));
    assert!(given_back() > out, "and gives it back there");
}

#[test]
fn str_made_without_an_allocator_uses_the_default_one() {
    // `make`, `from_members`, `from_view` and `from_look` are given no allocator: they use
    // `A::default()`
    let before = taken();
    let s: Str<Counting> = ListStore::from_members("hey".chars());
    assert_eq!(s.as_str(), "hey");
    let between = taken();
    assert!(between > before);
    let c: Str<Counting> = Store::from_look(s.look());
    assert_eq!(c, s);
    assert!(taken() > between);
}

#[allow(non_camel_case_types)]
struct __known_word;
impl Known for __known_word {
    type Data = &'static str;
    const DATA: &'static str = "known";
}

#[test]
fn a_known_text_takes_nothing() {
    let before = taken();
    let k = const { <Str<Counting> as FromKnown<__known_word>>::VALUE };
    assert_eq!(k.as_str(), "known");
    assert!(k.allocator().is_none());
    assert_eq!(taken(), before);
    // the default store is unchanged: `Str` is `Str<Global>`
    let g: Str = Str::from_static("known");
    assert_eq!(g.as_str(), k.as_str());
}

// ---------------------------------------------------------------- maps and sets

#[test]
fn map_takes_its_memory_from_the_allocator() {
    let empty: HashMapStore<i32, i32, Counting> = HashMapStore::new_in(Counting);
    assert_eq!(empty.len(), 0);
    assert_eq!(taken(), 0, "a map with no names takes nothing");
    let m = HashMapStore::from_entries_in([(1, 10), (2, 20)], Counting);
    assert!(taken() >= 1);
    assert_eq!(m.value(&2), Some(&20));
    let before = taken();
    let made: HashMapStore<i32, i32, Counting> =
        MapStore::from_pairs([(1, 10), (1, 10), (3, 30)]).unwrap();
    assert_eq!(made.len(), 2);
    assert!(
        taken() > before,
        "pairs are gathered in memory from the allocator"
    );
    assert!(MapStore::from_pairs([(1, 10), (1, 11)])
        .map(|_: HashMapStore<i32, i32, Counting>| ())
        .is_err());
    let out = given_back();
    drop((m, made));
    assert!(given_back() > out);
}

#[test]
fn set_takes_its_memory_from_the_allocator() {
    let s = HashSetStore::from_names_in(["a", "b"].map(Str::from), Counting);
    assert!(taken() >= 1);
    assert!(s.contains(&Str::from("a")));
    assert!(!s.contains(&Str::from("c")));
    let before = taken();
    let t: HashSetStore<char, Counting> = HashSetStore::new_in(Counting);
    assert_eq!(t.len(), 0);
    assert_eq!(taken(), before);
}

#[allow(non_camel_case_types)]
struct __known_prices;
impl Known for __known_prices {
    type Data = &'static [(i32, i32)];
    const DATA: &'static [(i32, i32)] = &[(1, 5), (2, 7)];
}

#[test]
fn a_known_map_takes_nothing() {
    let before = taken();
    let m = const { <HashMapStore<i32, i32, Counting> as FromKnown<__known_prices>>::VALUE };
    assert_eq!(m.value(&2), Some(&7));
    assert!(m.allocator().is_none());
    // copying it into a store with its own memory is where the allocator is used
    let owned: HashMapStore<i32, i32, Counting> = graph_std::copy_map(&m);
    assert!(owned.allocator().is_some());
    assert!(taken() > before);
    assert_eq!(
        owned,
        HashMapStore::from_entries_in([(1, 5), (2, 7)], Counting)
    );
}

#[test]
fn every_store_has_a_default_that_takes_nothing() {
    let before = taken();
    let m: HashMapStore<i32, i32, Counting> = Default::default();
    let s: HashSetStore<i32, Counting> = Default::default();
    let t: Str<Counting> = Default::default();
    let l: graph_std::VecList<i32, Counting> = Default::default();
    let p: graph_std::PoolVec<i32, 4> = Default::default();
    assert_eq!((m.len(), s.len(), t.as_str(), l.len(), p.len()), (0, 0, "", 0, 0));
    assert_eq!(taken(), before);
}
