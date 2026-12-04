# What the compiler makes

The Rust form of a name Rust sees, when you do not choose it, and how a definition is made.

How a name Rust sees looks in Rust is the compiler's choice, unless you choose it with
`Name.build.rust: "rust::Path";` ([Choosing the Rust form](choosing-the-rust-form.md)). Its defaults:

| In the language | In Rust, by default |
| --- | --- |
| a known number, text or Bool | a constant |
| `Int8` … `UInt64`, `F32`, `F64`, `Bool`, `Str` | `i8` … `u64`, `f32`, `f64`, `bool`, `String` |
| an exact number beside an `F64`, known when compiling (`x * 0.2`) | the `f64` nearest it, a constant (`x * 0.2`) |
| `0..=255`; `1..=31` | `u8`; an integer that holds the range, tested against its two ends when Rust gives it |
| a known exact number that is not whole, such as `1 / 3` | a constant `Ratio<i32>`, `Ratio<i64>` or `Ratio<i128>` (the narrowest that holds it) |
| an exact number that arrives while the program runs, whose numerator and denominator the compiler can bound, such as `n / 4` or `cents / people` for `Int32`s | a `Ratio` of the narrowest integers that hold every step of the work |
| `Rational`, and an exact number made from one, which nothing bounds | `BigRational` |
| a struct | a struct of the fields that are given and are sets of more than one value |
| `[T; _]`, and a list of any length | `Vec<T>` |
| `[T; <= 64]`, `[T; >= 1]` | `Vec<T>`, its length tested when Rust gives it |
| `[T; 3]`, and a list of known length whose members have one Rust type | `[T; 3]` (a constant when known) |
| `[Str, Int32]`, and a list of known length whose members differ | `(String, i32)` |
| `[A, B, C; _]` | `Vec<(A, B, C)>`, or a `Vec` of a struct when the parts need names |
| `[Header, ..[A, B; _], Checksum]` | a tuple of the parts: `(Header, Vec<(A, B)>, Checksum)` |
| `[..[A; _], Sep, ..[B; _]]` | a tuple of the parts: `(Vec<A>, Sep, Vec<B>)` |
| `[A \| B; _]` | a `Vec` of an `enum`: a tag for each member |
| `[A; _] \| [B; _]` | an `enum` of `Vec`s: one tag for the whole list |
| `T \| None` | `Option<T>` |
| a value whose entries arrive with it, like `Prices[k: Str]: Int32`, that the program only reads at keys | `HashMap<String, i32>`, named as the program names the set (`pub type Prices = HashMap<String, i32>;`) |
| a number worked out as the program runs | the narrowest of `i32`, `i64` and `i128` that holds every value it can have (`len` of `[T; <= 4]` is an `i32`, a sum of four `Int32`s an `i64`) |
| `Int32 \| Str`, `Int32 \| Str \| None`: values of different Rust types | `enum { Int32(i32), Str(String), None }`: a variant for each kind of value, named for its type, and one for each id |
| a `Template` (`f"…"`) | the text it is, a `String` |
| an `Html` | its `html`, a `String` |
| a choice of ids, like `Mode: Fast \| Slow` | `enum Mode { Fast, Slow }` |
| a visible set of many values of one Rust type narrower than it, like `Count: in 0..=99` or `level: Int32: >= 0` | a type of its own, named for the set, that only its `new` makes (`pub struct Count(i32);`, `Count::new(v) -> Result<Count, Refusal>`); another name of the same set is an alias (`pub type Age = Count;`) |
| a visible set that is all of its Rust type, like `Byte: in 0..=255` | the type, named: `pub type Byte = u8;`, and no test |
| a choice of structs with a field that tells them apart, like `Step` ([Compile time and run time](../compile-and-run-time/README.md)) | `enum Step { Inc(Inc), Dbl(Dbl) }` |

Exact numbers that are not whole come from the `num-rational` crate through graph-std,
behind its features `rational` (`Ratio`) and `bigrational` (`BigRational`), which the `graph`
crate passes on: a program whose values are whole numbers, texts and `F64`s depends on no
number crate. Generated code that keeps a `Ratio` names `graph_std::RationalFeature`, so a
crate without the feature is told which to switch on.

