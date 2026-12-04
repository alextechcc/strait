# graph-std: the `Store` traits and the library's stores

Book, section 10 "Stores", and section 12 "Fixing the Rust form with `extern`". Every value a
program keeps is kept by a store, a Rust type. The definition is what a value means; the store
is how it is kept.

## The traits

### `Store`: every store

```rust
pub trait Store: Sized {
    type Look<'a> where Self: 'a;   // what the definition lets you look at, borrowed
    type Parts;                     // what it takes to make a value, owned
    fn look(&self) -> Self::Look<'_>;
    fn make(parts: Self::Parts) -> Self;
    fn from_look(look: Self::Look<'_>) -> Self;   // copy a value of the same set in
}
```

`Look` and `Parts` are made **from the definition, not from the store**. For
`Point: { x: Int32, y: Int32 }` the generator writes `PointLook<'a> { x, y }` and
`PointParts { x, y }` once, and every store of `Point` uses them: the default
`struct Point { x: i32, y: i32 }` and a user's `PackedPoint(u64)` alike
(`tests/structs.rs`). This is what makes:

- **the default just one implementation** (requirement a): generated code only ever uses
  `look`, `make` and `from_look`, never the default struct's fields;
- **a store closed**: `Look` and `Parts` have exactly the definition's stored fields;
- **copying generic** (requirement d): `graph_std::copy::<A, B>(&a)` is
  `B::from_look(a.look())`, for any two stores whose `Look` is the same type.

Each field of a look is the look of the field's own store (the store of the set the field
is said to be in), so nothing is copied to look into a nested value: `TrackLook` holds a
`StrView` and a `SliceView`. Numbers, Bools, `char` and the tags are their own store and their
own look. `T | None` is `Option<T>`.

A choice is the same: `StepLook<'a>` is `enum { Inc(IncLook), Dbl(DblLook) }`, `StepParts`
an enum of the alternatives' stores.

### `ListStore` and `ListView`: the stores of `List`

`List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..] };` (a record whose
entries are at `0..len`, OPEN_QUESTIONS 159)

A list is looked at through a **view**, a `Copy` value borrowed from the store:

```rust
pub trait ListView: Copy {
    type Item;                                        // the member store's Look
    // what the definition holds:
    fn len(self) -> usize;                            // len
    fn get(self, i: usize) -> Option<Self::Item>;     // xs[i]: the entry at i, or None
    fn skip(self, n: usize) -> Option<Self>;          // xs[n..]: a view, no copy
    // what it writes from them, each with a default (requirement c):
    fn split(self) -> Option<(Self::Item, Self)>;     // first and rest: self[0], self[1..]
    fn is_empty(self) -> bool;
    fn slice(self, from: usize, to: usize) -> Option<Slice<Self>>;   // xs[from..to]
    fn iter(self) -> ListIter<Self>;
}

pub trait ListStore: Store {
    type Member: Store;
    type View<'a>: ListView<Item = <Self::Member as Store>::Look<'a>> where Self: 'a;
    const CAPACITY: usize = usize::MAX;
    fn view(&self) -> Self::View<'_>;
    fn empty() -> Self;                               // [], { len: 0 }
    fn cons(first: Self::Member, rest: Self) -> Self; // [first, ..rest]
    fn from_members(..) -> Self;      // default: cons from the back
    fn from_view(view: V) -> Self;    // copy in from ANY list view; default: split + cons
    fn make_list(parts: ListParts<Member, Self>) -> Self;
}
```

`rest` is a view of the same kind, so walking a list copies nothing (`SliceView` is one
position on in the same slice; `StrView` one character on in the same text). `xs[a..b]` is
`Slice<V>`, a view of the first `b - a` members of `xs[a..]`; it hands `get`, `len` and `skip`
to the inner view, so a quick view stays quick. A store that gives only `len`, `get`, `skip`,
`empty` and `cons` (the `Chain` store in `tests/lists.rs`) gets every other field from the
defaults.

A list store's `Look` is its `View`, and its `Parts` is `ListParts<Member, Self>`
(`Empty | Cons { first, rest }`: `[]` and `[first, ..rest]`). Two list stores have different views, so lists are copied
with `copy_list::<A, B>(&a)` = `B::from_view(a.view())`, generic over both stores. This is
not a rule for lists: any set that mentions itself has a look that mentions its own store
(see "Unclear" 6).

### Limits: `CAPACITY`

A store's limits are part of its set (`len: <= 64`), so a store never fails on its own. A
list store says its limit as `ListStore::CAPACITY` (`PoolVec<T, N>` says `N`). Making a
longer list is a broken contract, and `PoolVec::cons` panics. The compiler cannot read a Rust
constant while it compiles the language, so the generated code checks the two agree when Rust
compiles it (below).

