# Passing it down

The [reactive page case study](README.md) continued: the layers of the page, given `profile` from [Giving the database once](giving-the-database-once.md).

`profile` is an ordinary value, and is passed down the page like any other:

```graph
banner: Component & { show_user: UserProfile, current: Str,
    view: header & { body: [
        "Signed in as ",
        show_user & { user_id: current },
    ] },
};

comment: Component & { show_user: UserProfile, author: Str, words: Str,
    view: li & { body: [
        show_user & { user_id: author },
        words,
    ] },
};
```

No layer mentions the database. Each says that `show_user` is some `UserProfile`, and the
places that show a name give it the one field it still needs: `show_user & { user_id: author }`
is the component finished, and it stands in the list beside the words of the comment. The
sidebar is written like the banner.

Nothing a user wrote reaches the page unescaped, and nobody had to see to it: a name and the
words of a comment are texts in a `body`, and a text is escaped where it is written.

The list of comments is as long as the comments Rust gives. It is meant to be a list of
components in a `body`, `ul & { class: "comments", body: [comment & { show_user, author:
who, words: said } for [who, said] in items] }`, and in the notebook it can be written so.
For Rust, each comment is written out where it is made and the `ul` holds the finished text:
a list of components whose length arrives while the program runs has no Rust form yet ([What is not built](../limits/README.md)).

```graph
comment_list: Component & { show_user: UserProfile, items: [[Str, Str]; _],
    each: [
        (comment & { show_user, author: who, words: said }).html
        for [who, said] in items
    ],
    written: (join & { parts: each, by: "" }).text,
    view: ul & { class: "comments", body: { content_type: "text/html", html: written } },
};
```

`{ content_type: "text/html", html: written }` is what a `body` reads of an `Html`, so the text
is put in as it is. `{ show_user }` gives `comment` the `show_user` of `comment_list` ([Where a name is looked for](../names/where-a-name-is-looked-for.md)).
Inside the braces of `comment & { … }`, `show_user: show_user` would be the field mentioning
itself.

Every layer is a `Component`, so an `Html`, and its `html` is its view written out.
Asking for `page.view`, or `page.top`, previews it in the notebook.
