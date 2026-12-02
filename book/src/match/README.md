# Match

`match` finds out which set a value is in. Each arm is a pattern and a result, and each
arm is a scope: the names its pattern makes (those nothing around says anything about,
[Taking apart](../data/taking-apart.md)) are new, and inside the arm they are known to be in
the arm's set. This is how something wide becomes something narrower.

```graph
sign: {
    n: Int32,
    word: match n {
        0   => "zero",
        > 0 => "positive",
        _   => "negative",
    },
};

size: {
    n: Int32,
    word: match n {
        > 100 => "large",
        > 10  => "medium",  // 11 to 100: a value above 100 took the arm above
        _     => "small",
    },
};
```

```text
s: { n: Int32, w: match n { > 0 => 1, > 3 => 2, _ => 0 } };
warning[W-ARM-NEVER]: this arm is never taken: the arm `> 0` (line 1) above it fits every value it would
  = because: the arms are tried top to bottom, and the first that fits is taken (section 5)
  = help: remove the arm, move it above, or narrow the arms above it
```

As the program runs, a `match` is Rust's: the arms in the order written.

- **The arms are tried top to bottom, and the first the value fits is taken**, as in Rust,
  Haskell, OCaml and Elm. Two arms may overlap: a value in both takes the one written
  first. Inside an arm, the value is known to be in the arm's set and in none of the sets of
  the arms above it. The test is made by the compiler when the value is known, and as the
  program runs when it is an input, one value the host gives
  ([What arrives while the program runs](../compile-and-run-time/what-arrives-while-the-program-runs.md)).
- **A set flows through the arms in order.** A field nobody narrows is its set
  ([Given and computed fields](../structs/given-and-computed-fields.md)), and a `match` on
  a set splits it: each arm takes the part of what is still left that its pattern holds,
  a name the arm makes is that part, and an arm left nothing gives nothing. The `match` is
  the union of what each arm gives for its part. First still wins: a part two arms hold
  goes to the one written first. Read in the program, `sign.word` is
  `"zero" | "positive" | "negative"`: `0` takes `0` from `Int32`, `> 0` the numbers above
  it, and `_` the rest. With `clamp` ([What arrives while the program runs](../compile-and-run-time/what-arrives-while-the-program-runs.md)),
  `m: Int8 => m` takes the `Int8`s (so `m` is an `Int8`), `> 127` what is above them, `_`
  what is below, and `clamp.value` is `Int8 | 127 | -128`, which is `Int8`. For one value
  this is the rule above: the whole value goes to the first arm that holds it. Run from
  Rust, `n` is an input, and the `match` gives the same set.
- **An arm that is only `_`, or only a new name, fits every value.** Written last, it takes
  every value no arm above it fits, and inside it the value is known to be in none of their
  sets.
- **An arm the arms above it always take first is never taken**, and the compiler says so
  (`W-ARM-NEVER`), naming the arms above that cover it: an arm after `_`, `> 3` after
  `> 0`, or `_` after arms that already cover every value the `match` is given. It is a
  warning: the program builds. A value known while compiling is not judged by it: that the
  arm is not taken for one value says nothing of the others.
- **A name in an arm is read when something in scope says something about it.** `None`,
  `Str`, a name of the file, a field of the struct around, a name an outer arm made: the
  arm then asks whether the value is in that name's value. Any other name is new and names
  the part. `[a, a]` asks for two equal members. An arm that can never match, whatever it
  is given (`number: Number` where `number` is a struct), does not build
  (`E-PATTERN-NEVER`, [Taking apart](../data/taking-apart.md)).
- **The arms must cover everything the value may be**: its set, narrowed by what the
  struct says about it, as an input may be any of it. What is left of the set after the
  last arm must be nothing: `match n { 0 => "zero", > 0 => "positive", < 0 => "negative" }`
  covers `Int32`, and `match n { m: Int8 => m, > 127 => 127 }` does not build (`E-MATCH`:
  no arm takes the numbers below -128). A value known to be 5 needs only an arm for 5. To give no
  result for some values, say so: narrow the input (`n: Int32: > 0`), or write
  `_ => never`. Then those values have no struct ([Given and computed fields](../structs/given-and-computed-fields.md)), and Rust's door refuses them
  ([Rust](../rust/README.md)).
- **Inside an arm, the name matched is the arm's part of it.** Where the value matched is
  written as a name or a field read (`n`, `x.y`), the arm's result reads it as the part of its
  value the arm takes: in the arm's set and in none of the sets of the arms above it. With
  `n` a `Nat`, in `match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] }` the last arm's
  `n` is a whole number of at least 2, so `n - 1` is at least 1. It is the same name, known
  there to be in less, as a TypeScript or Kotlin variable is after a test: `^n` still names
  the `n` it hides. A name the arm's pattern makes is new (`m: Int8 => m` names `n` as an
  `Int8`), and `n` is narrowed beside it. Nothing else is: a field worked out from `n` outside
  the `match` is worked out from all of `n`. A value that is one value has no part to narrow
  to: it goes whole to the arm it fits.

```graph
previous: {
    n: UInt8,
    value: match n {
        0 => 0,
        _ => n - 1,  // n is 1 to 255 here: never below 0
    },
};
```

An arm's pattern is the pattern of [Taking apart](../data/taking-apart.md). It can take the value
apart and name the pieces:

```graph
describe: {
    v: _,
    word: match v {
        0      => "zero",
        [p, q] => "a pair",
        []     => "empty",
        Str    => "text",
        _      => "something else",
    },
};
```

If the value matched is written with a struct, put it in parentheses, since `{` after the
value starts the arms.

`x is P` asks the same question as a `match` with one arm, and gives a Bool: it is short for
`match x { P => true, _ => false }`. On a set it is `true` when all of it is in `P`, `false`
when none of it is, and `true | false` when part of it is. Any pattern can stand after `is`:

```graph
adult: age is Adult;
ok:    name is r"[a-z]+";
small: n is < 4;  // the same as n < 4
known: c is in colours;
digit: n is in 0..=9;
```

`is` binds as the comparisons do.
