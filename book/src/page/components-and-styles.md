# Components and styles

The [reactive page case study](README.md) continued: the library's daisyUI components.

The same library has the components of [daisyUI](https://daisyui.com), each the element it
styles ([The component](the-component.md)), its own fields working out daisyUI's classes:
`Btn` is a `Button`, `Badge` a `Span`, `Alert`, `Card`, `Navbar`, `Tabs`, `Stat`, `Stats` and
`Divider` are `Div`s, `Menu` a `Ul`, `DataTable` a `Div` around a `Table`, `TextInput` a
`Label` around an `Input`, `SelectInput` a `Select`, `Switch` and `Checkbox` `Input`s, `Modal`
a `Dialog`, `ProgressBar` a `Progress` and `Loading` a `Span`.

```graph
// not in the example: a form made of the library's components
sign_in: {
    ..Card,
    heading: "Sign in",
    content: [
        { ..TextInput, name: "email", words: "Email", kind: "email" },
        { ..Alert, color: "warning", inner: "Caps lock is on" },
    ],
    actions: [{ ..Btn, color: "primary", type: "submit", inner: "Go" }],
};
```

A component has a usual value for every field, so it is copied with `..` and the fields that
differ are written ([Copying](../set-operations/copying.md)). A field with a few values is a set of them, and a
condition of the component says so:

```graph
Size: in ["xs", "sm", "md", "lg", "xl"];
```

`{ ..Btn, scale: "huge" }` has no value, so a program that writes it does not build. The
attributes HTML knows are written on the copy as on any element (`type: "submit"` above, or
`title`, `id`, `disabled`), and those no library knows are entries of `x_attrs`
(`x_attrs["my-flag"]: "on"`). `more_classes` are
classes added to the component's own (`more_classes: ["w-full", "mt-4"]`): a copy that wrote
`class` would replace `btn btn-primary` whole. A component with parts of its own names them
as fields, as a web component names its slots, and works its `inner` out from them: a
`Card`'s `heading`, `content` and `actions`. Its daisyUI size is `scale`, its heading is
`heading`: a component's own field is never named like an attribute its element has, or it
would be written out (`title` is every element's tooltip; `size` is the width of an `Input`).
A component of yours is written the same way, as `UserProfile` was.

With htmx's attributes added to the table (`include "htmx.graph";`), they stand at the top
level too: `{ ..Btn, hx_post: "/login", inner: "Go" }`.

`{ ..Document, title: "Comments", content: page }.html` is a whole document a browser can
be sent: its own `title` and `content`, and the `HtmlRoot` element it writes, `root`. It loads
daisyUI's styles, Tailwind (which makes the utility classes a page uses, such as `mt-4`), htmx
and the script that changes the page in place, each from the server's own `/assets`: the files
are kept with the library (`crates/graph-html/vendor`), and nothing is fetched from anywhere
else.
