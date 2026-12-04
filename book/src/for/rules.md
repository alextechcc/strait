# Rules

Saying what every entry of a value is, or every field of a struct, whatever the keys are.

A field is written with its name, `title: "milk"`. A **rule** is written with its key as a
pattern in brackets after the name it gives entries to, `name[k: S]: T;` (OPEN_QUESTIONS 143
and 145): it writes no entry, and says what the entry at any key the pattern fits is
([Members at a key](../data/members-at-a-key.md)). Written after `fields` in braces,
`fields[k: S]: T`, it is a rule over the braces' field names, and says what any field with
such a name is ([Reading a field by its name](../data/reading-a-field-by-its-name.md)):

```graph
Ints_i: { fields[k: r".*_i"]: Int };            // any field whose name ends _i is an Int
Deep:   { fields[k: Str]: (Int: > 5) | Deep };  // every field, at any depth
bigger: Deep: { a: 6, b: { c: 7 } };            // fine: 6, and a struct whose c is 7
```

The key is a pattern, as in a `match` arm ([Taking apart](../data/taking-apart.md)): a new
name ranges over its set, and `T` (the value at the key) may read it: `Named: { fields[k: Str]:
{ name: k } };` says every field's `name` is the field's own name. A struct key names its fields
(`area[{ w: Number, h: Number }]: w * h;`): the key is the left of a statement, so a field whose
pattern names nothing is a name of the rule's own, hiding a name of that spelling outside (a key
field `order` is the key's, not the library's `order`); `{ w: width }` names `width` instead. A
list key is taken apart by a `match`. A
rule may mention itself, as `Deep` does, to reach fields at any depth. Several statements
about one name meet: a rule's set and what it is may be said apart (`fib[n: Nat]: UInt64;` and
`fib[n: Nat]: match n { … };`), and two statements about one key must agree.

A walk inside the brackets gives keys, one for each member walked: `by_name[p.name for p in
people]: p.age;` and `doubled[k for [k, v] in prices]: v * 2;` write an entry for each
([Walking with for](README.md)).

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
that is a text, and any fields named ending `_i`, which are `Int`s; so is `{ x: Str, ..Ints_i
}`. A name that two rules are about, or a rule and a written field, gets both.

**`is` and `match` test the fields that are there.** `({ a: 6, b: { c: 7 } }) is Deep` is
`true`, `({ a: 6, b: { c: 3 } }) is Deep` is `false`, and `({}) is Deep` is `true`: a struct
with no field breaks no rule. (A struct pattern that names fields asks that each is there; a
rule names none.)

**A name nobody gave**, read under a rule, is what the rule says such a field is, the whole
set: `bigger.zzz` is `(Int: > 5) | Deep`, as `h` of `Room: { w: 10 }` is the set `Room` says
`h` is in. A rule over `Str` therefore does not catch a misspelt name; a rule over a regex
leaves names outside it alone. To catch one, say there are no other names (`Closed`, below).

A rule writes no field, so a walk of the fields does not list it: `[k for [k, _] in
Deep.fields]` is `[]`. A rule over entries writes no entry, and lists none of its keys, so
`for` does not walk it: `[k for [k, _] in double]` does not build (`E-WALK`).

**The keys of a rule are any set**, not only names: numbers (`Int`, `Nat`), a struct set
(`Money`), a set of lists (`[Int; _]`), tags. `double[n: Int]: n * 2;` has an entry at every
whole number, read with brackets, `double[4]`. The field names of a rule after `fields` are any
set of texts, `Str`, a regex, or either narrowed, as in `N: { fields[k: Str: != "x": != "y"]:
never };`, a rule about every field name but `x` and `y`. Reading a rule's entry at a key is
[Members at a key](../data/members-at-a-key.md).

A rule is written after the name it gives entries to, never as a `for` in braces (`{ k: T
for k in Str }` does not build, and its help writes `name[k: Str]: T`). In braces, a rule over
their own entries is written after `self`, and a rule over their field names after `fields`,
which reads the braces' names: `Budget: { limit: Int, fields[k: r".*_cost"]: Int: <= limit }`
([The whole value: `self`](../names/naming-the-value.md)).

**A rule after `fields` that says a name is `never`** says no field has that name: a struct given one is
empty, the error names the field where it is given, and reading the name is the usual
error for a field that is not there. That is how the prelude's `Closed` says a struct has no
fields but its own ([Saying a struct has no other fields](../structs/saying-a-struct-has-no-other-fields.md)).

## What a rule is about

A rule is a statement a struct makes about the structs it holds, at any depth: `Deep` says
it of every field it has and of theirs. No rule is given to every struct. The file every
program is compiled in, `graphlang.graph` (the prelude, the program, the postlude, with the
files it includes: [The prelude](../library/prelude.md)), is a struct like any other, and what it says of the
structs it holds it says in its own statements.

A type that checks its values does not need a rule: it says so itself, by narrowing the
prelude's `Checked` with its condition ([Conditions](../set-operations/conditions.md)):

```graph
Span: Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi };
s:    Span: { lo: 2, hi: 9 };  // fine
```

## In Rust

Where every name is known when compiling, the rule was checked by the compiler and leaves
nothing behind: `bigger` is a plain Rust struct (here a constant). A value whose entries are
only a rule, given by Rust, is a map whose keys arrive while the program runs, read with
brackets and a default ([Values that may be missing, maps and
sets](../library/values-that-may-be-missing.md)):

```graph
Prices[k: Str]: Int32;
inv: { prices: Prices, at: Str, found: prices[at] or -1 };
inv.build.visible: true;
```

`prices` is a `graph_runtime::Map<String, i32>`. A rule that says more than the Rust types
(`Int32: >= 0`, or keys in a regex) would check each entry as Rust gives the map, and one
that mentions itself has no map form: both are not built yet
([What is not built](../limits/README.md)).
