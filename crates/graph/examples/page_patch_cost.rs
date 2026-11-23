//! What it costs to change the reactive page (`reactive_page/page.graph`, book section 15) in
//! a browser, three ways: writing the whole page again, settling and sending the part that
//! changed, and settling and sending the ops that change it in place.
//!
//!     cargo run --release -p graph --example page_patch_cost
//!
//! The page has 1000 users and 200 comments; the change is another user selected, which
//! reaches the header and the sidebar and not the comments.

use graph::graph_std::VecList;
use graph_html::patch::{diff, OpsJson, Rendered};
use std::hint::black_box;
use std::time::Instant;

graph::graph! {
    include "examples/reactive_page/page.graph";
}

graph_html::nodes!(Node, Attr);

fn inputs(selected: &str) -> PageInputs {
    let users: Vec<(String, String)> = (0..1000).map(|i| (format!("u{i}"), format!("User <{i}>"))).collect();
    let comments: Vec<(String, String)> =
        (0..200).map(|i| (format!("u{}", i * 7 % 1100), format!("Comment {i} says a < b & c > d, at some length."))).collect();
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
        let mut page = Page::new(b.clone());
        page.settle().html().len()
    });
    let whole_bytes = Page::new(b.clone()).settle().html().len();

    // 2. settle: only what reads `selected` is worked out again; the header is sent as HTML
    let mut page = Page::new(a.clone());
    page.settle();
    let mut flip = false;
    let settle = nanos(|| {
        flip = !flip;
        page.set_selected(if flip { "u2" } else { "u1" });
        let s = page.settle();
        s.top().len() + s.side().len()
    });
    let part_bytes = page.settled().top().len() + page.settled().side().len();

    // 3. the same settle, and the header's and sidebar's nodes compared with what they were:
    //    the ops are what is sent
    let mut page = Page::new(a.clone());
    page.settle();
    let mut before = (page.settled().top_nodes().clone(), page.settled().side_nodes().clone());
    let mut flip = false;
    let mut ops_bytes = 0;
    let patch = nanos(|| {
        flip = !flip;
        page.set_selected(if flip { "u2" } else { "u1" });
        let s = page.settle();
        let (top, side) = (diff(before.0.as_slice(), s.top_nodes().as_slice()), diff(before.1.as_slice(), s.side_nodes().as_slice()));
        let sent = OpsJson(&top).to_string().len() + OpsJson(&side).to_string().len();
        before = (s.top_nodes().clone(), s.side_nodes().clone());
        ops_bytes = sent;
        sent
    });

    // the comparing alone, and writing a node list out
    page.set_selected("u1");
    let was = page.settle().top_nodes().clone();
    page.set_selected("u2");
    let now = page.settle().top_nodes().clone();
    let diff_only = nanos(|| diff(was.as_slice(), now.as_slice()).len());
    let same = nanos(|| diff(now.as_slice(), now.as_slice()).len());
    let write = nanos(|| Rendered(now.as_slice()).to_string().len());

    // 4. a change that reaches nothing shown: a user who wrote no comment is renamed
    let mut users = a.users.clone().into_vec();
    let mut n = 0;
    let nothing = nanos(|| {
        n += 1;
        users[999].1 = format!("Renamed {n}");
        page.set_users(VecList::from(users.clone()));
        page.settle().html_changed()
    });

    println!("the reactive page, 1000 users, 200 comments; another user selected\n");
    println!("{:<58}{:>12}{:>12}", "", "time", "sent");
    println!("{:<58}{:>10.1} µs{:>10} B", "the whole page made again", whole / 1e3, whole_bytes);
    println!("{:<58}{:>10.1} µs{:>10} B", "settle, the two parts that changed sent as HTML", settle / 1e3, part_bytes);
    println!("{:<58}{:>10.1} µs{:>10} B", "settle, their nodes compared, the ops sent", patch / 1e3, ops_bytes);
    println!();
    println!("{:<58}{:>10.2} µs", "comparing the header's nodes alone (one text changed)", diff_only / 1e3);
    println!("{:<58}{:>10.2} µs", "comparing the header's nodes with themselves", same / 1e3);
    println!("{:<58}{:>10.2} µs", "writing the header's nodes out", write / 1e3);
    println!("{:<58}{:>10.1} µs{:>10} B", "a user who is not shown renamed (1000 users given again)", nothing / 1e3, 0);
}
