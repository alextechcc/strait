# Match

`match` finds out which set a value is in. Each arm is a pattern and a result, and each
arm is a scope: the names its pattern makes (those nothing around says anything about,
[Taking apart](../data/taking-apart.md)) are new, and inside the arm they are known to be in
the arm's set. This is how something wide becomes something narrower.

```graph
sign: { n: Int32,
    word: match n {
        0   => "zero",
        > 0 => "positive",
        _   => "negative",
    },
};
```

- **An arm fits when the value is known to be in the arm's set.** The test is made on the
  value itself, by the compiler if the value is known then and as the program runs if
  not.
- **The arms are not tried in order.** A value must not fit two arms. If the compiler
  cannot see that none will, the program does not build, so the order you write them in
  never matters.
- **An arm that is only `_`, or only a new name, is taken when no other arm fits.** There
  is at most one. Inside it, the value is known to be in none of the other arms' sets. When
  another arm fits every value the `match` is given, it is never taken, and the compiler
  says so (`W-ARM-NEVER`).
- **A name in an arm is read when something in scope says something about it.** `None`,
  `Str`, a name of the file, a field of the struct around, a name an outer arm made: the
  arm then asks whether the value is in that name's value. Any other name is new and names
  the part. `[a, a]` asks for two equal members. An arm that can never match, whatever it
  is given (`number: Numeric` where `number` is a struct), does not build
  (`E-PATTERN-NEVER`, [Taking apart](../data/taking-apart.md)).
- **The arms must cover everything the value is known to be**: its set, narrowed by what
  the struct says about it. A value known to be 5 needs only an arm for 5. To give no
  result for some values, say so: narrow the input (`n: Int32: > 0`), or write
  `_ => never`. Then those values have no struct ([Given and computed fields](../structs/given-and-computed-fields.md)), and Rust's door refuses them
  ([Rust](../rust/README.md)).
- **An arm does not narrow the value matched.** It names a new value: in
  `match n { m: Int8 => m, … }`, `m` (a new name) is `n` as an `Int8`, and `n` is still
  whatever it was.

An arm's pattern is the pattern of [Taking apart](../data/taking-apart.md). It can take the value
apart and name the pieces:

```graph
describe: { v: _,
    word: match v {
        0         => "zero",
        [p, q]    => "a pair",
        []        => "empty",
        Str       => "text",
        _         => "something else",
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
small: n is < 4;                   // the same as n < 4
known: c is in colours;
digit: n is in 0..=9;
```

`is` binds as the comparisons do.
