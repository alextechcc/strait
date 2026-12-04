# A walk through the examples

This page takes you from nothing to the larger examples, one small step at a time. You need
no knowledge of the language, and for the first nine steps no knowledge of Rust either.
Every answer printed below is what the program really prints.

The book, [`book/`](../book/src/SUMMARY.md) (an mdBook: `mdbook serve book`), is the full and exact account. This page is the
gentle way in: it shows each idea working before the book defines it.

- [Setting up](#setting-up)
- [The tour](#the-tour): eleven small programs, [`examples/tour/`](tour/)
  1. [Names](#1-names)
  2. [A name is a set](#2-a-name-is-a-set)
  3. [Structs: how anything is worked out](#3-structs-how-anything-is-worked-out)
  4. [Lists](#4-lists)
  5. [Walking a list](#5-walking-a-list)
  6. [Choosing with match](#6-choosing-with-match)
  7. [Repeating](#7-repeating)
  8. [Operators are fields](#8-operators-are-fields)
  9. [Texts](#9-texts)
  10. [Rust](#10-rust)
  11. [A library](#11-a-library)
- [Programs on events](#programs-on-events): eight small pages, [`examples/events/`](events/)
- [The larger examples](#the-larger-examples)
  - [Units](#units)
  - [A sensor](#a-sensor)
  - [A page](#a-page)
  - [Rust's own work, arranged](#rusts-own-work-arranged)
- [When a program does not build](#when-a-program-does-not-build)
- [The ideas on one page](#the-ideas-on-one-page)

## Setting up

Everything is run from the root of the repository. There are three ways to try a program.

**The REPL in a terminal.** It loads a file and then answers questions about it:

```
cargo run -q -p cargo-graph -- repl examples/tour/01_hello.notebook
```

The first run builds the compiler, which takes a minute. Then you get a `>` prompt. Type a
name and press Enter to see what it is. Ctrl-D leaves.

That command is long. `cargo install --path crates/cargo-graph` installs the tool once, and
after that the same thing is written the way the examples write it:

```
cargo graph repl examples/tour/01_hello.notebook
```

The tool has four commands:

| Command | What it does |
| --- | --- |
| `cargo graph repl file` | loads the file and answers questions about it |
| `cargo graph lint file` | says nothing if the program builds, and prints the error if it does not |
| `cargo graph expand file` | prints the Rust the compiler writes for the names Rust sees (`name.build.visible: true;`) |
| `cargo graph dot file` | prints a picture of each struct Rust sees, for Graphviz |

Inside the REPL, a line that ends in `;` is a statement added to the program, and a line
without one is a question. These help:

| Typed | Answer |
| --- | --- |
| `:defs` | every name defined, with what it is |
| `:left name` | what is still waiting in `name`, written as a program |
| `:undo` | takes back the last statement you typed |
| `:help` | the whole list |

**The REPL in a browser.** `cargo run -p graph-web -- 0.0.0.0:8790` starts it. Open
<http://localhost:8790> on the same machine, or <http://192.168.0.136:8790> from another
machine on the home network. The **Examples** menu holds the tour ("Tour 1" to "Tour 11")
and the larger examples. Choosing one opens it as a notebook: its prose in Markdown cells,
its statements in small code cells between them, each cell showing the value of its last
statement.

**From Rust.** Steps 10 and 11 and the larger examples are run by Rust:
`cargo run -p graph --example tour_rust`, and so on. Each is explained where it comes up.

**How to read a tour file.** Each step is a notebook (`.notebook`), written to be read from
top to bottom: `//!` lines are its prose (Markdown: a title, an introduction, then a heading
for each new thing), and between them come its code cells, a few statements each, written
as you would type them. A cell whose last statement has no `;` shows its value; one that
ends with `;` shows nothing. A code block in the prose is an example to try. The program
each notebook stands for is beside it (`01_hello.graph`, every statement ended with `;`),
written by `cargo graph program` for the tools and for Rust's `graph!`. Where a result matters, a second statement about the same name pins it
(`whole: 1;`): both hold, so if the first were anything else the file would not build.

## The tour

### 1. Names

[`tour/01_hello.notebook`](tour/01_hello.notebook)

A program is a list of statements. Each is `name: something;` and says what the name is.

```
greeting: "hello";
answer:   42;
twice:    answer * 2;
```

```
$ cargo graph repl examples/tour/01_hello.notebook
> greeting
"hello"
> twice
84
```

`twice` could be written above `answer`, and the file would mean the same. **Statements are
not steps to carry out from top to bottom.** They are facts, and all of them hold at once.
The compiler works out a name when somebody asks for it. (Only when you type into the REPL
a line at a time does a name have to be there before you use it.)

Numbers written plainly are exact. A third is a third:

```
third: 1 / 3;
whole: third * 3;
```

```
$ cargo graph repl examples/tour/01_hello.notebook
> third
1 / 3
> whole
1
> third.f64
0.3333333333333333f64
```

The last answer is an `F64`, Rust's `f64`: not a number but a value whose arithmetic rounds.
An exact number becomes one only when you write `.f64`, and the REPL writes one as Rust
does, `0.5f64`, so that you can always tell the two apart. No set of numbers ever rounds.

### 2. A name is a set

[`tour/02_narrowing.notebook`](tour/02_narrowing.notebook)

This is the idea the whole language is made of.

**Every name stands for a set: the values it could be.** `:` narrows the name to the set
written on its right. `42` is a set with one value in it. `Int` is the set of all whole
numbers. So `answer: 42` and `age: Int` are the same kind of statement. One of them happens
to leave a single value.

Sets are put together with two signs. `:` means "in both", and `|` means "in either":

```
Adult: Int: >= 18;         // a whole number, and 18 or more
Teen: in 13..=19;          // the whole numbers from 13 to 19
Small: 1 | 2 | 3;           // one of these three
```

`x is Set` asks whether a value is in a set:

```
$ cargo graph repl examples/tour/02_narrowing.notebook
> 19 is Teen
true
> 20 is Teen
false
> 2 is Small
true
> Adult
Int: >= 18
```

`Adult` is a name like `answer`. Nobody narrowed it down to one value, and that is all a
type is. There is no separate world of types.

A name may have several statements. Each narrows it further, and all of them hold:

```
a: Int32;                   // somewhere in Int32
a: > 0;                     // and above zero
a: 3;                       // and 3
```

```
$ cargo graph repl examples/tour/02_narrowing.notebook
> a
3
```

A name that is still wide is not an error. It is simply not known yet, and the REPL says what
is known about it:

```
age: Adult;
```

```
$ cargo graph repl examples/tour/02_narrowing.notebook
> age
Int: >= 18
> age + 1
age + 1, where age: Int: >= 18
```

A set may be empty. No number is both an `Int8` (-128 to 127) and above 200. The empty set is
written `never`. Asking about it is fine:

```
$ cargo graph repl examples/tour/02_narrowing.notebook
> (Int8: > 200)
never
> 5 is (Int8: > 200)
false
```

But a name must have a value. A statement `odd: Int8: > 200;` does not build
([When a program does not build](#when-a-program-does-not-build)). This one rule is the
language's whole error checking: a mistake is a name left with nothing it could be.

### 3. Structs: how anything is worked out

[`tour/03_structs.notebook`](tour/03_structs.notebook)

A struct is values by name, in braces. `.` reads a field.

```
point: { x: 3, y: 4 };
px:    point.x;             // 3
```

The fields of a struct are statements, like the statements of a program. So a field may be
worked out from the fields beside it:

```
Room: { w: Int32, h: Int32, area: w * h };
```

`w` and `h` are **given**: somebody has to say what they are. `area` is **computed**: it
follows from the other two. `Room` is a set, like `Adult`: the set of every room there could
be.

Now narrow it, with the same `:` as in step 2:

```
kitchen: Room: { w: 3, h: 4 };
```

"The rooms whose `w` is 3 and whose `h` is 4." There is only one such room, so everything
about it is known, its area too:

```
$ cargo graph repl examples/tour/03_structs.notebook
> kitchen
{ area: 12, h: 4, w: 3 }
> kitchen.area
12
> (Room: { w: 2, h: 2 }).area
4
```

**This is how a value is worked out from others.** Write a struct with a computed field,
give it the other fields with `:`, and read the computed one: `Room` works out areas. A
computation you read at its inputs, without making a value of it, is a **rule** (step 6):
`half[n: Int]: …` says what its member is at every `n`, and `half[10]` reads one, with the same
brackets as a list's member. Later steps have rules for a factorial and a sum of two vectors.

(The REPL shows fields in alphabetical order. They have no order of their own.)

Fields may be given a few at a time, and a struct that still waits for one is a perfectly
good value:

```
wide: Room: { w: 10 };     // still waits for h
hall: wide: { h: 2 };
```

```
$ cargo graph repl examples/tour/03_structs.notebook
> hall.area
20
> :left wide
wide: {
    area: 10 * h,
    h: Int32,
    w: 10,
};
```

`:left` shows what is left of `wide` once everything known has been worked out: the area is
`10 * h`, and waits for an `h`.

`..` copies the fields of a struct into new braces. A field written beside it replaces the
copied one. What is copied is the statement `area: w * h`, not the number 12, so the area
follows the new width:

```
bigger: { ..kitchen, w: 5 };
```

```
$ cargo graph repl examples/tour/03_structs.notebook
> bigger
{ area: 20, h: 4, w: 5 }
```

Last, a struct says only what is known about it, and nothing about any other field.
`{ area: Int }` is therefore every struct that has an `area`, whatever else it has, and a
room is one of them:

```
HasArea: { area: Int };
paint:   { wall: HasArea, coats: 2, litres: wall.area * coats / 10 };
job:     paint: { wall: kitchen };
```

```
$ cargo graph repl examples/tour/03_structs.notebook
> kitchen is HasArea
true
> point is HasArea
false
> job.litres
2.4
```

`paint` asks only for something with an area. Nothing had to declare that a `Room` is a
`HasArea`: it has the field, so it is one.

### 4. Lists

[`tour/04_lists.notebook`](tour/04_lists.notebook)

A list is values in order, in brackets.

```
xs:     [3, 1, 2];
longer: [0, ..xs, 9];       // `..xs` puts the members of xs there
upto:   0..3;               // a range: stops before 3
days:   1..=7;              // a range that includes its end
zeros:  [0; 3];             // `[items; n]`: the items written out n times
```

```
$ cargo graph repl examples/tour/04_lists.notebook
> xs[1]
1
> xs.len
3
> longer
[0, 3, 1, 2, 9]
> upto
[0, 1, 2]
> days
[1, 2, 3, 4, 5, 6, 7]
> zeros
[0, 0, 0]
> xs[..2]
[3, 1]
> xs.sorted
[1, 2, 3]
> xs.sum
6
```

Positions count from 0. `sorted`, `sum`, `max` and the like are fields every list has.

The left of `:` may be shaped like the value on the right. Then it takes the value apart and
names the pieces:

```
[head, ..middle, last]: [1, 2, 3, 4];
```

```
$ cargo graph repl examples/tour/04_lists.notebook
> head
1
> middle
[2, 3]
> last
4
```

**A set of lists is written like a list, with sets where the members go.** `_` means
"anything", so as a count it means "any number of times":

```
Pair:   [Str, Int32];               // a text, then a number
Ints:   [Int32; _];                 // any number of Int32s
Rows:   [Str, Int32; _];            // a text and a number, again and again
Hand:   [Str; in 1..=5];            // one to five texts
Framed: [Str, ..Ints, Bool];        // a text, then any Ints, then a Bool
```

```
$ cargo graph repl examples/tour/04_lists.notebook
> [1, 2] is Ints
true
> ["a", 1, "b", 2] is Rows
true
> ["a", 1, "b"] is Rows
false
> [] is Hand
false
> ["n", 1, 2, true] is Framed
true
```

The same notation answers questions other languages have special words for. "Is every member
above 0?" is "is the list in the set of lists whose members are all above 0?":

```
$ cargo graph repl examples/tour/04_lists.notebook
> xs is [> 0; _]
true
> xs is [.., > 2, ..]
true
```

The second reads: anything, then a member above 2, then anything. So: some member is above 2.

And a list makes a set, with `in`: the set of its members. This is what `in 13..=19` was in
step 2, since a range is a list.

```
primes: [2, 3, 5, 7];
Prime: in primes;
```

```
$ cargo graph repl examples/tour/04_lists.notebook
> 7 is Prime
true
> 4 is Prime
false
```

### 5. Walking a list

[`tour/05_for.notebook`](tour/05_for.notebook)

`[e for p in xs]` walks the list `xs` and writes `e` for each member. Read
`[x * 2 for x in xs]` as "`x * 2`, for each `x` in `xs`".

```
xs:      [3, 1, 2];
doubled: [x * 2 for x in xs];           // change every member
big:     [x for x: > 1 in xs];         // keep the members above 1
evens:   [x for x: % 2 == 0 in xs];  // keep those for which x % 2 is 0
squares: [i * i for i in 1..=4];        // walk a range to do something 4 times
```

```
$ cargo graph repl examples/tour/05_for.notebook
> doubled
[6, 2, 4]
> big
[3, 2]
> evens
[2]
> squares
[1, 4, 9, 16]
```

What stands between `for` and `in` is a pattern, like the left of `:` in step 4. A member
that does not fit it is left out. That is why one form both changes and chooses: in `big`,
the pattern `x: > 1` fits only the members above 1. It is the only way to choose: any
test is a pattern, as in `evens`, where `% 2 == 0` is a test with its subject left out.

The pattern may take a member apart, and two `in` parts give every combination:

```
pairs: [[1, "one"], [2, "two"]];
words: [word for [_, word] in pairs];
grid:  [[x, y] for x in 0..2 for y in 0..2];
```

```
$ cargo graph repl examples/tour/05_for.notebook
> words
["one", "two"]
> grid
[[0, 0], [0, 1], [1, 0], [1, 1]]
```

The fields of a list are lists too, so they can be walked. `enumerated` is each member with
its position:

```
names:  ["cy", "ann", "bo"];
ranked: [[i + 1, n] for [i, n] in names.sorted.enumerated];
total:  [x * x for x in xs].sum;
```

```
$ cargo graph repl examples/tour/05_for.notebook
> names.sorted.enumerated
[[0, "ann"], [1, "bo"], [2, "cy"]]
> ranked
[[1, "ann"], [2, "bo"], [3, "cy"]]
> total
14
```

In braces, a `for` writes a struct instead of a list. Each `[name, value]` pair gives one
field:

```
place[n for [i, n] in names.sorted.enumerated]: i;
```

```
$ cargo graph repl examples/tour/05_for.notebook
> place
{ ann: 0, bo: 1, cy: 2 }
> place.bo
1
```

### 6. Choosing with match

[`tour/06_match.notebook`](tour/06_match.notebook)

`match` finds out which set a value is in, and gives a result for each.

```
sign: { n: Int32,
    word: match n {
        0   => "zero",
        > 0 => "positive",
        _   => "negative",
    },
};
```

`sign` is a struct in the manner of step 3: give it `n`, read `word`.

```
$ cargo graph repl examples/tour/06_match.notebook
> (sign: { n: 7 }).word
"positive"
> (sign: { n: -5 }).word
"negative"
```

Each arm is a set on the left and a result on the right. Two things differ from other
languages:

- **The arms are not tried in order.** A value may fit only one arm, and the compiler checks
  that. So the order you write them in never matters. `_` alone is the arm for everything
  the others leave.
- **The arms must cover everything the value could be.** Nothing falls through.

An arm can name the value it fits. In the arm, the new name is known to be in the arm's set.
This is how something wide becomes something narrower:

```
clamp[n: Int32]: Int8: match n {
    m: Int8 => m,
    > 127    => 127,
    _        => -128,
};
```

`clamp` is a rule: `clamp[n: Int32]` says what its member is at every `Int32` `n`, and
`clamp[5]` reads the member at 5, as `xs[0]` reads a list's.

```
$ cargo graph repl examples/tour/06_match.notebook
> clamp[5]
5
> clamp[300]
127
```

`m` is `n`, known to be an `Int8`, so every member can be said to be an `Int8`.

There is no special way to fail. Something that can go wrong gives a value that says so, and
whoever uses it matches on it. Such a value is usually an id: `Odd: id;` makes a value that
is unique to where it is written, equal only to itself.

```
Odd: id;
half[n: Int]: match n % 2 {
    0 => n / 2,
    _ => Odd,
};
```

```
$ cargo graph repl examples/tour/06_match.notebook
> half[10]
5
> half[7]
Odd
```

### 7. Repeating

[`tour/07_self.notebook`](tour/07_self.notebook)

There are no loops. A statement may mention the name it is about, and that is the one way
anything is repeated. Such a name holds whatever can be built in finitely many steps,
starting from the part of the statement that does not mention the name.

A set that mentions itself:

```
Ints: [] | [Int32, ..Ints];
```

Read it as: a list in `Ints` is empty, or it is an `Int32` followed by a list that is in
`Ints` again. Start from `[]`. Then every list of one number is in it, then every list of
two, and so on: every list of numbers. It is the set step 4 wrote as `[Int32; _]`.

```
$ cargo graph repl examples/tour/07_self.notebook
> [1, 2] is Ints
true
> [1, "two"] is Ints
false
```

A list that reads its own earlier members:

```
facts: [1, ..[facts[n - 1] * n for n in 1..=9]];
```

The first member is 1. Each one after it is the member before it, times its position.

```
$ cargo graph repl examples/tour/07_self.notebook
> facts
[1, 1, 2, 6, 24, 120, 720, 5040, 40320, 362880]
```

Adding up a list is the same idea: keep a list of where you have got to, and read its end.

```
xs:    [3, 1, 2];
sums:  [0, ..[sums[i] + xs[i] for i in 0..xs.len]];
total: sums[xs.len];
```

```
$ cargo graph repl examples/tour/07_self.notebook
> sums
[0, 3, 4, 6]
> total
6
```

And a rule may read its own members, at a smaller `n` each time:

```
fact[n: Nat]: Int: match n {
    0 | 1   => 1,
    m: > 1 => m * fact[m - 1],
};
```

```
$ cargo graph repl examples/tour/07_self.notebook
> fact[5]
120
> fact[10]
3628800
```

`fact[m - 1]` is step 6's read again: the member at `m - 1`. A rule that reads itself says the
set of its members (`Int` here). Prefer the list where what you repeat is a walk along a list;
use the rule for a tree or a search.

### 8. Operators are tables

[`tour/08_operators.notebook`](tour/08_operators.notebook)

Each operator has a table in the prelude, and `a + b` reads the member of `operators.add` at
the pair `{ left: a, right: b }`. The tables have rules for numbers already. A struct of yours
gets `+` by a rule of `operators.add` about it, and nothing more is needed. (`-` reads
`operators.sub`, `*` `operators.mul`, `/` `operators.div`, `%` `operators.rem`.)

```
Vec2: { x: Rational, y: Rational };

operators.add[pair: { left: Vec2, right: Vec2 }]: Vec2: { x: pair.left.x + pair.right.x, y: pair.left.y + pair.right.y };
```

The rule says what the member is at every pair of two `Vec2`s: `pair` is the pair, and the
member is the sum. `p + q` is the member at `{ left: p, right: q }`. Writing `operators.add`
adds the rule to the prelude's table, for the whole program; all statements about a name
hold (step 2), wherever they are written.

```
p: Vec2: { x: 1, y: 2 };
q: Vec2: { x: 10, y: 20 };
```

```
$ cargo graph repl examples/tour/08_operators.notebook
> p + q
{ x: 11, y: 22 }
> p + q + q
{ x: 21, y: 42 }
> p + 1
never
```

`p + 1` leaves nothing: the rule is about two `Vec2`s, and the prelude's about two numbers.
No rule is about the pair, so the answer is the empty set, and a statement `wrong: p + 1;`
would not build.

An operator that takes several kinds of pair (a quantity times a quantity, a quantity times
a plain number) has a rule for each. The units library does that; see [Units](#units).

### 9. Texts

[`tour/09_texts.notebook`](tour/09_texts.notebook)

`f"…"` is a text with holes. Each `{…}` is replaced by the value written in it. After a `:`
in a hole comes how to write the value, as in Rust's `format!`.

```
n: 3; total: 12;
label: f"{n} of {total}";
share: f"{n * 100 / total:>5}%";    // `>5`: at least 5 characters wide, to the right

Item: { name: Str, qty: Int32, line: f"{qty} x {name}" };
tea:  Item: { name: "tea", qty: 2 };
```

```
$ cargo graph repl examples/tour/09_texts.notebook
> label
"3 of 12"
> share
"   25%"
> tea.line
"2 x tea"
> f"{n} + 1 is {n + 1}"
"3 + 1 is 4"
```

A regex is a set of texts: the texts it matches, from the first character to the last. It is
used like any other set.

```
Word: Str: r"[a-z]+";
```

```
$ cargo graph repl examples/tour/09_texts.notebook
> "ada" is Word
true
> "Ada" is Word
false
```

`f"…"` is a `Template`: a `Str`, the text it writes, that keeps the text and the values
apart (`template`, `values`). A struct that wants the parts reads them: the library's `Html` is one. Its `html` is the finished text (each text in a hole
escaped), and the web REPL
shows a value in `Html` as a page.

```
card: Html: f"<p>{n} of <b>{total}</b></p>";
```

```
$ cargo graph repl examples/tour/09_texts.notebook
> card.html
"<p>3 of <b>12</b></p>"
```

### 10. Rust

[`tour/10_rust.notebook`](tour/10_rust.notebook), run by
[`crates/graph/examples/tour_rust.rs`](../crates/graph/examples/tour_rust.rs)

So far the REPL gave the fields. In a real program Rust does. A program is written inside
Rust's `graph! { … }` (or in a file that it includes), and Rust sees only what the program
exports.

```
scale: { a: F64, b: F64,
    double: a * 2.0,
    triple: b * 3.0,
};
scale.build.visible: true;
```

`scale` still waits for `a` and `b`. Exported, it becomes a Rust type `Scale`:

- the fields nothing decides, `a` and `b`, are its **inputs**: Rust gives them to `new`, and
  changes them with `set_a` and `set_b`;
- the computed fields, `double` and `triple`, are its **outputs**: Rust reads them after
  `settle`.

```rust
graph::graph! {
    include "../../examples/tour/10_rust.graph";
}

let mut scale = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
let s = scale.settle();          // s.double() is 2, s.triple() is 3
scale.set_a(4.0);
let s = scale.settle();          // only `double` is worked out again
```

`settle` brings the outputs up to date, and works out again only what follows from what
changed. `triple` does not read `a`, so changing `a` leaves it alone. That is what
"reactive" means here.

The second part remembers something from one event to the next: it is a program on events.

```
Click:  { id };                           // handed in by Rust
Shown:  { id, count: Int64, big: Bool };  // sent out after each click
screen: Entity: { id };                   // outside the program: where Rust shows it

Counter: EventHandler: {
    count:   events.len % 100,
    big:     count > 50,
    send:    match event { Init => None, Click => Shown: { to: screen, count, big } },
};
counter: Counter: { id };
```

`Counter` is an `EventHandler`, a thing that handles events. It takes `Click`s (its `match
event` names them), and `events` is every click it took, newest first: the list grows, and the program is
worked out again from it, so nothing is changed in place. The count is how many clicks there
have been, round again after 99. `send` is what it sends at each click: a `Shown` to
`screen`, a thing outside the program. Before any click `event` is `Init`, and it sends
nothing. `counter` is one counter, with an `id` of its own, so it has an input of its own.

In Rust the program on events is one type, `App`: `App::new()` makes it, `app.handle(e)`
hands it one event, and each answers with what the program sent outside:

```
$ cargo run -p graph --example tour_rust
a = 1, b = 1: double = 2, triple = 3
a = 4:        double = 8, triple = 3
              differs from before: double true, triple false
at the start: 0 sent
3 clicks: count 3, big = false
50 clicks: count 53, big = true
47 clicks: count 0, big = false
1 clicks: count 1, big = false
```

Three clicks make 3; fifty more make 53, which is big; forty-seven more take it past 99 and
round to 0.

The same file still loads in the REPL, where a counter is tried with what it events written
out by hand. And `cargo graph expand examples/tour/10_rust.notebook` prints the Rust that the
compiler writes, if you want to see `Scale` and `App` themselves.

```
$ cargo graph repl examples/tour/10_rust.notebook
> (scale: { a: 1.5f64, b: 1f64 }).double
3f64
> (Counter: { events: [Click; 102] }).count
2
```

### 11. A library

[`tour/11_units.notebook`](tour/11_units.notebook)

`include "file";` makes another file's names usable. The file included here is a library
for units of measure, written in the language with nothing but what steps 1 to 9 showed.

```
include "../../crates/graph/examples/units/units.graph";

trip: Kilometres: { amount: 12.5 };
time: Hours: { amount: 1 / 4 };
walk: Metres: { amount: 500 };

speed: trip / time;
whole: trip + walk;
```

```
$ cargo graph repl examples/tour/11_units.notebook
> speed.amount
50
> speed.unit.short_name
"km/h"
> whole.amount
13
> whole.unit.short_name
"km"
> walk < trip
true
> trip + time
never
```

Kilometres divided by hours came out as 50 km/h. Kilometres plus metres came out in
kilometres. A length plus a time has no value at all, so a program that adds them does not
build. Nobody wrote a rule for km/h: the library's `div` worked out the unit. The next
section opens the library and shows how.

## Programs on events

A program that runs on events never changes: what grows is what it has been told. Each click,
file read or tick of a clock arrives as an **event**. A thing that hears events is an
`EventHandler`: it takes the kinds its `match event` names (or the set it narrows `event`
to, `event: Init | OnClick`), and writes `send`, what it sends at each step; the library keeps `events`, every event it took, newest first, and `sent`,
every event it sent. A thing with only an `id` hears nothing: an id is identity, not
listening.

```
Counter: EventHandler: { event: Init | OnClick, count: events.len };
counter: Counter: { id };
```

At each step `event` is the event the step is about, and at the start it is `Init`, so a
field's start value goes in an `Init =>` arm; `state` is the thing before this event. An
event sent with a `to` goes there (a handler, a topic, or a thing outside such as `files` or
`clock`); with no `to`, it goes outside, to the host. A value is watched by naming
`Changed: { watched: value }` in an arm of `match event`: each time the value changes, the handler
hears a `Changed` with `old` and `new`.

The book's chapter "State: events in, events out" is the full account; these eight notebooks
show one piece each, and each has a page to click in the Application tab. Open them from the
web REPL's Examples menu ("Events 1" to "Events 8"), or run one in a terminal, where each
line typed is an event handed in:

| Notebook | The piece |
| --- | --- |
| [`01_inputs`](events/01_inputs.notebook) | things that handle events: a counter, a button for another thing; a topic and a log of its newest hundred |
| [`02_on`](events/02_on.notebook) | `send`: one event to another thing, one back to itself by naming itself, stepping over another thing's list, choosing where by matching |
| [`03_series`](events/03_series.notebook) | a value step by step: a door with `state`, two doors, a smoothed reading over a topic (a rule read at its rest) |
| [`04_watching`](events/04_watching.notebook) | `Changed`: an alarm as a value becomes true, every change into a topic |
| [`05_outside`](events/05_outside.notebook) | a file read and its answer, a timer that watches a door and runs while it is open |
| [`06_rows`](events/06_rows.notebook) | a form of three boxes; rows keyed by place, `OrderedMap`, a row that fades out |
| [`07_thermostat`](events/07_thermostat.notebook) | a watcher raising alarms into a topic, passed on to `log` outside |
| [`08_rate`](events/08_rate.notebook) | rates on a handler: `quiet` (a search that waits), `at_most` (a pointer trail), `in_groups_of` |

```
$ cargo graph run examples/events/02_on.graph
Pressed: { to: bonus }
Pressed: { to: bell }
:show score.points
1
:show bell.dings
2
```

(The page's commands, printed after each event, are left out above.) A press on `bonus`
sends the score one `Point`, and `echo`, which steps over the bonus's events, sends the
bell a `Pressed` too; a press on the bell sends the bell itself a `Ding` (`Ding: { to: bell }`:
a thing that sends to itself names itself). So two presses ring the bell twice.

## The larger examples

### Units

[`crates/graph/examples/units/units.graph`](../crates/graph/examples/units/units.graph)
(book: [Case study: units](../book/src/units/README.md))

The library is about a hundred lines. Read it with the tour in mind; nothing in it is new.

**What a quantity is.** Three structs:

```
Dims:     { m: Int, kg: Int, s: Int, A: Int, K: Int, mol: Int, cd: Int };
Unit:     { dims: Dims, scale: Rational: > 0, offset: Rational, short_name: Str };
Quantity: { unit: Unit, dims: unit.dims, amount: Number | F64 };
```

`Dims` says what kind of thing is measured, as powers of the seven base units: a length is
`m: 1` and the rest 0, a speed is `m: 1, s: -1`. A `Unit` has its dims, a `scale` (how many
base units one of it is: a kilometre is 1000 metres) and a `short_name`. A `Quantity` is an
`amount` in a `unit`.

**The units themselves** are plain structs, and the types are narrowings (step 3):

```
kilometre:  { dims: length_dims, scale: 1000, offset: 0, short_name: "km" };
Length:     Quantity: { dims: length_dims };
Kilometres: Length: { unit: kilometre };
```

So `Kilometres: { amount: 12.5 }` is a quantity whose unit is known and whose amount is
12.5.

**The operators** are rules of the prelude's tables (step 8). Here is `+` of two quantities:

```
operators.add[pair: { left: Quantity, right: Quantity }]: match [pair.left, pair.right] { [a, b] => Quantity: {
    ..a,
    dims:   a.dims: b.dims,       // a length and a time leave nothing
    amount: a.amount + (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                        / a.unit.scale,
} };
```

Read it slowly, and every piece is from the tour:

- `for pair in { left: Quantity, right: Quantity }`: the rule is about every pair of
  quantities, and `[a, b]` names the two (step 6).
- `..a` copies the left side, so the result is in the left side's unit (step 3).
- `dims: a.dims: b.dims` is the whole check that the two measure the same thing. `:` is
  "in both" (step 2). If `a` is a length and `b` a time, nothing is in both, the field is
  empty, and there is no result. That is why `trip + time` answered `never`.
- `amount` brings `b` into `a`'s unit and adds.
- Any other pair is in no rule of the library, so `trip + 1` has no value either.

`div` works the same way, and builds the new unit as it goes: it subtracts the powers
(`m: 1` minus `s: 1` gives `m: 1, s: -1`), divides the scales, and writes the name with a
text with holes, `f"{a.unit.short_name}/{b.unit.short_name}"`. That is where "km/h" came
from.

Try it:

```
$ cargo graph repl crates/graph/examples/units/units.graph
> ((Kilometres: { amount: 3 }) + (Metres: { amount: 500 })).amount
3.5
> convert[{ from: DegreesC: { amount: 20 }, to: kelvin }].amount
293.15
```

**From Rust.** [`units_book/pace.graph`](../crates/graph/examples/units_book/pace.graph)
includes the library and exports one struct:

```
pace: {
    distance: Kilometres: { amount: F64 },
    taken:    Hours: { amount: F64 },
    speed:    distance / taken,
};
pace.build.visible: true;
```

The units are known. Only the two amounts are not, so they are the inputs Rust gives.

```
$ cargo run -p graph --example units_book
12.5 km in 0.25 h: 50 km/h
12.5 km in 0.5 h: 25 km/h
a marathon in 2 h: 21.0975 km/h
```

Here is the point of the whole design. Everything about the units was known when the program
was compiled, so the compiler did all of it then: it chose the arm of `div`, checked the
dims, built km/h. Ask what is left for the running program:

```
$ cargo graph repl crates/graph/examples/units_book/pace.graph
> :left pace
pace_speed_unit: { dims: { A: 0, K: 0, cd: 0, kg: 0, m: 1, mol: 0, s: -1 }, offset: 0, scale: 5 / 18, short_name: "km/h" };

pace: {
    distance: Kilometres: { amount: F64 },
    speed: Quantity: { amount: distance.amount / taken.amount, unit: pace_speed_unit },
    taken: Hours: { amount: F64 },
};
```

One division. The unit is a constant. **What is known is worked out by the compiler; what is
not known is worked out when the program runs; and it is one language for both.**

### A sensor

[`crates/graph/examples/sensor/sensor.graph`](../crates/graph/examples/sensor/sensor.graph),
run by [`sensor.rs`](../crates/graph/examples/sensor.rs) (book: [Case study: a sensor](../book/src/sensor/README.md))

A small machine reads a pressure sensor. At each settle, Rust hands the program the raw
numbers it read from the hardware. The program turns them into a pressure, smooths it, and
writes a log line when the pressure crosses a limit.

It has four parts.

1. **The units it needs** (volts, kilopascals), made the way the units library made its own.
2. **What is known about the hardware**: constants such as `volts_per_count: 3.3 / 4096`.
3. **One channel**, a struct in the manner of step 3: given a raw `count`, it computes the
   `volts` and from them the `pressure`.

   ```
   $ cargo graph repl crates/graph/examples/sensor/sensor.graph
   > (channel: { cal: calibration[0], count: 2111f64 }).pressure.amount
   49.82133846028646f64
   ```

   A raw count of 2111 is about 49.8 kPa.

4. **The monitor**, a rule over lists of means that reads itself at the rest of its key, read
   at the mean of each window Rust hands in:

   ```
   adc:   [Samples; _];                  // Rust hands each window in here
   means: [s.counts.sum.f64 / s.counts.len.f64 for s: { counts: [_, ..] } in adc];

   monitor[steps: [F64; _]]: { pressure: F64, smooth: F64, rate: F64 }: match steps {
       []             => { pressure: 50f64, smooth: 50f64, rate: 0f64 },
       [mean, ..rest] => {
           before:   monitor[rest],
           pressure: (channel: { … }).pressure.amount,
           smooth:   before.smooth + (pressure - before.smooth) * 0.25,
           rate:     pressure - before.pressure,
       },
   };
   now: monitor[means];

   measured:  EventHandler: { events: adc, send: match event { Init => None, _ => Measured: { to: display, … } } };
   limit_log: EventHandler: { id, send: match event {
       Changed: { watched: now.smooth > limit, new: true }  => Log: { … "warn" … },
       Changed: { watched: now.smooth > limit, new: false } => Log: { … "info" … },
       _                       => None,
   } };
   ```

   `monitor[rest]` is the monitor one mean earlier. An empty window has no mean, so it is left
   out of `means` and changes nothing. `measured` steps over `adc` and answers each window;
   `limit_log` watches the comparison and hears a `Changed` each time it changes, so each
   crossing is reported once.

```
$ cargo run -p graph --example sensor
settle  0:   3 samples  p =  49.82 kPa  smooth =  49.96 kPa  rate =   -0.18 kPa
settle  1:   2 samples  p =  49.79 kPa  smooth =  49.92 kPa  rate =   -0.03 kPa
settle  2:   4 samples  p =  98.03 kPa  smooth =  61.94 kPa  rate =  +48.24 kPa
settle  3:   2 samples  p =  98.03 kPa  smooth =  70.97 kPa  rate =   +0.00 kPa
settle  4:   1 samples  p =  98.24 kPa  smooth =  77.78 kPa  rate =   +0.20 kPa
settle  5:   3 samples  p =  98.01 kPa  smooth =  82.84 kPa  rate =   -0.22 kPa
          event [warn] pressure 82.8 kPa is above 80 kPa
settle  6:   1 samples  p =  97.97 kPa  smooth =  86.62 kPa  rate =   -0.04 kPa
settle  7:   2 samples  p =  33.24 kPa  smooth =  73.28 kPa  rate =  -64.72 kPa
          event [info] pressure is below the limit
settle  8:   1 samples  p =  33.24 kPa  smooth =  63.27 kPa  rate =   +0.00 kPa
settle  9:   3 samples  p =  33.41 kPa  smooth =  55.80 kPa  rate =   +0.16 kPa
settle 10:   1 samples  p =  33.30 kPa  smooth =  50.18 kPa  rate =   -0.11 kPa
settle 11:   1 samples  p =  33.43 kPa  smooth =  45.99 kPa  rate =   +0.13 kPa
```

At settle 2 the pressure jumps to 98 kPa. The smoothed value climbs after it, a quarter of
the way each time, and passes the limit of 80 at settle 5: one warning. At settle 7 the
pressure drops, the smoothed value falls below 80 again: one all-clear.

The pressure went through volts, a sensitivity in volts per kilopascal, and a division of
quantities, all with units checked. None of that runs on the machine. As with `pace`, the
compiler worked out the units, and what is left is arithmetic on plain floats.

Two lines deserve a word:

```
Window:  [UInt16; <= 8];
Window.build.rust: "graph_std::PoolVec<u16, 8>"; Window.build.visible: true;
```

The first is a set of lists from step 4: at most eight numbers. The second says which Rust
type keeps a `Window`: a fixed pool of eight, with no memory taken from the heap. The limit
of the pool and the limit of the set are the same number, so a list that would not fit the
pool is not in the set to begin with.

### A page

[`crates/graph/examples/reactive_page/page.graph`](../crates/graph/examples/reactive_page/page.graph),
run by [`reactive_page.rs`](../crates/graph/examples/reactive_page.rs) (book: [Case study: a reactive page](../book/src/page/README.md))

A web page built by a program: a header, a sidebar and a list of comments, each showing user
names looked up in a table of users.

Start smaller. [`crates/graph-web/examples/plain_page.notebook`](../crates/graph-web/examples/plain_page.notebook)
is a page with two inputs, and it is the best one to play with: in the web REPL, choose
**Plain reactive HTML** in Examples, and type into the page.

```
page: {
    name:  Str,
    count: Int32: >= 0,
    …
    twice:   count * 2,
    heading: Html: f"<h1>Hello, <span id=\"name\">{shown_name}</span>!</h1>",
    …
    html: Html: f"<main>{heading}<form><p>{name_box}</p><p>{count_box}</p>{results}</form></main>",
};
```

Each part is an `Html` (step 9): a part in a hole of another is put in as it is, and a
text in a hole (the name typed) is escaped. `name`
and `count` are inputs. Change `count`, and `twice` and the parts that show it are worked
out again; the heading is not.

The larger page has one idea of its own: **give something once, and pass the result down.**

```
UserProfile: Component: { db: {}, user_id: Str,
    user:  db[user_id] or Missing,
    shown: match user { Missing => user_id, name => name },
    …
};
```

`UserProfile` shows a user's name. It needs two things: the table of users, `db`, and the
`user_id` to look up. `db[user_id]` is the entry at that key (brackets read a value's
entries, never its fields), or `None` where `db` has none, and `or` gives `Missing` in its place.

```
$ cargo graph repl crates/graph/examples/reactive_page/page.graph
> (UserProfile: { db: { self["u1"]: "Ann" }, user_id: "u1" }).shown
"Ann"
> (UserProfile: { db: { self["u1"]: "Ann" }, user_id: "u7" }).shown
"u7"
```

The page gives the table once, near the top:

```
profile: UserProfile: { db: … },
```

`profile` is a `UserProfile` that waits only for a `user_id`, just as `wide` in step 3 was a
room that waited only for its `h`. It is an ordinary value, so it is handed down:

```
banner: Component: { show_user: UserProfile, current: Str,
    view: header: { body: [
        "Signed in as ",
        show_user: { user_id: current },
    ] },
};
```

`header` is an element of the HTML library: a struct whose `body` is what is inside it.
Every element is an `Html`, and so is a `Component` (a struct written as its `view`): its
`html` is its text, made from what is inside it. The
banner, the sidebar and each comment are given `show_user`, and finish it with the one
`user_id` they care about. None of them mentions the table. In other languages this takes a
special feature (a context, an injected dependency). Here it is giving fields a few at a
time.

```
$ cargo run -p graph --example reactive_page
the page:
<main><header>Signed in as <span class="user">Ann</span></header><div class="body"><aside class="profile">Profile: <span class="user">Ann</span></aside><ul class="comments"><li><span class="user">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li><li><span class="user">Ann</span>Thanks.</li><li><span class="user missing">u9</span>Who am I?</li></ul></div></main>

renamed u3 (no comments): changed nothing
renamed u2 (wrote a comment): changed talk, view
…
selected u2: changed top, side, view
…
```

(The middle is shortened; all of it is in
[`reactive_page.out`](../crates/graph/examples/reactive_page.out).)

The last lines are the reactive part. Rust made three changes and asked each time
what changed on the page. Renaming a user who wrote no comment changed nothing that is shown.
Renaming one who wrote a comment changed the comment list (`talk`) and so the whole page
(`view`), but not the header. Selecting another user changed the header and the sidebar, not
the comments. Nobody wrote those rules: `settle` knows which outputs read which inputs.

`cargo run -p htmx-demo` is one more page: a unit converter you can click on, served to a
browser. There the page is built on the Rust side, and the program is only the units and the
conversion ([`crates/htmx-demo/src/main.rs`](../crates/htmx-demo/src/main.rs)).

### Rust's own work, arranged

[`examples/report.graph`](report.graph) goes the other way round: the work is Rust's, and
the program only says what reads what.

```
extern summarize:    fn ([Order; _], Rates) => Totals;
extern render_table: fn (Totals, Style) => Table;

report: {
    orders: [Order; _],
    rates:  Rates,
    style:  Style,
    totals: summarize[[orders, rates]],
    table:  render_table[[totals, style]],
    …
};
report.build.visible: true;
```

`extern` names something written in Rust. In the language a Rust `fn` is a rule read at the
list of what it takes: `summarize[[orders, rates]]` is its answer. Exported,
`report` runs `summarize` only when the orders or the rates changed, and `render_table` only
when the totals or the style did. `cargo graph expand examples/report.graph` prints the Rust
type `Report` that does so.

## When a program does not build

[`examples/refused/`](refused/) holds four programs that are wrong on purpose, one mistake
each. `cargo graph lint` prints what the compiler says: what has no value and why, the file,
line and column with the line itself, and the steps of why (`because:`) and what to write
instead (`help:`) when there are any.

```
$ cargo graph lint examples/refused/empty_value.graph
error[E-NEVER]: `odd` has no value: `Int8` and `> 200` have nothing in common
  --> examples/refused/empty_value.graph:18:1
   |
18 | odd: Int8: > 200;                                          // does not build: no value
   | ^^^
   = because: `Int8` is `Int: >= -128: <= 127` (prelude)
```

| File | The mistake | The error |
| --- | --- | --- |
| [`empty_value.graph`](refused/empty_value.graph) | `odd: Int8: > 200;` leaves `odd` nothing to be | `E-NEVER` |
| [`missing_field.graph`](refused/missing_field.graph) | `point.z`, and nothing says a point has a `z` | `E-NO-FIELD`, with "did you mean `x`?" |
| [`unknown_name.graph`](refused/unknown_name.graph) | `width` is not defined anywhere | `E-NAME` |
| [`two_ways.graph`](refused/two_ways.graph) | `[..a, ..b]: [1, 2, 3];` could cut the list in four places | `E-PATTERN` |

`E-NEVER` is the one you will meet most. It is step 2's rule: a name must have a value. Two
statements that disagree, a field given a value outside its set, kilometres added to hours:
each leaves some name with nothing it could be, and the message says which two things had
nothing in common.

For a program that builds, `lint` prints nothing.

## The ideas on one page

| Idea | In one line | Step |
| --- | --- | --- |
| A name is a set | `age: Adult;` says `age` is somewhere in `Adult` | 2 |
| `:` narrows | several statements about one name all hold | 2 |
| `:` is "in both", `\|` is "in either" | `Int: >= 18`, `1 \| 2 \| 3` | 2 |
| A type is a wide name | `Adult` is a name nobody narrowed to one value | 2 |
| A value is a set of one | `3`, `"hello"` | 1, 2 |
| A name must have a value | `Int8: > 200` is `never`; a name narrowed to it does not build | 2 |
| A struct works things out | `Room: { w: 3, h: 4 }`, then read `.area` | 3 |
| Fields a few at a time | `wide: Room: { w: 10 };` waits for `h` | 3 |
| `..` copies | `{ ..kitchen, w: 5 }` | 3 |
| A set of lists looks like a list | `[Int32; _]`, `[Str, ..Ints, Bool]` | 4 |
| `in` makes a set from a list | `in primes`, `in 0..=9` | 4 |
| `for` changes and chooses | `[x * 2 for x: > 1 in xs]` | 5 |
| `match` asks which set | arms in no order, covering everything | 6 |
| Failing is a value | an id such as `Odd`, matched by whoever uses it | 6 |
| Repeating is a name that mentions itself | `Ints: [] \| [Int32, ..Ints];` | 7 |
| Operators are tables | `a + b` reads `operators.add` at the pair | 8 |
| Known now or known later, one language | the compiler works out what is known; Rust gives the rest | 10 |
| A thing that hears events is an `EventHandler` | it takes what its `match event` names, and writes `send`; it reads `event`, `events`, `state`, `states` and `sent` | 10, events |

From here: read [the book](../book/src/SUMMARY.md) from the start. Its examples are these, and
you have now seen each of them run.
