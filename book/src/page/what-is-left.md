# What is left

The [reactive page case study](README.md), last part: the Rust the page compiles to.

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
`HTML_REPLACEMENTS`.) That the page was written as structs with an `inner`, and not as a text
with holes, has left nothing behind: the elements, their fields and the walk over them were
all known, and what is left is the same `write!`.

`profile` itself is not an output. It is a struct still waiting for a `user_id`, which has
no Rust form. It is used by the outputs and kept by none.
