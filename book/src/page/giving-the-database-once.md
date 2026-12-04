# Giving the database once

The [reactive page case study](README.md) continued: the page Rust runs. `UserProfile` is from [The component](the-component.md); `banner`, `sidebar` and `comment_list` are on [Passing it down](passing-it-down.md).

The page is a struct Rust runs, holding the page's `Main` element in its field `shown`. Rust
gives it the users, as pairs of an id and a name, the comments, as pairs of an author's id and
the words, and the id of the user being looked at:

```graph
by_id: { users: [[Str, Str]; _], db[who for [who, name] in users]: name };

page: {
    users:    [[Str, Str]; _],
    comments: [[Str, Str]; _],
    selected: Str,

    profile: UserProfile: { db: match (by_id: { users }).db {
        NotUnique => { self[who for [who, name] in []]: name },
        found     => found,
    } },

    top:   banner: { show_user: profile, current: selected },
    side:  sidebar: { show_user: profile, current: selected },
    talk:  comment_list: { show_user: profile, items: comments },
    shown: Main: { inner: [top, Div: { class: "body", inner: [side, talk] }] },
};
page.build.visible: true;
```

The users become a map, `by_id`'s `db`, an entry for each pair ([Walking with
for](../for/README.md)); `db` is no field of `page` itself, which Rust reads whole. Their ids
arrive with the program running, so two pairs may give one id two names; then the result is `NotUnique`,
and the page treats nobody as known: its `db` is then a map with no entries, braces that write
their entries from an empty list, so `db[user_id]` is `None`, which `UserProfile` makes
`Missing`. (Plain `{}` writes no entries at all, and brackets on it do not build.)

`profile` is `UserProfile` with its `db` given. It is still waiting for a `user_id`: it is a
struct with a field to give, which is what `UserProfile` was, with one field fewer. Nothing
is worked out yet. Giving fields with `:` a few at a time is the `Room: { w: 10 }` of [Combining](../set-operations/combining.md)
again, here used to make a component that knows its database.

Each part is a component with the page's `profile` given to it. The whole page is one more
element, `shown`: a `Main` with the banner in it and a `Div` holding the other two parts. Its
`html` is the page written out, each part written once, as its own `html`
([HTML as values](html-as-values.md)): `page.shown.html` is the whole page, and `page.top.html`
the banner alone. (The page is a plain struct holding its element, not the element itself, so
that what Rust is given of it is what it reads: the element's own fields, `template`, `values`,
would otherwise be read from Rust too.)
