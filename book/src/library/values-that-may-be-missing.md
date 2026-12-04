# Values that may be missing, maps and sets

Values that may be missing, maps and sets held as data.

A value that may be missing is a set with `None` in it. `None` is an id (`None: id;`, [Identity](../structs/identity.md)), as are the library's other answers:
`None`, `Missing`, `NotANumber`, `Less`, `Same`, `Greater`, `Unordered` and
`NotUnique`:

```graph
maybe: Int32 | None;
```

## No silent absence

Nothing reads into a value that may be `None`. `user.address.city` does not build while
`address` may be `None`: the program says what happens when it is, with a `match`, or gives a
default in its place with `or`, before it reads the city. A missing value never travels on as
`None` until something far away trips over it, as Rust's `Option` and Elm's `Maybe` do not let
it travel either.

```graph
user:  { name: "ann", address: None };
city:  match user.address { None => "unknown", a => a.city };  // "unknown"
xs:    [3, 1, 2];
last:  xs[-1] or 0;  // 2
fifth: xs[4] or 0;   // 0
```

```text
error[E-MAY-FAIL]: `.city` reads `user.address`, which is `None`
 --> program.graph:2:20
  |
2 | city: user.address.city;
  |                    ^^^^
  = because: nothing reads into a value that may be a `Failure` (`None`, `Missing`, `Err`, …) before a `match` takes it apart: no silent absence
  = help: `None` has no fields: read `.city` where the value is no `Failure`
```

The same holds for every read that may find nothing: a position past the end of a list
([Lists](../data/lists.md)), a key with no entry ([Members at a key](../data/members-at-a-key.md)),
a field read by a name that may be none of the fields (`s.fields[k]`, [Reading a field by its
name](../data/reading-a-field-by-its-name.md)), and a field that may be given as `None`. Each is a value of the set `T | None`, matched before
it is used.

## Failures, and `or`

`None` is one of the library's **failures**: values that say there was no ordinary answer.
They make up the set `Failure`: `None`, `Missing`, `NotUnique`, `Err: { error }` (a failure that says why), a parse's `ParseFailure`, and
a program's own kinds, which join with a statement, never by how they are spelt:

```graph
ParseError: Failure: { line: Int };
bad:        ParseError: { line: 3 };
told:       bad is Failure;  // true
```

`Unordered`, `NotANumber`, `Infinity` and `MinusZero` are values, not failures: an order or a
float that is one is an answer.

`a or b` is `a`, or `b` where `a` is a failure; of two Bools it is whether either holds. It is
the prelude's table `operators.or`, written in the language beside the other operators. It is
looser than `and` and tighter than `|`: `x.n or 0 + 1` is `x.n or (0 + 1)`. In Rust,
`Int32 | None` is an `Option<i32>`, and `or` its `unwrap_or`.

```graph
port: { name: "web" }.fields["port"] or 8080;  // 8080: no field `port`
wait: (Err: { error: "offline" }) or 0;        // 0
```

## Maps

A **map** is a value whose entries are its data: keys and values that arrive while the program
runs, read with brackets ([Members at a key](../data/members-at-a-key.md)). There is no
separate kind of value for it: a value has only the entries it writes, and a map is one that
writes them from `[key, value]` pairs, with a walk after its name, `m[k for [k, v] in pairs]:
v`, or in braces after `self`, `{ self[k for [k, v] in pairs]: v }` ([Walking with
for](../for/README.md)). Pairs that arrive from Rust may give a key two values, so the result
may be `NotUnique`:

```graph
incoming: [[Str, F64]; _];           // given by Rust
rates[k for [k, v] in incoming]: v;  // a map, or NotUnique
use: match rates {
    NotUnique => 0.0,              // a key came twice, with two values
    m         => m["usd"] or 0.0,  // m is the map
};
```

