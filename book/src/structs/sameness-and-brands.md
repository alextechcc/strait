# Sameness and brands

When two structs are the same struct, and how to keep two apart.

`{ x: Int32, succ: x + 1 }` written in two places is one struct. The names of its fields
are part of it: `{ y: Int32, succ: y + 1 }` is a different one.

To keep two structs of the same shape apart, give each a field that differs. `tag` is the
one expression whose definition is the place it is written, so two uses of it are two
different definitions, and never equal. A `tag` is a value equal only to itself, shown by
the name of the statement it is written in:

```graph
metres: tag;
feet:   tag;
Metres: { unit: metres, value: Float64 };
Feet:   { unit: feet, value: Float64 };
```

`{ tag }` is `{ tag: tag }`, as `{ id }` is `{ id: ^id }`: a field `tag` whose value is a tag
of its own. Every value of the struct has the same tag, and no other struct has it, so two
tagged structs with the same fields are still two sets, and a value cannot be both. This is
how messages of one kind are written:

```graph
OnClick: { tag, target: Str };
OnFocus: { tag, target: Str };
OnKey:   { tag, target: Str, key: Str };
Ev:      OnClick | OnFocus | OnKey;  // three sets: OnClick and OnFocus do not merge

word: {
    e: Ev,
    value: match e {
        OnClick  => "click",
        k: OnKey => f"key {k.key}",
        _        => "other",
    },
};
clicked: OnClick: { target: "panel" };  // { tag: OnClick, target: "panel" }
said:    (word: { e: clicked }).value;  // "click"
```

A value is given its tag by being narrowed by the set, as `clicked` is; it does not write
it. A struct that does not say the tag is not a tagged one: `{ target: "panel" } is OnClick`
is `false` (it is not known to have the tag, [Arms over
structs](../match/arms-over-structs.md)), and `(OnFocus: { target: "panel" }) is OnClick` is
`false` too. `tag` is an ordinary field: `clicked.tag` is `OnClick.tag`, shown `OnClick`;
`clicked.tag == OnClick.tag` is `true`; and `{ tag: OnClick.tag, target: "panel" }` is an
`OnClick`. Since the tagged alternatives of a choice never overlap, the order of the arms of
a `match` over them does not matter.

Any set takes a tag the same way: `Admin: User: { tag };` is the `User`s with a tag of their
own. If the set says something of its own about `tag`, the tag must fit it, as any narrowing
must: `T: { tag: Str }: { tag };` leaves nothing (`E-NARROW` where `T` is used).

`Tag` is the set of every value `tag` makes, of any definition (a Bool is not one). `{ tag }`
is one struct's own tag, a single value; `{ tag: Tag }` is any struct that has a tag. Code
that works over every kind of message says so:

```graph
kinds: { events: [{ tag: Tag }; _], value: [e.tag for e in events] };
// [OnClick, OnKey]
seen: (kinds: { events: [clicked, OnKey: { target: "a", key: "x" }] }).value;
```

In Rust ([What the compiler makes](../rust/what-the-compiler-makes.md)) the tag is a constant
of the struct and is not kept: `OnClick` alone is `pub struct OnClick { pub target: … }`,
and `Ev` is an `enum` with one variant per tagged struct, `Ev::OnClick(OnClick)`,
`Ev::OnFocus(OnFocus)`, `Ev::OnKey(OnKey)`. The variant is the tag. `word`'s `match` is one
Rust `match`, its arm `k: OnKey` binding `Ev::OnKey(k)`. A value of `Tag` known only as the
program runs has no Rust form yet ([Not built yet](../limits/not-built-yet.md)).