### `Known` and `FromKnown`: building known values in `const` code (requirement b)

Stable Rust has no `const fn` in traits. It does work out the associated constants of a
generic impl in `const` code, once for each type they are used at. So:

```rust
pub trait Known: 'static { type Data: 'static; const DATA: Self::Data; }
pub trait FromKnown<K: Known>: Sized { const VALUE: Self; }
```

Generated code writes each known value as a zero-sized type implementing `Known`, and a store
implements `FromKnown<K>` for every `K` whose data it can take, with `VALUE` naming one of the
store's own inherent `const fn` constructors:

| Store | `Data` | `VALUE` |
| --- | --- | --- |
| `VecList<T>` | `&'static [T]` | `VecList::from_static(K::DATA)`: the members stay in fixed memory |
| `PoolVec<T, N>` (`T: Copy`) | `&'static [T]` | `PoolVec::from_slice(K::DATA)`: copied into the pool |
| `Str` | `&'static str` | `Str::from_static(K::DATA)` |
| `HashMapStore<K, V>` | `&'static [(K, V)]`, sorted, names once | `from_static`, searched by halves |
| `HashSetStore<K>` | `&'static [K]`, sorted, names once | `from_static` |
| numbers, Bools | the value | the value |
| a struct's store | its `Parts` | e.g. `PackedPoint::pack(K::DATA.x, K::DATA.y)` |

Why this and not the alternatives:

- **Generated code naming an inherent `const fn` directly** (`VecList::from_static(..)`)
  would also work for the library's stores, but the code generator does not know the inherent
  API of a user's `extern` type. With `FromKnown` it writes one form for every store, and a
  store that cannot build its values in `const` code is refused by `rustc` at that line, with
  the trait named in the error. The contract is in the type system.
- **A `from_static` pattern alone** cannot be required by a trait. It is what the stores use
  underneath.
- **A plain associated constant** (`const EMPTY: Self`) cannot carry a value's members;
  carrying them in the `Known` type parameter is what makes it work.

`HashMap` cannot be built in `const` code at all (its hasher and its allocation are not
`const`), so the library's map and set stores keep a second form: the known pairs, sorted, in
fixed memory. `VecList` and `Str` likewise keep a `&'static` form beside their heap form;
making a new list from a known one copies the members into a `Vec`.

`PoolVec`'s `FromKnown` needs `T: Copy` (a `const fn` cannot clone); `PoolVec::from_array`
moves members of any type into the pool in `const` code.

### The stores

| Store | Set | Quick |
| --- | --- | --- |
| `VecList<T>` | `List` (default) | `len`, `xs[i]`, `xs[a..b]`, `rest`: a slice, nothing copied |
| `PoolVec<T, N>` | a list set with `len: <= N` | the same; no heap, works under `no_std` without `alloc` |
| `Str` | `Str`; a list of `char` | `rest` without copying; `len` and `xs[i]` walk UTF-8 |
| `HashMapStore<K, V>` | maps | `get` (value or `Missing`); made from pairs (`NotUnique`) |
| `HashSetStore<K>` | sets held as data | `get` (`None` or `Missing`), `contains` |

Maps and sets implement `MapStore` (`get`, `len`, `pairs`, `from_pairs`,
`from_unique_pairs`), and are copied with `copy_map`. A map's look is the store itself, since
its names are only known by asking.

Features: `std` (default: everything), `alloc` (no maps), none (`PoolVec`, the traits, the
plain stores: `no_std`, no heap).

### Allocators (OPEN_QUESTIONS 18)

A store that uses a heap takes its memory from an allocator, written with the `allocator-api2`
crate (the standard library's `Allocator` trait, for stable Rust; graph-std re-exports
`Allocator`, `Global` and `AllocError`). The allocator is the store's last type parameter,
with the global one as its default, so `Str` and `HashMapStore<K, V>` are what they were:

| Store | With an allocator | Kept in |
| --- | --- | --- |
| `Str<A = Global>` | `Str::new_in(a)`, `from_str_in`, `from_chars_in` | `allocator_api2::vec::Vec<u8, A>` |
| `HashMapStore<K, V, A = Global>` | `new_in(a)`, `from_entries_in`, `from_map` | `hashbrown::HashMap<K, V, RandomState, A>` (`OwnedMap`) |
| `HashSetStore<K, A = Global>` | `new_in(a)`, `from_names_in` | `hashbrown::HashSet<K, RandomState, A>` (`OwnedSet`) |
| `VecList<T, A = Global>` | written, waiting on a test harness (below) | `allocator_api2::vec::Vec<T, A>` |

