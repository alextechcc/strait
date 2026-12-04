//! The Rust side of the HTML library of the graph language (`html.graph`, book section 15).
//!
//! In the language a page is a tree of elements, shaped like the HTML it is: `p & { class:
//! "lead", body: h1 & { body: f"Hello {name}" } }`. Every element is `Html` (the library's
//! set of HTML values), and its field `html` is the page written out, made from what is
//! inside it. What crosses to Rust is that tree, or its text.
//!
//! - [`patch`]: reads such trees. [`patch::Rendered`] writes one straight into a formatter,
//!   [`patch::parse`] reads an element's `html` back as its tree, and [`patch::diff`] finds
//!   what changed between two of them, as a short list of [`patch::Command`]s, `html.graph`'s
//!   commands (set this text, set this attribute, move, insert or remove this child), so a
//!   page in a browser is changed where it changed, and an element known by its `key` or
//!   `id` is moved, not rewritten. [`commands`] reads the commands a program works out (a
//!   `Patch`'s `changes`) as the same [`patch::Command`]s.
//! - [`assets`]: the files a page needs, vendored (no CDN): daisyUI's styles, Tailwind's
//!   browser build, htmx, idiomorph, and `graph-patch.js`, which carries out the commands
//!   in a browser.
//! - [`run`]: a program on events with the pages it shows ([`run::Running`]): what each page
//!   is sent (a `Patch`, as [`patch::Command`]s), and the event a browser reports (a click
//!   on an element, found in the page as it is now and handed in), on the evaluator.
//! - [`app`]: the browser as a host for a program written as Rust: [`BrowserApp`], which the
//!   generator implements (`LISTEN` and the routing from an element's path to its thing),
//!   and [`serve`], the loop (a page app's whole `main`).

pub mod app;
pub mod assets;
pub mod commands;
pub mod patch;
pub mod run;

// the library's kinds and its host trait side by side, as `Host: { rust: "graph_html::BrowserApp" }`
// names them: a kind `html.graph` declares is `graph_html::<Kind>`
pub use app::{
    serve, serve_with, BrowserApp, BrowserEvent, Change, Click, Connected, DblClick, ElementCommand, FocusOut, InputEvent, KeyDown, Listen, Step, Submit, Target,
};
pub use run::{OnThread, Out, Running};

/// Writes `s` escaped for HTML: `&`, `<`, `>` and `"` as the library's `esc` writes them
/// (`tests/html_graph.rs` checks that the two agree), and `'` as `&#39;`.
pub fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}
