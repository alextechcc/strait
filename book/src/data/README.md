# Data structures

There is one: the struct ([Structs](../structs/README.md)). A list is a struct of a particular shape, with a shorter way
of writing it. A field is read by a name written in the program, `s.x`, or by a name held
in a value, `s.fields[k]` ([Reading a field by its name](reading-a-field-by-its-name.md)).
Brackets read a value's entries, never its fields: the positions of a list, or what a rule
over a set of keys or a walk writes, read at any key, `x[k]` ([Members at a key](members-at-a-key.md)).
