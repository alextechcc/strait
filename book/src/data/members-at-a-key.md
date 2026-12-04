# Members at a key

Reading a value's entries: `x[k]` with any key.

There are two reads, and they never meet. `x.name` reads a **field**, a name written in the
program. `x[k]` reads an **entry**, at a key worked out, any value. `x["title"]` is not
`x.title`, just as `xs[0]`, the first member of a list ([Lists](lists.md)), is no field of it.
A value has only the entries it writes; a struct that writes none has none, and `point["x"]`
does not build (`E-NO-ENTRIES`; its help is `point.x`). A field read by a name worked out is
read through `fields` ([Reading a field by its name](reading-a-field-by-its-name.md)).

A value's entries are written one by one (`close["("]: ")"` writes the entry at `"("`), or by a
rule over a set of keys, written with its key as a pattern in brackets after the name it gives
entries to, `name[k: S]: T;` ([Rules](../for/rules.md)): the definition looks like the read. A
rule writes no entry. It says what the entry at any key in `S` is: reading `[x]` of it, with
`x` in `S`, is `T` with `k` standing for `x`.

```graph
double[n: Int]: n * 2;

a: double[4];   // 8
b: double[-3];  // -6
```

`double` holds no field, and has an entry at every whole number. A computation with an input
is such an entry: the input is the key. Keys are texts or numbers, below 0 too (`neg[-2]`), and
a rule also takes structs, lists and tags as keys ([Any set of keys](#any-set-of-keys)).

Inside braces, `self[…]: v` writes the braces' own entries, and a walk in the key writes one
for each member walked. A record may hold fields and entries side by side, and they never meet:

```graph
counts: [["pear", 2], ["fig", 1]];

stock: {
    owner: "Ann",                           // a field
    self[item for [item, n] in counts]: n,  // entries, from data
};

who:   stock.owner;          // "Ann": the field
pears: stock["pear"] or 0;   // 2
named: stock["owner"] or 0;  // 0: no entry is at "owner"
```

## Any set of keys

The keys of a rule are any set: texts, numbers, structs, a type of your own. With several
inputs, the key is a struct of them:

```graph
joined[key: { parts: [Str; _], by: Str }]: (join: { parts: key.parts, by: key.by }).text;

dashed: joined[{ parts: ["a", "b", "c"], by: "-" }];  // "a-b-c"
```

The keys may be lists. A set of lists written in the `for`, or named by a definition, is the
keys of a rule over lists; the rule takes its key apart with a `match` and may read itself at
the key's rest:

```graph
Numbers: [Int; _];
product[xs: Numbers]: match xs { [] => 1, [x, ..rest] => x * product[rest] };

six: product[[1, 2, 3]];  // 6
```

(A field of the struct around that holds a set of lists is a list given later, and is walked as
that list: `s: { names: [Str; _], seen[m for m in names]: None }` writes an entry of `seen`
for each name it is given.)

A member a type gives each of its values, with an input, is a rule written in the type. Its
value reads the value the member is read from, the braces' `cents` or the whole value
([The whole value: `self`](../names/naming-the-value.md)):

```graph
Money: { cents: Int, plus[other: Money]: Money: { cents: ^cents + other.cents } };

a:     Money: { cents: 300 };
b:     Money: { cents: 450 };
total: a.plus[b];  // Money: { cents: 750 }
```

`a.plus` is the rule read from `a`, so `^cents` there is `a`'s (the inner `Money`'s own
`cents` hides it). `b` is a `Money`, so `a.plus[b]` is what the
rule writes with `other` standing for `b`: a `Money` of 750 cents, which has a `plus` of its
own (`a.plus[b].plus[a]` is 1050 cents).

## What a read gives

- **A key in the rule's set** gives what the rule writes, with its name standing for the key.
- **Two rules about one key** both say something of its member: the member is in both
  sets, as a field written twice is ([Combining](../set-operations/combining.md)).
- **A key with no entry**, one no rule is about and nothing writes, gives `None`, as a
  position past the end of a list does, and `or` gives another value in its place, `m[k] or
  d`:

  ```graph
  half[n: Int: % 2 == 0]: n / 2;
  three: half[6];       // 3
  none:  half[7];       // None
  some:  half[7] or 0;  // 0
  ```

  A text is a key too: no rule of `half` is about `"x"`, so `half["x"]` is `None`. A
  field is another matter: `half` has no field `x`, so `half.x` does not build.
- **A set of keys** gives the set of the members at them: `double[1 | 2 | 3]` is
  `2 | 4 | 6`, and `half[2 | 3]` is `1 | None`.

## Each member is worked out once

A rule keeps each member it was asked for, by its key. A rule that reads its own members
works each of them out once, however many reads lead to it:

```graph
fib[n: Nat]: match n {
    0 => 0,
    1 => 1,
    _ => fib[n - 1] + fib[n - 2],
};

big: fib[90];  // 2880067194370816120
```

`fib[90]` works out the 91 members from `fib[0]` to `fib[90]`, each once. A member that
reads itself, as `loop[n: Int]: loop[n] + 1;` would, has no value.

## A recurrence in a loop

`fib` reads its own members only a few keys back: at `n - 1` and `n - 2`, never further, and
its keys are every whole number from 0 on. Such a rule is a **recurrence**: its member at a
key needs only the few members before it. A member of it is worked out from the least key up,
in one loop, and only those few are kept on the way:

```graph
steps[n: Nat]: match n {
    0 => 1,
    1 => 1,
    2 => 2,
    _ => (2 * steps[n - 1] + steps[n - 3]) % 1000007,
};

ten: steps[10];     // 1255
far: steps[10000];  // 764688
```

`steps` reads back three keys at most, so `steps[10000]` works out `steps[0]`, `steps[1]`,
and so on up to `steps[9999]`, each from the three before it, keeping only the last three: the
work grows with the key, what is held does not, and no read waits on a chain of others. The
first arms, the keys 0, 1 and 2, are the members that read no other; each later key reads
keys the loop has passed. What a member is does not change: it is the member the rule gives
at that key, however it is worked out. A member the program reads itself (`ten`) is kept, as
before.

The compiler sees this in what the rule writes: every read of its own members at its key less
a number written there, the greatest of those numbers its **window**. The choice is the
postlude's `folds` pass ([What the compiler makes](../rust/what-the-compiler-makes.md)): a rule
that reads itself any other way (`fib[n / 2]`), or whose keys have no least or leave some out,
keeps each member as above, and so does one whose `build.memoize` says how its members are
kept.

A rule over lists that reads itself at the rest of its key is one too, its keys counted by
their lengths from `[]`: `running[rest]`, with `[x, ..rest]` the key taken apart, is one key
back, and `running[xs[2..]]` two. Read at a list of twenty thousand members, its members at the
list's tails are worked out from `[]` up, each from the one before:

```graph
running[xs: [Int; _]]: match xs {
    [] => { total: 0, count: 0 },
    [x, ..rest] => {
        before: running[rest],
        total:  before.total + x,
        count:  before.count + 1,
    },
};

r: running[[3, 4, 5]];  // total 12, count 3, and `before`, the member at [4, 5]
```

Its members are structs: each is worked out, its fields with it, while the member before it is
at hand. `before` is a field of the member, the member one step back, which a reader follows as
any field (`r.before.total` is 9).

## Lists

A list is a record whose entries are its positions, `0` up to its `len`
([Lists](lists.md)): `List: { len: Nat, self[i: Nat: < len]: _, … }`, so `xs[i]` reads the
entry at `i`, `None` where there is none. Its fields, `len`, `first`, `rest` and the others,
are read with `.`: `xs["len"]` does not build, and its help is `xs.len`. A walk after a name over a list or a range that ends
writes one entry for each member ([Walking with for](../for/structs.md)); a rule is a `for`
over a set that is not walked.

## In Rust

A member read at a key known when compiling leaves nothing: `fib[90]` is a constant. A rule
read at a key that arrives while the program runs is worked out where it is read, as any
other step: `twice: { n: Int32, d: double[n] }` is `n * 2`.

A rule that reads its own members at such a key is a Rust `fn` that recurses. Its answer's
set is needed before the answer is worked out, so such a rule says the set of its members
first, as a field of a struct that combines with itself does
([A name that mentions itself](../sets-and-self/a-name-that-mentions-itself.md)):

```graph
fib[n: Nat]: UInt64: match n {
    0 => 0,
    1 => 1,
    _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
};

nth: { n: UInt8, number: fib[n] };
```

`fib[n]`, with `n` given by Rust, is `fn fib(n: u8) -> u64`: its key is in the set of the
first key it is read at (`UInt8`), its answer in the set the rule says (`UInt64`). In the last
arm, `n` is what the arms above it left, a whole number of at least 2
([Match](../match/README.md)): the keys `n - 1` and `n - 2` are then keys of the rule. A member
past the set the rule says has no value, as any narrowing; here the rule says 0 instead. A rule
that reads itself and says no set is refused where it is read at such a key, with what to
write.

A member read at a key that may be outside the rule's keys may be `None`, and an operator
refuses it with that read named: written `{ n: Int8, r: h[n] + 1 }` with `h` a rule over the
even numbers, `h[n]` may be `None` (the odd keys), and the program does not build until the
key is narrowed (a `match` on `n`) or `or` gives another value.

`fib` is a recurrence ([A recurrence in a loop](#a-recurrence-in-a-loop)), so its `fn` is one
loop from the least key up, its window of two members in locals, as a Rust programmer writes
one:

```rust
fn fib(at: u8) -> u64 {
    let (mut back1, mut back2) = (0u64, 0u64);
    for n in 0..=at {
        let v = match n {
            0 => 0,
            1 => 1,
            _ => back1.checked_add(back2).unwrap_or(0),
        };
        (back1, back2) = (v, back1);
    }
    back1
}
```

No table, no recursion: read at a key of 65 535 (an `n` that is a `UInt16`), `fib` is that
many steps of a loop, and two numbers held. The members it keeps are numbers or Bools, which locals hold; a
recurrence of other members, and a rule that is no recurrence, is a `fn` that recurses.

A rule over lists that reads itself at the rest of its key, read at a list Rust gives, is the
same loop over the list's tails, from `[]` up: the member at `[]` first, then a step for each
member of the list from its oldest (the list is newest first, so from its end), each step from
the member before it. The rest of the key is never made, since nothing but the member the loop
keeps is read at it:

```graph
total[xs: [F64; _]]: F64: match xs {
    []          => 0f64,
    [x, ..rest] => total[rest] + x,
};

sum: { xs: [F64; _], total: total[xs] };
```

```rust
fn total(xs: &[f64]) -> f64 {
    let mut back1 = 0f64;
    for &x in xs.iter().rev() {
        back1 = back1 + x;
    }
    back1
}
```

Read at a list that grows as events arrive (a topic, or a walk of one), such a rule is one value
the program keeps, stepped by each new member and never worked out again from the start
([State: In Rust](../state/in-rust.md)). A member that is a struct of numbers, Bools and ids is
then a `Copy` struct named for the rule, whose `INIT` is the member at `[]` and whose `step` is
the member at one more member, from the member at the rest (`self`); what the step names the
member at the rest (`before`) is no field of it. The sensor's monitor is one ([What it compiles
to](../sensor/what-it-compiles-to.md)).

As for every rule that reads itself at keys not known when compiling, a rule over lists read at
a list that arrives while the program runs says the set of its members first (`total[xs: [F64;
_]]: F64: …`, `monitor[steps: [F64; _]]: { pressure: F64, smooth: F64, rate: F64 }: …`).

How such a `fn` keeps its answers is the setting of the definition that holds the rule
([What the compiler makes](../rust/what-the-compiler-makes.md)):

```graph
fib.build.memoize: Memoized;
```

Then the `fn` recurses, given a table of its answers by key, kept by the struct that reads it,
and each member is worked out once, as in the evaluator (`LRU: { capacity }` keeps the most
recently used, `Recomputed` none). Left alone, a rule that is no recurrence keeps the 65 536
most recently used when its work reads itself more than once, and none when it reads itself
once. `passes: { folds: false }`, or `mode: Debug`, makes a recurrence such a `fn` too.

A member of a value, a method in Rust (`a.plus(b)`), is not built yet: see
[Not built yet](../limits/not-built-yet.md).
