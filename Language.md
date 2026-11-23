# The language

A pure, lazy, reactive language made of one thing: saying what set a name lies in. It is
embedded in Rust.

This book describes the language as it is meant to be written. The compiler is behind it
in places. Section 16 says exactly where, and what to write today instead; the examples
the compiler can already build are checked by `crates/graph/tests/book_examples.rs`.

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
14. [Case study: a sensor](#14-case-study-a-sensor)
15. [Case study: a reactive page](#15-case-study-a-reactive-page)
16. [What is not built](#16-what-is-not-built)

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
  does not matter. A struct given the same values as another of the same definition is that
  one, so what is worked out for one is not worked out again for the other.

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

### Doc comments

A comment of three slashes, `///`, says what the statement or field written after it is
for; one of `//!` says what the whole file is for. They are comments: a program means the
same with them or without them. They are kept, so that a file's names can be read about:
the web REPL's Docs pane shows them, and Rust shows them on the items the names become
(section 12). Four slashes, `////`, is a plain comment again.

~~~
//! Rooms and what they cost.

/// A room: its width and height, and the area they make.
Room: {
    /// In metres.
    w: Int32,
    h: Int32,
    area: w * h,
};
~~~

A doc comment is Markdown. A code block in it is an example, written as a cell of a
notebook that includes the file would be: a few statements, and lines that ask a question
and say its answer after `// =>`, the answer as the REPL writes it:

~~~
/// ```
/// kitchen: Room & { w: 3, h: 4 };
/// kitchen.area        // => 12
/// ```
~~~

`cargo graph test` runs every example: its statements must build together with the file,
and each question must be answered as written (`// => error E-CODE` asks for an error with
that code). A block marked `refused` must not build, which is how a doc shows what a name
does not allow; one marked `ignore`, or with another language (`text`, `rust`), is not run.
So what the docs say stays true as the file changes.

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
- **A text with holes** is `f"…"`: `f"{n} of {total}"` is the text with the values of `n`
  and `total` written in their places. A hole holds any value of the language, `{c.kind}`
  or `{xs.len + 1}`, and after a `:` how it is written, as in Rust's `format!`:
  `f"{price:>8.2}"`. `{{` and `}}` are braces. `t"…"` has the same holes but keeps the text
  and the values apart, for the structs that want them so (`Html & t"<p>{name}</p>"`).
  Both are short for `format` (section 10).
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
| `r"[a-z]+"` | the texts the regex matches, the whole text (Rust's regex syntax) |

```
Small: 1 | 2 | 3;
Adult: Int & >= 18;
Teen:  Int & >= 13 & < 20;

primes: [2, 3, 5, 7];
Prime:  in primes;          // the same set as 2 | 3 | 5 | 7
Digit:  in 0..=9;           // the whole numbers 0 to 9

Word:   Str & r"[a-z]+";    // the texts made only of a to z
```

`0..=9` is the list of the whole numbers from 0 to 9 (section 4), so `in 0..=9` is the set of
them: a range of whole numbers, as a set, is `in` and the range.

A regex is a set of texts, as a bound is a set of numbers. Like a bound, which reads the
`cmp` of what it is asked about (section 9), it asks only about something known to be a
text: on a value that might be something else, narrow it with a `match` first.

`Adult` is a name like any other. Nobody narrows it to one value, and that is all a type
is.

Parentheses only group: `(a + b) * c`. `.` binds most tightly, then `* / %`, then
`+ -`, then the comparisons, then `not`, `and` and `or`, then `&`, then `|`. Operators
of the same rank group from the left: `a - b - c` is `(a - b) - c`.

These words belong to the language and cannot be names: `match` `for` `in` `is` `and`
`or` `not` `export` `include` `extern` `tag` `here` `as` `fn` `any` `never` `type` `if`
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

**A set may be empty. A value may not.** `Int8 & > 200` has nothing in it. It is `never`,
the empty set. As a pattern it simply fits nothing: `Int32 | (Int8 & > 200)` is `Int32`, and
`5 is (Int8 & > 200)` is `false`. But a name, a field and a member of a list each hold a value,
and so do what a `match` looks at and what an operator works on. Each of these must be known
not to be empty. Where one is empty, the program does not build, at that place, whether or
not anything reads it. Where it is empty only for some of what a struct could be given, those
givens are simply not in the struct's set: the struct is narrowed, and a struct Rust runs
refuses them when Rust gives them (section 12). A `match` therefore
never looks at an empty value, and only the arms that can be taken are checked.

```
odd: Int8 & > 200;      // does not build: odd has no value
```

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
- **A struct with an empty field is empty.** A struct is a set of values, and each value of
  it holds one value in every field. So every statement in its braces, given or computed, is
  something each of its values meets. `{ n: Int32, small: Int8 & n }` is the structs whose
  `n` is an `Int8`, the same set as `{ n: Int32, n is Int8: true, small: n }`. Given 300
  there is no such struct, so `small & { n: 300 }` does not build, and nor does reading its
  `n`. A struct held in a field, or as a member of a list, is a value like any other: if it
  is empty, so is what holds it. Nothing is wrong with the definition itself: only some
  inputs leave nothing.

A field may hold a struct whose own fields are still open, like an operator's `left` and
`right` (section 9). Such a field holds a set of structs, and it is empty only when no
choice of those fields leaves a value. What it says about its own open fields narrows it,
not the struct that holds it: `{ v: Int32, scale_by: { k: Int32, value: Int8 & k } }` has
a value for every `v`, since `k: 1` leaves one.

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

`..` copies every statement of the braces, conditions included. In a copied statement,
the names of the copied struct's fields mean the fields of the new struct; any other name
means what it meant where it was written. `{ ..Span, lo: 9, hi: 2 }` is `never` (`Span` is
under "Conditions", below).

`..` does not check that the copy is what the original was: a field written beside it
replaces the copied one, and is not checked against it. `{ ..kitchen, area: "big" }`
builds, and is not a `Room`. To say that a struct meets another, use `&`, which narrows.
Here `Shape` is anything with an area and a perimeter that are the same kind of number,
and `Rectangle` is a `Shape`:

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

To use a field the other side of `&` brings without copying anything, say it in the braces:

```
Rectangle: Shape & {
    number_type: _,
    width:       number_type,
    height:      number_type,
    area:        width * height,
    perimeter:   width * 2 + height * 2,
};
```

`number_type: _` narrows nothing: the value already has a `number_type`, from `Shape`. It
makes `number_type` one of the names of these braces, so `width: number_type` is this
value's. A path names a field of a named set: `Shape.number_type` is any kind a `Shape`
may have, not this value's.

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

A piece narrows what the other pieces say, as `&` does: in `B: { ..A }; B: { x: 2 };` the
second piece does not replace the copied `x`, it narrows it, so with `A`'s `x` being 1,
`B.x` is `never`. A name in any piece may be a field written in any piece or copied into
one with `..`. A field that only `&` brings is used by saying it: `number_type: _`.

### Where a name is looked for

A **scope** is a place where names are made: a file, the braces of a struct, a `match`
arm (section 5), and a `for` (section 7). A name is looked for in the scope it is written
in, then in the one around that, and so on outwards, and the first name of that spelling
is the one meant. In one scope, every statement about a name is a piece of one
definition. A name made in a scope hides any name of the same spelling outside it.

A file's scope sits inside the library's, wherever the file is included: its names are
looked for in itself and in the files it includes, never in the file that includes it.
`include "file";` makes the file's names usable here; a statement here about one of them
makes a new name, which hides the included one here (section 12).

- Inside braces, a name finds the nearest field of that spelling, the one being written
  included: in `{ n: n - 1 }` the two `n`s are the same field, and nothing is one less than
  itself.
- `^name` is the second name of that spelling outwards: the one the nearest hides.
  `{ n: ^n - 1 }` is one less than the `n` outside the braces. `^^name` skips two. In a
  pattern, `^name` is the set `name` already is, and makes no name (section 4).
- `{ name }` says the field `name` and the name `name` around the braces are one value: it
  is short for `name: ^name`. `comment & { show_user }` gives `comment` the `show_user` of
  the struct it is written in, and `{ x }: point` names `point.x` as `x`.
- The names of a definition's braces are the fields written in any of its pieces and those
  `..` copies in. A field that only the other side of `&` brings is not one of them. To use
  it, say it: `number_type: _` narrows nothing and makes the name usable.
- To name one field of another struct, use a path: `Room.area` is the set of every room's
  area.

```
box:   { v: Int32, r: v + 1 };
outer: { v: Int32, out: (box & { v }).r };   // box's v is outer's v
five:  (outer & { v: 4 }).out;               // 5
```

### Conditions

The left of `:` is a pattern (section 4). A condition is a pattern made only of names that
are already there, and it narrows them together: `lo <= hi: true` leaves only the values
where `lo` is at most `hi`. Nothing is named. It is a condition every value of the struct
meets:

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

A list is a struct of one of two shapes, which the library names (section 10). The empty
list is `Empty`, whose `len` is 0. Any other list is a `Cons`, with three fields: `first`,
its first member; `rest`, the list of the others; and `len`, which is `rest.len + 1`.
Brackets are the short way to write one:

```
pair:   [10, 20];           // Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } }
empty:  [];                 // Empty
longer: [1, 2, ..pair];     // 1, 2, 10, 20
```

`len` is computed, so it is never written out: `pair.len` is 2 because its `rest` has
one member, whose `rest` is empty. The order of a list is in how it nests, so walking it
is following `rest` until the empty list. A list whose length arrives while the program
runs has a `rest` not known yet. Every list ends (section 8).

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
| `xs.len` | how many members there are: a whole number |
| `[1, 2, ..pair]` | `pair` is the rest after 2: `[1, 2, 10, 20]` |
| `[0, ..xs, 9, ..ys]` | the members of each in turn (section 7) |
| `[p, ..more]` as a pattern | `Cons & { first: p, rest: more }` |
| `[0; 4]` | `0` written out 4 times: `[0, 0, 0, 0]` |
| `[p, q; n]` | `p, q` written out `n` times over; `[p, q; 0]` is `[]` |
| `[p, q; _]` | the set `R` of `R: [] \| [p, q, ..R];` (section 8), without a name |
| `0..5` | the list `0, 1, 2, 3, 4` |
| `1..=5` | `1..5 + 1`: the list `1, 2, 3, 4, 5` |
| `xs[2..5]`, `xs[..3]`, `xs[2..]` | the part of the list at those positions; the first three; all but the first two |
| `xs[2..=5]`, `xs[..=3]` | the same, with the last position included |

`..` before a list in brackets puts its members there; at the end, that list is the rest.
`[a, ..xs, b, ..ys]` is short for the walk that writes the members of each part in turn,
`[m for part in [[a], xs, [b], ys], m in part]` (section 7). What follows `..` may be a set
of lists, anywhere in the brackets: `[Str, ..Ints, Bool]` is a text, then any list in
`Ints`, then a Bool. `..` between or before numbers, as in `0..5` and `xs[..3]`, is a range,
which is something else ("Ranges", below).

A list whose length and members are fixed is what other languages call a tuple.

### Again and again

`[items; n]` is the members before `;` written out `n` times in a row, as if typed:

```
zeros:  [0; 4];                     // [0, 0, 0, 0]
twice:  [0, 1; 2];                  // [0, 1, 0, 1]
Point3: [Float64; 3];               // [Float64, Float64, Float64]
```

The count is a pattern for a whole number, like any other pattern, and it counts copies of
what is before the `;`, not members. Where it is a set of numbers, the list has any number
of copies in it:

```
Ints:     [Int32; _];                     // any number of Int32s
Few:      [Reading; <= 64];               // at most 64
Some:     [Str; >= 1 & <= 16];            // 1 to 16
Sizes:    [UInt8; in [2, 4, 8]];          // 2, 4 or 8 of them
Packet:   { count: UInt8, body: [UInt8; count] };   // as many as `count` says
Threes:   [_, _, _; _];                   // a length that is a multiple of 3
Rgb:      [Int32, Int64, Int8; _];        // the three in turn, again and again
```

`[Int32, Int64, Int8; 2]` has six members: the count counts the group. To say how many
members, narrow `len`: `[Int32, Int64, Int8; _] & { len: <= 30 }` is the same set as
`[Int32, Int64, Int8; <= 10]`, and `Rgb & { len: 7 }` is `never`, since every list in `Rgb`
has a multiple of 3 members. `[items; _]` is short for a name that mentions itself (section
8): `[Int32; _]` is the set `Ints` of `Ints: [] | [Int32, ..Ints];`, so `[_; _]` is `List`.

Each copy is as if typed out, so the rules that hold for `[p, p, p]` hold for `[p; 3]`. A set
name means some member of the set at each place, so `[Int32; 3]` is three numbers that may
differ. A field's name means what that field holds, so in `{ k: Int32, xs: [k; _] }` every
member of `xs` is the one value `k` holds. Whether members may vary is where the `|` is
written, and nothing more:

```
Mixed:   [Int32 | Str; _];          // each member a number or a text: [1, "a", 2]
OneKind: [Int32; _] | [Str; _];     // all numbers, or all texts: not [1, "a"]
Same:    { k: Int32, xs: [k; _] };  // all the one value k: [7, 7, 7]
```

With `..`, a repeat stands inside a longer list, with members before and after it:

```
Frame:   [Header, ..[Int32, Int64, Int8; _], Checksum];
HasZero: [..List, 0, ..List];       // some member is 0
```

`&` says "in both", for sets of lists as for anything else:

```
InThrees: [Int32; _] & [_, _, _; _];         // Int32s, in threes
Labelled: [Str, ..List] & [..List, Int32];   // starts with a text, ends with a number
Three:    List & { len: 3 };                 // [_, _, _]
```

A set of lists says which members come, in order: this one, then that one; this or that;
and a group again and again. The compiler keeps it in that form, so it can tell whether a
list is in it by reading the members once, front to back, and it can see what two such sets
have in common, whether that is nothing, and whether one lies inside the other. A list
that arrives while the program runs is checked the same way, member by member (section 16
says how far this is built).

In a pattern, `..` may stand anywhere too, and takes some members as a list:

```
[first, ..middle, last]: [1, 2, 3, 4];   // first is 1, middle is [2, 3], last is 4
```

A pattern that makes names must fit a value in one way only, because a name holds one
value. `[..a, ..b]` could cut `[1, 2, 3]` in four places, so it does not build where it
makes names; `[first, ..middle, last]` cuts every list of two or more in one way. A pattern
that makes no names only needs some way to fit: `[1, 2, 3] is [.._, 2, .._]` is `true`.

### Ranges

`a..b` is the list of the whole numbers from `a` up to `b`, without `b` itself. `a..=b` is
short for `a..b + 1`, so it has `b` in it:

```
upto:  0..5;                 // [0, 1, 2, 3, 4]
days:  1..=7;                // [1, 2, 3, 4, 5, 6, 7]
none:  3..3;                 // []
```

A range is a list like any other. It is what is walked to do something a number of times
(section 7). In the brackets after a list it says which positions to keep: `xs[1..=3]` is
the members at positions 1, 2 and 3. Only there may an end be left out, since the list has
ends of its own: `xs[..3]`, `xs[2..]`.

The set of a range's members is written with `in`, like the set of any list (section 2). That
is how a range of whole numbers is written as a set:

```
Digit: in 0..=9;                     // the whole numbers 0 to 9
Month: in 1..=12;
Port:  in 0..65536;
Hand:  [Str; in 1..=5];              // one to five texts: the count `>= 1 & <= 5`
date:  { month: Month, day: in 1..=31 };
```

`in 0..=9` is the same set as `Int & >= 0 & <= 9`. The compiler keeps it as its two ends, so
asking whether a value is in a long range costs no more than in a short one, and a value that
arrives while the program runs is tested against the two ends, not looked for in a list. It
holds whole numbers only, where the bounds `>= 0 & <= 9` alone also hold a half. And as it is
made from a list, it can be listed: `Digit.len` is 10 (section 8).

A range has both ends, because every list ends (section 8). The whole numbers from 1 up are
not a range but a bound: `Int & >= 1`. A range goes up by one; for any other step, walk a
range and write what is wanted: `[i * 5 for i in 0..=4]` is `[0, 5, 10, 15, 20]` (section 7).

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
{ y }:              point;          // y is 4: `{ y }` names the field `y` as `y`
[[a, b], { y: c }]: [pair, point];  // patterns nest
```

| Pattern | Fits | Names |
| --- | --- | --- |
| `n` (a name not defined at the top level) | anything | the value |
| `Str`, `Odd` (a name defined at the top level), in a `match` arm or a `for` | what is in that set | nothing |
| `n & > 5` | what is in the set | the value |
| `0`, `> 0`, `== a`, `_ & Str`, `^b` | what is in the set | nothing |
| `_` | anything | nothing |
| `[p, q]` | a list of exactly two | what `p` and `q` name |
| `[p, ..more]` | a list of one or more | what `p` names, and the rest |
| `[p, ..middle, q]` | a list of two or more, cut in one way only (section 4, "Again and again") | what `p`, `middle` and `q` name |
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
and name it too, write the set after `&`: `s & Str`. To test against a name that is not
top-level, such as a field or a name an outer pattern made, write `^b`: in a pattern,
`^name` is the set `name` already is, and makes no name. `{ a: Int8, b: Int32, w: a is ^b }`
asks whether `a` is `b`'s value. A new name that hides another name and is never used is
refused, since it would fit anything.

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
- **The arms must cover everything the value is known to be**: its set, narrowed by what
  the struct says about it. A value known to be 5 needs only an arm for 5. To give no
  result for some values, say so: narrow the input (`n: Int32 & > 0`), or write
  `_ => never`. Then those values have no struct (section 3), and Rust's door refuses them
  (section 12).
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

`x is P` asks the same question as a `match` with one arm, and gives a Bool: it is short for
`match x { P => true, _ => false }`. Any pattern can stand after `is`:

```
adult: age is Adult;
ok:    name is r"[a-z]+";
small: n is < 4;                   // the same as n < 4
known: c is in colours;
digit: n is in 0..=9;
```

`is` binds as the comparisons do.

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

A match is refused when a value could fit two arms, as a value known only to be a
`Circle & Square` would here. To make a choice that can never be both, give each
alternative a field that differs.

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
  a list are the same.
- **A computed value is not stored.** `my_box` holds a `width` and a `height`. Its `area`
  and `perimeter` take no room: they follow from the other two.
- **Every value is checked, not just the ones that are reached.** Wherever the program has
  a value (a name, a field, a member, what a `match` looks at), it must be known not to be
  empty, even if nothing reads it, and even if, as the program runs, that place is never
  reached. Otherwise a value could be wrong without anyone noticing.

### What arrives while the program runs

A value that is not known yet is not special. It is simply wide: all that is known is the
set it was said to be in. And where a value is needed, it must be known not to be empty.
So a wide value does not fit where something narrower is needed:

```
clamp: { n: Int32, value: Int8 & n };
```

Given an `n` that arrives while the program runs, `value` is empty when `n` is not an
`Int8`, and then there is no such struct (section 3): `clamp` holds only the structs whose
`n` is an `Int8`. Run from Rust, a `clamp` therefore refuses 300 when Rust gives it
(section 12). To accept every `Int32` and bring it into range instead, `match` is what
narrows it. An arm names a new value known to be in the arm's set:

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
the empty list. `xs` must be known to be a list. Lists are the only thing `for` walks, and
the program always says which list: `for x in xs`, `for x in bag.items`, `for u in
users.members`. Nothing else is walked by a rule of its own. What is around it says what it
writes:

| Written | Writes |
| --- | --- |
| `[e for p in xs]` | a list: `e` for each member kept, in order |
| `{ e for p in xs }` | a struct: each `e` is a `[name, value]` pair, and gives that field |

A struct is not walked: a list it holds is, or its `fields`, a list of `[name, value]`
pairs (section 10). A text is not walked either: its `chars` are.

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

A struct that is not a list is not walked: `for p in point` does not build. Its `fields` is a
list of `[name, value]` pairs, one for every field the struct is known to have, and that list
is walked. `.x` on its own is a field name as a value. A `for` in braces makes a struct from
such pairs:

```
twice: { [k, v * 2] for [k, v] in point.fields };     // { x: 6, y: 8 }
```

A container of yours keeps what it holds in a list, an ordinary field, and that list is
walked:

```
Bag:  { items: [Int32; _] };
b:    Bag & { items: [5, 6] };
more: [x * 2 for x in b.items];          // [10, 12]
```

A pair cannot give `fields`, `type` or `graph`, which every struct has (section 10). And the
names a `for` in braces gives are data: `+` does not read an `add` that came as a pair, since
an operator is read only from a field written in braces (section 9).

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
as the one walked. So `[Int32 for _ in List]` is as long as any list, and each of its
members is an `Int32`: a list of any number of `Int32`s. That is the set `[Int32; _]`
(section 4), which is how a set of lists is written; the walk only means the same.

## 8. Sets, and names that mention themselves

`in xs` (section 2) is the set of the members of a list, so a set can be written as a
list:

```
Vowel:   in ["a", "e", "i", "o", "u"];
Squares: in [x * x for x in 1..10];
```

Most sets are only ever asked whether something fits: `Int32` and `r"[a-z]+"` cannot be
listed. A set made with `in` from a list can be listed too, since its members are finitely
many. It keeps them as data: its field `members` is a list of them, each once, in the order
they first come in the list, and its `len` counts them. A set is walked through that list:

```
seen:  in ["ann", "bo", "ann"];     // "ann" | "bo"
count: seen.len;                    // 2
loud:  [s.upper for s in seen.members];   // ["ANN", "BO"]
```

### A name that mentions itself

A statement may mention the name it is about. This is the only way anything is repeated:
`[items; _]` (section 4) is such a statement written without a name, `[Int32; _]` being the
set `Ints` below.

**A name that mentions itself holds what can be built in finitely many steps.** Start from
what its statement gives without mentioning the name, then build again from that, and so
on. Every value reached this way is in the set, and nothing else is.

```
tag Leaf;
Ints: [] | [Int32, ..Ints];
Tree: Leaf | { left: Tree, right: Tree };
```

`Ints` gives `[]`, then every one-member list, then every two-member list, and so on, so it
holds every list of `Int32`s: it is `[Int32; _]`. A name that mentions itself at the end of
its brackets, as `Ints` does, says "this, then again", and the compiler sees everything about
it that it sees about `[items; _]`: what it has in common with another such set, and whether
that is nothing (`Ints & Triples`, with `Triples: [] | [_, _, _, ..Triples];`, is the lists
of `Int32`s whose length is a multiple of 3). A name that mentions itself between other
members, `S: [] | [0, ..S, 1];` (as many 0s as 1s), still means what this section says, and
a known list is checked against it; but between it and another set the compiler may not be
able to tell, and a question it cannot answer does not build (section 16). `X: Int32 | X` is just `Int32`. A statement with nowhere to
start builds nothing: `a: b; b: a;`, `xs: [1, ..xs]` and `{ n: n - 1 }` are `never`, so they
do not build. So every value ends: every list reaches the empty list, and its `len` is a
whole number.

To check `[1, 2]` against `Ints`: it is not `[]`, so its first member must be an `Int32`
(it is) and its rest must be in `Ints`. The rest is `[2]`: its first member is an
`Int32`, and its rest is `[]`, which is in `Ints`. So `[1, 2]` is in `Ints`. Each step
looks at a smaller part of the value, so the check ends.

A set built from itself by arithmetic, `Pow2: 1 | Pow2 * 2`, means 1, 2, 4, 8 and so on.
But asking whether 3 is in it asks whether 1.5 is, then 0.75, and so on, and the compiler
cannot see that this ends, so the question does not build. Write such a set from a list
instead: `Pow2: in powers`, with `powers` from below, is the first 64 powers of two.

A name narrowed to one value is a set of one, so the same rule covers it. A list may read
itself by position: each member is worked out from the ones before it. Carrying a value
along a list is this: a list of where you have got to, read at its end.

```
powers: [1, ..[powers[i] * 2 for i in 0..63]];     // 1, 2, 4, 8, … 64 members
facts:  [1, ..[facts[n - 1] * n for n in 1..10]];  // 1, 1, 2, 6, 24, 120, …
f5:     facts[5];                                  // 120

sums:  [0, ..[sums[i] + xs[i] for i in 0..xs.len]];
total: sums[xs.len];                             // 6
```

`powers` is the one list its statement builds: its first member is 1, and each of the
others is the one before it doubled. `zs: [Int32, ..zs]` builds no list in finitely many
steps, so it is `never`, and does not build.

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

A struct that combines with itself, like `fact`, has a value only if the combining ends.
When what it is given is known, the compiler works it out, and does not build if it cannot
finish. When what it is given arrives while the program runs, the compiler must see that it
ends: each time the struct combines with itself, it is given a part of a value it was given
(a member, a `rest`, a field) or a whole number that is smaller and has a lower bound. A
search that might not end is given a number of steps it may take, and a tag for running
out. Repeating without end is Rust's part: Rust settles a struct as often as it likes
(section 12).

### What can go wrong

`{ n: n - 1 }` describes no value, since nothing is one less than itself. So it is
`never`, and does not build. The same goes for a list that would never reach the empty
list, and for a struct whose combining with itself would not end.

## 9. Operators

`+ - * / %` read a field of the values on either side: `add`, `sub`, `mul`, `div` and
`rem`. The field holds a struct with two fields to give, `left` and `right`, and one to
read, `value`. Both sides are given the pair:

```
a * b    is short for

((a.mul | b.mul) & { left: a, right: b }).value
```

`a.mul | b.mul` is the two sides' operators together. When both sides have the same one, as
two numbers do, it is that one (section 1). A side whose operator has no value for the pair is
an empty struct for it (section 3), and an empty part of `|` leaves nothing (section 3), so the
result is the answer of the side that has one.

`a` and `b` here are the two values, worked out where the operator is written. They are
not names looked up again inside the braces.

Numbers have these fields already (section 10), so on numbers the operators do what
section 2 says. They are provided by the compiler: a number's `mul` is multiplying, and
cannot be written in terms of anything simpler. `-x`, before something that is not a
number written out, is short for `x * -1`.

- **Both sides must be known to have the field.** A struct with no `mul` cannot be
  multiplied.
- **An operator gives `never` for the pairs it does not know.** That is usually a `match` on
  `[left, right]` whose last arm is `_ => never` (section 5). The other side may still answer
  them: a number's `mul` knows two numbers, so in `trip * 2` only the quantity's `mul` has a
  value, and that is the result. A type written later answers for a pair from its own side.
- **If neither side has a value, the result is `never`,** the empty set. So wherever its value
  is needed, it does not build (section 3).
- **If both sides have a value and they differ, the result is either of them.** That can only
  happen when two different types both answer for one pair. Give each pair to one of them.

A struct gets an operator as one more piece of its definition:

```
Vec2: { x: Rational, y: Rational };
Vec2: { add: { left: _, right: _, value: match [left, right] {
    [a & Vec2, b & Vec2] => Vec2 & { x: a.x + b.x, y: a.y + b.y },
    _                    => never,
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
compared until one says how. The library's `by_fields` gives both, comparing the data
fields one by one in the order of `fields` (section 10), for a struct that copies it in:

```
Point: { ..by_fields, x: Int32, y: Int32 };
```

`and`, `or` and `not` are for Bools.

## 10. The library

The library adds no way of using things. It is fields and structs.

The library is written in the language, as a file of its own that every program sees. Like
any file, it is a scope of its own (section 3): its names are looked for in itself, never in
the program, and a name the program defines hides the library's of the same spelling in the
program only. Its names carry doc comments with examples (section 2), which `cargo graph
test` runs; the libraries that come beside it (`units.graph`, `html.graph`,
`notebook.graph`) are documented the same way.

### What a value already has

Something computed from one value alone is a field of that value:

| On | Fields |
| --- | --- |
| any value | `type` `graph` |
| a number | `abs` `floor` `ceil` `round` `float` `float32`, and `add` `sub` `mul` `div` `rem` `eq` `cmp` `repr` `display` |
| a list | `sum` `min` `max` `sorted` `reversed` `enumerated` `pairs`, and `repr` when its members have one (`first`, `rest` and `len` are its own) |
| a text | `len` `trim` `upper` `lower` `chars` `int` `float`, and `repr` `display` |
| a Bool | `repr` `display` |
| a tag | `repr` |
| a struct | `fields` |
| a set made from a list | `members` `len` |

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

Where these come from: a list's fields are written in the library's file, as fields of the
two shapes of `List` (`Cons` and `Empty`), and so is every struct of the next part but
`format` (`wrap` and `saturate` are not built yet). The rest are provided by the compiler: `fields`, because the language has no way to
list the fields of a value; `type` and `graph`, which are what the compiler knows about a
value; and the fields of numbers, texts, Bools and tags and `format`, because a number or a
text is not a struct, so a written field would have no name for the value it belongs to
(whether to give it one is an open question). A written definition is what its field means,
also when the program runs: the Rust made from a program may use Rust's own `str::split` or a
`Vec`'s length, which must give the same answer.

- `repr` and `display` follow Rust's `Debug` and `Display`. `repr` is a text that writes
  the value as you would write it in the language: `[1, "x"].repr` is the text `[1, "x"]`.
  `display` is a text for people to read: `"x".display` is `x`, without the quotes.
- **Every value can be written out.** `format`'s `{:?}` writes a struct's own `repr` when it
  gives one. Otherwise it writes the value's view: numbers, texts and Bools as written in the
  language, a tag by its name, a list as its members in brackets, and a struct as its data
  fields in braces (below: its operators and its `repr` and `display` are left out). The view
  is shallow, so that one line stays one line: the top level is written whole, then each
  level below it, one depth at a time, as long as the whole text stays within about 160
  characters. A depth that would go over is not written: each struct there is `{…}`, and
  each list `[… 3 members]`. A long list is written as its first members and `… 90 more`.
  `{:#?}` writes all of it. The REPL (section 13) answers with the view.
- **`display` is chosen, never made up.** Numbers, texts and Bools have it. A struct has it
  only when it gives it, as a text computed from its fields, so `{}` of a struct without one
  does not build. A quantity (section 11) could give
  `display: f"{amount} {unit.short_name}"`.
- `fields` is a list of `[name, value]` pairs, one for every field the struct is known to
  have: given or computed, copied or from another piece, operators included. It does not list
  `type`, `graph` and `fields`, which are about the value, not part of it. Names that are
  numbers come first, in order, then the others in alphabetical order. The names alone are
  `[k for [k, _] in s.fields]`.
- **Data and notation.** The fields named `add` `sub` `mul` `div` `rem` `eq` `cmp` `repr`
  `display` back the language's notation: the operators and comparisons (section 9), and the
  holes of `format`. Every other field is data, `members` and `items` included. The library's
  `data` gives the pairs of `fields` that are data:
  `(data & { of: s }).value`. `same` and `by_fields` compare data, and the view writes it.
- `min` and `max`, like `first`, need a list known not to be empty: one in `Cons`.
- `sorted` puts the members in the order their `cmp` gives (section 9). No two members
  may be `Unordered`, so a list of floats, which may hold a value that is not a number,
  is matched first. Lists compare member by member. To sort by a key, sort pairs of key
  and value, and keep the values: `[p for [_, p] in [[p.y, p] for p in ps].sorted]`.
  Where two keys are the same, the values are compared too, so they need a `cmp`.
- `int` and `float` of a text are the number it spells, or the tag `NotANumber`.
- `enumerated` is each member with its position, `[[0, a], [1, b], …]`: the same as
  `[[i, xs[i]] for i in 0..xs.len]`. `pairs` is each member with the one after it,
  `[[a, b], [b, c], …]`, one fewer than `len`. Each is a list, so they chain, and changing or
  choosing the members stays `for` (section 7):

  ```
  ranked: thing.items.sorted.enumerated;              // [[0, …], [1, …], …]
  place:  { [name, i] for [i, name] in names.enumerated };   // a map from name to position
  rises:  [b - a for [a, b] in readings.pairs];
  ```

### What needs more than one value

These are structs with computed fields, combined with what you give like any struct of
yours. What you give and what you read are all of their fields: a library struct that
combines with itself passes its own fields on with `^` and `{ name }` (section 3), as
`join & { parts: [q, ..more], by }` does, so it has no field that only gives a value a
second name.

| Struct | You give | You read |
| --- | --- | --- |
| `wrap`, `saturate` | `n`, `into` (one of `Int8` … `UInt64`) | `value`: `n` brought into `into` |
| `split` | `text`, `by` | `parts` |
| `join` | `parts`, `by` | `text` |
| `replace` | `text`, `this`, `with` | `text_after` |
| `starts_with`, `ends_with`, `contains` | `text`, `this` | `value`: whether `text` begins with `this`, ends with it, has it anywhere in it |
| `format` | `text`, `with` (a list) | `value` |
| `same` | `a`, `b` | `value`: whether they are the same, data field by data field |
| `zip` | `left`, `right` (lists) | `value`: `[[x, y], …]`, the members side by side, as long as the shorter |
| `data` | `of` (a struct) | `value`: the pairs of `fields` that are data |
| `by_fields` | (copied in with `..`) | `eq` and `cmp` that compare the data fields one by one, in the order of `fields` |
| `get` | `from` (a struct), `at` (a field name) | `value`: that field, or the tag `Missing` |

```
sum32: (wrap & { n: 2000000000 + 2000000000, into: Int32 }).value;
words: (split & { text: line.trim, by: " " }).parts;            // ["two", "words"]
label: (format & { text: "{} of {:?}", with: [2, "three"] }).value;
rust:  (ends_with & { text: "main.rs", this: ".rs" }).value;    // true
```

`starts_with`, `ends_with` and `contains` follow Rust's methods of those names: the empty text
is at the start, at the end and inside of every text. Like `split` and `replace`, they are
written in the language. A text known to be of a shape is a regex (section 2):
`name is r".*\.rs"` asks the same as `ends_with` does of a `this` written out, and is a set as
well, so it can stand in a `match` arm. The three structs are for a `this` that is a value.

`format` follows Rust's `format!`: `{}` reads a value's `display` and `{:?}` its `repr`, so a
value without the field cannot be written that way. `{1}` writes the member at that
position. After a `:` comes Rust's spec, `[[fill]align][+][#][0][width][.precision][kind]`:

| Spec | Writes |
| --- | --- |
| `{:>8}` `{:*^9}` `{:<5}` | at least that many characters, aligned right, centred, left, filled with spaces or the character before the alignment |
| `{:+}` | a `+` before a number that is not negative |
| `{:05}` `{:+05}` | a number padded with zeros after its sign: `+0042` |
| `{:.2}` | a number with two digits after the point, or the first two characters of a text |
| `{:x}` `{:X}` `{:o}` `{:b}` | a whole number in base 16, 8 or 2; with `#`, after `0x`, `0o` or `0b` |
| `{:e}` `{:E}` | a number with an exponent: `1.5e3` |
| `{:?}` `{:#?}` | the `repr`; with `#`, the whole view (above) |
| `{:1$}` `{:.2$}` `{:.*}` | a width or precision that is a member of `with`: at that position, or the next one |

There is no `map`, `filter` or `fold`. They are `for` (section 7) and a list that
mentions itself (section 8).

### Said with what is there

Much of what other languages have a name for is already said by a pattern, a `for`, or a
field of a list. With `xs`, `ys` lists, `xss` a list of lists, and `a`, `b`, `d`, `v` values:

| To say | Write |
| --- | --- |
| every member is above 0 | `xs is [> 0; _]` |
| some member is above 0 | `xs is [.._, > 0, .._]` |
| `v` is one of the members | `v is in xs` |
| how many members are above 0 | `[x for x & > 0 in xs].len` |
| the first three; all but the first three | `xs[..3]`; `xs[3..]` |
| the last member | `xs[xs.len - 1]`, or taken apart: `[.._, last]: xs;` |
| the three largest | `xs.sorted.reversed[..3]` |
| the smaller of two values; the larger | `[a, b].min`; `[a, b].max` |
| two lists as one | `[..xs, ..ys]` |
| a list of lists as one list | `[m for part in xss, m in part]` |
| the sum of the squares | `[x * x for x in xs].sum` |
| every fifth number up to 20 | `[i * 5 for i in 0..=4]` |
| a whole number from 1 to 6 | `in 1..=6` |
| a text three times over | `(join & { parts: [s; 3], by: "" }).text` |
| `v`, or `d` where it is missing | `match v { Missing => d, found => found }` |

The first two are sets of lists (section 4): "every member is above 0" is being in the set
of lists whose members are all above 0. So they are also how a list is narrowed, not only
asked about: `Positives: [> 0; _];`.

### Texts with holes

A format text with its values written in the holes reads better, as `f"…"` (section 2):

```
n: 3; total: 12; w: 6;
label: f"{n} of {total}";                                          // "3 of 12"
same:  (format & { text: "{} of {}", with: [n, total] }).value;    // the same text
cell:  f"[{n * 100 / total:>w$}%]";                                // "[    25%]"
```

`f"…"` is short for `(format & t"…").value`, and `t"…"` for the struct `format` is given:
`t"{n} of {total}"` is `{ text: "{} of {}", with: [n, total] }`. Nothing else is new, so
what is written, what is left for run time and what is refused are `format`'s.

- A hole is a value of the language, then its spec after the first `:` that is not inside
  brackets or a text. It holds the value, not a position: `{}` and `{0}` are refused.
- A width or precision may be a name with `$` (`{x:>w$}`): its value goes after the holes'
  values in `with`, and the spec says its position, as Rust's `format!` does.
- The names in a hole are those of the place the text is written: `f"{text}"` writes the
  `text` around it, not the field of the struct it is short for.
- Escapes are those of any text, and are read first. A text inside a hole has its quotes
  escaped: `f"{(join & { parts: xs, by: \", \" }).text}"`.

`t"…"` is for structs that keep the text and the values apart, as `Template` and `Html` do
(below). An `f"…"` gives a finished text, which such a struct would read as a format text
again, so a `{` in a value would break it; with `t"…"` a value is only ever a value. Python's
t-strings are the same idea.

### Templates

The library provides renderable templates as ordinary structs:

```
Template: { text: Str, with: List,
    value: (format & { text, with }).value,
    display: value };
Html: Template & { content_type: "text/html" };
```

The notebook renders a `Template` as its formatted text, and its `Html` subtype as HTML.
For `page: { name: "hello", html: Html & t"<p>{name}</p>" };`, asking for `page` shows the
struct; asking for `page.html` previews the HTML. `Html & t"<p>{name}</p>"` is
`Html & { text: "<p>{}</p>", with: [name] }`. A string, or a struct that
merely has a field named `html`, has no preview. Runtime always shows the value tree.

A template's `display` is its `value`, so a hole writes a template as its finished text.
An `Html` in a hole of another `Html` is put in as it is:

```
name: "hello";
part: Html & t"<b>{name}</b>";
whole: Html & t"<p>{part}</p>";          // whole.value is "<p><b>hello</b></p>"
```

Nothing is escaped on the way: a hole writes a text exactly as it is, in an `Html` as
anywhere else. A text that should not be read as HTML, such as a name a user typed, is not
put in a hole: it is given as a text to an element of the HTML library (section 15), which
escapes it where it is written. A page is better written with those elements than as a text
with holes; an `Html` is what they give, and what is used for HTML that is already finished.
HTML form controls whose `name` identifies a Graph input (such as `page.name`) edit that
input in the notebook; dependent outputs are recomputed by Graph and patched in place.

### What a value is shown as

A notebook shows the value of a cell. How is the value's own to say, with two fields:
`content_type`, a MIME type, and `value`, the text of that type. An `Html` is such a value:
its `content_type` is `"text/html"`, so it is shown as a page. Nothing else is special
about `Html`, and any struct with the two fields is shown the same way:

| Value | `content_type` | Shown as |
| --- | --- | --- |
| `Html` | `text/html` | a page |
| `Markdown & { value: f"**{n}** readings" }` | `text/markdown` | formatted text |
| `Svg & { value: … }` | `image/svg+xml` | a drawing |
| `{ ..line_plot, x: hours, y: km }` | `application/vnd.vegalite.v5+json` | a chart |
| anything else | | text: the view above |

A value is always shown as text too, so a notebook that cannot draw a type falls back to
the view. A value that merely holds an `Html`, such as a struct with a field `html`, is
shown as its view; ask for the field to see the page. An element of the HTML library is a
struct like any other and is shown as one: `(render & { of: it }).html` is the page.

`Markdown`, `Svg` and the plots are in the notebook library
(`crates/graph-html/notebook.graph`), written in the language. A plot draws nothing: it is
data, a [Vega-Lite](https://vega.github.io/vega-lite/) spec as a struct, and its `value` is
that struct as JSON, which the library's `json` writes. The notebook's page does the
drawing.

```
hours: [0, 1, 2, 3];
km:    [0, 42, 95, 130];
trip:  { ..line_plot, x: hours, y: km, title: "Distance", x_title: "h", y_title: "km" };
```

`line_plot`, `bar_plot` and `scatter_plot` take two lists as long as each other, `x` and
`y`; `histogram` takes one, `values`, and counts how many fall in each of at most `bins`
ranges. Each has a title, the titles of its axes, a `width` and a `height`, with usual
values, so it is copied with `..` and the fields that differ are written (section 3).
`trip.spec` is the chart as a struct, to read or to change: `{ ..trip.spec, mark: "area" }`.

### Lists

Every list (section 4) is an ordinary definition:

```
Empty:  { len: 0 };
Cons:   { first: _, rest: List, len: rest.len + 1 };
List:   Empty | Cons;
```

`List` mentions itself, and holds what can be built from it in finitely many steps
(section 8): `Empty`, then every list of one member, then of two, and so on. So every
list ends, and its `len` is a whole number. `List` is `[_; _]`, and `List & { len: 3 }` is
`[_, _, _]`.

`[]` is short for `Empty`, and `[a, ..r]` for `Cons & { first: a, rest: r }`. A struct you
write out with `first` and `rest` is a list when you say which shape it is, at each level:

```
written_out: Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } };   // [10, 20]
```

Saying only `List & { first: 10, … }` is not enough: structs are open, so `{ len: 0 }` does
not rule out a `first`, and the result could be either shape. A struct with `first` and
`rest` and nothing else is not a list, has no `len`, and fits no list pattern. `xs: Cons`
says a list is known not to be empty.

### Stores

Every value the program keeps is kept by a **store**: a Rust type that holds it. By
default the compiler makes one for every set it keeps values of, of the plain kind
section 12 lists: a Rust struct for a struct, an `enum` for a choice, a `Vec` for a
list. That is only a default. Any set can be given a store of your own:

```
export List = graph_std::VecList;                 // the library's own default

Readings: [Reading; <= 64];
export Readings = firmware::PoolVec<Reading, 64>;  // a fixed pool: no heap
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
| sets made from a list | a `HashSet` | whether a value is in it, `len` |
| `Str` | a `String` | a text as a list of characters, without copying |

A store of your own is a Rust type that implements the library's `Store` trait, named
with `export Name = rust::Path;` in the same way (section 12).

One thing is not settled: a pool shared by many values can run out even when each value
fits its own set. How that shows in the language is still to be decided.

### Values that may be missing, maps and sets

A value that may be missing is a set with a tag in it. The library's tags are
`None`, `Missing`, `NotANumber`, `Less`, `Same`, `Greater`, `Unordered` and
`NotUnique`:

```
maybe: Int32 | None;
```

A **map** is a struct whose field names arrive while the program runs. It is made from
`[name, value]` pairs with a `for` in braces (section 7). Pairs that arrive from Rust
are not known to give each name one value, so the result may be the tag `NotUnique`:

```
incoming: [[Str, Float64]; _];          // given by Rust
rates:    { [k, v] for [k, v] in incoming };         // a map, or NotUnique
use:      match rates {
    NotUnique     => 0.0,                            // a name came twice, with two values
    m             => …,                              // m is the map
};
```

A map's fields are not known, so it is read with `get`, and the answer is the value or
`Missing`. It is walked through its `fields`, which are its entries: `[k for [k, _] in
rates.fields]` are its names. Its names are data: a name `add` that arrives is not `+`.

A map may also have fields that are known when the program is compiled:
`{ unit: "km" } & rates`. The known fields are worked out then and not stored (section 6);
only the names that arrive are kept, in the map's store. A name that arrives and is also a
known field must give it the same value, or the result is `NotUnique`, as for two pairs that
give one name different values.

A **set you hold as data**, such as the users seen so far, is a set like any other, made
from a list with `in` (section 8):

```
names: ["ann", "bo", "ann"];
users: in names;                     // "ann" | "bo"
known: "ann" is users;               // true
count: users.len;                    // 2
loud:  [u.upper for u in users.members];   // ["ANN", "BO"]
```

It is the same kind of thing as the sets of section 1, which say what a name could be: a
set of names is a set, whether it is used as a type or held as data. The library keeps it
in a `HashSet` (see "Stores" above), which answers `is` and `len` quickly.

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
        _ => never,
    } },

    sub: { left: _, right: _, value: match [left, right] {
        [a & Quantity, b & Quantity] => Quantity & {
            ..a,
            dims:   a.dims & b.dims,
            amount: a.amount - (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                                / a.unit.scale,
        },
        _ => never,
    } },

    mul: { left: _, right: _, value: match [left, right] {
        [a & Quantity & { unit: { offset: 0 } }, b & Quantity & { unit: { offset: 0 } }] => Quantity & {
            unit:   {
                dims:       { [k, x + y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                scale:      a.unit.scale * b.unit.scale,
                offset:     0,
                short_name: f"{a.unit.short_name}·{b.unit.short_name}",
            },
            amount: a.amount * b.amount,
        },
        [a & Quantity, n & Numeric]  => Quantity & { ..a, amount: a.amount * n },
        [n & Numeric,  a & Quantity] => a * n,
        _                            => never,
    } },

    div: { left: _, right: _, value: match [left, right] {
        [a & Quantity & { unit: { offset: 0 } }, b & Quantity & { unit: { offset: 0 } }] => Quantity & {
            unit:   {
                dims:       { [k, x - y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                scale:      a.unit.scale / b.unit.scale,
                offset:     0,
                short_name: f"{a.unit.short_name}/{b.unit.short_name}",
            },
            amount: a.amount / b.amount,
        },
        [a & Quantity, n & Numeric] => Quantity & { ..a, amount: a.amount / n },
        _                           => never,
    } },

    cmp: { left: _, right: _, value: match [left, right] {
        [a & Quantity, b & Quantity] => match (a - b).amount {
            < 0  => Less,
            > 0  => Greater,
            == 0 => Same,
            _    => Unordered,
        },
        _ => never,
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
  and needs no converting. The arm takes only units with no offset: 20 °C times 2 m has
  no meaning, so it reaches `_ => never`, the other side is a quantity too, and the result is
  `never`. The check is where the inputs are taken apart, so
  the product carries no condition, and `..` copies it like any other quantity.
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
- `trip + 1`: neither side's `add` has a value for a length and a number.
- `(DegreesC & { amount: 20 }) * trip`: a temperature has an offset, so no arm of `mul`
  takes the pair, and the result is `never`.
- `Length & { unit: hour }`: an hour's dims are not a length's.
- `(convert & { from: trip, to: hour }).value`: the same, inside `convert`.

And `trip == metres` does not build at all: a quantity has no `eq`.

All of that is decided by the compiler. When the amounts arrive while the program runs,
nothing else does:

```
pace: { distance: Kilometres & { amount: Float64 },
        taken:    Hours & { amount: Float64 },
        speed:    distance / taken };
export pace;
```

Exported to Rust (section 12), `pace` takes two `f64`s, `distance.amount` and
`taken.amount`, since `speed` needs them, and the amount of `speed` is one division. No
quantity type crosses: only the numbers inside vary. The unit of
`speed`, km/h, and its dimensions are known to the compiler: nothing about them is
stored, and nothing about them is checked as the program runs.

## 12. Rust

The language lives inside Rust's `graph! { … }`. Rust sees only what the program exports:

```
export pace;                              // the compiler makes its Rust form
export Reading = crate::Reading;          // your Rust type keeps its values
```

An exported name becomes a Rust item of the same name, and go-to-definition from the Rust
item lands on the statement. `export name;` leaves the Rust form to the compiler;
`export Name = rust::Path;` chooses it: the Rust type is the set's store (section 10).
What an exported item needs comes with it: a struct Rust runs brings the types of its inputs
and outputs, so `export run;` brings `Step` without `export Step;`. Everything else stays
inside the language, and the compiler generates nothing for it.

An `export` line asks for a Rust item, so a name it exports that cannot have one does not
build. The error points at the field or statement that is the reason and says why: an input
`x: Int` has no size, a stored field in `Int32 | Str` or `Inc | Str` has no Rust form yet
(section 16), a tag or a set of many values has no Rust item of its own. A name no `export`
line names gets no Rust item when it cannot have one, and that is no error: nothing asked for
it. An exported struct that only reads such a name's fields that do have a Rust form still
builds.

### What the compiler makes

How an exported name looks in Rust is the compiler's choice, unless you choose it with
`export Name = rust::Path;` (below). Its defaults:

| In the language | In Rust, by default |
| --- | --- |
| a known number, text or Bool | a constant |
| `Int8` … `UInt64`, `Float32`, `Float64`, `Bool`, `Str` | `i8` … `u64`, `f32`, `f64`, `bool`, `String` |
| `in 0..=255`; `in 1..=31` | `u8`; an integer that holds the range, tested against its two ends when Rust gives it |
| a struct | a struct of the fields that are given and not known to one value |
| `[T; _]`, and a list of any length | `Vec<T>` |
| `[T; <= 64]`, `[T; >= 1]` | `Vec<T>`, its length tested when Rust gives it |
| `[T; 3]`, and a list of known length whose members have one Rust type | `[T; 3]` (a constant when known) |
| `[Str, Int32]`, and a list of known length whose members differ | `(String, i32)` |
| `[A, B, C; _]` | `Vec<(A, B, C)>`, or a `Vec` of a struct when the parts need names |
| `[Header, ..[A, B; _], Checksum]` | a tuple of the parts: `(Header, Vec<(A, B)>, Checksum)` |
| `[..[A; _], Sep, ..[B; _]]` | a tuple of the parts: `(Vec<A>, Sep, Vec<B>)` |
| `[A \| B; _]` | a `Vec` of an `enum`: a tag for each member |
| `[A; _] \| [B; _]` | an `enum` of `Vec`s: one tag for the whole list |
| `T \| None` | `Option<T>` |
| `Int32 \| Str`, `Int32 \| Str \| None`: values of different Rust types | `enum { Int32(i32), Str(String), None }`: a variant for each kind of value, named for its type, and one for each tag |
| a `Template`, such as an `Html` | its `value`, a `String` |
| a choice of tags, like `Mode: Fast \| Slow` | `enum Mode { Fast, Slow }` |
| a choice of structs with a field that tells them apart, like `Step` (section 6) | `enum Step { Inc(Inc), Dbl(Dbl) }` |

A choice of values whose Rust types differ is an `enum` with a variant for each kind of value,
named for its type (`Int32(i32)`, `Float64(f64)`, `Str(String)`, `Bool(bool)`, a struct's
name, a list's for its members), and a variant for each tag, as a programmer would write it.
The variants come in one order, whatever order the set is written in: numbers, Bools, texts,
lists (by their members), values of stores, then the tags.
Values whose Rust types join into one are one kind: `Int8 | Int32` is an `i32`, and one kind
of value with some tags keeps its one variant `Value(T)` (`enum { Value(i32), Fast, Slow }`).
It is named after the program's name for a set of that Rust form (`Cell: Int32 | Str;` is
`enum Cell`), else after where it is (`OneX` for the field `x` of `one`), and it is `Copy`,
`Eq` and `Hash` when each variant's type is. A `match` on such a value is a Rust `match` on
the `enum`, each arm the variant it asks for with the value bound:

```
one: { x: Int32 & > 0 | Str, n: match x { i & Int32 => i + 1, s & Str => s.len } };
```

```rust
pub enum OneX { Int32(i32), Str(String) }

fn n(x: &OneX) -> i64 {
    match x {
        OneX::Int32(i) => *i as i64 + 1,
        OneX::Str(text) => text.chars().count() as i64,
    }
}
```

`[Int32 | Str; _]` is a `Vec` of such an `enum`, a tag for each member. `[Float64; _] |
[Str; _]` is an `enum` of `Vec`s, `{ Float64(Vec<f64>), Str(Vec<String>) }`, one tag for the
whole list. The empty list is in both sets, so Rust may give it as either variant: the
program sees one empty list either way, and a `match` on its members takes neither variant's
arm. A list the program gives to Rust in such a set is in the first variant that holds it, so
an empty one is in the first variant. The door tests the variant Rust gives against that
variant's set: `[Float64; <= 3] | [Str; _]` tests the length of the numbers only.

A list's Rust form follows the shape it is written in, so a program pays only for what it
leaves open: a count that is known needs no length kept, a group that repeats is kept as
groups, so a half group cannot be there to test, and a choice made once for the whole list
costs one tag, not one for each member. What the Rust type cannot say, such as a length of
at most 64 kept in a `Vec`, or members `> 0`, is tested when Rust gives the value. Two ways
of writing one set may get different Rust forms (`[Float64, Float64, Float64; _]` is a `Vec`
of triples, `[Float64; _] & [_, _, _; _]` a `Vec` of numbers whose length is tested): the
shape written is how the program says what to keep. The language still sees the list it
wrote: a `Vec` of triples is a list of numbers whose `len` is three times as many, and
`[head, ..body, sum]` taking `(Header, Vec<(A, B)>, Checksum)` apart reads the three parts
where they are kept. A list given by Rust is tested against a set made of parts as the
compiler reasons about it: the members are read once, front to back, each asked once which
of the set's member sets it is in; a test that only counts members (`[_, _, _; _]`) reads
only the length.

A field known to be one value, like the `kind` that tells `Inc` from `Dbl`, and a
computed field, like their `result`, are not stored, so the Rust struct does not hold
them. A template is kept as the text it makes: its `text` is known, and its `with`
is what the text is made from, so Rust reads only its `value`. `Rational`, `Int` and `Nat` values and fields that hold sets have no
default Rust form: what uses them must be known when the program is compiled, or given a
store with `export Name = rust::Path;`.

Values known when the program is compiled are worked out then: by this compiler, or by
Rust `const` code it writes, which Rust runs in a `const {}` block. Which of the two is
the compiler's choice; the answer is the same.

### Structs Rust runs

An exported struct with fields still to give becomes a Rust type that runs it. What each
field is to Rust follows from the struct itself:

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
export scale;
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
    clicks: [Int32; _],     // what happened since the last settle
    step:   Int32,
    count:  Int64,
    next:   { count: (wrap & { n: ^count + clicks.len * step, into: Int64 }).value },
    big:    next.count > 5,
};
export counter;
```

Rust gives `count` its first value, which is tested against `count`'s set like any input.
At each settle after that, it is what `next.count` was at the one before, and that needs no
test: a program builds only if `next.count` is in `count`'s set whenever `count` is. Nothing is changed in place: `count` is what was kept, and
`next.count` is a new value. Inside the braces of `next`, `count` means `next.count`;
`^count` is the kept `count` it hides (section 3).

A source is asked for the names the program reads with `get`, and `get` gives `Missing`
until Rust has provided that one.

Rust's inputs, and the first values of kept fields, are tested when they are given, for
every reason the struct could be left without a value: a condition that does not hold, an
input outside its set, or a computed
field that would be empty for these inputs. Then `new` returns a `Result`, and a setter that
would empty the struct is refused and keeps the old value. An output that is a value or one
of some tags is an `enum`.

### Choosing the Rust form

`export Name = rust::Path;` exports `Name` and fixes the Rust type that keeps its values.
The compiler must use it, and Rust code can rely on it. It is a store (section 10): it
answers what the definition of `Name` lets you look at, and it is closed.

```
Reading: { x: Int32, y: Int32, z: Int32 };
export Reading = crate::Reading;          // your struct, with the store derived for it
```

Choosing a type does not stop the compiler from working out what is known. A known value
of a chosen type is still worked out when the program is compiled, and
built with the store's `const` code in a `const {}` block. So a store must be able to
make its values in `const` code. A list known in a program for a small machine then
lands in fixed memory, with nothing done as the program runs.

An exported name whose Rust form is not chosen belongs to the compiler, and its Rust form
may change. For a Rust type that other Rust code relies on, write the type yourself and
export the name with it.

A value that arrives from Rust is of the Rust type of an input, so it has exactly that
type's fields: the compiler knows its shape as fully as that of a value written in the
program, and only the values in it are not known yet.

### Files and Rust items

- `include "file";` makes a file's names usable here. The file is a scope of its own
  (section 3): its names are looked for in itself, in the files it includes and in the
  library, never in the file that includes it. A statement here about one of its names
  makes a new name, which hides the included one here only, so a program cannot add a piece
  to an included definition; to extend one, make a new name: `MyQuantity: Quantity & { … }`.
- `include "file" as geo;` makes the file's statements one struct named `geo`, so
  `geo.area` is its `area`. Its braces do not see the including file's names either.
- `extern name: fn (A, B) => C = rust::path;` names a Rust function. In the language it
  is a struct with one field to give, `of`, and one to read, `value`:
  `(name & { of: [a, b] }).value`.
- `extern Name = rust::Path;` names a Rust type that the program does not define. Its
  values can be carried and given to Rust, but not looked inside.
- `export name;` and `export Name = rust::Path;` make a name of the program visible to Rust
  (above).
- A name's doc comment (section 2) is the doc of the Rust item it becomes (its struct, enum
  or constant), so Rust's tools show it. An example in it is marked as written in this
  language, so Rust does not take it for Rust to test.

Inside `graph! { … }` Rust reads the program's tokens itself, and it keeps `f"` and `t"` for
itself: there a text with holes is written with a space, `f "{n} of {total}"`, which is the
same. A file `graph!` includes may write `f"…"`.

`export` goes from the language to Rust, and `extern` from Rust into the language. In an
`extern` line without `= path`, the Rust item of the same name is meant.

`graph! { … }` goes where Rust items go: in a module, or in a function body as long as no
type of the program is used by two of the structs it exports (each struct's Rust items are
in a module of their own, and two modules in a function body cannot see each other's
items).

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

### When a program does not build

A program that does not build is told where, why, and when it can be seen, what to write.
An empty value names what left it empty: the statements about a name that have nothing in
common, each with its line; the two sides of an `&`; the pair no side's operator has a value
for (section 9); a division by zero. In a struct, the field named is the one the emptiness
starts at, not a field computed from it:

```
Room: { w: Int32, h: Int32, area: w * h };
k:    Room & { w: "wide", h: 4 };
```

```text
E-NEVER (line 2): in `k`, the field `w` has no value: its statements have nothing in
common: `Int32` (line 1) and `"wide"` (line 2)
```

A name or a field nothing defines is answered with the one it is a slip of (``did you mean
`width`?``), or with what the same thing is called here when the word is another language's:
`xs.length` is `xs.len`, `null` is a set with the tag `None` in it, `if` is a `match`, and
`a = 3` is `a: 3`.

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
  is never worked out is part of what a program says. As the program runs, most of it is
  ordinary branching: a `match` works out only the arm it takes.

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
  It is the value itself, written in the language with the view of section 10 (the data
  fields, one depth at a time within a size), not its `display` or `repr`: those are
  fields like any other, and you see them by asking for them.
- **A statement about a name already given narrows it, as anywhere else.** `age: 30`
  after `age: Adult` says more about `age`. It does not replace it. To change your mind,
  the REPL takes a statement back, which a program never does.
- **Rust is the edge.** The language, the library and stores written in it all run in
  the REPL. A Rust function named with `extern`, or a store that is your own Rust type,
  needs that Rust compiled first and loaded, so a REPL that only has the language itself
  shows such names as waiting.

## 14. Case study: a sensor

This section is a second case study, like section 11: a small program for a machine that
reads a pressure sensor, written with nothing but sections 1 to 12 and the units library
of section 11. It lives with the examples (`crates/graph/examples/sensor/`), and runs with
`cargo run -p graph --example sensor`.

The machine has a 12-bit converter. At each settle, Rust gives the program the raw counts
it read since the last one. The program turns them into a pressure, smooths it, works out
how fast it changes, and writes a log line when the pressure crosses a limit, once for each
crossing.

### The units it needs

The units library has lengths, times and temperatures. A sensor needs volts and pascals,
so the example includes the library and adds them, the same way section 11 made the
others:

```
voltage_dims:     { ..no_dims, m: 2, kg: 1, s: -3, A: -1 };
pressure_dims:    { ..no_dims, m: -1, kg: 1, s: -2 };
sensitivity_dims: { ..no_dims, m: 3, s: -1, A: -1 };      // volts per unit of pressure

Voltage:     Quantity & { dims: voltage_dims };
Pressure:    Quantity & { dims: pressure_dims };
Sensitivity: Quantity & { dims: sensitivity_dims };

volt:         { dims: voltage_dims,     scale: 1,        offset: 0, short_name: "V" };
kilopascal:   { dims: pressure_dims,    scale: 1000,     offset: 0, short_name: "kPa" };
volt_per_kpa: { dims: sensitivity_dims, scale: 1 / 1000, offset: 0, short_name: "V/kPa" };

Volts:       Voltage & { unit: volt };
VoltPerKpa:  Sensitivity & { unit: volt_per_kpa };
```

A volt is a kilogram square metre per second cubed per ampere, which is what its `dims`
say. Nothing else about volts is built in.

### What is known about the hardware

```
volts_per_count: 3.3 / 4096;

Calibration: { offset: Int, gain: Rational };
calibration: [{ offset: 12, gain: 1.0021 }, { offset: -7, gain: 0.9987 }];

sensor_zero: Volts & { amount: 0.2 };
sensitivity: VoltPerKpa & { amount: 0.03 };
```

The converter gives 4096 steps over 3.3 volts. Each channel was calibrated once, at the
factory: a number of counts to take off and a gain to correct by. The sensor gives 0.2 V at
zero pressure, and 0.03 V more for each kilopascal. All of this is known when the program
is compiled, and all of it is exact.

### One channel

```
channel: {
    cal:      Calibration,
    count:    Float64,
    volts:    Volts & { amount: (count - cal.offset) * (cal.gain * volts_per_count) },
    pressure: Pressure & ((volts - sensor_zero) / sensitivity),
};
```

`volts` is the count, calibrated and scaled. `pressure` subtracts the sensor's zero and
divides by its sensitivity. The division is the units library's `div`: it takes away the
powers, so volts divided by volts per kilopascal has the dims of a pressure, and
`Pressure &` checks that it does. A mistake in the units does not build: written
`volts / volt_per_kpa_wrong`, or with the volts added to a temperature, the dims do not
agree, the result is `never`, and reading it is an error (section 3).

### What is kept small

The machine has no heap. The samples of one settle, and the events of one settle, are kept
in fixed pools (section 10, "Stores"):

```
Window:  [UInt16; <= 8];
export Window = graph_std::PoolVec<u16, 8>;

Event:   { level: Str, message: Str };
Events:  [Event; <= 2];
export Events = graph_std::PoolVec<Event, 2>;
```

A window holds at most eight readings, because its set says so, and its store is a pool of
eight. A longer list is not a `Window`.

### The monitor

```
limit: 80.float;

monitor: {
    samples: Window,
    sensor:  channel & { cal: calibration[0], count: samples.sum.float / samples.len.float },

    avg:     Float64,                     // kept: the smoothed pressure, kPa
    last:    Float64,                     // kept: the pressure at the settle before
    alarm:   Bool,                        // kept: whether the pressure is above the limit

    p:       sensor.pressure.amount,
    smooth:  avg + (p - avg) * 0.25,
    rate:    p - last,
    high:    smooth > limit,

    events:  Events & match [high, alarm] {
        [true, false] => [Event & { level: "warn",
                                    message: f"pressure {smooth:.1} kPa is above {limit} kPa" }],
        [false, true] => [Event & { level: "info", message: "pressure is back below the limit" }],
        _             => [],
    },

    next:    { avg: smooth, last: p, alarm: high },
};
export monitor;
```

- **The reading** is the mean of the window, given to channel 0. Which channel is known, so
  its calibration is known too.
- **Smoothing** moves a quarter of the way from what was kept towards the new pressure.
  `avg` is a kept field (section 12): Rust gives its first value, and after each settle it
  is what `next.avg` was.
- **The rate of change** is the difference from the pressure kept from the settle before.
- **Events** are edge-triggered. `alarm` keeps whether the pressure was above the limit at
  the settle before; an event is written only when `high` differs from it. Both arms that
  write an event give a list of one, the other a list of none, so `events` is always a list
  of at most two, and is kept in its pool.

### What it compiles to

Everything about units is gone when the program runs: the `match` that chose `div`, the
powers, the scales and the checks were all known. The calibration of channel 0, the volts
per count and the gain are multiplied together when compiling. What is left of `pressure`
for one reading is a subtraction, a multiplication, a subtraction and a division on
`f64`s:

```rust
// the mean of the window, walked where it is kept: nothing is copied out of the pool
fn sensor_count(samples: &Window) -> f64 {
    f64::from(samples.as_slice().iter().copied().map(u32::from).sum::<u32>()) / samples.len() as f64
}
// volts
const fn sensor_volts_amount(sensor_count: f64) -> f64 {
    (sensor_count - 12.0) * 0.000_807_355_957_031_25
}
// kilopascals
const fn last(sensor_volts_amount: f64) -> f64 {
    (sensor_volts_amount - 0.2) / 0.03
}
// smoothing, and (in `settle`) the rate of change
const fn avg(kept_avg: f64, last: f64) -> f64 {
    kept_avg + (last - kept_avg) * 0.25
}
let rate = last - self.kept_last;
```

(The excerpt is shortened: each step's value is kept in a field of its own, so `settle`
works out again only what a changed input reaches. `0.000_807_355_957_031_25` is
1.0021 × 3.3 / 4096, worked out exactly and then made a float once.)

The inputs Rust gives are the window and the first values of the kept fields:

```rust
pub struct MonitorInputs {
    pub alarm: bool,
    pub avg: f64,
    pub last: f64,
    pub samples: graph_std::PoolVec<u16, 8>,
}
```

and the events come back in their pool, `graph_std::PoolVec<Event, 2>`, each `Event` a Rust
struct of two texts:

```rust
pub struct Event { pub level: Cow<'static, str>, pub message: Cow<'static, str> }
```

Rust drives it like any struct the compiler makes. The example gives it twelve windows of
readings, rising past the limit and falling back:

```rust
let mut g = Monitor::new(MonitorInputs { samples: window(&[2110, 2114, 2109]),
                                         avg: 50.0, last: 50.0, alarm: false });
for r in readings {
    g.set_samples(window(r));
    let s = g.settle();
    // … print s.p(), s.smooth(), s.rate(), and each event of s.events()
}
```

```text
settle  0:   3 samples  p =  49.82 kPa  smooth =  49.96 kPa  rate =   -0.18 kPa
settle  1:   2 samples  p =  49.79 kPa  smooth =  49.92 kPa  rate =   -0.03 kPa
settle  2:   4 samples  p =  98.03 kPa  smooth =  61.94 kPa  rate =  +48.24 kPa
settle  3:   2 samples  p =  98.03 kPa  smooth =  70.97 kPa  rate =   +0.00 kPa
settle  4:   1 samples  p =  98.24 kPa  smooth =  77.78 kPa  rate =   +0.20 kPa
settle  5:   3 samples  p =  98.01 kPa  smooth =  82.84 kPa  rate =   -0.22 kPa
          event [warn] pressure 82.8 kPa is above 80 kPa
settle  6:   1 samples  p =  97.97 kPa  smooth =  86.62 kPa  rate =   -0.04 kPa
settle  7:   2 samples  p =  33.24 kPa  smooth =  73.28 kPa  rate =  -64.72 kPa
          event [info] pressure is back below the limit
settle  8:   1 samples  p =  33.24 kPa  smooth =  63.27 kPa  rate =   +0.00 kPa
settle  9:   3 samples  p =  33.41 kPa  smooth =  55.80 kPa  rate =   +0.16 kPa
settle 10:   1 samples  p =  33.30 kPa  smooth =  50.18 kPa  rate =   -0.11 kPa
settle 11:   1 samples  p =  33.43 kPa  smooth =  45.99 kPa  rate =   +0.13 kPa
```

The pressure jumps at settle 2, but the smoothed pressure crosses the limit only at settle
5, and the event is written once; it stays above at settle 6 with no second event. When the
smoothed pressure falls below the limit again, at settle 7, the other event is written.

One thing is not yet as small as the machine would like: an event's message is made with
`format`, so it is a text the program builds as it runs, and it takes memory from the heap.

## 15. Case study: a reactive page

This section is a case study, like section 11: a page of a web application written with
nothing but sections 1 to 10 and run from Rust as section 12 says. It lives with the
examples (`crates/graph/examples/reactive_page`).

The page shows who is signed in, a profile, and a list of comments. Each of them shows a
user's name, and the names are in a database that Rust gives. The point of the example is
how the database reaches the places that show a name: it is given once, near the top, and
what is passed down the page is a component that has its database already.

### HTML as values

A page is written as it is in HTML. The HTML library (`crates/graph-html/html.graph`) has
one struct for each element, and nothing else is needed to write one down: its attributes
are its fields, and what is inside it is its field `body`.

```
p & { class: "lead", body: h1 & { body: f"Hello {name}" } } -> greeting;
```

`greeting` is `<p class="lead"><h1>Hello Ann</h1></p>`, as a value: a struct with three fields,
one of which holds another struct. Each element is one line of the library, and giving it
fields is section 3's `&`:

```
p:    { element: "p" };
span: { element: "span" };
```

- **`body` is what is inside**: a text, a number, an element, an `Html` (section 10),
  anything with a `view` (a component, below), or a list of these. A list is written as any
  list is, so a list of rows is a walk: `ul & { body: [li & { body: w } for w in words] }`.
- **Every other field is an attribute.** Its name is the attribute's with `_` for `-`, so
  `hx_post` is `hx-post` and `data_id` is `data-id`. A `_` at the end is left out, for the
  names the language keeps for itself: `type_`, `for_`, `min_`, `max_`. An attribute that is
  `true` is written alone (`disabled`), one that is `false` is left out, and a number is
  written as it is.
- **Nobody escapes anything.** A text is escaped where it is written out, whether it is
  inside an element or the value of an attribute, so a name a user typed is safe wherever
  it is put. An `Html` is finished text and is put in as it is.
- **`key` says which element this is** among its neighbours when the page changes (below).
  It is not written out.

The element is the page as data. Two things are read from it, both through the library's
`render`, an ordinary struct:

```
render: { of: _,
    nodes: (^nodes & { of }).list,
    html:  (write & { nodes }).html };
```

`(render & { of: page }).nodes` is the same page as a flat list of nodes in document order:
an element is its opening node, the nodes of what is inside it, and a closing node. A node is
one of four structs, told apart by its field `node` (section 6):

```
Attr:  { name: Str, value: Str };
Open:  { node: "open", kind: Str, key: Str, attrs: [Attr; _] };
Text:  { node: "text", words: Str };
Raw:   { node: "raw", html: Str };
Close: { node: "close", kind: Str };
```

`(render & { of: page }).html` is the nodes written out, an `Html`, so the notebook previews
it as a page. Making the nodes is ordinary code: a `match` on what is inside (a text, a
number, a list, an element), and the element's attributes read from its `fields` (section
10). Writing them out is a `match` on which of the four a node is:

```
node_html: { node: _, html: match node {
    opening & Open  => (format & { text: "<{}{}>", with: [
                          opening.kind,
                          (join & { parts: [(attr_html & { attr: one }).html for one in opening.attrs], by: "" }).text,
                       ] }).value,
    words & Text    => (esc & { of: words.words }).html,
    finished & Raw  => finished.html,
    closing & Close => f"</{closing.kind}>",
} };
```

`esc` is four `replace`s, written once in the library; it is the only place a text is
escaped.

In a pattern, a name defined at the top of a file means its set (section 4), and the
elements are such names: with the library included, `for [a, b] in pairs` asks for pairs of
an `a` element and a `b` element, and keeps none. A program that includes the library names
what its patterns make with words that are not elements, as the example does (`who`,
`said`). A layer of the page cannot be called `header` either: that would hide the element
in the whole file (section 3), so the example's is `banner`.

### The component

```
UserProfile: { db: {}, user_id: Str,
    user:  (get & { from: db, at: user_id }).value,
    shown: match user { Missing => user_id, name => name },
    class: match user { Missing => "user missing", _ => "user" },
    view:  span & { class, body: shown },
};
```

`UserProfile` waits for two things: a database `db`, a map from ids to names, and a
`user_id`. Its `view` is the user's name in a `span`. A name that is not in the database is
`Missing` (section 10), and then the id is shown instead, marked so. `{ class }` gives the
`span` the `class` worked out beside it (section 3).

A struct with a `view` is a **component**: it goes wherever an element goes, and what is
written there is its `view`. Nothing declares it; having the field is enough (section 4,
"A struct is an interface").

### Giving the database once

The page is a struct Rust runs. Rust gives it the users, as pairs of an id and a name, the
comments, as pairs of an author's id and the words, and the id of the user being looked at:

```
page: {
    users:    [[Str, Str]; _],
    comments: [[Str, Str]; _],
    selected: Str,

    profile: UserProfile & { db: match ({ [id, name] for [id, name] in users }) {
        NotUnique => {},
        found     => found,
    } },

    top:  (render & { of: banner & { show_user: profile, current: selected } }).html,
    side: (render & { of: sidebar & { show_user: profile, current: selected } }).html,
    talk: (render & { of: comment_list & { show_user: profile, items: comments } }).html,
    html: (render & { of: main & { body: [top, div & { class: "body", body: [side, talk] }] } }).html,

    top_nodes:  (render & { of: banner & { show_user: profile, current: selected } }).nodes,
    side_nodes: (render & { of: sidebar & { show_user: profile, current: selected } }).nodes,
};
export page;
```

The users become a map with a `for` in braces (section 7). Their ids arrive with the
program running, so two pairs may give one id two names; then the result is `NotUnique`,
and the page treats nobody as known (`{}` has no fields, so `get` gives `Missing`).

`profile` is `UserProfile` with its `db` given. It is still waiting for a `user_id`: it is a
struct with a field to give, which is what `UserProfile` was, with one field fewer. Nothing
is worked out yet. Giving fields with `&` a few at a time is section 3's `Room & { w: 10 }`
again, here used to make a component that knows its database.

Each part is a component with the page's `profile` given to it, and `render` is given it as
it is: `top` is the banner written out, an `Html`. The whole page is one more element: a
`main` with the banner in it and a `div` holding the other two parts, each as the `Html` it
was written out as. An `Html` in a `body` is put in as it is (section 10), so no part is
worked out twice. The `main` could as well hold the three components themselves; the page
would be the same.

### Passing it down

`profile` is an ordinary value, and is passed down the page like any other:

```
banner: { show_user: UserProfile, current: Str,
    view: header & { body: ["Signed in as ", show_user & { user_id: current }] } };

comment: { show_user: UserProfile, author: Str, words: Str,
    view: li & { body: [show_user & { user_id: author }, words] } };
```

No layer mentions the database. Each says that `show_user` is some `UserProfile`, and the
places that show a name give it the one field it still needs: `show_user & { user_id: author }`
is the component finished, and it stands in the list beside the words of the comment. The
sidebar is written like the banner.

Nothing a user wrote reaches the page unescaped, and nobody had to see to it: a name and the
words of a comment are texts in a `body`, and a text is escaped where it is written.

The list of comments is as long as the comments Rust gives:

```
comment_list: { show_user: UserProfile, items: [[Str, Str]; _],
    each: [(render & { of: comment & { show_user, author: who, words: said } }).html.value
           for [who, said] in items],
    written: (join & { parts: each, by: "" }).text,
    view: ul & { class: "comments", body: Html & t"{written}" } };
```

It is meant to be `ul & { class: "comments", body: [comment & { … } for [who, said] in
items] }`, a list of components in a `body`, and in the notebook it can be written so. For
Rust, each comment is written out where it is made and the `ul` holds the finished `Html`:
a list of elements whose length arrives while the program runs has no Rust form yet (section
16). `{ show_user }` gives `comment` the `show_user` of `comment_list` (section 3). Inside
the braces of `comment & { … }`, `show_user: show_user` would be the field mentioning itself.

Every part's `html` is an `Html`, and so is the page's. Asking for `page.html`, or
`page.top`, previews it in the notebook.

### Changing the page in place

A page in a browser should not be sent again each time something changes. What changed is
known twice over, and nothing new is needed to know it.

First, `settle` works out only what reads what changed, and each output says whether its
value changed (section 12). A part of the page nothing reached is not looked at.

Second, the nodes of a part before a settle and after it are two lists of plain data, and
comparing them gives exactly what to change in the browser: this text, this attribute,
this child moved, put in or taken out. The Rust side of the library does the comparing
(`graph_html::patch::diff`) and a small script in the page does what it says
(`graph-patch.js`). The nodes the compiler knows are constants, so what is compared is the
few that arrived.

Two elements are **the same element** when they are of the same kind and known by the same
thing:

- An element with a `key` is known by it among its neighbours: `li & { key: item.id, … }`.
- An element with no `key` and an `id` is known by its `id`.
- An element with neither is known by its place: the third child is the third child.

So a list whose rows have keys can be put in another order, and each row in the browser is
moved, not written again: what was typed into it, its focus and its scrolling go with it. A
row with no key that changes places is, to the page, a row whose words changed. `key` is
for the page's own bookkeeping and is not written out; `id` is an attribute like any other,
which also names the element to the rest of the page. Keys need only differ among the
children of one element; `id`s differ in the whole page, as HTML asks.

### What Rust runs

```rust
let mut page = Page::new(PageInputs {
    users:    pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
    comments: pairs(&[("u2", "Nice <b>page</b>!"), ("u1", "Thanks."), ("u9", "Who am I?")]),
    selected: "u1".into(),
});
let s = page.settle();
println!("{}", s.html());
```

An `Html` reaches Rust as the text it makes (section 12), so `s.html()` is the page's HTML,
a `&str`, and `s.top()` the banner's.

```text
<main><header>Signed in as <span class="user">Ann</span></header><div class="body">
<aside class="profile">Profile: <span class="user">Ann</span></aside>
<ul class="comments"><li><span class="user">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>
<li><span class="user">Ann</span>Thanks.</li><li><span class="user missing">u9</span>Who am I?</li></ul>
</div></main>
```

`settle` works out only what reads what changed, and each output says whether its value
changed (section 12):

- Renaming `u3`, who wrote no comment and is not selected, changes no output.
- Renaming `u2`, who wrote a comment, changes `talk` and `html`, not `top` or `side`.
- Selecting `u2` changes `top`, `side` and `html`. The comments do not read `selected`,
  and are not worked out again.

The nodes reach Rust as a list of the program's `Node` type. Selecting `u2` changes one text
of the banner, and that is all a browser showing the page is sent:

```rust
use graph_html::patch::diff;
graph_html::nodes!(Node, Attr);          // the program's nodes are the library's

let before = page.settled().top_nodes().clone();
page.set_selected("u2");
let s = page.settle();
if s.top_nodes_changed() {
    let ops = diff(before.as_slice(), s.top_nodes().as_slice());
    // [{"op":"text","path":[1,0],"text":"Bo"}]
}
```

A path is the positions to follow from the part's own element through child nodes: child 1
of the `header` is the `span`, and its child 0 is the text. `graph_html::patch::Rendered`
writes a list of nodes straight into a formatter, for the first time a page is sent.

### Components and styles

The same library has the components of [daisyUI](https://daisyui.com) as structs with a
`view`, each made of elements with daisyUI's classes: `btn`, `badge`, `alert`, `card`,
`navbar`, `menu`, `tabs`, `data_table`, `text_input`, `select_input`, `toggle`, `checkbox`,
`modal`, `stat` and `stats`, `progress_bar`, `loading`, `divider`.

```
{ ..card, title: "Sign in", body: [
    { ..text_input, name: "email", label: "Email", kind: "email" },
    { ..alert, color: "warning", body: "Caps lock is on" },
], actions: [{ ..btn, color: "primary", body: "Go", attrs: { hx_post: "/login" } }] } -> sign_in;
```

A component has a usual value for every field, so it is copied with `..` and the fields that
differ are written (section 3, "Copying"). A field with a few values is a set of them, and a
condition of the component says so:

```
Size:  in ["xs", "sm", "md", "lg", "xl"];
```

`{ ..btn, size: "huge" }` has no value, so a program that writes it does not build. `attrs`
is more attributes for the component's element, and `class` more classes. A component of
yours is written the same way, as `UserProfile` was.

`{ ..document, title: "Comments", body: page.html }.html` is a whole document a browser can
be sent. It loads daisyUI's styles, Tailwind (which makes the utility classes a page uses,
such as `mt-4`), htmx and the script that changes the page in place, each from the server's
own `/assets`: the files are kept with the library (`crates/graph-html/vendor`), and nothing
is fetched from anywhere else.

### What is left

Everything about the HTML is known to the compiler: the tags, the attributes, the classes,
the order of the parts. What is left for Rust is the database, the lookups and the
escaping. The map is built once, from the users, however many places show a name:

```rust
let pairs = users.into_vec().into_iter();
let mut map: HashMap<String, String> = HashMap::with_capacity(pairs.size_hint().0);
for (key, value) in pairs {
    match map.entry(key) {
        Entry::Vacant(entry) => { entry.insert(value); }
        Entry::Occupied(entry) => if *entry.get() != value { return HashMap::new(); },
    }
}
```

The header and the sidebar both show the selected user, so they share one lookup. Each
comment is written by one template, given the comment and the map. Every element and
attribute of it is in its one `format!` text, and the name is read with one lookup:

```rust
let missing = found.is_none();
let _ = write!(
    out,
    "<li><span class=\"{}\">{}</span>{}</li>",
    if missing { "user missing" } else { "user" },
    CharMap(found.unwrap_or(author), HTML_REPLACEMENTS),
    CharMap(words, HTML_REPLACEMENTS),
);
```

(Some local names are shortened. `CharMap` writes a text with each character the four
`replace` steps of `esc` replace written as its replacement, from the table
`HTML_REPLACEMENTS`.) That the page was written as structs with a `body`, and not as a text
with holes, has left nothing behind: the elements, their fields and the walk over them were
all known, and what is left is the same `write!`.

`profile` itself is not an output. It is a struct still waiting for a `user_id`, which has
no Rust form. It is used by the outputs and kept by none.

## 16. What is not built

The compiler builds the book as written, apart from the points below. The examples it
builds are checked by `crates/graph/tests/book_examples.rs`, and each claim of the book by
the tests in `crates/graph-compiler/tests/sections/`. Questions the book leaves open are listed in
`OPEN_QUESTIONS.md`; nothing that depends on one of them is built.

### Waiting on an open question

- **Fields that hold a set** (section 3's `number_type`, `NumberKind`, `Rectangle`,
  `FloatRect`, `box_area`, section 6's `scaled`), and the `into` of `wrap` and `saturate`
  (section 10): whether `[Rational, Float32, Float64]` holds three sets or three numbers.
  `wrap` and `saturate` are not in the library, so section 12's `counter` does not build.
- **Kept fields whose sum is an `Int`, a list input reset at each settle, and sources**
  read with `get` (section 12): the mechanism of kept fields is built; sources are not.
- **Equality of sets** other than named sets.
- **The sum of an empty list** (`[].sum`): refused while compiling, 0 as the program runs, until
  this is decided.
- **A pool of memory shared by several stores** (section 10).

### Not built yet

What a program exports by its own `export` line and that needs one of these does not build:
the error names the field and why it has no Rust form yet (section 12). What is not exported
is left out of the Rust items.

- **Choices of values in Rust, the rest**: a list the program writes out and gives to Rust as
  one of some sets of lists (`match n { 0 => [], _ => xs }` with `xs: [Int32; _] | [Str; _]`);
  walking such a value with `for`; a choice of sets of lists made of parts
  (`[A, B; _] | [C; _]`), or of two sets whose members Rust keeps alike
  (`[Int32 & > 0; _] | [Int32 & < 0; _]`), which would have to keep which set beside the list;
  a stored field of a struct's store that is a choice of values; and a choice of a struct and
  a value (`Inc | Str`). Each has no Rust form and is refused. A list made of several parts of
  any length (`[..[A; _], Str, ..[B; _]]`) given by Rust is a tuple of its members and a `Vec`
  for each repeat.
- **Lists that arrive while the program runs**: telling whether one is in a narrower list
  set member by member, a member at a position not known when compiling, parts and ranges
  whose ends are not known, sorting or taking apart such a list inside a definition, and a
  `for` with two `in` parts over one. Walking, summing, counting, sorting at the top of a
  definition, and taking apart in a `match` are built.
- **A list of elements as long as a list from Rust** (a `for` over a list from Rust whose
  members are elements, as a `body`; in general, walking a run-time list of lists of
  structs), so section 15's comment list writes each comment out where it is made and holds
  the finished `Html`, and a browser is sent that list as HTML to morph into, not as ops.
  The page's other parts are elements whose nodes Rust compares.
- **A part of a list that may be there or not, in a struct Rust runs**
  (`[..match shown { true => [x], false => [] }, y]` with `shown` given by Rust): the output
  has no Rust form. So in the HTML library an attribute that is a `Bool` given by Rust
  (`checked: done`), a component's part that is left out when empty (`card`'s `title`) given
  by Rust, and a component's variant given by Rust (`color: match online { … }`) do not
  build for Rust; a text, a number or a class that arrives does. Known when compiling, or in
  the notebook, all of them build.
- **What changed on a page worked out by the compiler.** Rust compares the nodes of an
  output before and after a settle (section 15); a settle that yields the ops itself, with
  nothing compared, waits for the point above (open question 66).
- **A plot of data given by Rust** (section 10): it is written with `zip`, below.
- **A store from another crate for a set of this program** (`export Node = graph_html::Node;`):
  Rust's rules on implementing traits stand in the way (open question 39).
- **Taking each pair apart while walking a list from Rust** (`[k, v]` in section 10's
  `rates`).
- **Two Rust items of one name**: a struct Rust runs that an included file defines and the
  program defines again (hiding it, section 3) would need a Rust module for the included
  file; the two are not kept apart yet.
- **What is left of a name that `^` reached** (section 13) is written with the name alone,
  which may then mean the nearer one.
- **Seeing that a struct that combines with itself ends, when what it is given arrives
  while the program runs** (section 8): such a struct, like `fact` given its `n` by Rust,
  builds without the check. When what it is given is known, the compiler works it out and
  does not build if it cannot finish.
- **A set built from itself by arithmetic** (`Pow2: 1 | Pow2 * 2`): the statement itself
  does not build, so asking whether a number is in it does not come up.
- **An input whose set depends on another input** (`{ n: UInt8, i: in 0..n }`, section 3's
  `Window` with `from: Int32 & <= to`), given by Rust: Rust's door tests each input against
  its own set, not against another input. Such a struct is refused. Known to the compiler,
  both are checked; and `i is in 0..n` in a `match` or as a Bool is built.
- **`enumerated`, `pairs` and `zip` of lists that arrive while the program runs**
  (section 10): each is written with a range as long as the list, and a range whose end
  arrives has no run-time step yet. Walking the positions has the same limit.
- **A quotient worked out as the program runs, rounded or compared with a constant**
  (`(a / b).round`, `a / b < 1 / 2` with `b` given by Rust); its `floor`, `ceil` and `float`
  are built.
- **A store of your own for a set of maps** (a `for` in braces over a set of lists).
- **`starts_with`, `ends_with` and `contains` with a `this` that arrives while the program
  runs** (section 10). A `this` known when compiling, asked of a text that arrives, is built:
  it is Rust's method of that name.
- **`format` details**: refusing a value the text does not use; a width or precision
  (`{:1$}`, `{x:>w$}`) that arrives while the program runs; a negative number in base 16, 8
  or 2 (`{:x}`), whose digits are the bits of the Rust integer that keeps it; `{:x?}` of
  anything but a number.
- **The drawing of a graph** in the HTML library (`graph_view`): it builds as a definition
  and has no value for a real graph, since its rows read themselves at a position that
  arrives.
- **A field said to be a `Bool`, given a `Bool` member of a list from Rust inside a `for`**
  is refused as possibly empty; a struct that holds the `Bool` is passed instead (the demo
  `htmx-demo` does so).

### Built, with limits

- **Doc comments** are kept on statements, tags and the fields of a struct written in
  braces; one before an `extern`, `export` or `include` line, or anywhere else, is a plain
  comment. `//!` documents the file wherever in it it is written. In an example, a question
  that is checked is one line.

- **The check that `match` arms are apart is as strong as the prover**, which handles
  ranges, comparisons, lengths, shapes, literals, tags, regexes and sets of lists (the last
  two exactly, with automata).
  Arms it cannot tell apart are refused even when they are in fact apart, and regexes with
  `\b` or look-around cannot be told apart at all.
- **Sets of lists against each other** (`&`, whether two share a list, whether one lies
  inside another) are exact when every count repeats from some point on: a number, a range,
  a list of numbers, and `&` and `|` of these, worked through one copy at a time up to 4096
  copies. Past that, for a count such as `in powers`, and for a name that mentions itself
  between other members (`S: [] | [0, ..S, 1];`), the compiler cannot tell, and a question
  it must answer does not build. A known list is always checked exactly. Whether one set
  lies inside another is seen when each member set of one is inside or apart from each of
  the other's (`Int32` and `_`, `Int32` and `Str`); a member set that overlaps another only
  in part (`> 0` and `< 10`) leaves it unseen.
- **A range is written out before `in` reads it**, and a list of more than ten million
  members is refused, so `in 0..5000000000` does not build: write the bounds,
  `Int & >= 0 & < 5000000000`. Up to that length the set is kept as its two ends.
- **A set that mentions itself with nowhere to start, but not alone** (`X: X & Int32`) is
  not seen to be `never`, so it builds; asking whether something is in it gives `false`.
- **A list not known when compiling, given some of its fields** (`List & { first: 10 }`)
  does not build: the compiler cannot see that the `rest` whose `max` it would read is not
  empty. A list not known that is given nothing (`xs: List`, or a field `xs: List`) builds,
  and its `len` is a whole number.
- **Solving backwards.** `b + 1: 10` is a condition that must hold. The compiler does not
  work out from it that `b` is 9.
- **Go-to-definition from a library name** lands on an item in `graph::library` whose
  documentation is the library's statement, not on the statement itself.
- **Texts made by `format`** while the program runs use the heap, even in a program whose
  lists are kept in fixed pools.
- **The REPL** writes what is left of a value not known as the expression typed, with known
  names in it not replaced by their values.