A map's keys arrive while the program runs, so a key may have no entry, and the read gives
`None` there: `rates[k]` is the value or `None`, and `rates[k] or 1.0` gives another value in
its place. Keys are texts or numbers, below 0 too. The map is walked with `for`, a `[key,
value]` pair for each entry, the numbers first, ascending, then the texts
([Structs](../for/structs.md)), so `[k for [k, _] in rates]` are its keys. Its keys are data:
a key `"add"` that arrives is not `+`, and a key `"len"` is no field.

A map may also have fields, beside its entries: `{ unit: "km", self[k for [k, v] in incoming]:
v }`. The two never meet: `.unit` reads the field, and `["unit"]` an entry at `"unit"`, if one
arrived. The known fields are worked out when the program is compiled and not stored ([Compile
time and run time](../compile-and-run-time/README.md)); only the entries that arrive are kept,
in the map's store.

The prelude's `Map` gives a value with entries the fields a reader of a map wants:

```graph
Map: { keys: [k for [k, _] in self], values: [v for [_, v] in self], len: keys.len };

tally: Map: { self[k for [k, v] in [["b", 2], ["a", 1], ["len", 9]]]: v };
ks:    tally.keys;         // ["a", "b", "len"]
n:     tally.len;          // 3: the field
nine:  tally["len"] or 0;  // 9: the entry at "len"
```

`keys`, `values` and `len` are fields, so no key that arrives reaches them. Printed, a value
shows its fields first and then its entries, each written `self[key]: value`: `tally` is `{
keys: ["a", "b", "len"], len: 3, values: [1, 2, 9], self["a"]: 1, self["b"]: 2, self["len"]:
9 }`.

## Sets held as data

A **set you hold as data**, such as the users seen so far, is a set like any other, made
from a list with `in` ([Sets, and names that mention themselves](../sets-and-self/README.md)):

```graph
names: ["ann", "bo", "ann"];
users: in names;                          // "ann" | "bo"
known: "ann" is users;                    // true
count: users.len;                         // 2
loud:  [u.upper for u in users.members];  // ["ANN", "BO"]
```

It is the same kind of value as the sets of [The idea](../getting-started/README.md), which say
what a name could be: a set of names is a set, whether it is used as a type or held as data.
The library keeps it in a `HashSet` (see [Stores](stores.md)), which answers `is` and `len`
quickly.

## A set that depends on an input

The list `in` is given may be worked out from inputs, and so be known only when they are
given. The set is then the members the list has once they are:

```graph
UserId: Str: r"u[0-9]+";
users[who for [who, name] in [[UserId, Str]; _]]: name;  // an input from Rust
selected: in [k for [k, _] in users];                    // one of the users there are
ids:      [Int32; _];                                    // an input from Rust
pick:     in ids;                                        // one of its members
```

Before `users` is given, `selected` is a member of the list of the users' ids, which the
compiler knows only as a `UserId`. Once it is given, `selected` is one of them: given
`users["u1"]: "Ann"` and `users["u2"]: "Bo"`, `selected: "u7"` does not build, and says that `"u7"` is
not in `in [k for [k, _] in users]`. It is one rule: `in xs` is the set of the members of
`xs`, whatever `xs` is when it is known, and the compiler before the inputs are given and the
running program after agree on it. A set of lists used where a list is needed is some member
of it, as any set is ([Sets, and names that mention themselves](../sets-and-self/README.md)), so
`in ids` with `ids` not given yet is "a member of whatever list `ids` will be".

`in` takes a list. A map is no list, and its keys are its entries': `in users` does not
build, `in [k for [k, _] in users]` is the set of its keys.

A struct Rust runs tests such a field as one of its conditions, as it tests `lo <= hi`
([Structs Rust runs](../rust/structs-rust-runs.md)): `new` and `update` refuse inputs whose `pick` is
not among `ids`, and taking a user away together with the comments that name them, in one
`update`, goes through. For a list Rust walks it (`ids.as_slice().contains(&pick)`); for the
keys of a map it asks the map (`users.contains_key(&selected)`), and the list of names is never
made.

