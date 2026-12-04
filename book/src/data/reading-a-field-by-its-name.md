# Reading a field by its name

Reading a field whose name is held in a value: `s.fields[k]`.

`s.x` reads the field `x`, a name written in the program. Brackets read something else: a
value's **entries** ([Members at a key](members-at-a-key.md)), and a struct has only the
entries it writes. Its fields are not among them: `point["x"]` is not `point.x`, just as
`xs[0]` is not a field `0` of a list, and it does not build:

```text
point: { x: 3, y: 4 };
a: point["x"];
error[E-NO-ENTRIES]: brackets read a value's entries, and this struct has none
  = because: a struct has only the entries it writes, with `name[k …]: v` or `self[…]: v`; its fields are not entries
  = help: read the field with `.`: `point.x`
```

A name that is worked out, walked or given by Rust is read through **`fields`**, a member
every struct has: the struct's fields seen as entries, keyed by their names. Brackets read it
as they read any entries:

```graph
point: { x: 3, y: 4 };
which: "y";
a:     point.fields["x"];       // 3: the same as point.x
b:     point.fields[which];     // 4
c:     point.fields["q"] or 0;  // 0: point has no field q
```

Nothing here depends on how a name is spelt, and a name that cannot be written after `.`, such
as `"+"`, is read the same way. A key that is no name (a struct, a tag) is the name of no
field.

`fields` is the one member the core gives a struct (designer, 2026-12-03, "for now"): which
fields a struct has cannot be said in the language itself. It leaves out what every struct
has, `self` and `fields` itself: what `{}`, the set of all structs, has, not a rule about how
those names are spelt. So `fields` is a name taken on every struct, as `self` is ([The whole
value: `self`](../names/naming-the-value.md)).

## What it reads, for each kind of name

| `k` is | `s.fields[k]` is | In Rust |
| --- | --- | --- |
| a text known when compiling, `"x"` | exactly `s.x` | the field: `p.x` |
| one of some names, each a field of `s`, `k: "x" \| "y"` | the field `k` names: `s.x` when `k` is `"x"`, … | a `match` on `k` |
| a name that may be none of the fields, `k: Str` | the field `k` names, or `None` where `s` has none | a `match` on `k` |

**A name known to be one of the fields gives the field, never `None`.** `p.fields[k]` with `k:
"x" | "y"`, in a `Point`, is `p.x` when `k` is `"x"` and `p.y` when it is `"y"`, and is read
into like any field.

**A name that may be none of them may give `None`**, as an entry read at a key with no entry
does, so it is matched, or given a default with `or`, before anything reads into it
([Values that may be missing](../library/values-that-may-be-missing.md)):

```graph
f: { k: Str, v: point.fields[k] or 0 };
g: { k: "x" | "q", v: match k { n: ("x" | "y") => point.fields[n] + 1, _ => 0 } };
```

Written `point.fields[k] + 1` with `k: "x" | "q"`, the program does not build: the read may be
`None` (the name may be `"q"`), which `+` cannot work on, and the help is to narrow `k` or give
another value with `or`.

**Static and dynamic agree.** What the compiler says `s.fields[k]` is, is what it is as the
program runs: the union of the fields `k` may name, each chosen exactly when `k` is its name,
and `None` for each name that is none of them. A struct narrowed by `Closed` and an open one
are read the same way, because a value has the fields its set gives it and no others ([Saying
a struct has no other fields](../structs/saying-a-struct-has-no-other-fields.md)).

## Walking the fields

`s.fields` is walked as any value with entries is, as `[name, value]` pairs: the names that
are numbers first, in order, then the others in alphabetical order ([Structs](../for/structs.md)):

```graph
names: [k for [k, _] in point.fields];      // ["x", "y"]
total: [v for [_, v] in point.fields].sum;  // 7
```

A struct itself is not walked, since it has no entries unless it writes some: `for [k, v] in
point` does not build (`E-NO-ENTRIES`), and its help is `for [k, v] in s.fields`.

## Rules over field names

A rule written after `fields`, in braces, is a rule over the braces' field names: `fields[k:
S]: T` says every field whose name is in `S` is a `T` ([Rules](../for/rules.md)).

```graph
Budget: { limit: Int, fields[k: r".*_cost"]: Int: <= limit };

trip: Budget: { limit: 100, hotel_cost: 80, food_cost: 30 };  // fine
```

That is how the prelude's `Closed` says a struct has no fields but its own ([Saying a struct
has no other fields](../structs/saying-a-struct-has-no-other-fields.md)), and how the HTML
library's `GlobalAttributes` says what each attribute every element takes is ([HTML as
values](../page/html-as-values.md)). Written without `fields`, `Budget[k: …]: …` is a rule
over `Budget`'s entries, and `self[k: …]: …` in braces one over the braces' entries: neither
says anything of a field.

## Fields written by a walk

`fields[k for p in xs]: v` in braces writes a field for each member walked, so a struct can be
made by choosing another's fields by name:

```graph
Point: { x: Int32, y: Int32, z: Int32 };
p:     Point: { x: 1, y: 2, z: 3 };
flat:  { fields[n for n in in ["x", "z"]]: p.fields[n] };  // { x: 1, z: 3 }
```

`flat.x` is read with `.`, as any field. (A walk in a key whose values are whole sets, such as
`fields[axis for axis in ["x", "y", "z"]]: F64`, is not built yet: write it as a rule over the
names, `fields[k: "x" | "y" | "z"]: F64`; [Built, with limits](../limits/built-with-limits.md).)

And a table of names can say which field each entry reads. Here each direction reads the field
of `p` its row names:

```graph
axes[k for [k, v] in [["across", "x"], ["up", "z"]]]: v;
along[d for [d, f] in axes]: p.fields[f];

up: along["up"] or 0;  // 3
```

`axes` and `along` have entries, read with brackets; the names `axes` holds choose fields of
`p`. Each `f` the walk gives is `"x"` or `"z"`, fields `p` has, so `p.fields[f]` is never
`None`.

## In Rust

A name known when compiling leaves nothing: `p.fields["y"]` is `p.y`. A name chosen while the
program runs, from some texts, is a `match` on the text:

```graph
Point: { x: Int32, y: Int32, z: Int32 };
pick:  { k: "x" | "y" | "z", p: Point, v: p.fields[k] };
pick.build.visible: true;
```

```rust
pub fn v(&self) -> i32 {
    match self.inputs.k.get().as_str() {
        "x" => self.inputs.p.x,
        "y" => self.inputs.p.y,
        _ => self.inputs.p.z, // `K` holds only "x", "y" and "z"
    }
}
```

A field written by a walk is a plain field of the struct Rust is given (`flat` above is a
struct with `x` and `z`).

A map Rust gives is a value with entries, not fields, and is read with brackets: `prices[item]
or -1` is one `get` of its `HashMap`, `prices.get(&item).copied().unwrap_or(-1)`
([Values that may be missing, maps and sets](../library/values-that-may-be-missing.md)).
