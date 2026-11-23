# Rules

Saying what every member of a struct is, whatever the members are called.

A `for` in braces over a list writes a field for each member. Over a set of names that
cannot be listed, such as `Str` or a regex, there is nothing to walk: it writes no field. It
says what any field with such a name is. That is a **rule**:

```graph
Ints_i: { [k, Int] for k in r".*_i" };              // any name ending _i is an Int
Deep:   { [k, (Int & > 5) | Deep] for k in Str };   // every member, at any depth
bigger: Deep & { a: 6, b: { c: 7 } };               // fine: 6, and a struct whose c is 7
```

`k` is each name the rule is about, and `T` (the second of the pair) may read it:
`{ [k, { name: k }] for k in Str }` says every member's `name` is its own name. A rule may
mention itself, as `Deep` does, to reach members at any depth.

**`&` narrows the fields that are there.** `Deep & { a: 6, b: { c: 7 } }` has the fields `a`
and `b`; each is also a `(Int & > 5) | Deep`. Names nobody gave are not fields: a running
struct has the fields it was given and no others ([Everything is lazy](../compile-and-run-time/everything-is-lazy.md)).
A field the rule leaves with nothing is an error that names the rule:

```text
small: Deep & { a: 3 };
error: in `small`, the field `a` has no value: `a` is 3, but `Deep` (line 2) says
every member is `(Int & (> 5)) | Deep`
```

A rule and written fields go together, by `&` or by copying: `{ x: Str } & Ints_i` is an `x`
that is a text, and any names ending `_i`, which are `Int`s; so is `{ x: Str, ..Ints_i }`. A
name that two rules are about, or a rule and a written field, gets both.

**`is` and `match` test the fields that are there.** `({ a: 6, b: { c: 7 } }) is Deep` is
`true`, `({ a: 6, b: { c: 3 } }) is Deep` is `false`, and `({}) is Deep` is `true`: a struct
with no field breaks no rule. (A struct pattern that names fields asks that each is there; a
rule names none.)

**A name nobody gave**, read under a rule, is what the rule says such a field is, and not known
yet: `bigger.zzz` waits, as `h` of `Room & { w: 10 }` does. A rule over `Str` therefore does not
catch a misspelt name; a rule over a regex leaves names outside it alone.

A rule writes no field, so `for` does not walk it: `[p for p in Deep]` is `[]`.

The pair is written `[k, T]`, with `k` the name walked, one `in` part and no conditions;
anything else is refused (`E-RULE`), since there is nothing to walk.

## In Rust

Where every name is known when compiling, the rule was checked by the compiler and leaves
nothing behind: `bigger` is a plain Rust struct (here a constant). A struct that is only a
rule, given by Rust, is a map whose names arrive while the program runs, read with `get`
([Values that may be missing, maps and sets](../library/values-that-may-be-missing.md)):

```graph
Prices: { [k, Int32] for k in Str };
inv:    { prices: Prices, at: Str,
    found: match (get & { from: prices, at }).value { Missing => -1, v => v },
};
export inv;
```

`prices` is a `graph_runtime::Map<String, i32>`. A rule that says more than the Rust types
(`Int32 & >= 0`, or names in a regex) would check each entry as Rust gives the map, and one
that mentions itself has no map form: both are not built yet
([What is not built](../limits/README.md)).
