# Choosing the Rust form

You may choose the Rust type that keeps a set's values, with `Name.build.rust: "rust::Path";`.

A set's `build.rust` is a setting ([What the compiler makes](what-the-compiler-makes.md#how-a-definition-is-made-build)):
the Rust type that keeps its values, as Rust writes it. The compiler must use it, and Rust code
can rely on it. It is a store ([The library](../library/README.md)): it answers what the
definition of `Name` lets you look at, and it is closed. The prelude says its own the same way
(`Int32.build.rust: "i32";`).

```graph
Reading: { x: Int32, y: Int32, z: Int32 };
Reading.build.rust: "crate::Reading";  // your struct, with the store derived for it
Reading.build.visible: true;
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

A visible name whose Rust form is not chosen belongs to the compiler, and its Rust form
may change. For a Rust type that other Rust code relies on, write the type yourself and
name it in the set's `build.rust`.

Where a set is exactly the set of one of Rust's primitive types (`F64` and `f64`, `Int32` and
`i32`) and its written operations give exactly what the primitive's give, the compiler may
work its values out with that primitive too, while compiling: the prelude's definition stays
what the values mean, and tests check the two agree (the evaluator keeps an `F64` as an
`f64` so).

A value that arrives from Rust is of the Rust type of an input, so it has exactly that
type's fields: the compiler knows its shape as fully as that of a value written in the
program, and only the values in it are given as the program runs.
