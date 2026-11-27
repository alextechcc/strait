# Sameness and brands

When two structs are the same struct, and how to keep two apart.

`{ x: Int32, succ: x + 1 }` written in two places is one struct. The names of its fields
are part of it: `{ y: Int32, succ: y + 1 }` is a different one.

To keep two structs of the same shape apart, give each a field that differs. `id` is the
one expression whose value is unique to the place it is written, so two uses of it are two
different values, and never equal ([Identity](identity.md)). An id is equal only to itself,
and is shown by the name of the statement it is written in:

```graph
metres: id;
feet:   id;
Metres: { unit: metres, value: Float64 };
Feet:   { unit: feet, value: Float64 };
```

`{ id }` is `{ id: id }`, as `{ n }` is `{ n: ^n }`: a field `id` whose value is an id of its
own. Written on a definition, every value of the struct has the same id, and no other struct
has it, so two such structs with the same fields are still two sets, and a value cannot be
both: the id is the struct's kind. This is how events of one kind are written:

```graph
OnClick: { id, target: Str };
OnFocus: { id, target: Str };
OnKey:   { id, target: Str, key: Str };
Ev:      OnClick | OnFocus | OnKey;  // three sets: OnClick and OnFocus do not merge

word: {
    e: Ev,
    value: match e {
        OnClick  => "click",
        k: OnKey => f"key {k.key}",
        _        => "other",
    },
};
clicked: OnClick: { target: "panel" };  // { id: OnClick, target: "panel" }
said:    (word: { e: clicked }).value;  // "click"
```

A value is given its id by being narrowed by the set, as `clicked` is; it does not write
it. A struct that does not say the id is not one of the kind: `{ target: "panel" } is
OnClick` is `false` (it is not known to have the id, [Arms over
structs](../match/arms-over-structs.md)), and `(OnFocus: { target: "panel" }) is OnClick` is
`false` too. `id` is an ordinary field: `clicked.id` is `OnClick.id`, shown `OnClick`;
`clicked.id == OnClick.id` is `true`; and `{ id: OnClick.id, target: "panel" }` is an
`OnClick`. Since the alternatives of a choice that each have an id of their own never
overlap, the order of the arms of a `match` over them does not matter.

Any set takes an id the same way: `Admin: User: { id };` is the `User`s with an id of their
own. If the set says something of its own about `id`, the id must fit it, as any narrowing
must: `T: { id: Str }: { id };` leaves nothing (`E-NARROW` where `T` is used).

`Id` is the set of every value `id` makes, of any definition (a Bool is not one). `{ id }`
is one struct's own id, a single value; `{ id: Id }` is any struct that has an id. Code
that works over every kind of event says so:

```graph
kinds: { events: [{ id: Id }; _], value: [e.id for e in events] };
// [OnClick, OnKey]
seen: (kinds: { events: [clicked, OnKey: { target: "a", key: "x" }] }).value;
```

Written on a value rather than a definition, `{ id }` makes one particular thing
(`front_door: Door: { id }`), and inside a `for`, `id[k]` makes one per key: [Identity](identity.md).

In Rust ([What the compiler makes](../rust/what-the-compiler-makes.md)) a kind's id is a
constant of the struct and is not kept: `OnClick` alone is `pub struct OnClick { pub target:
… }`, and `Ev` is an `enum` with one variant per struct, `Ev::OnClick(OnClick)`,
`Ev::OnFocus(OnFocus)`, `Ev::OnKey(OnKey)`. The variant is the id. `word`'s `match` is one
Rust `match`, its arm `k: OnKey` binding `Ev::OnKey(k)`. A value of `Id` known only as the
program runs has no Rust form yet ([Not built yet](../limits/not-built-yet.md)).
