//! A reactive page: a component given its database once, with `&`, and passed down a tree of
//! views as an ordinary value (the program is `reactive_page/page.graph`, in the book's
//! notation).
//!
//! Rust gives the page its users, its comments and the selected user, and reads the HTML of
//! each part. `settle` works out only what reads what changed: renaming a user who wrote no
//! comment leaves the comment list as it was; selecting another user changes the header and
//! the sidebar, not the comments.
//!
//! Run it with `cargo run -p graph --example reactive_page`. What it prints is in
//! `reactive_page.out`; `examples/WALKTHROUGH.md` ("A page") explains it in plain words.

use graph::graph_std::VecList;

graph::graph! {
    include "examples/reactive_page/page.graph";
}

// The page's nodes are nodes of the HTML library: graph-html writes them out and finds
// what changed between two lists of them, where they are.
graph_html::nodes!(Node, Attr);

fn html_of(ns: &VecList<Node>) -> String {
    graph_html::patch::Rendered(ns.as_slice()).to_string()
}

fn pairs(xs: &[(&str, &str)]) -> VecList<(String, String)> {
    VecList::from(
        xs.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect::<Vec<_>>(),
    )
}

fn changed(s: &PageSettled<'_>) -> String {
    let mut out = Vec::new();
    for (name, c) in [
        ("top", s.top_changed()),
        ("side", s.side_changed()),
        ("talk", s.talk_changed()),
        ("html", s.html_changed()),
    ] {
        if c {
            out.push(name);
        }
    }
    if out.is_empty() {
        "nothing".into()
    } else {
        out.join(", ")
    }
}

/// What `main` prints (`tests/examples.rs` compares it with `reactive_page.out`).
pub fn run() -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let mut page = Page::new(PageInputs {
        users: pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
        comments: pairs(&[
            ("u2", "Nice <b>page</b>!"),
            ("u1", "Thanks."),
            ("u9", "Who am I?"),
        ]),
        selected: "u1".into(),
    });
    {
        let s = page.settle();
        writeln!(out, "the page:\n{}\n", s.html()).unwrap();
    }

    // Cy wrote no comment: renaming Cy changes nothing that is shown
    page.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    writeln!(
        out,
        "renamed u3 (no comments): changed {}",
        changed(&page.settle())
    )
    .unwrap();

    // Bo wrote a comment: the comment list changes, the header (Ann) does not
    page.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    {
        let s = page.settle();
        writeln!(out, "renamed u2 (wrote a comment): changed {}", changed(&s)).unwrap();
        writeln!(out, "  comments: {}", s.talk()).unwrap();
    }

    // another user is selected: the header and the sidebar change, the comments do not
    let header_before = page.settled().top_nodes().clone();
    page.set_selected("u2");
    let s = page.settle();
    writeln!(out, "selected u2: changed {}", changed(&s)).unwrap();
    writeln!(out, "  header: {}", s.top()).unwrap();
    writeln!(out, "  header, from its nodes by graph-html: {}", html_of(s.top_nodes())).unwrap();
    // what a browser showing the page is sent: the one text that changed
    let ops = graph_html::patch::diff(header_before.as_slice(), s.top_nodes().as_slice());
    writeln!(out, "  header, what changes in a browser: {}", graph_html::patch::OpsJson(&ops)).unwrap();
    writeln!(out, "\nthe page:\n{}", s.html()).unwrap();
    out
}

fn main() {
    print!("{}", run());
}
