# The library

The library adds no way of using things. It is fields and structs.

The library is written in the language, as a file of its own that every program sees. Like
any file, it is a scope of its own ([Narrowing, combining and copying](../names/README.md)): its names are looked for in itself, never in
the program, and a name the program defines hides the library's of the same spelling in the
program only.
