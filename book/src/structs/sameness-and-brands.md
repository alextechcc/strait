# Sameness and brands

When two structs are the same struct, and how to keep two apart.

`{ x: Int32, succ: x + 1 }` written in two places is one struct. The names of its fields
are part of it: `{ y: Int32, succ: y + 1 }` is a different one.

To keep two structs of the same shape apart, give each a field that differs. `here` is
the one expression whose definition is the place it is written, so two uses of it are two
different definitions, and never equal:

```graph
metres: here;
feet:   here;
Metres: { brand: metres, value: Float64 };
Feet:   { brand: feet, value: Float64 };
```

`tag Name;` is short for `Name: here;`: a value equal only to itself.

`tag Name: S;` is short for `Name: S: { brand: here };`: the values of `S` that carry a
brand of their own, a `here` shown as `Name`. Every `Name` has the same brand, and no other
set has it, so two tagged structs with the same fields are still two sets, and a value
cannot be both. This is how messages of one kind are written:

```graph
tag OnClick: { target: Str };
tag OnFocus: { target: Str };
tag OnKey: { target: Str, key: Str };
Ev: OnClick | OnFocus | OnKey;  // three sets: OnClick and OnFocus do not merge

word: {
    e: Ev,
    value: match e {
        OnClick  => "click",
        k: OnKey => f"key {k.key}",
        _        => "other",
    },
};
clicked: OnClick: { target: "panel" };  // { brand: OnClick, target: "panel" }
said:    (word: { e: clicked }).value;  // "click"
```

A value is given its brand by being narrowed by the tag, as `clicked` is; it does not write
it. A struct that does not say the brand is not a tagged one: `{ target: "panel" } is
OnClick` is `false` (it is not known to have the brand, [Arms over
structs](../match/arms-over-structs.md)), and `(OnFocus: { target: "panel" }) is OnClick` is
`false` too. `brand` is an ordinary field: `clicked.brand` is `OnClick`, and `{ brand:
OnClick.brand, target: "panel" }` is an `OnClick`. Since the tagged alternatives of a choice
never overlap, the order of the arms of a `match` over them does not matter.

The field is `brand` because `tag` is a word of the language and cannot be a field. `S` may
say something of its own about `brand`; then the brand must fit it, as any narrowing must:
`tag T: { brand: Str };` leaves nothing (`E-NARROW` where `T` is used). After `:` comes any
set: `tag Admin: User;` is the `User`s with the brand `Admin`.

In Rust ([What the compiler makes](../rust/what-the-compiler-makes.md)) the brand is a
constant of the struct and is not kept: `OnClick` alone is `pub struct OnClick { pub target:
… }`, and `Ev` is an `enum` with one variant per tagged struct, `Ev::OnClick(OnClick)`,
`Ev::OnFocus(OnFocus)`, `Ev::OnKey(OnKey)`. The variant is the brand. `word`'s `match` is one
Rust `match`, its arm `k: OnKey` binding `Ev::OnKey(k)`.
