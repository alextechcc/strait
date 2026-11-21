# The language

A pure, lazy, reactive language made of one thing: saying what set a name lies in. It is
embedded in Rust.

This book describes the language as it is meant to be written. The compiler is behind it
in places. Section 14 says exactly where, and what to write today instead; the examples
the compiler can already build are checked by `crates/graph/tests/book.rs`.

The examples of each section stand on their own, and the same name may mean different
things in different sections. A section that uses another's examples says so.

1. [The idea](#1-the-idea)
2. [Basic syntax](#2-basic-syntax)
3. [Narrowing, combining and copying](#3-narrowing-combining-and-copying)
4. [Data structures](#4-data-structures)
5. [Match](#5-match)
6. [Compile time and run time](#6-compile-time-and-run-time)
7. [Walking with for](#7-walking-with-for)
8. [Sets, and names that mention themselves](#8-sets-and-names-that-mention-themselves)
9. [Operators](#9-operators)
10. [The library](#10-the-library)
11. [Case study: units](#11-case-study-units)
12. [Rust](#12-rust)
13. [Seeing what is left](#13-seeing-what-is-left)
14. [What is not built](#14-what-is-not-built)

## 1. The idea

- **Every name stands for a set of values it could be.** A name nothing has been said
  about could be anything.
- **The one operation is `:`, which narrows the thing on its left.** `a: Int32` says `a`
  is somewhere in `Int32`. `a: 3` says it is exactly 3. A name narrowed to one value is
  known.
- **A type and a value are the same kind of thing.** `Int32` is a set of many values and
  `3` is a set of one. Both are written on the right of `:`.
- **Nothing is worked out until it is asked for.**
- **Two things with the same definition are the same thing.** Where they were written
  does not matter.

Everything else in the book is this idea applied: to structures, to values that arrive
while the program runs, and to repetition.

## 2. Basic syntax

A statement is `name: pattern;`. It says the name lies in the set the pattern writes.

```
answer:   42;
greeting: "hello";
ratio:    1 / 3;           // exact: one third, not 0.333…
```

Statements are not run in order, so they may come in any order and refer to each other.
Comments are `//` to the end of the line.

`value -> name;` is the same statement written the other way round, for when that reads
better: `answer + 1 -> after;` is `after: answer + 1;`.

### Numbers, text and Bools

- A minus sign written straight before a number is part of it: `-128` is one number.
- A number written plainly is **exact**, decimals included: `1 / 3 * 3` is `1`, and
  `1609.344` is the exact fraction it looks like. Arithmetic on exact numbers never
  overflows or rounds.
- A **float** is a separate kind of number: a `Float32` or a `Float64`. A plain number is
  never a float, so a float set holds no plain numbers: `Float64 & 1.5` leaves nothing.
  `x.float` is the `Float64` nearest to `x`, and `x.float32` the nearest `Float32`.
- When an exact number and a float meet in arithmetic, the exact number becomes a float
  of that kind first. A `Float32` and a `Float64` do not meet: turn one into the other.
  Comparing an exact number with a float compares the two exactly.
- `a / b` divides, and `a % b` is the remainder of two whole numbers. On exact numbers
  both need `b` to be known not to be 0. On floats they do what they do in Rust.
- Text is in double quotes.
- `true` and `false` are the two Bools. `and`, `or` and `not` combine them, and the
  comparisons `== != < <= > >=` produce them.

These sets come with the language:

| Set | What is in it |
| --- | --- |
| `Rational`, `Int`, `Nat` | the exact numbers; the whole ones; the whole ones from zero up |
| `Int8` … `Int64`, `UInt8` … `UInt64` | the whole numbers that fit that many bits |
| `Float32`, `Float64` | floats |
| `Numeric` | `Rational \| Float32 \| Float64`: any number |
| `Str`, `Bool` | text; `true` and `false` |

### Patterns

Everything on the right of `:` is a pattern, and a pattern is a way of writing a set.

| Pattern | The set it writes |
| --- | --- |
| `3`, `"red"` | that one value |
| `Int32`, `Str` | a named set |
| `a` (any name) | whatever `a` is known to be |
| `_` | anything |
| `> 0`, `<= hi`, `== a` | everything that compares so |
| `a + 1`, `w * h` | the value worked out |
| `p \| q` | what is in either |
| `p & q` | what is in both |
| `[p, q]` | a list: values in order |
| `{ x: p, y: q }` | a struct: values by name |
| `in xs` | every member of the list `xs` |

```
Small: 1 | 2 | 3;
Adult: Int & >= 18;
Teen:  Int & >= 13 & < 20;

primes: [2, 3, 5, 7];
Prime:  in primes;          // the same set as 2 | 3 | 5 | 7
```

`Adult` is a name like any other. Nobody narrows it to one value, and that is all a type
is.

Parentheses only group: `(a + b) * c`. `.` binds most tightly, then `* / %`, then
`+ -`, then the comparisons, then `not`, `and` and `or`, then `&`, then `|`. Operators
of the same rank group from the left: `a - b - c` is `(a - b) - c`.

These words belong to the language and cannot be names: `match` `for` `in` `and`
`or` `not` `include` `extern` `tag` `here` `as` `fn` `any` `never` `type` `if`
`then` `else` `where` `impl` `static`.

## 3. Narrowing, combining and copying

### Narrowing

`:` narrows the thing on its left to the set on its right. A name starts as anything, and
its statement narrows it.

A name may have more than one statement in the same scope. They all hold, so each narrows
the name further:

```
a: Int32;
a: > 0;
a: 3;              // a is 3: it is an Int32, above zero, and 3
```

This is the same as writing the sets together with `&`: `a: Int32 & > 0 & 3;`.

Statements have no order, so there is no "earlier" or "later" statement about a name.
Wherever in the scope they are written, all of them hold, and every use of the name sees
the result of all of them.

**A set may be empty. A value may not.** `a: Int8; a: > 200;` builds: nothing is in
both, so `a` is `never`, the set with nothing in it. That is a fine set, but it is no
value. So wherever the value of `a` is needed (read, worked out from, or given to Rust),
`a` must be known not to be empty, and here it does not build:

```
odd: Int8 & > 200;      // builds: odd is never
a:   odd;               // builds, while nothing reads a
b:   a + 1;             // does not build: a has no value to add 1 to
```

The error is where a value is needed, not where the empty set is made. The compiler warns
about a set it can see is empty when nothing uses it.

Outside its own scope, nothing changes a name. Using a name in another pattern makes a
new value and leaves the old one as it was:

```
b: a & Int8;       // b is 3 too. Nothing more has been said about a.
```

A name is always a set, and using it in a pattern means that set. `x: y` says `x` lies
inside whatever `y` is. When `y` has been narrowed to one value, that is a set of one, so
`x` is that value. When `y` is still wide, `x` is as wide, and can be narrowed on its
own. Inside a struct, a name that is one of its fields works differently ("Given and
computed fields", below).

### Structs say what is known

A struct is values by name. Its fields are statements, exactly like those of a program:

```
point: { x: 3, y: 4 };
px:    point.x;             // 3
```

A struct says what is known about its fields, and nothing about any others. So
`{ x: 3, y: 4 }` is every struct whose `x` is 3 and whose `y` is 4, whatever else it has.
A field need not be narrowed to one value:

```
Point: { x: Int32, y: Int32 };
```

`Point` is every struct with an `x` and a `y` that are `Int32`s, and `point` is inside
it.

**A field can be read only when the value is known to have it.** `point.x` builds.
`point.colour` does not: nothing says `point` has a colour.

### Given and computed fields

A field may be written from the other fields of its struct:

```
room:  { w: 3, h: 4, area: w * h };
room_area: room.area;   // 12
```

`w` and `h` are **given**. `area` is **computed**: it follows from the others. It is an
ordinary field, and its statement says it is exactly `w * h`.

**Inside a struct, a field's name means what that field holds.** Think of one value of
the struct at a time: in it, each field holds one value. A statement in the braces that
names a field means what that field holds in the same value. That goes for a field of
this struct, of a struct around it, and a path starting from one, like `p.y`. A name
defined outside every struct, like `Int32` or `Adult`, means its whole set.

```
T: { a: Int32, b: a, c: a - b };         // b is what a holds, so c is always 0
```

`b` is not some other `Int32`: it is the one `a` holds. When a field holds a set, as
`number_type` does below, a field written from it is some member of that set.

Two things follow for every struct with computed fields:

- **A computed field is worked out from its inputs as they are.** In
  `{ w: Int32, h: Int32, area: w * h }`, once `w` is 3 and `h` is 4, `area` is 12. It is
  never some other product of two `Int32`s.
- **A computed field may be empty for some inputs.** In
  `{ n: Int32, small: Int8 & n }`, given 5, `small` is 5. Given 300, `small` is `never`.
  Given a name that may be any `Int32`, `small` may be `never`, so wherever the value of
  `small` is needed, that does not build. Nothing is wrong with the definition itself.

### Combining

`&` is what is in both. For structs, that is every struct that meets both sides, so it
has the fields of both:

```
origin_x: Point & { x: 0 };              // the Points whose x is 0
named:    Point & { name: Str };         // the Points that also have a name
```

Giving the fields of a struct with computed fields is the same thing:

```
Room:    { w: Int32, h: Int32, area: w * h };
kitchen: Room & { w: 3, h: 4 };
size:    kitchen.area;                   // 12
```

`kitchen` is every `Room` whose `w` is 3 and whose `h` is 4. There is only one, and its
`area` is 12. Fields may be given a few at a time:

```
wide: Room & { w: 10 };                  // still waits for h
hall: wide & { h: 2 };                   // area 20
```

A value that does not fit leaves nothing: `Room & { w: "wide" }` is `never`.

The two sides of `&` do not see each other's fields. To use another struct's fields inside
braces, copy them with `..` (below), or name one with a path: `Room.area`.

`.` binds more tightly than `&`, so reading a field of a combination takes parentheses:
`(Room & { w: 3, h: 4 }).area`.

### Copying

`..name` inside braces copies every field of that struct into them. A field written in
the same braces replaces the copied one. Anything said about the field elsewhere, in
another piece of the definition or on the other side of `&`, narrows it as usual:

```
origin: { x: 0, y: 0 };
above:  { ..origin, y: 5 };              // { x: 0, y: 5 }
room2:  { ..kitchen, w: 5 };             // area 20: the copied area is w * h, with the new w
Room3:  { ..Room, d: Int32, volume: area * d };
```

What is copied are the fields' statements, so a computed field follows the new values.
This is also how a default is written: copy a struct that has every field, and replace
the ones that differ.

`..` checks nothing. The copy is a new struct, and need not be what the old one was:
`{ ..kitchen, area: "big" }` builds, and is not a `Room`. To say that a struct meets
another, use `&`, which narrows. Here `Shape` is anything with an area and a perimeter
that are the same kind of number, and `Rectangle` is a `Shape`:

```
number_kinds: [Rational, Float32, Float64];
NumberKind:   in number_kinds;             // one of the three sets

Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };

Rectangle: Shape & {
    ..Shape,
    width:     number_type,
    height:    number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};
```

`..Shape` brings `Shape`'s fields, `number_type` among them, into the braces, and the
`area` and `perimeter` written there replace the copied ones. `Shape &` then checks that
the result is still a `Shape`: its `area` must still be of the type.

`number_type` holds a set: one of the three kinds of number. It does not hold a number,
which is what `number_type: Numeric` would say, since the members of `Numeric` are
numbers. A set does not remember how it was built (`Int8 | Int16` is the same set as
`Int16`), so the three kinds are kept as a list, and `in` makes "one of them".

`area` and `perimeter` are each some member of the set `number_type` holds, separately,
so a rectangle's area and perimeter can differ. `width` and `height` are always the same
kind of number, since there is one `number_type`. To choose the kind, say which set it
holds with `==`; `number_type: Float64` would say it holds a float.

```
FloatRect: Rectangle & { number_type: == Float64 };
my_box:    FloatRect & { width: 1.float, height: 3.float };
box_area:  my_box.area;                  // 3.0
```

### Saying it in pieces

Several statements about one name are one definition written in pieces. For a struct, the
pieces share a scope, since they are one definition, so a definition can be split up:

```
Rectangle: Shape & { ..Shape, width: number_type, height: number_type };
Rectangle: { area: width * height };
Rectangle: { perimeter: width * 2 + height * 2 };
```

### Where a name is looked for

A **scope** is a place where names are made. These are scopes:

- a file. Its statements are the fields of one struct (section 12 shows a file used as
  one);
- the braces of a struct. Its names are its fields: the ones written there, the ones
  `..` copies in, and those of the other pieces of the same definition;
- a `match` arm (section 5) and a `for` (section 7).

A name is looked for in the scope it is written in, then in the one around that, and so
on outwards. In one scope, every statement about a name is a piece of one definition. A
name made in a scope hides any name of the same spelling outside it.

- A name finds the nearest field of that name, the one being written included. In
  `{ n: n - 1 }` the two `n`s are the same field, and nothing is one less than itself. To
  use an outer `n`, give it another name outside the braces.
- To name one field of another struct, use a path: `Room.area`.

### Conditions

The left of `:` may be an expression. The statement is then a condition every value of
the struct meets:

```
Span: { lo: Int32, hi: Int32, lo <= hi: true };
s:    Span & { lo: 2, hi: 9 };
```

`Span & { lo: 9, hi: 2 }` is `never`. A field's own set may also mention the other
fields: `Window: { from: Int32 & <= to, to: Int32 };`.

## 4. Data structures

There is one: the struct. A list is a struct of a particular shape, with a shorter way
of writing it.

### Lists

A list is a struct. The empty list is `{ len: 0 }`. Any other list has three fields:
`first`, its first member; `rest`, the list of the others; and `len`, which is
`rest.len + 1`. Brackets are the short way to write one:

```
pair:   [10, 20];           // { first: 10, rest: { first: 20, rest: { len: 0 } } }
empty:  [];                 // { len: 0 }
longer: [1, 2, ..pair];     // 1, 2, 10, 20
```

`len` is computed, so it is never written out: `pair.len` is 2 because its `rest` has
one member, whose `rest` is empty. The order of a list is in how it nests, so walking it
is following `rest` until the empty list. A list whose length arrives while the program
runs has a `rest` not known yet. A list that does not end never reaches the empty list,
and its `len` is no whole number (section 8).

`first`, `rest` and `len` are how the language looks at a list, not how it is kept. The
library keeps lists in a Rust `Vec`, with the members side by side (section 10), so
reading position 5 of such a list is one step, not five.

Everything said about structs in section 3 holds for lists, since a list is one:

- **Each position has its own set.** `[Str, Int32]` is a text followed by a number.
- **`&` works position by position**, because it works field by field.
  `[10, _] & [_, 20]` is `[10, 20]`.
- **Length is ordinary narrowing.** `[10, 20] & [10, 20, 30]` leaves nothing: one says
  `len` is 2 and the other 3.
- **A position can be read only when the list is known to have it.**

The rest of the list notation is short for something about `first` and `rest`:

| Written | Means |
| --- | --- |
| `xs[i]` | the member at position `i`, counted from 0: `rest` `i` times, then `first` |
| `xs.len` | how many members there are: a whole number for a list that ends |
| `[1, 2, ..pair]` | `pair` is the rest after 2: `[1, 2, 10, 20]` |
| `[p, ..more]` as a pattern | `{ first: p, rest: more }` |
| `0..5` | the list `0, 1, 2, 3, 4` |
| `1..` | starts at 1 and does not end |
| `xs[2..5]`, `xs[..3]` | the part of the list at those positions; the first three |

`..` before a list in brackets always means "this list is the rest". The list may be any
list in a set: `Ints: [] | [Int32, ..Ints];` (section 8). `..` between or before
numbers, as in `0..5` and `xs[..3]`, is a range, which is something else.

A list of any number of `Int32`s is written with `for` (section 7):
`[Int32 for _ in Finite]`, where `Finite` is every list that ends (section 10).

A list whose length and members are fixed is what other languages call a tuple.

### Structs

Section 3 covers most of what a struct is. What remains:

**There is no changing a field.** A struct is what it was written as. To have a different
one, write a new one, copying the old and replacing what changes: `{ ..point, x: 10 }`.

**A named struct is a type.** `p: Point` below says `p` is some `Point`, not known yet:

```
mirror: { p: Point, flipped: Point & { x: p.y, y: p.x } };
there:  (mirror & { p: { x: 1, y: 2 } }).flipped;     // { x: 2, y: 1 }
```

**A struct is an interface.** Since a struct says only what is known, `HasArea` below is
everything with an `area`, given or computed:

```
HasArea: { area: Float64 };
Circle:  { r: Float64, area: r * r * 3.0 };
Square:  { side: Float64, area: side * side };
measure: { shape: HasArea, twice: shape.area * 2.0 };

m1: (measure & { shape: Circle & { r: 1.float } }).twice;   // 6.0
```

There are no methods and no "self". `area` is a field computed from its neighbours.

### Taking apart

The left of a statement is a pattern too, shaped like the value it takes apart. Each name
in it is a statement about that name, in the scope the pattern is written in. The plain
`name: …` statement is the simplest case: a pattern that is one name.

```
[one, two]:         pair;           // one is 10, two is 20
[head, ..tail]:     longer;         // head is 1, tail is [2, 10, 20]
{ x: left, y: up }: point;          // left is 3, up is 4
{ x: across }:      point;          // only the field wanted
[[a, b], { y: c }]: [pair, point];  // patterns nest
```

| Pattern | Fits | Names |
| --- | --- | --- |
| `n` (a name not defined at the top level) | anything | the value |
| `Str`, `Odd` (a name defined at the top level), in a `match` arm or a `for` | what is in that set | nothing |
| `n & > 5` | what is in the set | the value |
| `0`, `> 0`, `== a`, `_ & Str` | what is in the set | nothing |
| `_` | anything | nothing |
| `[p, q]` | a list of exactly two | what `p` and `q` name |
| `[p, ..more]` | a list of one or more | what `p` names, and the rest |
| `{ x: p, y: q }` | a struct that has `x` and `y` | what `p` and `q` name |

A name in a pattern is a statement like any other. On the left of a statement, the
pattern is in the scope around it, so a name already said there is narrowed further:
with `limit: 10;` beside it, `[limit, x]: pair;` also says `limit` is the first member of
`pair`, and if the two differ, `limit` is `never`. In a `match` arm or a `for`, the pattern has a
scope of its own, so the names it makes are new.

In a `match` arm or a `for`, a bare name follows Rust's rule. A name defined at the top level
of the program (a statement of the file, a `tag`, or a library name such as `Str` or `None`)
means its set there, as it does anywhere else: the pattern `Str` fits a value known to be a
text, and `Odd` fits the tag `Odd`. Any other bare name makes a new name, which fits anything,
and hides a name of the same spelling made by a pattern or a field around it. To test a piece
and name it too, write the set after `&`: `s & Str`. To ask whether a piece equals a value
that has no top-level name, compare it: `== limit`.

A value that does not fit the pattern leaves the names in it empty: `[one]: pair;` makes
`one` `never`, because `pair` has two members. Where a value may or may not fit, use
`match` (section 5).

These are the only patterns that name things. They are used in three places, and mean the
same in each, except that a bare top-level name is a test only in the last two: the left of
a statement, the arm of a `match`, and between `for` and `in` (section 7).

### Sameness and brands

`{ x: Int32, succ: x + 1 }` written in two places is one struct. The names of its fields
are part of it: `{ y: Int32, succ: y + 1 }` is a different one.

To keep two structs of the same shape apart, give each a field that differs. `here` is
the one expression whose definition is the place it is written, so two uses of it are two
different definitions, and never equal:

```
metres: here;
feet:   here;
Metres: { brand: metres, value: Float64 };
Feet:   { brand: feet,   value: Float64 };
```

`tag Name;` is short for `Name: here;`: a value equal only to itself.

## 5. Match

`match` finds out which set a value is in. Each arm is a pattern and a result, and each
arm is a scope: the names its pattern makes are new, and inside the arm they are known
to be in the arm's set. This is how something wide becomes something narrower.

```
sign: { n: Int32, word: match n {
    0   => "zero",
    > 0 => "positive",
    _   => "negative",
} };
```

- **An arm fits when the value is known to be in the arm's set.** The test is made on the
  value itself, by the compiler if the value is known then and as the program runs if
  not.
- **The arms are not tried in order.** A value must not fit two arms. If the compiler
  cannot see that none will, the program does not build, so the order you write them in
  never matters.
- **An arm that is only `_`, or only a name that makes a new name, is taken when no other
  arm fits.** There is at
  most one. Inside it, the value is known to be in none of the other arms' sets.
- **The arms must cover everything** the value could be.
- **An arm does not narrow the value matched.** It names a new value: in
  `match n { m & Int8 => m, … }`, `m` is `n` as an `Int8`, and `n` is still whatever it
  was.

An arm's pattern is the pattern of "Taking apart" in section 4. It can take the value
apart and name the pieces:

```
describe: { v: _, word: match v {
    0         => "zero",
    [p, q]    => "a pair",
    []        => "empty",
    Str       => "text",
    _         => "something else",
} };
```

If the value matched is written with a struct, put it in parentheses, since `{` after the
value starts the arms.

### Arms over structs

Two structs may be told apart even though neither rules out the other's fields:

```
c: Circle & { r: 1.float };
kind: match c {
    Circle => "circle",
    Square => "square",
};                                  // "circle"
```

`c` has an `r` and an `area`, which is all `Circle` asks. It is not known to have a
`side`, so it is not known to be a `Square`. One arm fits.

A match is refused when a value could fit two arms, as
`Circle & Square & { r: 1.float, side: 1.float }` would here. To make a choice that can
never be both, give each alternative a field that differs.

### Failures are values

There is no special way to fail. Something that can go wrong gives a value that says so,
and whoever uses it matches. Such a value is usually a tag (section 4):

```
tag Odd;
half: { n: Int, value: match n % 2 {
    0 => (n / 2).floor,
    _ => Odd,
} };
quarter: { of: Int, value: match (half & { n: of }).value {
    Odd => Odd,
    h   => (half & { n: h }).value,
} };
```

`floor` (section 10) gives the whole number at or below `n / 2`, which here is `n / 2`
itself. In the arm `h`, the value is known not to be `Odd`, so it is an `Int`.

### Proving a field is there

A field can be read only when the value is known to have it. An arm that fits is that
knowledge. This asks whether a value meets an interface, and the answer may be no:

```
tag NoArea;
area_of: { thing: _, area: match thing {
    s & HasArea => s.area,
    _           => NoArea,
} };
```

`thing` may be anything. In the first arm `s` is `thing` as a `HasArea`, so `s.area`
builds. `thing.area` would not.

In Rust terms this asks a value, as the program runs, whether it has a trait. Nothing is
declared to make it so: a value meets an interface by having the fields. And as with
traits, a value may meet several interfaces at once, which is why each question is asked
with one arm and a default.

## 6. Compile time and run time

There is one language, not one for each. **What is known when the program is compiled is
computed by the compiler. What is not known is computed when the program runs.** The same
statement may be either, depending on what it is given.

```
box_area: my_box.area;                                   // the constant 3.0
scaled:   { r: FloatRect, k: Float64, area: r.area * k };
```

`box_area` is known, so no multiplication is left in the program. `scaled.area` waits for
an `r` and a `k`.

**When the program runs, every set that is used is one value.** A struct then has the
fields it was given, each with one value, and no others. Being open, and being wide, are
ways of describing what a value may turn out to be. They are not things a value is.

### Everything is lazy

- **Nothing is computed until it is asked for.** Reading `my_box.area` multiplies. If
  nothing reads `my_box.perimeter`, it is never worked out. Statements and the members of
  a list are the same, which is what lets a list go on without end (section 8).
- **A computed value is not stored.** `my_box` holds a `width` and a `height`. Its `area`
  and `perimeter` take no room: they follow from the other two.
- **Checks are made where values are needed, not when they are reached.** Wherever the
  program needs a value, it must be known not to be empty, even if, as the program runs,
  that place is never reached. Otherwise a value could be wrong without anyone noticing.
  A set that nothing needs may be empty.

### What arrives while the program runs

A value that is not known yet is not special. It is simply wide: all that is known is the
set it was said to be in. And where a value is needed, it must be known not to be empty.
So a wide value does not fit where something narrower is needed:

```
clamp: { n: Int32, value: Int8 & n };
```

Given an `n` that arrives while the program runs, `value` may be `never`, since `n` may
not be an `Int8`. So wherever `value` is needed, this does not build. `match` is what
narrows it. An arm names a new value known to be in the arm's
set:

```
clamp: { n: Int32, value: Int8 & match n {
    m & Int8 => m,
    > 127    => 127,
    _        => -128,
} };
```

When `n` is known to the compiler, the compiler picks the arm and the others are gone.
When it is not, the test happens as the program runs. Either way a value of a set is
really in it; nothing is assumed.

The same goes for conditions. `Span & { lo: 2, hi: 9 }` is checked by the compiler. A
`Span` whose fields arrive later is checked by a `match` you write.

Arithmetic is exact, so the sum of two `Int32`s is an `Int`, which has no size. Anything
worked out as the program runs must end up in a set with a size, and a `match` is how it
gets there.

### Sets cost nothing

A set is always known, so it is not stored. A temperature that cannot be below absolute
zero is a `Float64` with a bound, and as the program runs it is a bare float:

```
Celsius: Float64 & >= -273.15;
warmer:  { t: Celsius, by: Float64, total: t + by, value: Celsius & match total {
    ok & Celsius => ok,
    _            => t,
} };
```

### One of several

When a value is one of several known things, what is stored is which one. To make a
choice that can never be two things at once, give each alternative a field that differs:

```
Inc:  { kind: "inc", x: Int32, result: x + 1 };
Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
Step: Inc | Dbl;
run:  { step: Step, out: step.result };
```

`Inc` adds one to its `x`, and `Dbl` doubles it. A `Step` is either of them, with its `x`
given. `run` is given a step and reads its `result`. Both alternatives have a `result`, so
it can be read without asking which one `step` is.

When `step` arrives while the program runs, what is stored is which of the two it is,
and its `x`. Reading `out` works out the `result` of that one.

A value as wide as `_` is handled the same way. It carries what it is, so that a `match`
such as `area_of` in section 5 can ask. A value known to be a `Rectangle` carries nothing
but its given fields.

### What is looked at is what is known

Everything that looks at a value sees what the value is known to be, and no more:
reading a field, taking it apart, walking its fields (section 7), and the fields below.
To look at more, first narrow it with a `match`.

Narrowing never throws a field away: `Point & t` is `t`, with every field `t` has. And a
value that arrives from Rust is of the Rust type of an input, with exactly that type's
fields (section 12), so the compiler always knows which fields a value has, even when
it does not know what is in them. What is seen is therefore the same at compile time and
as the program runs.

What the compiler knows about a value can be read like a field.

- `v.type` is the set `v` is known to be in. For a known value that is the set of just
  that value.
- `v.graph` is how a value follows from what is not known yet: a list of steps, each
  `{ op, text, reads }`, where `reads` holds the positions of the earlier steps it uses.

```
trip:  { km: Float64, hours: Float64, speed: km / hours, fast: speed > 100.0 };
steps: trip.graph;
```

## 7. Walking with for

`for p in xs` walks a list: its `first`, then the `first` of its `rest`, and so on until
the empty list. `xs` must be known to be a list. That is the only thing `for` walks. What is
around it says what it writes:

| Written | Writes |
| --- | --- |
| `[e for p in xs]` | a list: `e` for each member kept, in order |
| `{ e for p in xs }` | a struct: each `e` is a `[name, value]` pair, and gives that field |

A struct is walked through its `fields`, a list of `[name, value]` pairs (section 10).

```
xs:      [3, 1, 2];
doubled: [x * 2 for x in xs];             // [6, 2, 4]
```

What stands between `for` and `in` is a pattern, as in "Taking apart" in section 4.
Members that do not fit it are left out, so the same form chooses as well as changes:

```
big:    [x for x & > 1 in xs];            // [3, 2]

pairs:  [[1, "one"], [2, "two"]];
firsts: [a for [a, b] in pairs];          // [1, 2]
```

After the `in` part may come conditions, written as they are in a struct. A member is
kept only if they hold:

```
evens: [x for x in xs, x % 2: 0];         // [2]
```

Two `in` parts give every combination, the second inside the first:

```
grid: [[x, y] for x in 0..3, y in 0..2];
```

A `for` is one scope, so a name made in two of its `in` parts is said twice, and must be
the same in both. That joins two walks:

```
prices: { apple: 3, pear: 2 };
counts: { apple: 4, pear: 5 };
cost:   { [k, p * c] for [k, p] in prices.fields, [k, c] in counts.fields };
                                          // { apple: 12, pear: 10 }
```

### Structs

A struct is walked through its `fields`: a list of `[name, value]` pairs, one for each
field the struct is known to have. `.x` on its own is a field name as a value. A `for` in
braces makes a struct from such pairs:

```
twice: { [k, v * 2] for [k, v] in point.fields };     // { x: 6, y: 8 }
```

Two pairs with the same name and the same value give one field. When two pairs give one
name different values, the result is not a struct but the tag `NotUnique`, so a `for` in
braces gives the struct or `NotUnique`. Where the compiler can see that no name gets two
values, the result is known to be the struct, and `NotUnique` does not come into it.
That is so when the names come straight from the fields of one struct, as in `twice`
above and `cost` earlier, and when the compiler can see every pair. Otherwise, as with
pairs that arrive from Rust, whoever uses the result matches (section 10).

Walking a list walks its members. To have the positions as well, walk the positions:

```
numbered: [[i, xs[i]] for i in 0..xs.len];   // [[0, 3], [1, 1], [2, 2]]
```

### Lists not known yet

Walking a list that is not known yet gives a list that is not known yet either, as long
as the one walked. So `[Int32 for _ in Finite]` is as long as any list that ends, and each
of its members is an `Int32`: a list of any number of `Int32`s.

## 8. Sets, and names that mention themselves

`in xs` (section 2) is the set of the members of a list, so a set can be written as a
list:

```
Vowel:   in ["a", "e", "i", "o", "u"];
Squares: in [x * x for x in 1..10];
```

A set is never listed out. It is only ever asked whether something fits. Asking that of a
set made from an endless list walks the list until it finds the value, and never ends
when the value is not there.

### A name that mentions itself

A statement may mention the name it is about. This is the only way anything is repeated.
What it means depends on whether the name is a set of many values or one value:

- **A set** that mentions itself holds every value that can be checked against it, one
  step at a time, without any step going wrong. Where the statement mentions the set
  again, the check takes it as holding there too, and goes on to the next step.
- **A value** that mentions itself, a list or a field, is the one value its statement
  describes. A list is worked out a member at a time, each member from the ones before
  it. A field such as `{ n: n - 1 }` describes no value, since nothing is one less than
  itself, so it is `never`.

**A set** that mentions itself describes values of any depth:

```
tag Leaf;
Ints: [] | [Int32, ..Ints];
Tree: Leaf | { left: Tree, right: Tree };
```

To check `[1, 2]` against `Ints`: it is not `[]`, so its first member must be an `Int32`
(it is) and its rest must be in `Ints`. The rest is `[2]`: its first member is an
`Int32`, and its rest is `[]`, which is in `Ints`. No step went wrong, so `[1, 2]` is
in `Ints`. A list of `Int32`s that never ends is in `Ints` too: no step of its check
ever goes wrong, however far it goes. This is how Haskell reads its types.

The one kind of set this reading does not suit is a set built from itself by arithmetic.
`Pow2: 1 | Pow2 * 2` is meant to be 1, 2, 4, 8 and so on, but checking 3 asks whether
1.5 is in it, then 0.75, and no step ever goes wrong, so 3 is in it too, and so is every
number. Write such a set from a list instead: `Pow2: in powers[..64]`, with `powers`
from below, is the first 64 powers of two.

**A list** that mentions itself can go on without end. Each member may use the members
before it:

```
naturals: [0, ..[n + 1 for n in naturals]];      // 0, 1, 2, 3, …
powers:   [1, ..[p * 2 for p in powers]];        // 1, 2, 4, 8, …
tenth:    powers[10];                            // 1024
```

`powers` starts with 1 and goes on with the doubles of itself. That is harmless, because
a member is only worked out when it is read, and reading `powers[10]` reads eleven of
them. Such a list never reaches the empty list, so its `len` would have to be one more
than itself, which no whole number is. It is a `List` but not `Finite` (section 10), and
every position of it can be read. `naturals[..5]` is a list that ends again.

A list may read itself by position. Carrying a value along a list is this: a list of
where you have got to, read at its end.

```
facts: [1, ..[facts[n - 1] * n for n in 1..]];   // 1, 1, 2, 6, 24, 120, …
f5:    facts[5];                                 // 120

sums:  [0, ..[sums[i] + xs[i] for i in 0..xs.len]];
total: sums[xs.len];                             // 6
```

**A struct** may combine with itself. Each computed field must then say what set it is
in:

```
fact: { n: Nat, value: Int & match n {
    0 | 1   => 1,
    m & > 1 => m * (fact & { n: m - 1 }).value,
} };
f5: (fact & { n: 5 }).value;                     // 120
```

Use this where what is repeated is not a walk along a list: a tree, or a search.

### What can go wrong

Asking for something that is not there never ends. `[x for x & < 0 in naturals][0]` looks
for a member that does not exist. The compiler refuses the cases it can see, and cannot
see them all.

`{ n: n - 1 }` describes no value, so it is `never`, and cannot be used where a value is
needed.

A list that does not end cannot be checked member by member. It can be narrowed only
where the compiler sees, from how it is written, that every member fits.

## 9. Operators

`+ - * / %` read a field of the values on either side: `add`, `sub`, `mul`, `div` and
`rem`. Both sides are asked. Each answers with a result, or with the tag `NotMine` when
it does not know that pair:

```
a * b    is short for

match (a.mul & { left: a, right: b }).value {
    NotMine => match (b.mul & { left: a, right: b }).value {
        NotMine => never,
        y       => y,
    },
    x => match (b.mul & { left: a, right: b }).value {
        NotMine => x,
        y       => x & y,
    },
}
```

`NotMine` in an arm asks whether an answer is that tag, since it is a name defined at the
top level (section 4). An arm that is only a new name, like `y`, is taken when the other arm
does not fit (section 5).

`a` and `b` here are the two values, worked out where the operator is written. They are
not names looked up again inside the braces.

Numbers have these fields already (section 10), so on numbers the operators do what
section 2 says. They are provided by the compiler: a number's `mul` is multiplying, and
cannot be written in terms of anything simpler. `-x`, before something that is not a
number written out, is short for `x * -1`.

- **Both sides must be known to have the field.** A struct with no `mul` cannot be
  multiplied.
- **A side answers `NotMine` for the pairs it does not know.** That is usually a `match`
  on `[left, right]` whose last arm is `_ => NotMine`. A number's `mul` knows two
  numbers, so in `trip * 2` the number answers `NotMine` and the other side gives the
  result.
- **If both sides answer `NotMine`, the result is `never`,** the empty set. So wherever
  its value is needed, it does not build (section 3). No rule beyond the definition is
  needed.
- **Two answers must agree.** When both sides know the pair, their answers are combined
  with `&`. Where they say different things about one field, nothing is left: the result
  is `never`. When the compiler cannot see that two answers worked out as the
  program runs are equal, it does not build either. Answers with different fields do not
  conflict: the result has both. To make two kinds of result clash, give each a field
  that differs.

A struct gets an operator as one more piece of its definition:

```
Vec2: { x: Rational, y: Rational };
Vec2: { add: { left: _, right: _, value: match [left, right] {
    [a & Vec2, b & Vec2] => Vec2 & { x: a.x + b.x, y: a.y + b.y },
    _                    => NotMine,
} } };

p: Vec2 & { x: 1, y: 2 };
q: p + p;                                // { x: 2, y: 4 }
```

`left` repeats the value whose field this is. That is on purpose: a struct has no name
for itself, and with both sides in the pattern one `match` covers either order.

### Comparisons

Comparisons are read from fields in the same way, and combined the same way.

- `a == b` reads `eq`, whose answer is a Bool. `a != b` is `not (a == b)`.
- `a < b`, `a <= b`, `a > b` and `a >= b` read `cmp`, whose answer is one of the tags
  `Less`, `Same`, `Greater` and `Unordered`. `a < b` is whether it is `Less`, `a <= b`
  whether it is `Less` or `Same`, and so on. `Unordered` makes all four false, as a float
  that is not a number does in Rust.
- The patterns `== a`, `< 0` and the rest read the same fields.

Numbers, text, Bools, lists, tags and sets have `eq` already. Numbers, text, Bools and
lists have `cmp`. A struct has neither until it gives them, so two structs cannot be
compared until one says how. The library's `by_fields` gives both, comparing field by
field, for a struct that copies it in:

```
Point: { ..by_fields, x: Int32, y: Int32 };
```

`and`, `or` and `not` are for Bools.

## 10. The library

The library adds no way of using things. It is fields and structs.

### What a value already has

Something computed from one value alone is a field of that value:

| On | Fields |
| --- | --- |
| any value | `type` `graph` |
| a number | `abs` `floor` `ceil` `round` `float` `float32`, and `add` `sub` `mul` `div` `rem` `eq` `cmp` `repr` `display` |
| a list | `sum` `min` `max` `sorted` `reversed`, and `repr` when its members have one (`first`, `rest` and `len` are its own) |
| a text | `len` `trim` `upper` `lower` `chars` `int` `float`, and `repr` `display` |
| a Bool | `repr` `display` |
| a tag | `repr` |
| a struct | `fields` `keys` |

```
line:  "  two words ";
shout: line.trim.upper;         // "TWO WORDS"
low:   [4, 9].min;              // 4
```

These names are **reserved**: no struct of yours may have a field called `type`, `min`,
`fields` or any other of them. The operator fields `add` `sub` `mul` `div` `rem` `eq`
`cmp`, and `repr` and `display`, are the exception that is not one: any struct may give
them, which is what section 9 is for.
`first`, `rest` and `len` are what make a struct a list, and `next` belongs to Rust
(section 12).

Numbers, text, Bools and tags are not structs. They have the fields above, but do not fit
a struct pattern: `3` is not in `{ abs: _ }`, and `{}` is every struct, not everything.

- `repr` and `display` follow Rust's `Debug` and `Display`. `repr` is a text that writes
  the value as you would write it in the language: `[1, "x"].repr` is the text `[1, "x"]`.
  `display` is a text for people to read: `"x".display` is `x`, without the quotes. Like the
  operator fields, a struct has neither until it gives them, as a text computed from its
  fields: a quantity (section 11) could give
  `display: (format & { text: "{} {}", with: [amount, unit.short_name] }).value`.
- `fields` is a list of `[name, value]` pairs, and `keys` the names alone, for the fields
  the struct is known to have. Names that are numbers come first, in order, then the
  others in alphabetical order.
- `sum`, `min`, `max`, `sorted` and `reversed` need a list known to be `Finite`. `min` and
  `max`, like `first`, need one known not to be empty.
- `sorted` puts the members in the order their `cmp` gives (section 9). No two members
  may be `Unordered`, so a list of floats, which may hold a value that is not a number,
  is matched first. Lists compare member by member. To sort by a key, sort pairs of key
  and value, and keep the values: `[p for [_, p] in [[p.y, p] for p in ps].sorted]`.
  Where two keys are the same, the values are compared too, so they need a `cmp`.
- `int` and `float` of a text are the number it spells, or the tag `NotANumber`.

### What needs more than one value

These are structs with computed fields, combined with what you give like any struct of
yours.

| Struct | You give | You read |
| --- | --- | --- |
| `wrap`, `saturate` | `n`, `into` (one of `Int8` … `UInt64`) | `value`: `n` brought into `into` |
| `split` | `text`, `by` | `parts` |
| `join` | `parts`, `by` | `text` |
| `replace` | `text`, `this`, `with` | `text_after` |
| `format` | `text`, `with` (a list) | `value` |
| `same` | `a`, `b` | `value`: whether they are the same, field by field |
| `by_fields` | (copied in with `..`) | `eq` and `cmp` that compare field by field |
| `get` | `from` (a struct), `at` (a field name) | `value`: that field, or the tag `Missing` |

```
sum32: (wrap & { n: 2000000000 + 2000000000, into: Int32 }).value;
words: (split & { text: line.trim, by: " " }).parts;            // ["two", "words"]
label: (format & { text: "{} of {:?}", with: [2, "three"] }).value;
```

`format` follows Rust's `format!`: `{}` reads a value's `display` and `{:?}` its `repr`, so a
value without the field cannot be written that way. Width, alignment and precision are as
in Rust.

There is no `map`, `filter` or `fold`. They are `for` (section 7) and a list that
mentions itself (section 8).

### Lists

Every list (section 4), and the lists that end, are ordinary definitions:

```
List:   { len: 0 } | { first: _, rest: List, len: rest.len + 1 };
Finite: List & { len: Nat };
```

`List` mentions itself, and holds every list that can be checked one step at a time
without going wrong (section 8): those that end, and those that do not. `Finite` does not
mention itself. It is the lists whose `len` is a whole number, which is the lists that
end, since the `len` of an endless list would be one more than itself.

The compiler knows a list is `Finite` when it is written in brackets, when it comes from
Rust, and when it is made by `for` from lists that end. An endless list given where a
`Finite` one is needed does not build.

A struct you write out with `first` and `rest` is a list:

```
written_out: { first: 10, rest: { first: 20, rest: { len: 0 } } };   // the same as [10, 20]
```

### Stores

Every value the program keeps is kept by a **store**: a Rust type that holds it. By
default the compiler makes one for every set it keeps values of, of the plain kind
section 12 lists: a Rust struct for a struct, an `enum` for a choice, a `Vec` for a
list. That is only a default. Any set can be given a store of your own:

```
extern List = graph_std::VecList;                 // the library's own default

Readings: [Reading for _ in Finite] & { len: <= 64 };
extern Readings = firmware::PoolVec<Reading, 64>;  // a fixed pool: no heap
log:      { latest: Readings, … };
```

`log.latest` is kept in the pool, because it is said to be a `Readings`. Every other list
keeps the default. This is how a program fits a small machine with no heap: give the
sets it keeps stores that allocate from fixed pools, sized for each type.

- **The definition is the meaning; the store is how it is kept.** A store answers what
  the definition lets you look at. For `List`: which of the two shapes a value is, its
  `first` and `rest` (for a `Vec`, `rest` is a view of the same members, one position
  on, so nothing is copied), and making `{ first: x, rest: r }`. Nothing about lists or
  any other set is built into the compiler: it reads these lines.
- **A store may answer a field more quickly than its definition.** `VecList` gives `len`
  as the `Vec`'s length, and `xs[i]` as a direct read. The definition is what the answer
  means, and the store must give the same answer. The compiler cannot prove that it
  does; it trusts a store as it trusts an `extern` Rust function, and can test the store
  against the definition on many values.
- **A store's limits are part of its set.** A pool that holds at most 64 readings is the
  store of a set that says `len: <= 64`. A longer list is not in that set, so it is
  `never`, and fails where its value is needed, when the program is compiled or through
  a `match`. A store never fails on its own.
- **A field is kept by the store of the set it is said to be in.** A value moved from a
  field of one set to a field of another is copied from one store to the other.
- **A store is closed.** It holds exactly the fields of its definition. A value with an
  extra field, such as `[1, 2] & { colour: "red" }`, does not fit it. Peel the extra off
  first, by making a new list: `[x for x in xs]`.

The library's stores:

| Set | Store | What is quick |
| --- | --- | --- |
| `List` | a `Vec` | `len`, `xs[i]`, parts of a list |
| maps | a `HashMap` | `get`, and making one from pairs |
| sets held as data | a `HashSet` | whether a name is in it |
| `Str` | a `String` | a text as a list of characters, without copying |

A store of your own is a Rust type that implements the library's `Store` trait, named
with `extern` in the same way.

One thing is not settled: a pool shared by many values can run out even when each value
fits its own set. How that shows in the language is still to be decided.

### Values that may be missing, maps and sets

A value that may be missing is a set with a tag in it. The library's tags are
`None`, `Missing`, `NotANumber`, `NotMine`, `Less`, `Same`, `Greater`, `Unordered` and
`NotUnique`:

```
maybe: Int32 | None;
```

A **map** is a struct whose field names arrive while the program runs. It is made from
`[name, value]` pairs with a `for` in braces (section 7). Pairs that arrive from Rust
are not known to give each name one value, so the result may be the tag `NotUnique`:

```
incoming: [[Str, Float64] for _ in Finite];          // given by Rust
rates:    { [k, v] for [k, v] in incoming };         // a map, or NotUnique
use:      match rates {
    NotUnique     => 0.0,                            // a name came twice, with two values
    m             => …,                              // m is the map
};
```

A map's fields are not known, so it is read with `get`, and the answer is the value or
`Missing`.

A **set you hold as data**, such as the names seen so far, is a map whose values are all
`None`:

```
names: ["ann", "bo", "ann"];
seen:  { [name, None] for name in names };    // { ann: None, bo: None }
```

A field known to be one value is not stored (section 6), so `seen` keeps only which names
it has. `get` gives `None` for a name that is there and `Missing` for one that is not.
This is a different thing from the sets of section 1, which say what a name could be:
`in seen.keys` is the set of the names in `seen`.

## 11. Case study: units

This section is a case study, not part of the library: a units-of-measure library
written in the language with nothing but sections 1 to 10, as anyone could write it.
It lives with the examples.

A quantity is a plain value: its dimensions, its unit and an amount. The dimensions and
the unit are almost always known to the compiler, so every check on them is made when
the program is compiled, and as the program runs a quantity is a bare
number (section 6).

```
Dims:    { m: Int, kg: Int, s: Int, A: Int, K: Int, mol: Int, cd: Int };
no_dims: Dims & { m: 0, kg: 0, s: 0, A: 0, K: 0, mol: 0, cd: 0 };

Unit:     { dims: Dims, scale: Rational & > 0, offset: Rational, short_name: Str };
Quantity: { unit: Unit, dims: unit.dims, amount: Rational | Float64 };
```

`Dims` holds the power of each SI base unit: a speed is `m` to the 1 and `s` to the -1.
A unit has dimensions, and says how to turn an amount into SI base units: times `scale`,
plus `offset`. Only temperatures have an offset. A quantity's dimensions are its unit's.

Each kind of dimension copies `no_dims` and replaces the powers that are not 0:

```
length_dims:      { ..no_dims, m: 1 };
time_dims:        { ..no_dims, s: 1 };
temperature_dims: { ..no_dims, K: 1 };

Length:      Quantity & { dims: length_dims };
Time:        Quantity & { dims: time_dims };
Temperature: Quantity & { dims: temperature_dims };

metre:     { dims: length_dims,      scale: 1,    offset: 0,      short_name: "m" };
kilometre: { dims: length_dims,      scale: 1000, offset: 0,      short_name: "km" };
second:    { dims: time_dims,        scale: 1,    offset: 0,      short_name: "s" };
hour:      { dims: time_dims,        scale: 3600, offset: 0,      short_name: "h" };
kelvin:    { dims: temperature_dims, scale: 1,    offset: 0,      short_name: "K" };
celsius:   { dims: temperature_dims, scale: 1,    offset: 273.15, short_name: "°C" };

Metres:     Length & { unit: metre };
Kilometres: Length & { unit: kilometre };
Seconds:    Time & { unit: second };
Hours:      Time & { unit: hour };
DegreesC:   Temperature & { unit: celsius };
```

The operators are one more piece of `Quantity` (section 9):

```
Quantity: {
    add: { left: _, right: _, value: match [left, right] {
        [a & Quantity, b & Quantity] => Quantity & {
            ..a,
            dims:   a.dims & b.dims,       // a length and a time leave nothing
            amount: a.amount + (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                                / a.unit.scale,
        },
        _ => NotMine,
    } },

    sub: { left: _, right: _, value: match [left, right] {
        [a & Quantity, b & Quantity] => Quantity & {
            ..a,
            dims:   a.dims & b.dims,
            amount: a.amount - (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                                / a.unit.scale,
        },
        _ => NotMine,
    } },

    mul: { left: _, right: _, value: match [left, right] {
        [a & Quantity, b & Quantity] => Quantity & {
            unit:   {
                dims:       { [k, x + y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                scale:      a.unit.scale * b.unit.scale,
                offset:     0,
                short_name: (format & { text: "{}·{}",
                                        with: [a.unit.short_name, b.unit.short_name] }).value,
            },
            amount: a.amount * b.amount,
            a.unit.offset == 0 and b.unit.offset == 0: true,
        },
        [a & Quantity, n & Numeric]  => Quantity & { ..a, amount: a.amount * n },
        [n & Numeric,  a & Quantity] => a * n,
        _                            => NotMine,
    } },

    div: { left: _, right: _, value: match [left, right] {
        [a & Quantity, b & Quantity] => Quantity & {
            unit:   {
                dims:       { [k, x - y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                scale:      a.unit.scale / b.unit.scale,
                offset:     0,
                short_name: (format & { text: "{}/{}",
                                        with: [a.unit.short_name, b.unit.short_name] }).value,
            },
            amount: a.amount / b.amount,
            a.unit.offset == 0 and b.unit.offset == 0: true,
        },
        [a & Quantity, n & Numeric] => Quantity & { ..a, amount: a.amount / n },
        _                           => NotMine,
    } },

    cmp: { left: _, right: _, value: match [left, right] {
        [a & Quantity, b & Quantity] => match (a - b).amount {
            < 0  => Less,
            > 0  => Greater,
            == 0 => Same,
            _    => Unordered,
        },
        _ => NotMine,
    } },
};

convert: { from: Quantity, to: Unit, value: Quantity & {
    ..from,
    unit:   to,
    dims:   from.dims,                // and so also to.dims: the two must agree
    amount: (from.amount * from.unit.scale + from.unit.offset - to.offset) / to.scale,
} };

close: { a: Quantity, b: Quantity, within: Quantity,
         gap:   a - b,
         value: gap.amount.abs <= (convert & { from: within, to: gap.unit }).value.amount };
```

How each part works:

- **Adding and subtracting** keep the left side's unit and bring the right side's amount
  into it: into SI base units, then into the left unit. `dims` is both sides' dims at
  once, so adding a length to a time leaves nothing.
- **Multiplying and dividing** add or take away the powers, pairing them by name with
  the join of section 7, and multiply or divide the scales, so `km * km` is in `km·km`
  and needs no converting. The condition refuses units with an offset: 20 °C times 2 m
  has no meaning.
- **A number** on either side of `*`, or on the right of `/`, only scales the amount.
- **`convert`** gives the same quantity in another unit. Its result says `dims` twice,
  once from `from` and once, through `Quantity`, from the new unit, so the two must have
  the same dimensions.
- **Comparing** subtracts, which brings both sides into one unit and checks their dims,
  and looks at the sign. A quantity has no `eq`, so `==` does not build: amounts that
  were converted are rarely exactly equal. `close` asks whether two quantities are within
  a tolerance instead.

```
trip:  Kilometres & { amount: 12.5 };
time:  Hours & { amount: 1 / 4 };
extra: Metres & { amount: 500 };

speed:  trip / time;                                  // 50 km/h
longer: trip + extra;                                 // 13 km
area:   trip * trip;                                  // 156.25 km·km
double: 2 * trip;                                     // 25 km
metres: (convert & { from: trip, to: metre }).value;  // 12500 m
further: trip > extra;                                // true
near:   (close & { a: trip, b: metres,
                   within: Metres & { amount: 1 } }).value;   // true
```

Each of these is `never`, so none of them builds wherever its value is needed:

- `trip + time`: `dims` would be `m` to the 1 and to the 0 at once.
- `trip + 1`: neither side's `add` knows a length and a number.
- `(DegreesC & { amount: 20 }) * trip`: the condition on offsets does not hold.
- `Length & { unit: hour }`: an hour's dims are not a length's.
- `(convert & { from: trip, to: hour }).value`: the same, inside `convert`.

And `trip == metres` does not build at all: a quantity has no `eq`.

All of that is decided by the compiler. When the amounts arrive while the program runs,
nothing else does:

```
pace: { distance: Kilometres & { amount: Float64 },
        taken:    Hours & { amount: Float64 },
        speed:    distance / taken };
```

Run from Rust (section 12), `pace` takes two `f64`s, `distance.amount` and
`taken.amount`, since `speed` needs them, and the amount of `speed` is one division. No
quantity type crosses: only the numbers inside vary. The unit of
`speed`, km/h, and its dimensions are known to the compiler: nothing about them is
stored, and nothing about them is checked as the program runs.

## 12. Rust

The language lives inside Rust's `graph! { … }`. Every name the program defines becomes a
Rust item of the same name, made by the compiler, and go-to-definition from the Rust item
lands on the statement. There is no `export`: defining a name is what makes it visible to
Rust.

### What the compiler makes

How a name looks in Rust is the compiler's choice, unless you fix it with `extern`
(below). Its defaults:

| In the language | In Rust, by default |
| --- | --- |
| a known number, text or Bool | a constant |
| `Int8` … `UInt64`, `Float32`, `Float64`, `Bool`, `Str` | `i8` … `u64`, `f32`, `f64`, `bool`, `String` |
| a struct | a struct of the fields that are given and not known to one value |
| a list that ends | `Vec<T>` |
| `T \| None` | `Option<T>` |
| a choice of tags, like `Mode: Fast \| Slow` | `enum Mode { Fast, Slow }` |
| a choice of structs with a field that tells them apart, like `Step` (section 6) | `enum Step { Inc(Inc), Dbl(Dbl) }` |

A field known to be one value, like the `kind` that tells `Inc` from `Dbl`, and a
computed field, like their `result`, are not stored, so the Rust struct does not hold
them. `Rational`, `Int` and `Nat` values, endless lists and fields that hold sets have no
default Rust form: what uses them must be known when the program is compiled, or given a
store with `extern`.

Values known when the program is compiled are worked out then: by this compiler, or by
Rust `const` code it writes, which Rust runs in a `const {}` block. Which of the two is
the compiler's choice; the answer is the same.

### Structs Rust runs

A struct with fields still to give becomes a Rust type that runs it. What each field is
to Rust follows from the struct itself:

- **Inputs** are the fields that nothing decides and that something needs. Rust gives
  them, to `new` and with `set_…(…)`. In section 11's `pace`, `speed` needs
  `distance.amount` and `taken.amount`, so those are its inputs. The `left` and `right`
  inside its operator fields are never needed as values, so they are not.
- **Outputs** are the computed fields. Rust reads them after `settle`.
- **Kept fields** are the fields named in `next`: Rust gives their first value, and after
  that each is what `next` said at the settle before.
- **Sources** are fields with no fields known that are read with `get`: a lookup by name
  that Rust fills when asked, with `provide_…(…)`.

```
scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
```

```rust
let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
g.settle();
g.set_a(4.0);
let s = g.settle();              // only `double` is recomputed
assert!(s.double_changed() && !s.triple_changed());
```

`settle` brings the outputs up to date, recomputing only what follows from what changed.

`next` is a field whose own fields say what each kept field will be at the next settle:

```
counter: {
    clicks: [Int32 for _ in Finite],     // what happened since the last settle
    step:   Int32,
    count:  Int64,
    total:  count + clicks.len * step,
    next:   { count: (wrap & { n: total, into: Int64 }).value },
    big:    next.count > 5,
};
```

Rust gives `count` its first value. At each settle after that, it is what `next.count`
was at the one before. Nothing is changed in place: `count` is what was kept, and
`next.count` is a new value. The sum has a name of its own, `total`, because inside the
braces of `next` the name `count` would mean `next.count` itself (section 3).

A source is asked for the names the program reads with `get`, and `get` gives `Missing`
until Rust has provided that one.

An input whose set has a condition is tested when it is set, and `new` returns a
`Result`. An output that is a value or one of some tags is an `enum`.

### Fixing the Rust form with `extern`

`extern Name = rust::Path;` fixes the Rust type that keeps the values of `Name`. The
compiler must use it, and Rust code can rely on it. It is a store (section 10): it
answers what the definition of `Name` lets you look at, and it is closed. When `Name` has
no definition in the program, its values can be carried and given to Rust, but not
looked inside.

```
Reading: { x: Int32, y: Int32, z: Int32 };
extern Reading = crate::Reading;          // your struct, with the store derived for it
```

Fixing a type with `extern` does not stop the compiler from working out what is known. A
known value of an `extern` type is still worked out when the program is compiled, and
built with the store's `const` code in a `const {}` block. So a store must be able to
make its values in `const` code. A list known in a program for a small machine then
lands in fixed memory, with nothing done as the program runs.

Everything that is not fixed with `extern` belongs to the compiler, and its Rust form
may change. For a Rust type that other Rust code relies on, write the type yourself and
`extern` it.

A value that arrives from Rust is of the Rust type of an input, so it has exactly that
type's fields: the compiler knows its shape as fully as that of a value written in the
program, and only the values in it are not known yet.

### Files and Rust items

- `include "file";` adds a file's statements. `include "file" as geo;` makes them one
  struct named `geo`, so `geo.area` is its `area`.
- `extern name: fn (A, B) => C = rust::path;` names a Rust function. In the language it
  is a struct with one field to give, `of`, and one to read, `value`:
  `(name & { of: [a, b] }).value`.
- `extern Name = rust::Path;` says which Rust type keeps the values of `Name` (section
  10). When `Name` has no definition in the program, its values can be carried and
  given to Rust, but not looked inside.

Without `= path`, the Rust item of the same name is meant.

## 13. Seeing what is left

Compiling a program works out everything that is known. What is left is still a program
in this language: the statements that wait for something, with every known value written
in as a constant. The compiler can write it out as source, and `v.graph` (section 6) is
the same thing as a list of steps.

Here is `pace` from section 11, as written and as what is left:

```
pace: { distance: Kilometres & { amount: Float64 },
        taken:    Hours & { amount: Float64 },
        speed:    distance / taken };
```

```
km_per_h: { dims: { m: 1, kg: 0, s: -1, A: 0, K: 0, mol: 0, cd: 0 },
            scale: 5 / 18, offset: 0, short_name: "km/h" };

pace: {
    distance: Kilometres & { amount: Float64 },
    taken:    Hours & { amount: Float64 },
    speed:    Quantity & { unit: km_per_h, amount: distance.amount / taken.amount },
};
```

The `match` that chose `div`, the join of the powers, the division of the scales and the
check on offsets are all gone, because they were known. What they gave is written in:
`km_per_h` is a constant the compiler worked out. The steps are still there to read:
each step that is left remembers the statement it came from.

### Running is giving more

Running a program is the same thing as compiling it, with more known. Give `pace` its
inputs and what is left is smaller again:

```
given: pace & { distance: { amount: 12.5.float }, taken: { amount: 0.25.float } };
```

What is left of `given` is its value: a `speed` of 50 km/h. So there is no separate way to
debug a program. To see what a program does with some inputs, give it those inputs and
read what is left: as source, or as a graph.

In the graph, every step is a node, and a node can be **expanded** into the statements it
was worked out from, with what was known at that point filled in. Expanding `speed`
shows `distance / taken`; expanding that shows the `div` of `Quantity` with its arm
chosen; and so on back to the source. A node the compiler worked out, and a node the
running program worked out, expand the same way, because they are the same kind of
thing: a statement that became known.

### What running needs

What is left after compiling is fixed: the compiler knows every step, and what each step
reads. That decides how the program runs:

- **Knowing what changed needs nothing as the program runs.** Which outputs follow from
  which inputs is known when the program is compiled, so `settle` (section 12) is fixed
  code that recomputes what a change reaches. Nothing is recorded or looked up as the
  program runs to find it.
- **Recomputing only what changed is a choice, not a rule.** For a small program it may
  be cheaper to work everything out again at each settle. The answer is the same either
  way.
- **Laziness is what the language means, not how it runs.** That a field nobody reads
  is never worked out, and that a list can go on without end, are part of what a program
  says. As the program runs, most of it is ordinary branching: a `match` works out only
  the arm it takes. Only a list without end, read at a position that arrives while the
  program runs, needs its members worked out as they are read.

### A REPL (a stretch goal)

Since a program, its types and what is left of it are all written in the language, the
same compiler can be used a line at a time: a REPL, where you type statements and ask
about names.

```
> Adult: Int & >= 18;
> Adult                       // a set is shown as what it is
Int & >= 18
> age: Adult;
> age + 1                     // not known yet: what is left is shown
age + 1, where age: Int & >= 18
> age: 30;
> age + 1
31
> (trip / time).amount        // with section 11 loaded
50
> (trip / time).unit.short_name
"km/h"
```

- **A line is a statement added to the program**, and an expression on its own is a
  question about it. The answer is what is left (this section): a value when everything
  it needs is known, and otherwise the part still waiting, with what is known about it.
  It is the value itself, written in the language, not its `display` or `repr`: those are
  fields like any other, and you see them by asking for them.
- **A statement about a name already given narrows it, as anywhere else.** `age: 30`
  after `age: Adult` says more about `age`. It does not replace it. To change your mind,
  the REPL takes a statement back, which a program never does.
- **Rust is the edge.** The language, the library and stores written in it all run in
  the REPL. A Rust function named with `extern`, or a store that is your own Rust type,
  needs that Rust compiled first and loaded, so a REPL that only has the language itself
  shows such names as waiting.

## 14. What is not built

The compiler builds sections 2, 4, 5, 6 and 12 as written, apart from the points below.
Combining structs with `&` (section 3) is written differently today, and sections 7 to
11 and 13 are ahead of the compiler. `crates/graph/examples/units.rs` is an earlier units
library, in the notation the compiler accepts today.

### Written differently today

| The book | What the compiler accepts today |
| --- | --- |
| `Room & { w: 3, h: 4 }` | `{ w: 3, h: 4, ..Room }` |
| `(Room & { w: 3, h: 4 }).area` | `{ w: 3, h: 4, ..Room }.area` |
| `Room & { d: Int32, volume: area * d }` | `{ d: Int32, volume: area * d, ..Room }`: `..name` must come last |
| `value: Int8 & match n { … }` in a struct | `value: Int8, value: match n { … }` |
| `{ x: across }: point;` | `{ x: across, .. }: point;` |
| `1.float` given to a float field | `1.0`: a plain number given to a float field is taken as that float |
| `in primes` | `{ of: primes, ..one_of }.is` |
| `[x * 2 for x in xs]` | `{ of: [xs, { x: _, is: x * 2 }], ..map }.is` |
| `[x for x & > 1 in xs]` | `{ of: [xs, { x: _, is: x > 1 }], ..filter }.is` |
| `point.fields` | `{ of: point, ..entries }.is` |
| a list that mentions itself, to carry a value | `{ of: [xs, 0, { acc: Int64, x: _, is: … }], ..fold }.is` |
| `xs[1]`, `xs[i]`, `xs[2..5]` | `pair.1`, `{ of: [xs, i], ..at }.is`, `{ of: [xs, 2, 5], ..slice }.is` |
| `0..5` | `{ of: 5, ..range }.is` |
| `xs.len`, `line.trim`, `v.repr` | `{ of: xs, ..len }.is`, `{ of: line, ..text.trim }.is`, `{ of: v, ..show }.is` |
| `(wrap & { n: a + b, into: Int32 }).value` | `{ of: [Int32, a + b], ..wrap }.is` |
| `(split & { text: line, by: " " }).parts` | `{ of: [line, " "], ..text.split }.is` |
| `(n / 2).floor` | `{ of: [n, 2], ..quot }.is` |
| `Int32 \| None` | `{ of: Int32, ..Optional }.is` |
| `clicks: [Int32 for _ in Finite]` | `clicks: { of: Int32, ..Events }.is` |
| `count: Int64`, kept by `next` | `count: { of: [Int64, 0], ..Kept }.is`: the first value is given in the language |
| `Step: Inc \| Dbl`, a choice between structs | `{ of: [Inc, Dbl], ..one_of }.is` |
| `(get & { from: prices, at: key }).value` | `{ of: key, ..prices }.is` |
| `(name & { of: [a, b] }).value` for a Rust function | `{ of: [a, b], ..name }.is` |

The right-hand column is one convention. Fields are given by writing a new struct that
includes the other with `..`, and a library entry has `of`, what it works on, and `is`,
the result. Neither is part of the language. They go when the left column is built.

### Not built at all

- **Structs that say only what is known.** Today a struct has exactly the fields written
  in it, and a pattern ending in a bare `..` allows others.
- **`&` between structs.**
- **`..` copying.** Today `..name` brings in the fields of a struct that are not written
  beside it, and must come last. A field written beside it cannot replace one of a
  different set.
- **More than two statements about a name**, and a struct written in pieces. Today a
  name may have two statements, and one must lie inside the other.
- **Looking a name up as section 3 describes.** Today a field written `x: x` takes the
  `x` outside the struct, and the names in a `match` arm are not always new.
- **Adding a computed field** to a struct that still has fields to give, as `Room3` does
  to `Room`. Adding to a fully known struct works.
- **A field that holds a set**, like `number_type`.
- **Rust items for every name, and inputs worked out as section 12 says.** Today
  `export name;` and `export name as Name;` choose what Rust sees, and the inputs are
  every field nothing decides.
- **Seeing a list as `first`, `rest` and `len`.** Today a list is a structure of its
  own to the compiler, kept side by side. `[10, 20]` cannot be written or matched as
  `{ first: 10, rest: { first: 20, rest: { len: 0 } } }`, and it has no `first` or
  `rest` fields. `List` and `Finite` are not definitions.
- **Stores** (`extern Name = rust::Path;`, section 10). Today the compiler chooses how
  every value is kept, and `extern type` names a Rust type the program only carries.
- **Reading a set that mentions itself step by step**, as section 8 says.
- **Maps and sets as data** made with a `for` in braces, and `NotUnique`.
- **Laziness for fields.** Every field of a struct is worked out, and `settle` computes
  every output a change reaches, read or not.
- **`for`**, in brackets and in braces; `fields` and `keys`.
- **Endless lists**, ranges without an end, and lists that mention themselves. Members of
  a list are worked out all at once today.
- **A set that mentions itself** (`Ints`, `Tree`) is refused as a value that depends on
  itself. A struct that combines with itself works. Two structs that combine with each
  other are refused.
- **Empty sets that build.** Today a narrowing the compiler sees is empty is refused
  where it is written, not where a value is needed.
- **Narrowing a field to a smaller set that is not one value**, as in
  `Room & { w: Small }`. A field is given exactly, or left alone.
- **Operators and comparisons read from fields** (section 9), `NotMine`, and
  `by_fields`. Today `+ - * / %` and the comparisons work only on the kinds of value the
  compiler knows.
- **Writing what is left as source, and expanding the nodes of the graph** (section 13).
- **The REPL** (section 13), a stretch goal.

### Built, with limits

- **The name matched is narrowed inside an arm**, so `Int8 => n` builds. Write
  `m & Int8 => m`, which also builds.
- **Taking apart on the left of a statement** takes a list of names or a struct of names.
  Nested patterns and `..rest` work only in `match` arms.
- **The check that match arms are apart is as strong as the prover**, which handles
  ranges, comparisons, lengths, shapes, literals and tags. Arms it cannot tell apart are
  refused even when they are in fact apart. It also does not know that a product of two
  numbers above zero is above zero.
- **Solving backwards.** `b + 1: 10` is a condition that must hold. The compiler does not
  work out from it that `b` is 9.
- **Tags that carry a value.** `Some` carries the value of an `Optional`. Today it is
  made with `{ of: v, ..Some }.is` and matched with the arm `{ of: v, ..Some } => …`. The
  book has no `Some`: a value that may be missing is `Int32 | None`.
- **A struct with computed fields is not a Rust struct of its name.** It crosses the
  boundary as a tuple.
- **Every computed field of a struct Rust runs is an output.** There is no way to keep
  one private.
- **A field said to be of a struct type forgets what the compiler knew about the value
  given.** `q: _` keeps it.
- **`#[memo]` cannot be written on a field**, only on a statement.
- **Go-to-definition from a field read** such as `p.alpha` to the field of a struct type
  is not connected; names, statements and Rust items are.