- **A known value needs no allocator.** `from_static` and `FromKnown::VALUE` build a value in
  fixed memory, in `const` code, for any `A`; `allocator()` is `None` for it.
- **A value made without an allocator given** (`make`, `cons`, `from_members`, `from_view`,
  `from_look`, `from_pairs`, `collect`) uses `A::default()`, so the `Store`, `ListStore` and
  `MapStore` impls need `A: Allocator + Clone + Default`. `cons` uses its `rest`'s allocator
  when the rest has one. An allocator that is not `Default` (a reference to an arena) is used
  through the `…_in` constructors.
- **A map's `Parts`** is now the hash map with its allocator (`OwnedMap<K, V, A>`), so a map
  made from parts keeps the parts' memory.
- **Naming the store fixes `A`.** The plain constructors (`from_static`, `from_vec`,
  `from_entries`, `from_names`, `From<String>`, `From<&str>`) are on the `Global` stores, as
  `HashMap::new` is; a store made through a trait (`HashSetStore::from_pairs(…)`) with nothing
  else saying which store it is needs its type written (`let seen: HashSetStore<Str> = …`),
  since Rust does not use a default type parameter to infer one.
- **`PoolVec` has no allocator parameter.** Its members are in a fixed array inside the value
  itself: it takes no memory from anywhere, which is what it is for (`no_std` without
  `alloc`). Where the value lives (a `static`, the stack, inside another store) is decided by
  whoever holds it.
- `tests/alloc.rs` proves it with a counting allocator: what `Str`, the map and the set
  keep is taken from it and given back to it, and a known value takes nothing.

`VecList<T, A>` is written (`allocator_api2::vec::Vec<T, A>`, the same constructors as `Str`,
`into_vec` and `from_vec` without copying for `Global`), but not in place yet: graph-codegen's
hand-written targets include `src/vec_list.rs` by path (`tests/targets/support.rs`), and that
test crate has no `allocator-api2`. It needs one line in graph-codegen's `Cargo.toml`:
`[dev-dependencies] allocator-api2 = { version = "0.2.21", default-features = false,
features = ["alloc"] }`.

### Testing a store against the definition

`graph_std::check` makes each list two ways, by the definition (`cons` from `empty`) and the
store's quick way (`from_members`), plus `make` and `from_view`, and compares every quick
answer with the definition's on many seeded values: walking `first`/`rest`, `is_empty`,
`len`, `xs[i]`, `xs[n..]`, `xs[a..b]` and their `len` and positions, `look`/`from_look`.
A user runs `check::list_store_random::<MyStore>(seed, count, max_len, |rng| member)`.

## What codegen must emit

Not wired yet. For each case, what the generated Rust looks like (`gs` = `::graph_std`):

- **A known list** `primes: [2, 3, 5, 7];` kept by store `S` (`gs::VecList<u32>` by default):

  ```rust
  #[allow(non_camel_case_types)] struct __known_primes;
  impl gs::Known for __known_primes {
      type Data = &'static [u32];
      const DATA: &'static [u32] = &[2, 3, 5, 7];
  }
  pub const PRIMES: S = <S as gs::FromKnown<__known_primes>>::VALUE;
  // or, inside an expression: const { <S as gs::FromKnown<__known_primes>>::VALUE }
  ```

  Nested known lists put the inner lists' `VALUE`s (or `from_static`) in the outer `DATA`.
  Known maps and sets are written with their pairs sorted by name, each name once.

- **Reading a list** `xs` of store `S`: `let v = gs::ListStore::view(&xs);` then
  `v.split()` for a `match` on the two shapes (`None` is `{ len: 0 }`,
  `Some((first, rest))`), `v.len()`, `v.get(i)`, `v.skip(n)`, `v.slice(a, b)`. Where the
  compiler has proved the position is there, it may `unwrap` (or `unwrap_unchecked`). A member
  read this way is a look; a `for` walks `v.iter()`.

- **Making a list**: `S::empty()`, `S::cons(x, r)`, or `S::from_members(iter)` for a list
  made whole (brackets, a `for`). When the result is said to be in another set than its parts,
  each part is copied in first: `gs::copy_list::<A, B>(&r)`, or `B::from_view(view)` for a
  view (a `rest`, a slice).

