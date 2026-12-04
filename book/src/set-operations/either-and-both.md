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
| of two sets a type writes (`has`) | the type's own `both`, else field by field | the type's own `either`, else a `Union` |
| may be empty | yes (`never`) | no |

## A union's alternatives

When neither side says otherwise, `a | b` is a `Union`, which the prelude writes:

```graph
// the prelude, in part
Union: { id, any_of: [_; _], has[x: _]: true is in [x is a for a in any_of] };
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
same:    Ev.id == Union.id;                  // true
```

So a program can list the kinds of message a union holds, and a router, a reader of JSON or
a table of handlers can be checked against them while compiling. `any_of`, not `one_of`: a
value may be in more than one alternative, and a `match` gives it to the first arm that holds
it ([Match](../match/README.md)). Values written more than once are kept once (`(1 | 1 |
2).any_of` is `[1, 2]`), and sets of numbers are one set, not a union: `Int8 | Int16` is
`Int16`, which has no `any_of`.

**A union's `id` is the kind's**, `Union`'s: the kinds of its alternatives are `[a.id for a
in Ev.any_of]`. `Ev is Union` asks, as `is` always does, about a value of `Ev`, which is one
of its alternatives, so it is `false`; a `Union` written by hand is one
(`(Union: { any_of: [OnClick, OnKey] }) is Union`).

**Any other field of a union is that field of each alternative, together.** `Ev.target` is
every alternative's `target`, `Str`; the prelude says so of every field of a union but `id`,
`any_of`, `has` and `either`, with a rule ([Rules](../for/rules.md)). A value of a union is
one of its alternatives, so it has no `any_of`: in `{ e: Ev, n: e.any_of }`, `e` is an
`OnClick` or an `OnKey` (Rust gives one of them), and the struct does not build.

## A struct that stands for a set

A struct that writes `has` stands for the set of the values its `has` lets in. `has` is a
rule ([Rules](../for/rules.md)), and its member at a value is whether the value is in the set
(a value its key leaves out is not):

```graph
Even: { has[x: Rational]: x % 2 == 0 };
a:    4 is Even;  // true
b:    3 is Even;  // false
n:    4: Even;    // 4
```

A value that is not a struct is in such a set, or narrowed by it with `:`, by its `has`. A
struct is in it as any struct is in a struct, and where it is not, by its `has`: a `Union`
written by hand holds the values of its alternatives (`3 is s` with `s: Union: { any_of: [1,
3] }`). A struct that writes no `has` is data, whatever else it writes.

## A type's own `both` and `either`

As `+` reads a type's `add`, `:` and `|` read a `both` and an `either` that a type which
stands for a set writes, so that it can say how two of its sets combine:

```graph
a: Within: { lo: 0, hi: 10 };
b: Within: { lo: 5, hi: 20 };
m: a: b;   // Within: { lo: 5, hi: 10 }
j: a | b;  // Within: { lo: 0, hi: 20 }
```

- **Only between two sets.** A type's operators are asked when both sides stand for a set.
  `Within: { lo: 0, hi: 9 }` gives `Within` its ends with braces that are no set: they are
  met field by field, as any struct is. Two statements about one name are a `both` too, so
  `w: Within: { lo: 0, hi: 10 }; w: Within: { lo: 5, hi: 20 };` makes `w` the span from 5 to
  10.
- **The arms say which pairs they know.** A type's `both` is a rule whose member at the pair
  of the two sides, `{ left, right }`, is their meet: `both[{ left, right }]: match [left,
  right] { … }`. Where its `match` reaches `_ => never`, the pair is not one it
  knows: it is handed to the other side's `both`, and last to the core, which meets the two
  field by field. So `never` from a type's operator never empties a value by itself, as for
  `+` ([Operators](../operators/README.md)). For `|` the core makes a `Union`.
- **The answer keeps the left side's kind and checks.** The prelude's operators answer with a
  copy of the left side, `{ ..a, lo: …, hi: … }` ([Copying](copying.md)), so a checked kind
  stays checked: a `Within` holds a number, and two that share none meet in nothing.
- **Laws.** Pieces combine in any order and may repeat, so a type's `both` and `either` must
  keep the laws a lattice keeps: each is idempotent (`a: a` is `a`), commutative and
  associative, and exact (`a: b` holds what both hold, `a | b` what either holds, nothing
  more). The prelude names them, `MeetSemilattice` for `both` and `JoinSemilattice` for
  `either` (both together, `SetAlgebra`), and tries them on a structure's `samples` with
  `holds`, each made set asked about the structure's `points`, as the laws of the other
  families are ([Operators and their families](../operators/families.md)). A program that
  says `lawful: true: laws_hold[my_sets];` does not build when its type
  breaks one.

## Sets of numbers

The prelude writes two such types. `Within` is the numbers between two ends; an end is a
number, which is in the set, an `Excluded` number, which is not, or `None`, no end on that
side. `Congruent` is a class of remainders, the numbers `x` with `x - m * (x / m).floor`
equal to `r`; two classes meet in one class by the Chinese remainder theorem, or in nothing.

```graph
w: Within: { lo: Excluded: { at: 0 }, hi: None };  // the numbers above 0
c: Congruent: { m: 4, r: 1 };
k: Congruent: { m: 6, r: 3 };
d: c: k;                             // Congruent: { m: 12, r: 9 }
e: Int: Within: { lo: 0, hi: 255 };  // UInt8
```

Met with a set of numbers, such a set is the numbers it holds, kept in the compiler's one form
for sets of numbers ([Patterns](../getting-started/patterns.md)): `Int: Within: { lo: 0, hi:
255 }` is `UInt8`. Tests check that what the prelude's `has`, `both` and `either` give and
what that form gives agree, on spans with closed, open and missing ends and on classes of
remainders.

## In Rust

A union of kinds is an `enum` with a variant for each alternative, as before
([Sameness and brands](../structs/sameness-and-brands.md)): `any_of` is read while compiling,
and leaves nothing behind. A set of numbers met with numbers is a range or a test at the door,
as `Int: >= 0: <= 255` is.
