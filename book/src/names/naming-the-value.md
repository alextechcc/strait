# The whole value: `self`

Every struct has a member `self`: the struct itself. The examples use `Room` from
[Combining](../set-operations/combining.md).

Inside braces a field's name means what that field holds ([Given and computed fields](../structs/given-and-computed-fields.md)).
That reaches the fields the braces write. It does not reach the value as a whole, nor a
field that somebody adds later with `:`. For those, the braces read `self`:

```graph
Room: { w: Int32, h: Int32, area: w * h, names: [k for [k, _] in self.fields] };

kitchen: Room: { w: 3, h: 4, floor: "tiles" };
size:    kitchen.area;   // 12
has:     kitchen.names;  // ["area", "floor", "h", "names", "w"]
```

Nothing in the compiler knows the name. One statement of the prelude gives it:

```graph
(s: {}).self: s;
```

A pattern may begin the path on a statement's left, and the names it makes stand for each
value of its set, as a rule key's names do ([Members at a key](../data/members-at-a-key.md)). `s: {}` is every
struct (`{}` says nothing, so every struct is in it), so the statement reads "for each struct
`s`, its `self` is `s`". `self` is **the one value being looked at**, whichever it is: for
`kitchen` it is `kitchen`, with its `floor`, although `Room` was written before anybody thought
of a floor.

- **`self` is a field like any other.** It is a name in the braces, as the fields they write
  are. It is read from outside too: `kitchen.self` is `kitchen`.
- **A walk of `self.fields` lists every field the value has** ([Walking with
  for](../for/structs.md)), the computed ones and the one being written included, in the usual
  order. A walk reads the names, and works a value out only when it reads `v`: `names` above
  reads no value at all.
- **`self.w` is the field `w` of the value.** Where the braces write `w`, `self.w` and `w` are
  the same value. A field read by name is one the definition says the value has, as anywhere
  else: `Room` itself is a value that is checked, so `self.floor` does not build unless the
  braces say what `floor` is. What nobody can name ahead is reached by walking.
- **`self` is a value like any other.** It may be given to another struct, compared, or be
  what a field holds: `same: self` holds the value itself, not a copy of it.
- **A field that needs itself has no value**, as in `{ n: n - 1 }`: `{ a: self.a + 1 }`, and
  `all: [v for [_, v] in self.fields]`, which reads every value, its own among them.
- **`fields` leaves it out.** What every struct has is not what a struct says: `s.fields`
  leaves out what every struct has (what `{}`, the set of all structs, has: `self`, and
  `fields` itself), so `==` by fields, ordering and `repr`, which walk a struct's fields,
  never follow `self`. `self` and `fields` are taken on every struct: `{ self: 3 }` says the
  struct is `3`, and is empty.
- **In Rust, `self` is `self`**: the value a method of the struct's `impl` is given. It takes
  no room in the struct.

## Braces inside braces

A struct's own fields are new names of its braces and hide the outer ones, and `self` is one
of them. Inside braces inside braces, `self` is the inner struct and `^self` is the one around
it (`^^self` two out):

```graph
Doc: { title: Str, link: { to: ^self, label: title } };

d:     Doc: { title: "Notes" };
label: d.link.label;     // "Notes": the link has no title of its own
to:    d.link.to.title;  // "Notes"
```

`[ ]`, `match` arms, keys and the holes of an `f"…"` are scopes but not structs, so they leave
`self` as it is. A struct handed in place, `(join: { parts: …, by: … })`, is braces: inside
them `self` is that struct, so the value around is `^self` there.

In a copy, `{ ..self, … }` ([Copying](../set-operations/copying.md)), the name written after `..` keeps its outer
meaning everywhere in those braces, as any name written there does: `self` there is the value
copied. A field written beside it replaces the copied one, and reads the copied one as
`self.events` (written `events`, it would be the copy's own field and need itself):

```graph
Log: { events: List, before: { ..self, events: self.events[1..] } };

l:   Log: { events: [3, 2, 1] };
one: l.before.events;  // [2, 1]
```

## What braces say of `self`

`self` is the struct, so a statement about it is about the struct: `self: X` in braces
narrows the whole value by `X`, as a chain `X: { … }` does. Brackets after it are another
matter: they write the braces' **entries**, not a statement narrowing the whole value.
`self[k: …]: …` is a rule over the braces' entries, `self[k for p in xs]: v` writes one entry
for each member walked, and `self["a"]: 1` one entry ([Members at a
key](../data/members-at-a-key.md)). A rule over the braces' field names is written after
`fields`, `fields[k: …]: …` ([Rules](../for/rules.md)), and reads the braces' names:

```graph
Budget: { limit: Int, fields[k: r".*_cost"]: Int: <= limit };

trip: Budget: { limit: 100, hotel_cost: 80, food_cost: 30 };  // fine
over: Budget: { limit: 100, hotel_cost: 120 };
// error: `hotel_cost` is 120, but `Budget` says every member whose name is in
// `r".*_cost"` is `Int: <= limit`
```

## A value with one stored field

A type of yours often keeps one value and works the rest out from it. With `self`, every
such field is written in the type, and a field may be the value itself:

```graph
Money: {
    cents:   Int,
    display: f"{(cents / 100).floor}.{cents % 100:02} EUR",
    is_debt: cents < 0,
    owed:    match is_debt { true => Money: { cents: 0 - ^cents }, false => self },
};
operators.add[pair: { left: Money, right: Money }]: Money: {
    cents: pair.left.cents + pair.right.cents,
};
operators.eq[pair: { left: Money, right: Money }]: pair.left.cents == pair.right.cents;

price: Money: { cents: 1250 };
shown: f"{price}";           // "12.50 EUR"
same:  price.owed == price;  // true: `owed` of a price is the price
```

The inner `Money`'s own `cents` hides the outer one, so the outer is `^cents`. What `+` and
`==` mean for two `Money`s is a rule of the operator's table, keyed by the pair
([Operators](../operators/README.md)): both sides are in the key, `left` and `right`.

## Why it cannot surprise

`:` only ever narrows: a field that has a value keeps it, whatever is combined in later.
So what a field worked out from `self` can only change by *more being known*: `names` grows
when a field is added, and a walk of the attributes of an element finds the attributes it
was given ([HTML as values](../page/html-as-values.md)). Nothing can replace a field under a definition that reads
it, which is what makes a "self" surprising in languages where a later definition
overrides an earlier one.

Equal structs are still one struct ([Sameness and brands](../structs/sameness-and-brands.md)): two values made from the same
definition and given the same fields are the same value, and `self` in both is that value.