A choice of values whose Rust types differ is an `enum` with a variant for each kind of value,
named for its type (`Int32(i32)`, `F64(f64)`, `Str(String)`, `Bool(bool)`, a struct's
name, a list's for its members, `Empty` for the list of none, `[]`), and a variant for each
id, as a programmer would write it.
An output can mix a success value with error structs: `UInt16 | EmptyInput | NotInteger`
keeps a number or one of those records. Its inferred enum includes only the alternatives
the output can produce, even when a shared error set names more errors.
The variants come in one order, whatever order the set is written in: numbers, Bools, texts,
lists (by their members), values of stores, then the ids.
Values whose Rust types join into one are one kind: `Int8 | Int32` is an `i32`, and one kind
of value with some ids keeps its one variant `Value(T)` (`enum { Value(i32), Fast, Slow }`).
It is named after the program's name for a set of that Rust form (`Cell: Int32 | Str;` is
`enum Cell`), else after where it is (`OneX` for the field `x` of `one`), and it is `Copy`,
`Eq` and `Hash` when each variant's type is. A `match` on such a value is a Rust `match` on
the `enum`, each arm the variant it asks for with the value bound:

```graph
one: { x: (Int32: > 0) | Str, n: match x { i: Int32 => i + 1, s: Str => s.len } };
```

```rust
pub enum OneX { Int32(i32), Str(String) }

fn n(x: &OneX) -> i64 {
    match x {
        OneX::Int32(i) => *i as i64 + 1,
        OneX::Str(text) => text.chars().count() as i64,
    }
}
```

`[Int32 | Str; _]` is a `Vec` of such an `enum`, a tag for each member. `[F64; _] |
[Str; _]` is an `enum` of `Vec`s, `{ F64(Vec<f64>), Str(Vec<String>) }`, one tag for the
whole list. The empty list is in both sets, so Rust may give it as either variant: the
program sees one empty list either way, and a `match` on its members takes neither variant's
arm. A list the program gives to Rust in such a set is in the first variant that holds it, so
an empty one is in the first variant. The door tests the variant Rust gives against that
variant's set: `[F64; <= 3] | [Str; _]` tests the length of the floats only.

A list's Rust form follows the shape it is written in, so a program pays only for what it
leaves open: a count that is known needs no length kept, a group that repeats is kept as
groups, so a half group cannot be there to test, and a choice made once for the whole list
costs one tag, not one for each member. What the Rust type cannot say, such as a length of
at most 64 kept in a `Vec`, or members `> 0`, is tested when Rust gives the value. Two ways
of writing one set may get different Rust forms (`[F64, F64, F64; _]` is a `Vec`
of triples, `[F64; _]: [_, _, _; _]` a `Vec` of floats whose length is tested): the
shape written is how the program says what to keep. The language still sees the list it
wrote: a `Vec` of triples is a list of numbers whose `len` is three times as many, and
`[head, ..body, sum]` taking `(Header, Vec<(A, B)>, Checksum)` apart reads the three parts
where they are kept. A list given by Rust is tested against a set made of parts as the
compiler reasons about it: the members are read once, front to back, each asked once which
of the set's member sets it is in; a test that only counts members (`[_, _, _; _]`) reads
only the length.

