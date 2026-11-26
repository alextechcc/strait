# Narrowing

The first idea of the language, from [Getting started](../getting-started/README.md), worked out: what `:` does to a name.

`:` narrows the thing on its left to the set on its right. A name starts as anything, and
its statement narrows it.

A name may have more than one statement in the same scope. They all hold, so each narrows
the name further:

```graph
a: Int32;
a: > 0;
a: 3;              // a is 3: it is an Int32, above zero, and 3
```

This is the same set as writing them in one chain: `a: Int32: > 0: 3;`. Each `:` narrows
what is before it by what is after it. A chain has a direction: what is after a `:`
refines what is before it, and may say more but not contradict it or widen it (for the
fields of a struct, this is checked where they are written, [Combining](combining.md)), so
the wider set comes first.

Statements have no order, so there is no "earlier" or "later" statement about a name.
Wherever in the scope they are written, all of them hold, none refines another, and every
use of the name sees the result of all of them.

**A set may be empty. A value may not.** `Int8: > 200` has nothing in it. It is `never`,
the empty set. Inside a set it simply adds nothing: `Int32 | (Int8: > 200)` is `Int32`. A
pattern that is empty whatever it is given, though, is a mistake: `5 is (Int8: > 200)` does not
build (`E-PATTERN-NEVER`, [Taking apart](../data/taking-apart.md)). But a name, a field and a member of a list each hold a value,
and so do what a `match` looks at and what an operator works on. Each of these must be known
not to be empty. Where one is empty, the program does not build, at that place, whether or
not anything reads it. Where it is empty only for some of what a struct could be given, those
givens are simply not in the struct's set: the struct is narrowed, and a struct Rust runs
refuses them when Rust gives them ([Rust](../rust/README.md)). A `match` therefore
never looks at an empty value, and only the arms that can be taken are checked.

```graph
odd: Int8: > 200;      // does not build: odd has no value
```

Outside its own scope, nothing changes a name. Using a name in another pattern makes a
new value and leaves the old one as it was:

```graph
b: a: Int8;       // b is 3 too. Nothing more has been said about a.
```

A name is always a set, and using it in a pattern means that set. `x: y` says `x` lies
inside whatever `y` is. When `y` has been narrowed to one value, that is a set of one, so
`x` is that value. When `y` is still wide, `x` is as wide, and can be narrowed on its
own. Inside a struct, a name that is one of its fields works differently ([Given and
computed fields](../structs/given-and-computed-fields.md)).