- **A struct's default store**: for each struct set, `XLook<'a>`, `XParts`, the default
  `struct X` of its stored fields, `impl gs::Store for X`, and
  `impl<K: gs::Known<Data = XParts>> gs::FromKnown<K> for X`. Reading a field is
  `x.look().field`; making one is `X::make(XParts { .. })`. For a choice, `XLook` and `XParts`
  are enums with one variant per alternative.

- **A store named by `Name.build.rust: "path";`**: everything above, with `path` in place of the default
  type, and nothing generated for the store itself beyond the `XLook`/`XParts` types. Plus
  compile-time checks that the type is a store of this set:

  ```rust
  const _: () = {
      fn is_store<S: for<'a> gs::Store<Look<'a> = XLook<'a>, Parts = XParts>>() {}
      let _ = is_store::<path> as fn();
      // for a list set whose definition says `len: <= 64`:
      assert!(<firmware::PoolVec<Reading, 64> as gs::ListStore>::CAPACITY >= 64);
  };
  ```

  If the set has no bound on `len`, the store's `CAPACITY` must be `usize::MAX`.
  `List.build.rust: "graph_std::VecList";` names the store without its member: the generator adds
  the member's store as the first type argument (`VecList<M>`).

- **Copying** whenever a value goes from a field of one set into a field of another:
  `gs::copy`, `gs::copy_list` or `gs::copy_map`; within one set, nothing is copied.

## Unclear in the book, or not possible as written

1. **The shared pool is not settled** (book, end of "Stores"; OPEN_QUESTIONS 11). Nothing
   here is built for it. `PoolVec` keeps its pool inside each value, so it can never run out
   beyond its own set's bound.

2. **Which store keeps `rest`?** "A field is kept by the store of the set it is said to be
   in." By `List`'s definition, `rest` is said to be a `List`, so the rest of a `Readings`
   value would be kept by `List`'s store (`VecList`), and reading `rest` of a pool list would
   copy, against "for a `Vec`, `rest` is a view of the same members, ... nothing is copied".
   What is built: reading `rest` gives a view of the same store, and a copy is made only when
   a value is kept in a field of another set. The book should say so.

3. **How the compiler learns a store's limit.** "A store's limits are part of its set" says
   the set must carry the bound, but not how the store's limit is checked against it. Built:
   `ListStore::CAPACITY` and a `const` assertion in generated code (above). Only lists have
   a limit here; a store of another set with a limit has nowhere to say it.

4. **Which fields a store answers quickly is a convention, not something the language
   states.** The book says `VecList` "gives `len` as the `Vec`'s length, and `xs[i]` as a
   direct read". `xs[i]` and `xs[a..b]` are notations, not fields, and nothing in the language
   says that a Rust method named `get` answers `rest` `i` times then `first`. Here `ListView`
   names them (`len`, `get`, `skip`, `slice`) with defaults from `split`. For any other set,
   a store has no way to say "I answer this computed field quickly", so the generated code
   always works such a field out from the definition. If the book wants that in general, it
   needs a way to say which field a store's Rust item answers.

5. **"Nothing about lists is built into the compiler"** vs. the traits here: `ListView` and
   `ListStore` are written by hand in the library for `List`. The general rule would be that
   the generator derives such a view trait from any definition that mentions itself (see 6).
   That generation is not designed.

6. **Copying a value of a set that mentions itself** (`Tree: Leaf | { left: Tree, right: Tree }`)
   between two stores. Its look mentions its own store at `left` and `right`, so two stores
   of `Tree` have different looks and the generic `copy` does not apply. Lists solve it with a
   view trait (`from_view`); `Tree` would need the same, generated (5).

7. **`Str` is a list of characters, but which characters?** Built: Rust `char`s (Unicode
   scalar values). `len` and `xs[i]` on a text then walk its UTF-8, so they are not quick,
   while the table says the store makes "a text as a list of characters, without copying"
   quick (only `rest` is). Is a text's `len` (section 10, "a text: `len`") its characters,
   its bytes, or its graphemes?

8. **`const` construction is not possible for every Rust type.** "A store must be able to
   make its values in `const` code": a `HashMap` cannot be built in `const` code, so the map
   and set stores keep a second, static form. A user's store that wraps a type with no
   `const` constructor cannot be the store of a set with known values; `rustc` refuses it at
   the `FromKnown` line. And `PoolVec` copies known members only when they are `Copy`.

9. **Order of a map's `fields`.** Section 10 says `fields` lists names that are numbers
   first, in order, then the rest alphabetically. A `HashMap` has no order, so `fields` and
   `keys` of a map must sort `pairs()`; the map stores do not keep that order.

10. **"Same value" when making a map from pairs.** Built with Rust's `PartialEq`, so two
    pairs `[k, NaN]` give `NotUnique`, and `0.0` and `-0.0` count as the same value. The
    book's `eq` for floats is not spelled out.

11. **`List.build.rust: "graph_std::VecList";`** names a store without its member type, while
    `Readings.build.rust: "firmware::PoolVec<Reading, 64>";` names it whole. Assumed above: the
    generator adds the member store when the path has no arguments. The book should say which form is
    meant.
