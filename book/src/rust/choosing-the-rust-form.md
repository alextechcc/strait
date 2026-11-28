# Choosing the Rust form

`export Name = rust::Path;`, the way to choose the Rust form.

`export Name = rust::Path;` exports `Name` and fixes the Rust type that keeps its values.
The compiler must use it, and Rust code can rely on it. It is a store ([The library](../library/README.md)): it
answers what the definition of `Name` lets you look at, and it is closed.

```graph
Reading: { x: Int32, y: Int32, z: Int32 };
export Reading = crate::Reading;  // your struct, with the store derived for it
```

Choosing a type does not stop the compiler from working out what is known. A known value
of a chosen type is still worked out when the program is compiled, and
built with the store's `const` code in a `const {}` block. So a store must be able to
make its values in `const` code. A list known in a program for a small machine then
lands in fixed memory, with nothing done as the program runs.

A known exact number that is not whole needs no store: it is a `const` `Ratio`, made with
`Ratio::new_raw` (a `const fn`), as [What the compiler makes](what-the-compiler-makes.md)
says. Choose a type for such numbers when Rust code must rely on one (a `Ratio<i64>` for
every share, say).

An exported name whose Rust form is not chosen belongs to the compiler, and its Rust form
may change. For a Rust type that other Rust code relies on, write the type yourself and
export the name with it.

A value that arrives from Rust is of the Rust type of an input, so it has exactly that
type's fields: the compiler knows its shape as fully as that of a value written in the
program, and only the values in it are given as the program runs.
