# Rules

Saying what every member of a struct is, whatever the members are called.

A `for` in braces over a list writes a field for each member. Over a set of names that
cannot be listed, such as `Str` or a regex, there is nothing to walk: it writes no field. It
says what any field with such a name is. That is a **rule**:

```graph
Ints_i: { k: Int for k in r".*_i" };            // any name ending _i is an Int
Deep:   { k: (Int: > 5) | Deep for k in Str };  // every member, at any depth
bigger: Deep: { a: 6, b: { c: 7 } };            // fine: 6, and a struct whose c is 7
```

`k` is each name the rule is about, and `T` (the field's value) may read it:
`{ k: { name: k } for k in Str }` says every member's `name` is its own name. A rule may
mention itself, as `Deep` does, to reach members at any depth.

**`:` narrows the fields that are there.** `Deep: { a: 6, b: { c: 7 } }` has the fields `a`
and `b`; each is also a `(Int: > 5) | Deep`. Names nobody gave are not fields: a running
struct has the fields it was given and no others ([Everything is lazy](../compile-and-run-time/everything-is-lazy.md)).
A field the rule leaves with nothing is an error that names the rule:

```text
small: Deep: { a: 3 };
error[E-NEVER]: `small` is not `Deep`: its `a` is 3, but it needs to be in the set `(Int: > 5) | Deep`
  = because: `Deep` (line 2) says every member is in the set `(Int: > 5) | Deep`
```

A rule and written fields go together, by `:` or by copying: `{ x: Str }: Ints_i` is an `x`
that is a text, and any names ending `_i`, which are `Int`s; so is `{ x: Str, ..Ints_i }`. A
name that two rules are about, or a rule and a written field, gets both.

**`is` and `match` test the fields that are there.** `({ a: 6, b: { c: 7 } }) is Deep` is
`true`, `({ a: 6, b: { c: 3 } }) is Deep` is `false`, and `({}) is Deep` is `true`: a struct
with no field breaks no rule. (A struct pattern that names fields asks that each is there; a
rule names none.)

**A name nobody gave**, read under a rule, is what the rule says such a field is, the whole
set: `bigger.zzz` is `(Int: > 5) | Deep`, as `h` of `Room: { w: 10 }` is the set `Room` says
`h` is in. A rule over `Str` therefore does not catch a misspelt name; a rule over a regex
leaves names outside it alone. To catch one, say there are no other names (`Closed`, below).

A rule writes no field, so `for` does not walk it: `[k for k: _ in Deep]` is `[]`.

The field is written `k: T`, with `k` the name walked and one `in` part;
anything else is refused (`E-RULE`), since there is nothing to walk. The names are any set
of texts that cannot be listed: `Str`, a regex, or either narrowed, as in
`{ k: never for k in Str: != "x": != "y" }`, a rule about every name but `x` and `y`.

**The keys of a rule are any set that is not walked**, not only names: numbers (`Int`,
`Nat`), a struct set (`Money`), a set of lists (`[Int; _]`), tags. `{ n: n * 2 for n in Int }` has a member at every
whole number, read with brackets, `double[4]`; a list, a range that ends and a set that can
be listed (`in xs`) are still walked, and so is a field of the struct around that holds a set
of lists: it is a list given later. Reading a rule's member at a key is
[Members at a key](../data/members-at-a-key.md).

**A rule that says a name is `never`** says no field has that name: a struct given one is
empty, the error names the field where it is given, and reading the name is the usual
error for a field that is not there. That is how the prelude's `Closed` says a struct has no
fields but its own ([Saying a struct has no other fields](../structs/saying-a-struct-has-no-other-fields.md)).

## What a rule is about

A rule is a statement a struct makes about the structs it holds, at any depth: `Deep` says
it of every member it has and of theirs. No rule is given to every struct. The file every
program is compiled in, `graphlang.graph` (the prelude, the program, the postlude:
[The prelude](../library/prelude.md)), is a struct like any other, and what it says of the
structs it holds it says in its own statements.

A type that checks its values does not need a rule: it says so itself, by narrowing the
prelude's `Checked` with its condition ([Conditions](../set-operations/conditions.md)):

```graph
Span: Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi };
s:    Span: { lo: 2, hi: 9 };  // fine
```

## In Rust

Where every name is known when compiling, the rule was checked by the compiler and leaves
nothing behind: `bigger` is a plain Rust struct (here a constant). A struct that is only a
rule, given by Rust, is a map whose names arrive while the program runs, read with `get`
([Values that may be missing, maps and sets](../library/values-that-may-be-missing.md)):

```graph
Prices: { k: Int32 for k in Str };
inv: {
    prices: Prices,
    at:     Str,
    found:  match (get: { from: prices, at }).value { Missing => -1, v => v },
};
inv.build.visible: true;
```

`prices` is a `graph_runtime::Map<String, i32>`. A rule that says more than the Rust types
(`Int32: >= 0`, or names in a regex) would check each entry as Rust gives the map, and one
that mentions itself has no map form: both are not built yet
([What is not built](../limits/README.md)).
