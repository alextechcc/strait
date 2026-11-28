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

- **An arm fits when the whole value is in the arm's set.** The test is made on the value
  itself: by the compiler when the value is known, or is a set (a field nobody narrows is
  its set, [Given and computed fields](../structs/given-and-computed-fields.md)), and as
  the program runs when it is an input, one value the host gives
  ([What arrives while the program runs](../compile-and-run-time/what-arrives-while-the-program-runs.md)).
  Read in the program, `sign.word` is `"negative"`: `n` is the set `Int32`, which neither
  `0` nor `> 0` holds all of, and `_` does. Run from Rust, `n` is an input, and each arm
  may be taken.
- **The arms are tried top to bottom, and the first the value fits is taken**, as in Rust,
  Haskell, OCaml and Elm. Two arms may overlap: a value in both takes the one written
  first. Inside an arm, the value is known to be in the arm's set and in none of the sets of
  the arms above it.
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
  struct says about it, as an input may be any of it. A set no arm holds the whole of has
  no arm to take: `match n { 0 => "zero", > 0 => "positive", < 0 => "negative" }` covers
  `Int32` for Rust's `n`, but read with `n` nobody narrows it has no value. A value known to be 5 needs only an arm for 5. To give no
  result for some values, say so: narrow the input (`n: Int32: > 0`), or write
  `_ => never`. Then those values have no struct ([Given and computed fields](../structs/given-and-computed-fields.md)), and Rust's door refuses them
  ([Rust](../rust/README.md)).
- **An arm does not narrow the value matched.** It names a new value: in
  `match n { m: Int8 => m, … }`, `m` (a new name) is `n` as an `Int8`, and `n` is still
  whatever it was.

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
`match x { P => true, _ => false }`. Any pattern can stand after `is`:

```graph
adult: age is Adult;
ok:    name is r"[a-z]+";
small: n is < 4;  // the same as n < 4
known: c is in colours;
digit: n is in 0..=9;
```

`is` binds as the comparisons do.
