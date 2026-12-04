//! A reactive page: a component given its database once, with `:`, and passed down a tree of
//! views as an ordinary value (the program is `reactive_page/page.graph`, in the book's
//! notation).
//!
//! Rust gives the page its users, its comments and the selected user, and reads the HTML of
//! each part (each part is `Html`, given to Rust as its `html`). Each part is worked out when it is read,
//! and kept until an input it reads changes. Rust keeps the parts it read and compares them
//! with the new ones: renaming a user who wrote no comment leaves every part as it was;
//! selecting another user changes the header and the sidebar, not the comments.
//!
//! Run it with `cargo run -p graph --example reactive_page`. What it prints is in
//! `reactive_page.out`; `examples/WALKTHROUGH.md` ("A page") explains it in plain words.

use graph::graph_std::VecList;

graph::graph! {
    include "examples/reactive_page/page.graph";
}

fn pairs(xs: &[(&str, &str)]) -> VecList<(String, String)> {
    VecList::from(
        xs.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect::<Vec<_>>(),
    )
}

/// The HTML of each part, as read now.
fn parts(p: &Page) -> [(&'static str, String); 4] {
    [
        ("top", p.top().to_string()),
        ("side", p.side().to_string()),
        ("talk", p.talk().to_string()),
        ("shown", p.shown().to_string()),
    ]
}

/// The parts that differ from what was read before, and keeps what is read now.
fn changed(p: &Page, before: &mut [(&'static str, String); 4]) -> String {
    let now = parts(p);
    let mut out = Vec::new();
    for ((name, old), (_, new)) in before.iter().zip(now.iter()) {
        if old != new {
            out.push(*name);
        }
    }
    *before = now;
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
    writeln!(out, "the page:\n{}\n", page.shown()).unwrap();
    let mut before = parts(&page);

    // Cy wrote no comment: renaming Cy changes nothing that is shown
    page.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    writeln!(
        out,
        "renamed u3 (no comments): changed {}",
        changed(&page, &mut before)
    )
    .unwrap();

    // Bo wrote a comment: the comment list changes, the header (Ann) does not
    page.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    writeln!(out, "renamed u2 (wrote a comment): changed {}", changed(&page, &mut before)).unwrap();
    writeln!(out, "  comments: {}", page.talk()).unwrap();

    // another user is selected: the header and the sidebar change, the comments do not
    let header_before = graph_html::patch::parse(page.top());
    page.set_selected(String::from("u2"));
    writeln!(out, "selected u2: changed {}", changed(&page, &mut before)).unwrap();
    writeln!(out, "  header: {}", page.top()).unwrap();
    // what a browser showing the page is sent: the one text that changed, found by reading
    // the header back as its tree of elements
    let header = graph_html::patch::parse(page.top());
    writeln!(out, "  header, read back by graph-html: {}", graph_html::patch::Rendered(&header)).unwrap();
    let changes = graph_html::patch::diff(&header_before, &header);
    writeln!(out, "  header, what changes in a browser: {}", graph_html::patch::CommandsJson(&changes)).unwrap();
    writeln!(out, "\nthe page:\n{}", page.shown()).unwrap();
    out
}

fn main() {
    print!("{}", run());
}
