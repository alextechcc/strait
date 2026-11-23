# Giving the database once

The [reactive page case study](README.md) continued: the page Rust runs. `UserProfile` is from [The component](the-component.md); `banner`, `sidebar` and `comment_list` are on [Passing it down](passing-it-down.md).

The page is a struct Rust runs. Rust gives it the users, as pairs of an id and a name, the
comments, as pairs of an author's id and the words, and the id of the user being looked at:

```graph
page: {
    users:    [[Str, Str]; _],
    comments: [[Str, Str]; _],
    selected: Str,

    profile: UserProfile & {
        db: match ({ [id, name] for [id, name] in users }) {
            NotUnique => {},
            found     => found,
        },
    },

    top:  (render & { of: banner & { show_user: profile, current: selected } }).html,
    side: (render & { of: sidebar & { show_user: profile, current: selected } }).html,
    talk: (render & { of: comment_list & { show_user: profile, items: comments } }).html,
    html: (render & { of:
        main & { body: [
            top,
            div & { class: "body", body: [side, talk] },
        ] },
    }).html,

    top_nodes: (render & { of:
        banner & { show_user: profile, current: selected },
    }).nodes,
    side_nodes: (render & { of:
        sidebar & { show_user: profile, current: selected },
    }).nodes,
};
export page;
```

The users become a map with a `for` in braces ([Walking with for](../for/README.md)). Their ids arrive with the
program running, so two pairs may give one id two names; then the result is `NotUnique`,
and the page treats nobody as known (`{}` has no fields, so `get` gives `Missing`).

`profile` is `UserProfile` with its `db` given. It is still waiting for a `user_id`: it is a
struct with a field to give, which is what `UserProfile` was, with one field fewer. Nothing
is worked out yet. Giving fields with `&` a few at a time is the `Room & { w: 10 }` of [Combining](../set-operations/combining.md)
again, here used to make a component that knows its database.

Each part is a component with the page's `profile` given to it, and `render` is given it as
it is: `top` is the banner written out, an `Html`. The whole page is one more element: a
`main` with the banner in it and a `div` holding the other two parts, each as the `Html` it
was written out as. An `Html` in a `body` is put in as it is ([The library](../library/README.md)), so no part is
worked out twice. The `main` could as well hold the three components themselves; the page
would be the same.
