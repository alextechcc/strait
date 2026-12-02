# Naming the value being defined

A name for the whole value, written where the value is defined. The examples use `Room`
from [Combining](../set-operations/combining.md).

Inside braces a field's name means what that field holds ([Given and computed fields](../structs/given-and-computed-fields.md)).
That reaches the fields the braces write. It does not reach the value as a whole, nor a
field that somebody adds later with `:`. For those, the definition gives the value a name:

```graph
Room: r: { w: Int32, h: Int32, area: r.w * r.h, names: [k for k: _ in r] };

kitchen: Room: { w: 3, h: 4, floor: "tiles" };
size:    kitchen.area;   // 12
has:     kitchen.names;  // ["area", "floor", "h", "names", "w"]
```

`r: { … }` is the pattern that names a value, `x: Set` ([Taking apart](../data/taking-apart.md)), written on the
right of a statement: `Room` is every value `r` that is in the braces, and the braces may
make statements about `r`. So `r` is not `Room`, the set. It is **the one value being looked
at**, whichever it is: for `kitchen` it is `kitchen`, with its `floor`, although `Room` was
written before anybody thought of a floor.

- **`r.w` is the field `w` of the value.** Where the braces write `w`, `r.w` and `w` are the
  same value. A field read by name is one the definition says the value has, as anywhere
  else: `Room` itself is a value that is checked, so `r.floor` does not build unless the
  braces say what `floor` is. What nobody can name ahead is reached by walking.
- **`for k: v in r` walks every field the value has** ([Walking with for](../for/structs.md)), the computed ones and
  the one being written included, in the usual order. A walk reads the names, and works a
  value out only when it reads `v`: `names` above reads no value at all, and a walk that keeps
  some members by their names reads only theirs.
- **`r` itself is a value like any other.** It may be given to another struct
  (`(area_of: { room: r }).value`), compared, or be what a field holds: `same: r` holds the
  value itself, not a copy of it.
- **A field that needs itself has no value**, as in `{ n: n - 1 }`: `{ a: r.a + 1 }`, and
  `all: [v for _: v in r]`, which reads every value, its own among them.
- **`r` is not a field.** It is not walked, not copied, takes no room, and Rust never sees it:
  in the Rust the compiler makes, `r.w` is `self.w`.

## Where the name is written, and what makes it one

The name comes first in a chain of `:`s: `r: { … }`, `e: Html: { … }`. It is a new
name when nothing of that spelling is in scope and something after it reads it. Otherwise
the statement means what it always did:

```graph
Wide: Room: { w: 10 };  // `Room` is in scope: the set, narrowed
Tall: Rom: { h: 10 };   // error: nothing called `Rom` is here: did you mean `Room`?
```

`Rom` is not taken for a new name, because nothing reads it. The name is in scope in the
braces of that chain and in every struct written inside them, where it still means
the outer value; a struct inside may give itself a name of its own. A name that is also
written as a field of the same braces is refused: one name has one meaning in a scope.

The name follows the definition wherever it goes. In a copy (`{ ..Room, floor: "oak" }`,
[Copying](../set-operations/copying.md)) it is the copy. In a rule ([Rules](../for/rules.md)) it is the value whose field the rule is
asked about:

```graph
Budget: b: { limit: Int }: { k: Int: <= b.limit for k in r".*_cost" };

trip: Budget: { limit: 100, hotel_cost: 80, food_cost: 30 };  // fine
over: Budget: { limit: 100, hotel_cost: 120 };
// error: `hotel_cost` is 120, but `Budget` says every member whose name is in
// `r".*_cost"` is `Int: <= b.limit`
```

## A value with one stored field

A type of yours often keeps one value and works the rest out from it. With a name for the
value, every such field is written in the type, and a field may be the value itself:

```graph
Money: m: {
    cents:   Int,
    display: f"{(m.cents / 100).floor}.{m.cents % 100:02} EUR",
    is_debt: m.cents < 0,
    owed:    match m.is_debt { true => Money: { cents: 0 - m.cents }, false => m },
};
operators.add: {
    pair: Money: { cents: pair.left.cents + pair.right.cents }
    for pair in { left: Money, right: Money }
};
operators.eq: {
    pair: pair.left.cents == pair.right.cents
    for pair in { left: Money, right: Money }
};

price: Money: { cents: 1250 };
shown: f"{price}";           // "12.50 EUR"
same:  price.owed == price;  // true: `owed` of a price is the price
```

What `+` and `==` mean for two `Money`s is a rule of the operator's table, keyed by the pair
([Operators](../operators/README.md)), so it needs no name for the value: both sides are in the
key, `left` and `right`.

## Why it cannot surprise

`:` only ever narrows: a field that has a value keeps it, whatever is combined in later.
So what a field worked out from `r` can only change by *more being known*: `names` grows
when a field is added, and a walk of the attributes of an element finds the attributes it
was given ([HTML as values](../page/html-as-values.md)). Nothing can replace a field under a definition that reads
it, which is what makes a "self" surprising in languages where a later definition
overrides an earlier one.

Equal structs are still one struct ([Sameness and brands](../structs/sameness-and-brands.md)): two values made from the same
definition and given the same fields are the same value, and `r` in both is that value.