A visible set of many values has no one value to be a constant. When it is all of its
members' Rust type, its Rust form is that type, named for the set in UpperCamel, as a
program's name for a pool is (`pub type Window = PoolVec<u16, WINDOW_LEN>;`). When the set
says more than the type, it is a type of its own: a struct of one private field that only
its `new` makes, and `new` refuses a value not in the set with a `Refusal` that names the
set. Whatever holds a `Count` holds a number in `0..=99`, and has nothing left to test ("parse,
don't validate"). `get` gives the value back. The same set is one type whatever names it
(`Age: Count;` is `pub type Age = Count;`), and an input of a struct Rust runs whose set is
narrower than its Rust type is of that set's type, so a value passes from one struct to
another as it is.

```graph
Count: in 0..=99;
level: Int32: >= 0;
Byte:  in 0..=255;
Count.build.visible: true;
level.build.visible: true;
Byte.build.visible: true;
```

```rust
pub struct Count(i32);
impl Count {
    pub const REFUSAL: Refusal = Refusal::new("Count", "", "`x >= 0 && x <= 99` does not hold", 1, 0);
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        if matches!(v, 0..=99) { Ok(Self(v)) } else { Err(Self::REFUSAL) }
    }
    pub const fn get(self) -> i32 { self.0 }
}
pub struct Level(i32);   // the same, with `v >= 0`
pub type Byte = u8;
```

A set whose members have no one sized Rust type (`Int: > 0`, `Int32 | Str`) has no Rust
item of its own; it is used where it is named.

A field known to be one value, like the `kind` that tells `Inc` from `Dbl`, and a
computed field, like their `result`, are not stored, so the Rust struct does not hold
them. A template is kept as the text it makes: its `template` is known, and its `values`
are what the text is made from, so Rust has only the text it is (a `String` made
with `format!`); an `Html` keeps its parts until its `html` is written. `Int` and `Nat` values and
fields that hold sets have no default Rust form: what uses them must be known when the
program is compiled, or given a store with `Name.build.rust: "rust::Path";`.

An exact number that is not whole keeps its exact value in Rust too: the same number the
compiler would work out ([Compile time and run time](../compile-and-run-time/README.md)).
The `Ratio` and `BigRational` types are the `num-rational` crate's, named through
`graph_std`. The compiler follows the numerators and denominators through the arithmetic:
`cents / people`, for `cents: Int32: >= 0` and `people: Int32: >= 1: <= 12`, has a
numerator at most `cents` and a denominator at most 12, so it is a `Ratio<i32>` made by
`Ratio::new(cents, people)`; `a / b` for an `Int64` `a` needs `i128`s (the numerator may be
2^63); `q + 1 / 7` needs the product of the two denominators. The type is chosen so that no
step of `Ratio`'s own `+`, `-`, `*`, `/` and comparisons can overflow, so none is tested as
the program runs. An input in `Rational` (with bounds or not, such as `Rational: >= 0`)
says nothing of its denominator, so it is a `BigRational`, of its set's own type
(`Amount(BigRational)`, tested by `Amount::new`), and what is made from it is one too. A number narrowed to a sized set of whole numbers
(`Int32: n / 2`) is refused when it is not in it, never cut or wrapped.

```graph
THIRD:  1 / 3;
split:  { cents: Int32: >= 0, people: Int32: >= 1: <= 12, each: cents / people };
scaled: { amount: Rational: >= 0, by: Int32: >= 1: <= 8, out: amount * by / 3 };
```

```rust
pub const THIRD: Ratio<i32> = Ratio::new_raw(1, 3);

fn each(cents: i32, people: i32) -> Ratio<i32> {
    Ratio::new(cents, people)
}

fn out(amount: &BigRational, by: i32) -> BigRational {
    amount * BigInt::from(by) / BigInt::from(3)
}
```

## How a definition is made: `build`

How a definition is made is said apart from what it means, in its **settings**: the fields of
its `build`. A setting changes what the Rust costs, or what Rust sees of it, never what a value
is. Each is read by a part of the postlude ([The prelude](../library/prelude.md)), given the
definition's settings and nothing else of the program; a setting nothing says is its whole
set, and the postlude chooses.

| Setting | What it says | Left alone |
| --- | --- | --- |
| `visible: true` | Rust sees the name: a Rust item of its name ([Rust](README.md)) | nothing is visible |
| `rust: "i32"` | the Rust type that keeps the set's values, as Rust writes it ([Choosing the Rust form](choosing-the-rust-form.md)) | the compiler chooses, as the table above says |
| `memoize: Memoized`, `Recomputed`, `LRU: { capacity: 1000 }` | how what it works out is kept (`Memoization`) | the postlude chooses, below |
| `parallel: Parallel`, `Sequential` | whether its independent work runs at once (`Parallelism`) | `Sequential` |

A definition says its settings in its own braces, `App: { …, build: { memoize: Memoized } }`,
which is a field of `App` like any other, or by a path at the top of a file,
`App.build.memoize: Memoized;`, which is said about the name and narrows nothing
([Conditions](../set-operations/conditions.md)). The path reads the same for any name the
file sees: a struct, a set that is not a struct (`Count.build.visible: true;`), a name of the
library (`Int32.build.rust: "i32";`, as the prelude says it) or of an included file. Both
places combine, as pieces of one definition do: two that say otherwise do not build.

```graph
App: { n: Int32, m: Int32, double: n * 2, total: double + m, label: f"{n} items" };
App.build.visible: true;
App.build.memoize: Memoized;  // later, by hand or by a profiler
```

`build` is said to the compiler: it is not an output, and Rust has no getter for it. Nor is
it data: `==` by fields and `{:?}` leave it out (a walk of the fields, `for [k, v] in
s.fields`, meets it, as any field it writes). A `build` that is not a struct of these settings, each in
its set, does not build, and the error names the setting:

```text
error[E-SETTING]: `App.build.visble` is not a setting (did you mean `visible`?): the settings are `memoize`, `parallel`, `rust` and `visible`
```

**`memoize`.** An output of a struct Rust runs is worked out when it is read. Whether it is
then kept, in a cell, until an input it reads changes (`Memoized`), or worked out again at
each read (`Recomputed`), is the struct's `memoize`. A struct that says none leaves the choice
to the postlude, which keeps a walk of a list or a text made, and works a few operations on
numbers out again (a cell costs about as much as they do). A text, a list or a struct Rust is
lent is always kept, to be lent. `LRU: { capacity }` is for the other kind of keeping, below.

**A table of answers.** A rule that reads its own members at keys that arrive as the program
runs (`fib[n: Nat]: …` reading `fib[n - 1]` and `fib[n - 2]`, read at an `n` Rust gives) is a
Rust `fn` that calls itself, given the key. What its `memoize` says is whether its members are
kept, by key, across every read: `Memoized` keeps every one (a `HashMap`), `LRU: { capacity }`
the `capacity` most recently used (graph-std's `Lru`: a member past it is forgotten, and worked
out again when read), and `Recomputed` none. Left alone, the postlude chooses by how many times
the work reads the rule's own members: once, as a chain does (`tri[n: Nat]: Nat: match n { 0 =>
0, _ => n + tri[n - 1] }`), nothing is read twice, so nothing is kept; more, and the same keys
may be read many times, so the 65 536 most recently used are kept. (A rule that reads itself
only a few keys back is a loop instead, below.)

```graph
fib[n: Nat]: UInt64: match n {
    0 => 0,
    1 => 1,
    _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
};
fib.build.memoize: LRU: { capacity: 1000 };
nth: { n: UInt8, number: fib[n] };
nth.build.visible: true;
```

```rust
fn fib(n: u8, answers: &mut ::graph_std::Lru<u8, u64>) -> u64 {
    if let Some(v) = answers.get(&n) {
        return *v;
    }
    let v = if n == 0 { 0 } else if n == 1 { 1 } else {
        match fib(n - 1, answers).checked_add(fib(n - 2, answers)) {
            Some(t) => t,
            None => 0,
        }
    };
    answers.insert(n, v);
    v
}
```

The struct Rust runs keeps the table (`fib: RefCell<Lru<u8, u64>>`), lent to the `fn` while
it runs, and `nth`'s `number` is the `fn`'s answer at the `n` it is given. A member may need,
through its reads, the member at the same key: `hops[at: Nat]: UInt8: … hops[at * 2 % 7] + 1 …`
goes round from 1 (1, 2, 4, 1, …). Such a member needs itself, so it has no value, in Rust as
in the language; where the compiler sees the round while it works the rule out, the program
does not build (`E-NEVER`). Where every chain of reads is seen to end, because the key is less
at every read (`fib`'s `n - 1` and `n - 2`) or more at every read, and a sized whole number has
a least and a greatest value, the `fn` is as above. Where it is not, the `fn` marks the keys it
is working a member out for (a `HashSet` beside the table, since a table may forget a member but
must not forget a mark), and a read of a key it has marked is an `Err` (`graph_runtime::Trap`),
passed on with `?`: the output is a `Result`, and the program does not run until Rust's stack
ends.

```rust
fn hops(at: u8, asking: &mut HashSet<u8>) -> Result<u8, Trap> {
    if !asking.insert(at) {
        return Err(Trap { failure: "`hops`'s `value` asks for itself with the same `at`: it has no value".into() });
    }
    let v = if at == 0 { 0 } else { hops((u16::from(at) * 2 % 7) as u8, asking)?.checked_add(1).unwrap_or(0) };
    asking.remove(&at);
    Ok(v)
}
```

Which answers are kept never changes what a value is; a test checks the three agree with the
evaluator.

A rule that reads its own members only a few keys back (`fib[n: Nat]: … fib[n - 1] + fib[n -
2] …`, read at a key from Rust) is a recurrence, and left alone it is no `fn` that
recurses but one loop from its least key up, keeping only the members its reads reach back to
in locals: the postlude's `folds` pass chooses so from how the rule reads itself, as [Members at
a key](../data/members-at-a-key.md#a-recurrence-in-a-loop) shows. A rule whose `memoize` says
`Memoized`, `LRU` or `Recomputed` is the `fn` above, as it says.

**`parallel`.** The language has no order: the members of a walk whose work does not read each
other may be worked out at once. A struct Rust runs that says `parallel: Parallel` has each
such walk whose work for each member is more than a few operations (it walks a list, makes a
text or recurses) run on several threads, by [rayon](https://docs.rs/rayon), which splits the
work only where it pays: a map (`par_iter().map`), a filter (`filter`, the members kept in
their order), a test of every member (`all`), and a sum of whole numbers, worked out in the
same walk as the members it adds (`map(…).sum()`, no list made between). A walk whose members'
work is a few operations stays one loop (a thread costs more than it saves). Each thread is
given at least 64 members (`at_least`, rayon's `with_min_len`): a list that arrives shorter is
walked on the thread that asks, and one whose set keeps it shorter (`[Int32; <= 32]`) is never
walked at once. Left alone, the postlude chooses `Sequential`: it is not told how long a list
that arrives is, and a program that runs nothing at once needs no threads. The sequential form
is the meaning, and the two give the same lists, in the same order.

A sum of floats is the one answer that may differ: its additions come in another order, and
the last bits of a float sum depend on the order. It is worked out at once only where the
struct itself says `Parallel`, and then `W-FLOAT-ORDER` says so (silence it where it is meant;
say `Sequential` to keep the order).

```graph
Scores: {
    points:  [Int32; _],
    labels:  [f"{p} points" for p in points],
    doubled: [p * 2 for p in points],
};
Scores.build.visible: true;
Scores.build.parallel: Parallel;
```

`labels` makes a text for each member, so it runs at once; `doubled` is a few operations a
member, so it stays one loop:

```rust
pub fn labels(&self) -> &VecList<String> {
    self.labels.get_or_init(|| {
        use graph_std::rayon::prelude::*;
        VecList::from_vec(self.inputs.points.as_slice().par_iter().with_min_len(64).map(|p| format!("{p} points")).collect())
    })
}
```

Rust's threads come from graph-std's feature `parallel` (the `graph` crate's too): generated
code that runs a walk at once names `graph_std::ParallelFeature`, so a crate without it is told
which to switch on, and a program that runs nothing at once depends on no thread pool.

### How the program is compiled: `mode` and `passes`

A setting is said of one definition. Two more settings are said of the whole program, among its
own statements (or in its tuning file, below), and read by the postlude's passes:

- **`mode`**: `mode: Debug;` keeps the generated Rust close to the program: every step a step
  of its own, named, no count folded into the field that reads it, no row dropped; `mode:
  Release;` takes every pass. Left alone, each pass chooses, as `Release` does. (`mode` is
  in `CompilerMode`, `Debug | Release`; a program's own `mode` of another set is its own
  value, and says nothing to the compiler.)
- **`passes`**: one field for a pass, `false` to switch it off, or a struct of its own
  settings: `passes: { kept: false, parallel: { at_least: 10000 } }`. The passes a program
  may name are `kept` (what is stored of a list that grows, [Step by
  step](../state/machines.md#what-is-kept)), `parallel` (`false`: nothing runs at once,
  whatever a struct says, for a target with no threads; `at_least`: the fewest members a
  thread is given), `inlining` (`false`: every step named) and `folds` (`false`: a rule that
  reads its own members a few keys back is a `fn` that recurses, not a loop over its window,
  [Members at a key](../data/members-at-a-key.md#a-recurrence-in-a-loop)). A pass switched on
  by name is on in `Debug` too; another name does not build (`E-SETTING`).

```graph
Steps: {
    n:       Int32,
    m:       Int32,
    xs:      [Int32; _],
    total:   (n * 2) + m,
    tripled: [x * 3 + n for x in xs],
    big:     (n * 3) > m,
};
Steps.build.visible: true;
mode: Debug;  // `n * 2` a step of its own, which `total` reads
```

What a value is never depends on the mode or the passes: a test builds programs both ways and
checks they agree with the evaluator.

### A tuning file

How a program is made can be said apart from what it means, in a file of its own: its
**tuning file**, written by hand or by a profiler. The root file reads the program as two
files, `include ["main.graph", "tuning.graph"] as main;` ([The prelude](../library/prelude.md)):
`main.graph` is the program being compiled, and `tuning.graph` is read as more statements of
it, so what it says about `App` is said about the program's own `App`, as a statement in the
program's file would be ([Saying it in pieces](../names/saying-it-in-pieces.md)).

```graph
// app.graph: what the program means
App: { n: Int32, m: Int32, double: n * 2, total: double + m, label: f"{n} items" };
App.build.visible: true;
```

```graph
// app.tuning.graph: how it is made
App.build.memoize: Recomputed;  // cheap, read often: no cells
```

Where the tuning file is, the host says: `cargo graph lint --tuning app.tuning.graph
app.graph` (and `expand`, `dot`, `repl`, `run`); in a notebook, the tab named `tuning.graph`.
A host told of none reads none. `graph!` is given only its tokens, so it lists the files
itself: `include ["app.graph", "app.tuning.graph"];` reads any files as one file, the way the
root reads the program.

A tuning file only adds: it narrows, it never replaces. One that says otherwise than the
program does not build, and the error names both files:

```graph
// app.graph
App: { n: Int32, build: { memoize: Memoized } };
```

```graph
// tuning.graph
App.build.memoize: Recomputed;
```

```text
error[E-NEVER]: the condition `App.build.memoize: Recomputed` does not hold: `App.build.memoize` is `Memoized`, but it needs to be in the set `Recomputed`
 --> app.graph:2:1
  |
2 | App: { n: Int32, build: { memoize: Memoized } };
  | ^^^
  = because: at line 2 of `tuning.graph`, read as part of the program: `App.build.memoize: Recomputed;`
```

Being more of the program, a tuning file may narrow anything. A setting changes only how the
program is made; anything else may change what it means, so that is warned about
(`W-TUNING-MEANING`; the settings are the fields the postlude names, `postlude.properties`).
Where it is meant, `// silence: W-TUNING-MEANING` at the end of the line says so.

```graph
App: { n: Int32, m: Int32, total: n + m };
App.m: 3;  // in the tuning file: W-TUNING-MEANING
```

Values known when the program is compiled are worked out then: by this compiler, or by
Rust `const` code it writes, which Rust runs in a `const {}` block. Which of the two is
the compiler's choice; the answer is the same.
