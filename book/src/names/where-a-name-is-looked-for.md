# Where a name is looked for

Scopes: which statement a name means.

A **scope** is a place where names are made: a file, the braces of a struct, a `match`
arm ([Match](../match/README.md)), and a `for` ([Walking with for](../for/README.md)). A name is looked for in the scope it is written
in, then in the one around that, and so on outwards, and the first name of that spelling
is the one meant. In one scope, every statement about a name is a piece of one
definition. A name made in a scope hides any name of the same spelling outside it.

A file's scope sits inside the library's, wherever the file is included: its names are
looked for in itself and in the files it includes, never in the file that includes it.
`include "file";` makes the file's names usable here; a statement here about one of them
makes a new name, which hides the included one here ([Rust](../rust/README.md)). A path is
different: `a.b: X` makes no name, it narrows the name `a` found as any name is, so a file
may add a piece to a name of a file it includes or of the prelude, for the whole program
([Conditions](../set-operations/conditions.md)).

- Inside braces, a name finds the nearest field of that spelling, the one being written
  included: in `{ n: n - 1 }` the two `n`s are the same field, and nothing is one less than
  itself.
- `^name` is the second name of that spelling outwards: the one the nearest hides.
  `{ n: ^n - 1 }` is one less than the `n` outside the braces. `^^name` skips two. In a
  pattern, `^name` is the set `name` already is, and makes no name ([Data structures](../data/README.md)).
- `{ name }` says the field `name` and the name `name` around the braces are one value: it
  is short for `name: ^name`. `comment: { show_user }` gives `comment` the `show_user` of
  the struct it is written in, and `{ x }: point` names `point.x` as `x`.
- The names of a definition's braces are the fields written in any of its pieces, those
  `..` copies in (except a copied field of the spelling of the name written after `..`,
  which keeps its outer meaning: [Copying](../set-operations/copying.md)), and, for braces on the right of `:`, the fields of what is on its left:
  in `Counter: Base: { next: twice + 1 }`, `twice` is `Base`'s field, of this value
  ([Combining](../set-operations/combining.md)). A field that another statement's `:`
  brings is not one of them, nor a field of the right of a `:` in the braces on its left.
  A field of the left hides a name of the same spelling outside, and is hidden by one the
  braces write.
- To name one field of another struct, use a path: `Room.area` is the set of every room's
  area.
- The value the braces describe, as a whole, is `self`, a member every struct has: inside
  braces it is the one value being looked at, with every field it has, and `^self` is the
  struct one out ([The whole value: `self`](naming-the-value.md)).

```graph
box:   { v: Int32, r: v + 1 };
outer: { v: Int32, out: (box: { v }).r };  // box's v is outer's v
five:  (outer: { v: 4 }).out;              // 5
```
