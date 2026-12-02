# Identity

Two doors with the same fields are still two doors. Which one a value is, its identity, is
`id`: one concept for "unique".

`id` is a value unique to where it is written. `Id` is the set of every id in the program,
and `{ id }` is short for `{ id: id }`: a field `id` holding an id of its own. Nothing else
makes an id, and nothing else is needed to tell such values apart.

## Kinds and particular values

The same `{ id }` means a kind or a particular value, depending on where it is written. Written
in a definition's own braces, it is one id shared by every value of the definition: a kind,
such as a kind of event. Written on a value, it is that value's own: one particular value, such
as one door. Written in the braces of a field, it is the particular value at that field of each
value ([An identity inside another](#an-identity-inside-another)).

```graph
OnClick:    { id, x: Int32 };  // on a definition: one id, shared by every OnClick
clicked:    OnClick: { x: 1 };
again:      OnClick: { x: 2 };
one_kind:   clicked.id == again.id;  // true: both are OnClicks
Door:       { open: Bool };
front_door: Door: { id, open: false };  // on a value: one door
back_door:  Door: { id, open: false };
two_doors:  front_door.id == back_door.id;  // false
```

A kind with no other fields is still a struct, `Increment: { id }`, so it can be given and
matched as any struct is; `Increment: id` is a bare id. An id is shown by where it is written:
`clicked` is `{ id: OnClick, x: 1 }`, and `front_door.id` is `front_door`.

The library names the values with an identity: an `Entity` is a struct with an id of its own,

```graph
Entity: { id: Id };
```

so `front_door is Entity` is `true`, and so is `clicked is Entity`: which of the two a value
is, a kind or a particular value, depends only on where its `id` was written.

A definition that has an id of its own cannot also give each of its values one: two ids in
one field leave nothing, as any two values do (`T: { id }: { id }` is empty). Particular values
do not need kind ids: they are told apart by their shape, and only events are matched by kind.

## In a `for`, you give the key

A bare `id` inside a `for` would be one id for every member: every row of a list would be the
same row. So it does not build. Write `id[k]`, with a key `k` that stays with the member:
you know what is stable (a number given when the row was added, a name), as React's `key` and
Elm's `Html.Keyed` ask of you.

```graph
Row: { id: Id, text: Str };
Todos: { adds: [Str; _], rows: [Row: { id: id[n], text: adds[n] } for n in 0..adds.len] };
shopping: Todos: { id, adds: ["milk", "eggs"] };
first: shopping.rows[0].id;                         // shopping → rows → 0
apart: shopping.rows[0].id == shopping.rows[1].id;  // false
```

```text
Row:  { id: Id, n: Int32 };
rows: [Row: { id, n } for n in 0..3];

error[E-ID-KEY]: a bare `id` inside a `for` would be one id for every member: give each member a key of its own with `id[k]`
 --> rows.graph:2:15
  |
2 | rows: [Row: { id, n } for n in 0..3];
  |               ^^
  = help: write `id[k]` with a key `k` that stays with the member, such as `id[n]` in `[Row: { id: id[n] } for n in …]`
```

The key is a number, a text, a Bool or an id. Two members given the same key have one identity.
A key may also be given outside a `for`, where it names one of several ids written in one
place: `Pair: { left: Door: { id: id["left"] }, right: Door: { id: id["right"] } }` gives
every pair two doors of its own.

## An id is a path

"Where it is written" is the path to it from a statement, through fields and keys:
`front_door`, or `shopping → rows → 0`. You never write a path out; it is how an id is shown,
and how the place it names is found. So two lists made by one definition have different rows,
although each row's `id[n]` is written once, inside `Todos`:

```graph
Row: { id: Id, text: Str };
Todos: { adds: [Str; _], rows: [Row: { id: id[n], text: adds[n] } for n in 0..adds.len] };
shopping: Todos: { id, adds: ["milk", "eggs"] };
chores: Todos: { id, adds: ["sweep"] };
two_rows: shopping.rows[0].id == chores.rows[0].id;  // false
```

Row 0 of `shopping` is `shopping → rows → 0`, and row 0 of `chores` is `chores → rows → 0`.

## An identity inside another

An `id` written in the braces of a field, rather than in the statement's own, is the
particular value at that field of each value made: its path goes through the field. A
counter's button that hears its clicks is a button of each counter, not one button shared by
all:

```graph
Door:       { open: Bool };
Hall:       { front: Door: { id, open: false }, back: Door: { id, open: true } };
upstairs:   Hall: { id };
downstairs: Hall: { id };
front:      upstairs.front.id;                         // upstairs → front
apart:      upstairs.front.id == downstairs.front.id;  // false
two_doors:  upstairs.front.id == upstairs.back.id;     // false
```

So `Counter: { plus: button: EventHandler: { id, … }, count: plus.events.len }` gives
`counter: Counter: { id }` its own `counter → plus`, which is where the browser hands that
button's clicks ([Handlers and topics](../state/receivers.md)).

Identity is where a value is made. A row built in another list has another path, so another
id: make each value with an identity in one place, and choose what to show by keeping some
of them, as React makes a component anew when it moves to another parent.

## A copy keeps its ids

Copying a value moves no place, so a copy has the ids of what it copies, the ones written in
its own braces (`{ id }`) and the ones its fields make (`id[k]`):

```graph
Row: { id: Id, text: Str };
Todos: { adds: [Str; _], rows: [Row: { id: id[n], text: adds[n] } for n in 0..adds.len] };
shopping: Todos: { id, adds: ["milk", "eggs"] };
more: { ..shopping, adds: ["milk", "eggs", "tea"] };
one_list: more.id == shopping.id;                 // true: the same list
one_row: more.rows[0].id == shopping.rows[0].id;  // true: the same row
```

A struct that keeps its earlier values as copies of itself (a value one step ago, and the
one before) keeps one identity at every step.

## Identity is not equality

`==` compares values, and `same` compares structs field by field. A copy with one field
changed is not the same value, but it has the same identity:

```graph
Door:       { open: Bool };
front_door: Door: { id, open: false };
opened:     { ..front_door, open: true };
one_door:   opened.id == front_door.id;                  // true: the same door
one_value:  (same: { a: opened, b: front_door }).value;  // false: it is open now
```

The two are kept apart: a program compares values, and only the library compares ids
(`a.id == b.id`), to say which handler an event is for. An id is identity and nothing more: a
value with one takes no events unless it is an `EventHandler`
([Handlers and topics](../state/receivers.md)). An id has `==` (each is equal only to
itself: the prelude's rule of `operators.eq` over `IdPair`) and no `<`: ids are not in any
order.

## In Rust

An id known when compiling leaves nothing behind. A kind's id is a constant of its struct and
is not stored, and a choice of kinds is an `enum` whose variant is the id ([Sameness and
brands](sameness-and-brands.md)). An id known only as the program runs (a field `id: Id` given
by Rust, or an `id[k]` whose key arrives while the program runs) has no Rust form yet ([Not
built yet](../limits/not-built-yet.md)).
