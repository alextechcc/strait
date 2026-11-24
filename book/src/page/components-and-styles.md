# Components and styles

The [reactive page case study](README.md) continued: the library's daisyUI components.

The same library has the components of [daisyUI](https://daisyui.com) as `Component`s ([The component](the-component.md)), each
a `view` made of elements with daisyUI's classes: `btn`, `badge`, `alert`, `card`,
`navbar`, `menu`, `tabs`, `data_table`, `text_input`, `select_input`, `toggle`, `checkbox`,
`modal`, `stat` and `stats`, `progress_bar`, `loading`, `divider`.

```graph
// not in the example: a form made of the library's components
sign_in: { ..card,
    title: "Sign in",
    body: [
        { ..text_input, name: "email", label: "Email", kind: "email" },
        { ..alert, color: "warning", body: "Caps lock is on" },
    ],
    actions: [
        { ..btn, color: "primary", body: "Go", attrs: { hx_post: "/login" } },
    ],
};
```

A component has a usual value for every field, so it is copied with `..` and the fields that
differ are written ([Copying](../set-operations/copying.md)). A field with a few values is a set of them, and a
condition of the component says so:

```graph
Size: in ["xs", "sm", "md", "lg", "xl"];
```

`{ ..btn, size: "huge" }` has no value, so a program that writes it does not build. `attrs`
is more attributes for the component's element, and `class` more classes. A component of
yours is written the same way, as `UserProfile` was.

`{ ..document, title: "Comments", body: page.view }.html` is a whole document a browser can
be sent. It loads daisyUI's styles, Tailwind (which makes the utility classes a page uses,
such as `mt-4`), htmx and the script that changes the page in place, each from the server's
own `/assets`: the files are kept with the library (`crates/graph-html/vendor`), and nothing
is fetched from anywhere else.
