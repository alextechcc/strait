# Rules

Saying what every member of a struct is, whatever the members are called.

A field is written with its name, `title: "milk"`. A **rule** is written with its key as a
pattern in brackets after the name it gives members to, `name[k: S]: T;` (OPEN_QUESTIONS 143
and 145): it writes no field, and says what the member at any key the pattern fits is. Over
names, it says what any field with such a name is:

```graph
Ints_i[k: r".*_i"]: Int;              // any name ending _i is an Int
Deep[k: Str]: (Int: > 5) | Deep;      // every member, at any depth
bigger: Deep: { a: 6, b: { c: 7 } };  // fine: 6, and a struct whose c is 7
```

The key is a pattern, as in a `match` arm ([Taking apart](../data/taking-apart.md)): a new
name ranges over its set, and `T` (the member's value) may read it: `Named[k: Str]: { name: k
};` says every member's `name` is its own name. A struct key names its fields when they are
new (`area[{ w: Number, h: Number }]: w * h;`), and a list key is taken apart by a `match`. A
rule may mention itself, as `Deep` does, to reach members at any depth. Several statements
about one name meet: a rule's set and what it is may be said apart (`fib[n: Nat]: UInt64;` and
`fib[n: Nat]: match n { … };`), and two statements about one key must agree.

A walk inside the brackets gives keys, one for each member walked: `by_name[p.name for p in
people]: p.age;` and `doubled[k for [k, v] in (data: { struct: prices }).value]: v * 2;` write a member for each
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

A rule writes no field, so `for` does not walk it: `[k for [k, _] in Deep]` is `[]`.

**The keys of a rule are any set**, not only names: numbers (`Int`, `Nat`), a struct set
(`Money`), a set of lists (`[Int; _]`), tags. `double[n: Int]: n * 2;` has a member at every
whole number, read with brackets, `double[4]`. The names are any set of texts, `Str`, a
regex, or either narrowed, as in `N[k: Str: != "x": != "y"]: never;`, a rule about every name
but `x` and `y`. Reading a rule's member at a key is [Members at a key](../data/members-at-a-key.md).

The form before question 145, a `for` in braces over a set that is not walked (`{ k: T for k
in Str }`), still reads as a rule while the repository is moved to the form above. A rule over
a struct's own keys is written after `self`, in its braces, and reads their names:
`Budget: { limit: Int, self[k: r".*_cost"]: Int: <= limit }` ([The whole value:
`self`](../names/naming-the-value.md)).

**A rule that says a name is `never`** says no field has that name: a struct given one is
empty, the error names the field where it is given, and reading the name is the usual
error for a field that is not there. That is how the prelude's `Closed` says a struct has no
fields but its own ([Saying a struct has no other fields](../structs/saying-a-struct-has-no-other-fields.md)).

## What a rule is about

A rule is a statement a struct makes about the structs it holds, at any depth: `Deep` says
it of every member it has and of theirs. No rule is given to every struct. The file every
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
nothing behind: `bigger` is a plain Rust struct (here a constant). A struct that is only a
rule, given by Rust, is a map whose names arrive while the program runs, read with `get`
([Values that may be missing, maps and sets](../library/values-that-may-be-missing.md)):

```graph
Prices[k: Str]: Int32;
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
