# Either and both

`|` and `:` as operators, and the alternatives of a union.

`a | b` is what is in either side, and `a: b` what is in both. They are the two ways sets
combine, and the language names them as it names its other operators: `|` is `either` and `:`
is `both` ([Operators](../operators/README.md)). Two statements about one name are a `both`
too: `a: Int32; a: > 0;` is `a: Int32: > 0` ([Narrowing](narrowing.md)).

| | `both` (`:`) | `either` (`\|`) |
| --- | --- | --- |
| for sets | the largest set inside both sides | the smallest set holding both sides, exactly |
| of two structs | field by field: each field agrees with the same field of the other ([Combining](combining.md)) | a `Union` of the two |
| may be empty | yes (`never`) | no |

## A union's alternatives

When neither side says otherwise, `a | b` is a `Union`, which the prelude writes:

```graph
Union: { id, any_of: [_; _] };  // the prelude
```

`any_of` is the union's own field, as `first`, `rest` and `len` are a list's: its
alternatives, in the order they are written, each the set itself. A set nobody narrowed is
its set ([Structs say what is known](../structs/structs-say-what-is-known.md)), so walking
`any_of` gives the sets, and `x is a` asks whether `x` is in one of them:

```graph
OnClick: { id, target: Str };
OnKey:   { id, target: Str, key: Str };
Ev:      OnClick | OnKey;

kinds:   [a.id for a in Ev.any_of];  // [OnClick, OnKey]
count:   Ev.any_of.len;              // 2
clicked: OnClick: { target: "panel" };
which:   [clicked is a for a in Ev.any_of];  // [true, false]
```

So a program can list the kinds of message a union holds, and a router, a reader of JSON or
a table of handlers can be checked against them while compiling. `any_of`, not `one_of`: a
value may be in more than one alternative, and a `match` gives it to the first arm that holds
it ([Match](../match/README.md)). Values written more than once are kept once (`(1 | 1 |
2).any_of` is `[1, 2]`), and sets of numbers are one set, not a union: `Int8 | Int16` is
`Int16`, which has no `any_of`.

**Any other field of a union is that field of each alternative, together.** `Ev.target` is
every alternative's `target`, `Str`. A value of a union is one of its alternatives, so it
has no `any_of`: in `{ e: Ev, n: e.any_of }`, `e` is an `OnClick` or an `OnKey` (Rust gives
one of them), and the struct does not build.

## A type's own `both` and `either`

As `+` reads a type's `add`, `:` and `|` are to read a `both` and an `either` a type writes,
so that a type can say how two of its values combine: two spans meet in the span they share,
and two spans that overlap join into one. The type's `both` and `either` must then keep the
laws a lattice keeps, since pieces combine in any order and may repeat: each is idempotent
(`a: a` is `a`), commutative and associative, and `either` is exact (never a set bigger than
the two sides). They are tried on the type's samples, as the laws of the operator families
are ([Operators and their families](../operators/families.md)), and a type whose operators
break them does not build.

This is decided, and not built: when `:` reads a type's `both` rather than meeting field by
field, and what it then gives, wait on an open question
([Waiting on an open question](../limits/waiting-on-an-open-question.md)). Until then `:` is
always field by field and `|` always a `Union`.

## In Rust

A union of kinds is an `enum` with a variant for each alternative, as before
([Sameness and brands](../structs/sameness-and-brands.md)): `any_of` is read while compiling,
and leaves nothing behind.
