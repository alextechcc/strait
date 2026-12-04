//! What it costs to change the reactive page (`reactive_page/page.graph`, book section 15) in
//! a browser, three ways: writing the whole page again, reading and sending the parts that
//! changed, and reading them and sending the commands that change them in place.
//!
//!     cargo run --release -p graph --example page_patch_cost
//!
//! The page has 1000 users and 200 comments; the change is another user selected, which
//! reaches the header and the sidebar and not the comments.

use graph::graph_std::VecList;
use graph_html::patch::{diff, parse, CommandsJson, Rendered};
use std::hint::black_box;
use std::time::Instant;

graph::graph! {
    include "examples/reactive_page/page.graph";
}

fn inputs(selected: &str) -> PageInputs {
    let users: Vec<(String, String)> = (0..1000).map(|i| (format!("u{i}"), format!("User <{i}>"))).collect();
    let comments: Vec<(String, String)> =
        (0..200).map(|i| (format!("u{}", i * 7 % 1100), format!("Comment {i} says a < b: c > d, at some length."))).collect();
    PageInputs { users: VecList::from(users), comments: VecList::from(comments), selected: selected.into() }
}

/// The time of one `f`, in nanoseconds: the best of several rounds of many runs.
fn nanos<T>(mut f: impl FnMut() -> T) -> f64 {
    let mut best = f64::MAX;
    for _ in 0..7 {
        let runs = 200;
        let start = Instant::now();
        for _ in 0..runs {
            black_box(f());
        }
        best = best.min(start.elapsed().as_nanos() as f64 / f64::from(runs));
    }
    best
}

fn main() {
    // 1. no dirty tracking: the page is made again from its inputs and sent whole
    let (a, b) = (inputs("u1"), inputs("u2"));
    let whole = nanos(|| {
        let page = Page::new(b.clone());
        page.shown().len()
    });
    let whole_bytes = Page::new(b.clone()).shown().len();

    // 2. only what reads `selected` is forgotten and worked out again when it is read; the
    //    header and the sidebar are sent as HTML
    let mut page = Page::new(a.clone());
    page.shown();
    let mut flip = false;
    let parts = nanos(|| {
        flip = !flip;
        page.set_selected(String::from(if flip { "u2" } else { "u1" }));
        page.top().len() + page.side().len()
    });
    let part_bytes = page.top().len() + page.side().len();

    // 3. the same, and the header and the sidebar read back as their trees and compared
    //    with what they were: the commands are what is sent
    let mut page = Page::new(a.clone());
    page.shown();
    let mut before = (parse(page.top()), parse(page.side()));
    let mut flip = false;
    let mut ops_bytes = 0;
    let patch = nanos(|| {
        flip = !flip;
        page.set_selected(String::from(if flip { "u2" } else { "u1" }));
        let now = (parse(page.top()), parse(page.side()));
        let (top, side) = (diff(&before.0, &now.0), diff(&before.1, &now.1));
        let sent = CommandsJson(&top).to_string().len() + CommandsJson(&side).to_string().len();
        before = now;
        ops_bytes = sent;
        sent
    });

    // the reading back, the comparing alone, and writing a tree out
    page.set_selected(String::from("u1"));
    let was = parse(page.top());
    page.set_selected(String::from("u2"));
    let text = page.top().to_string();
    let read = nanos(|| parse(&text).len());
    let now = parse(&text);
    let diff_only = nanos(|| diff(&was, &now).len());
    let same = nanos(|| diff(&now, &now).len());
    let write = nanos(|| Rendered(&now).to_string().len());

    // 4. a change that reaches nothing shown: a user who wrote no comment is renamed
    let mut users = a.users.clone().into_vec();
    let mut n = 0;
    let nothing = nanos(|| {
        n += 1;
        users[999].1 = format!("Renamed {n}");
        page.set_users(VecList::from(users.clone()));
        page.shown().len()
    });

    println!("the reactive page, 1000 users, 200 comments; another user selected\n");
    println!("{:<58}{:>12}{:>12}", "", "time", "sent");
    println!("{:<58}{:>10.1} µs{:>10} B", "the whole page made again", whole / 1e3, whole_bytes);
    println!("{:<58}{:>10.1} µs{:>10} B", "the two parts that changed read, sent as HTML", parts / 1e3, part_bytes);
    println!("{:<58}{:>10.1} µs{:>10} B", "the same, their trees read back and compared, the commands sent", patch / 1e3, ops_bytes);
    println!();
    println!("{:<58}{:>10.2} µs", "reading the header back as its tree", read / 1e3);
    println!("{:<58}{:>10.2} µs", "comparing the header's trees alone (one text changed)", diff_only / 1e3);
    println!("{:<58}{:>10.2} µs", "comparing the header's tree with itself", same / 1e3);
    println!("{:<58}{:>10.2} µs", "writing the header's tree out", write / 1e3);
    println!("{:<58}{:>10.1} µs{:>10} B", "a user who is not shown renamed (1000 users given again)", nothing / 1e3, 0);
}
