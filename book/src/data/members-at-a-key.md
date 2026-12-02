# Members at a key

Reading a member that a rule gives: `x[k]` with any key.

There is one read: **the member of a value at a key.** `x.name` is that read with the key
written as a name; `x[k]` is the same read with the key worked out, any value. `x["title"]`
is `x.title`, and `xs[0]` is the first member of a list ([Lists](lists.md)).

A value's members are given one by one (`title: "milk"`), or by a rule over a set of keys,
`{ k: T for k in S }` ([Rules](../for/rules.md)). A rule writes no member. It says what the
member at any key in `S` is: reading `[x]` of it, with `x` in `S`, is `T` with `k` standing
for `x`.

```graph
double: { n: n * 2 for n in Int };

a: double[4];   // 8
b: double[-3];  // -6
```

`double` holds no member, and has one at every whole number. A computation with an input is
such a member: the input is the key.

## Any set of keys

The keys of a rule are any set: texts, numbers, structs, a type of your own. With several
inputs, the key is a struct of them:

```graph
joined: {
    key: (join: { parts: key.parts, by: key.by }).text
    for key in { parts: [Str; _], by: Str }
};

dashed: joined[{ parts: ["a", "b", "c"], by: "-" }];  // "a-b-c"
```

A member a type gives each of its values, with an input, is a rule written in the type. The
name of the value ([Naming the value being defined](../names/naming-the-value.md)) reads
the value the member is read from:

```graph
Money: m: {
    cents: Int,
    plus:  { other: Money: { cents: m.cents + other.cents } for other in Money },
};

a:     Money: { cents: 300 };
b:     Money: { cents: 450 };
total: a.plus[b];  // Money: { cents: 750 }
```

`a.plus` is the rule with `m` standing for `a`. `b` is a `Money`, so `a.plus[b]` is what the
rule writes with `other` standing for `b`: a `Money` of 750 cents, which has a `plus` of its
own (`a.plus[b].plus[a]` is 1050 cents).

## What a read gives

- **A key in the rule's set** gives what the rule writes, with its name standing for the key.
- **Two rules about one key** both say something of its member: the member is in both
  sets, as a field written twice is ([Combining](../set-operations/combining.md)).
- **A key no rule is about** gives `None`, as a position past the end of a list does, and
  `??` gives another value in its place:

  ```graph
  half:  { n: n / 2 for n in Int: % 2 == 0 };
  three: half[6];       // 3
  none:  half[7];       // None
  some:  half[7] ?? 0;  // 0
  ```

  A name written in the program that nothing gives is still refused when compiling, as
  `.name` is: `half.x` and `half["x"]` do not build.
- **A set of keys** gives the set of the members at them: `double[1 | 2 | 3]` is
  `2 | 4 | 6`, and `half[2 | 3]` is `1 | None`.

## Each member is worked out once

A rule keeps each member it was asked for, by its key. A rule that reads its own members
works each of them out once, however many reads lead to it:

```graph
fib: {
    n: match n {
        0 => 0,
        1 => 1,
        _ => fib[n - 1] + fib[n - 2],
    }
    for n in Nat
};

big: fib[90];  // 2880067194370816120
```

`fib[90]` works out the 91 members from `fib[0]` to `fib[90]`, each once. A member that
reads itself, as `{ n: loop[n] + 1 for n in Int }` would, has no value.

## Lists

A list's members are at its positions, `rest` that many times and then `first`
([Lists](lists.md)): a list is made with `Cons` and `Empty`, not with a rule, and `xs[i]`
reads it as before. A `for` in braces over a list or a range that ends still writes one
field for each member ([Walking with for](../for/structs.md)); a rule is a `for` over a
set that is not walked.

## In Rust

A member read at a key known when compiling leaves nothing: `fib[90]` is a constant. A rule
read at a key that arrives while the program runs is worked out where it is read, as any
other step: `twice: { n: Int32, d: double[n] }` is `n * 2`.

A rule that reads its own members at such a key is a Rust `fn` that recurses. Its answer's
set is needed before the answer is worked out, so such a rule says the set of its members
first, as a field of a struct that combines with itself does
([A name that mentions itself](../sets-and-self/a-name-that-mentions-itself.md)):

```graph
fib: {
    n: UInt64: match n {
        0 => 0,
        1 => 1,
        _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
    }
    for n in Nat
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
key is narrowed (a `match` on `n`) or `??` gives another value.

The `fn` keeps no answers unless the program says so, with the setting of the definition
that holds the rule ([What the compiler makes](../rust/what-the-compiler-makes.md)):

```graph
fib.build.memoize: Memoized;
```

Then the `fn` is given a table of its answers by key, kept by the struct that reads it, and
each member is worked out once, as in the evaluator.

A member of a value, a method in Rust (`a.plus(b)`), is not built yet: see
[Not built yet](../limits/not-built-yet.md).
