//! Target for the reactive page (book section 15,
//! `crates/graph/examples/reactive_page/page.graph`).
//!
//! Everything about the HTML is known: the tags, the attributes, the classes, the order.
//! What is left is the database (a `HashMap`, since the ids arrive at run time), the
//! lookups, and the escaping. Each part is `Html`, given to Rust as its `html`: each is
//! written with one `write!` into one `String`, escaping as it goes. The outputs fall into
//! three groups, each worked out again only when what it reads changed:
//!
//! - *who*: `top`, `side`: the selected user's class and name;
//! - *talk*: the comments, each with its author's class and name;
//! - `view`: the page's top element, `top`, `side` and `talk` put together.
//!
//! The users are kept as given, for `to_inputs`, with an index from each id to its place in
//! the list, so a name is stored once (`Db`); a setter compares lookups in the old and the
//! new index, as before. `update` gives several inputs at once.
//!
//! What belongs to `page` (the lookup, the escaping table, the writers) is in a private
//! module of that name, re-exported (README, "Where the items go").

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use graph_std::VecList;

pub use page::{Page, PageInputs, PageOutputs, PageSettled};

mod page {
    use super::VecList;
    use core::convert::Infallible;
    use graph_std::text::CharMap;
    use std::collections::hash_map::{Entry, HashMap};
    use std::fmt::Write as _;

    // ---------------------------------------------------------------- the component

    /// `UserProfile: { db, user_id }`: `user` is the lookup (`Missing` is `None`).
    #[derive(Clone, Copy)]
    struct Who<'a> {
        user_id: &'a str,
        user: Option<&'a str>,
    }

    impl<'a> Who<'a> {
        fn of(db: &'a Db, user_id: &'a str) -> Self {
            Self { user_id, user: db.get(user_id) }
        }
        const fn shown(self) -> &'a str {
            match self.user {
                Some(name) => name,
                None => self.user_id,
            }
        }
        const fn class(self) -> &'static str {
            match self.user {
                Some(_) => "user",
                None => "user missing",
            }
        }
    }

    /// `esc`: the four `replace`s, in order, as one table: graph-std's `CharMap` writes the
    /// text straight into the formatter in one pass, with no `String` of its own.
    const HTML_ESCAPES: &[(char, &str)] = &[('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;"), ('"', "&quot;")];

    const fn esc(s: &str) -> CharMap<'_> {
        CharMap(s, HTML_ESCAPES)
    }

    /// The users as given, and the map from id to name the page reads them through: an id's
    /// place in the list, so each name is stored once. The map is `{}` when an id is given two
    /// names (`NotUnique`).
    #[derive(Clone, Debug, Default)]
    struct Db {
        users: VecList<(String, String)>,
        at: HashMap<String, usize>,
    }

    impl Db {
        fn new(users: VecList<(String, String)>) -> Self {
            let mut at = HashMap::with_capacity(users.len());
            for (i, (id, name)) in users.iter().enumerate() {
                match at.entry(id.clone()) {
                    Entry::Vacant(e) => {
                        e.insert(i);
                    }
                    Entry::Occupied(e) if users.as_slice()[*e.get()].1 != *name => {
                        at = HashMap::new();
                        break;
                    }
                    Entry::Occupied(_) => {}
                }
            }
            Self { users, at }
        }

        /// The name of `id`, or `None` (`Missing`).
        fn get(&self, id: &str) -> Option<&str> {
            self.at.get(id).map(|&i| self.users.as_slice()[i].1.as_str())
        }
    }

    // ---------------------------------------------------------------- the page

    #[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
    pub struct PageInputs {
        pub users: VecList<(String, String)>,
        pub selected: String,
        pub comments: VecList<(String, String)>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct PageOutputs {
        pub side: String,
        pub talk: String,
        pub top: String,
        pub view: String,
    }

    #[derive(Clone, Debug)]
    pub struct Page {
        /// `users` and the map the page reads them through.
        db: Db,
        comments: VecList<(String, String)>,
        selected: String,
        top: String,
        side: String,
        talk: String,
        view: String,
        who_stale: bool,
        talk_stale: bool,
        who_changed: bool,
        talk_changed: bool,
        view_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct PageSettled<'a> {
        g: &'a Page,
    }

    fn top(w: Who<'_>) -> String {
        format!("<header>Signed in as <span class=\"{}\">{}</span></header>", w.class(), esc(w.shown()))
    }

    fn side(w: Who<'_>) -> String {
        format!(
            "<aside class=\"profile\">Profile: <span class=\"{}\">{}</span></aside>",
            w.class(),
            esc(w.shown())
        )
    }

    /// `talk`, in a `String` of `capacity` bytes (a settle gives the old list's length: a new list
    /// is usually about as long, so it is written with no regrowth).
    fn talk(db: &Db, comments: &VecList<(String, String)>, capacity: usize) -> String {
        let mut s = String::with_capacity(capacity);
        s.push_str("<ul class=\"comments\">");
        for (author, words) in comments.iter() {
            let w = Who::of(db, author);
            let _ = write!(
                s,
                "<li><span class=\"{}\">{}</span>{}</li>",
                w.class(),
                esc(w.shown()),
                esc(words)
            );
        }
        s.push_str("</ul>");
        s
    }

    /// `view`'s `html`, written into `s` (a settle reuses the old page's buffer).
    fn view_into(s: &mut String, top: &str, side: &str, talk: &str) {
        const OPEN: &str = "<main>";
        const BODY: &str = "<div class=\"body\">";
        const CLOSE: &str = "</div></main>";
        const KNOWN_LEN: usize = OPEN.len() + BODY.len() + CLOSE.len();
        s.clear();
        s.reserve(KNOWN_LEN + top.len() + side.len() + talk.len());
        for part in [OPEN, top, BODY, side, talk, CLOSE] {
            s.push_str(part);
        }
    }

    impl Page {
        #[must_use]
        pub fn new(inputs: PageInputs) -> Self {
            let PageInputs { users, selected, comments } = inputs;
            let db = Db::new(users);
            let w = Who::of(&db, &selected);
            let (top, side) = (top(w), side(w));
            let talk = talk(&db, &comments, 0);
            let mut view = String::new();
            view_into(&mut view, &top, &side, &talk);
            Self {
                db,
                comments,
                selected,
                top,
                side,
                talk,
                view,
                who_stale: false,
                talk_stale: false,
                who_changed: false,
                talk_changed: false,
                view_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> PageInputs {
            PageInputs {
                users: self.db.users.clone(),
                selected: self.selected.clone(),
                comments: self.comments.clone(),
            }
        }

        /// Changes several inputs at once, each as its setter would.
        pub fn update(&mut self, f: impl FnOnce(&mut PageInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_users(next.users);
            self.set_selected(next.selected);
            self.set_comments(next.comments);
        }

        /// A new database reaches the selected user if their entry changed, and the comments if
        /// any author's did: one lookup each, not a rendering. The same list again is nothing
        /// to do.
        pub fn set_users(&mut self, v: impl Into<VecList<(String, String)>>) {
            let v = v.into();
            if v == self.db.users {
                return;
            }
            let db = Db::new(v);
            let differs = |id: &str| self.db.get(id) != db.get(id);
            self.who_stale |= differs(&self.selected);
            // (the comments are not asked once they are to be written again anyway)
            if !self.talk_stale {
                self.talk_stale = self.comments.iter().any(|(author, _)| differs(author));
            }
            self.db = db;
        }

        /// Sets `selected`; the next `settle` reports what it reaches.
        pub fn set_selected(&mut self, v: impl Into<String>) {
            let v = v.into();
            if self.selected != v {
                self.selected = v;
                self.who_stale = true;
            }
        }

        /// Sets `comments`; the next `settle` reports what it reaches.
        pub fn set_comments(&mut self, v: impl Into<VecList<(String, String)>>) {
            let v = v.into();
            if self.comments != v {
                self.comments = v;
                self.talk_stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.who_stale || self.talk_stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub fn settle(&mut self) -> PageSettled<'_> {
            self.who_changed = false;
            self.talk_changed = false;
            self.view_changed = false;
            if self.who_stale {
                let w = Who::of(&self.db, &self.selected);
                let top = top(w);
                // `top` shows the class and the escaped name, and escaping keeps texts apart,
                // so `side` changes exactly when it does
                if top != self.top {
                    self.top = top;
                    self.side = side(w);
                    self.who_changed = true;
                }
                self.who_stale = false;
            }
            if self.talk_stale {
                let talk = talk(&self.db, &self.comments, self.talk.len());
                if talk != self.talk {
                    self.talk = talk;
                    self.talk_changed = true;
                }
                self.talk_stale = false;
            }
            // `top` ends at its first `</header>` and `side` at its first `</aside>` (escaping
            // keeps `<` out of the texts), so `view` changes exactly when one of its parts does:
            // no comparison, and the old buffer is written over
            if self.who_changed || self.talk_changed {
                view_into(&mut self.view, &self.top, &self.side, &self.talk);
                self.view_changed = true;
            }
            PageSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> PageSettled<'_> {
            PageSettled { g: self }
        }
    }

    impl<'a> PageSettled<'a> {
        pub const fn side(self) -> &'a str {
            self.g.side.as_str()
        }
        /// Whether `side` changed in the last settle.
        pub const fn side_changed(self) -> bool {
            self.g.who_changed
        }
        pub const fn talk(self) -> &'a str {
            self.g.talk.as_str()
        }
        /// Whether `talk` changed in the last settle.
        pub const fn talk_changed(self) -> bool {
            self.g.talk_changed
        }
        pub const fn top(self) -> &'a str {
            self.g.top.as_str()
        }
        /// Whether `top` changed in the last settle.
        pub const fn top_changed(self) -> bool {
            self.g.who_changed
        }
        pub const fn view(self) -> &'a str {
            self.g.view.as_str()
        }
        /// Whether `view` changed in the last settle.
        pub const fn view_changed(self) -> bool {
            self.g.view_changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> PageOutputs {
            let g = self.g;
            PageOutputs {
                side: g.side.clone(),
                talk: g.talk.clone(),
                top: g.top.clone(),
                view: g.view.clone(),
            }
        }
    }

    graph_runtime::impl_graph!(Page, PageInputs, PageOutputs, PageSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/reactive_page.rs`

fn pairs(xs: &[(&str, &str)]) -> VecList<(String, String)> {
    VecList::from(xs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>())
}

fn page() -> Page {
    Page::new(PageInputs {
        users: pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
        comments: pairs(&[("u2", "Nice <b>page</b>!"), ("u1", "Thanks."), ("u9", "Who am I?")]),
        selected: "u1".into(),
    })
}

#[test]
fn the_page_shows_each_user_by_name() {
    let mut p = page();
    let s = p.settle();
    assert_eq!(s.top(), "<header>Signed in as <span class=\"user\">Ann</span></header>");
    assert_eq!(
        s.side(),
        "<aside class=\"profile\">Profile: <span class=\"user\">Ann</span></aside>"
    );
    assert_eq!(
        s.talk(),
        "<ul class=\"comments\">\
         <li><span class=\"user\">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>\
         <li><span class=\"user\">Ann</span>Thanks.</li>\
         <li><span class=\"user missing\">u9</span>Who am I?</li></ul>"
    );
    assert!(s.view().starts_with("<main><header>"));
    assert_eq!(
        s.view(),
        format!("<main>{}<div class=\"body\">{}{}</div></main>", s.top(), s.side(), s.talk())
    );
}

#[test]
fn settle_recomputes_only_what_reads_what_changed() {
    let mut p = page();
    p.settle();
    // a user with no comment and not selected: nothing shown changes, nothing is redone
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    assert!(!p.is_stale());
    {
        let s = p.settle();
        assert!(!s.top_changed() && !s.side_changed() && !s.talk_changed() && !s.view_changed());
    }
    // the author of a comment: the comments change, the header does not
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    {
        let s = p.settle();
        assert!(s.talk_changed() && s.view_changed());
        assert!(!s.top_changed() && !s.side_changed());
        assert!(s.talk().contains("Bob"));
    }
    // another user selected: the header and the sidebar change, the comments do not
    p.set_selected("u2");
    let s = p.settle();
    assert!(s.top_changed() && s.side_changed() && s.view_changed());
    assert!(!s.talk_changed());
    assert!(s.top().contains("Bob"));
}

#[test]
fn an_id_given_twice_with_two_names_leaves_nobody_known() {
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Annie")]));
    let s = p.settle();
    assert!(s.top().contains("user missing"));
    // the same name twice is one entry
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Ann")]));
    assert!(p.settle().top().contains("\"user\">Ann<"));
}

#[test]
fn a_name_is_escaped_where_it_is_written() {
    use graph_runtime::Graph;
    let out = Page::eval(PageInputs {
        users: VecList::EMPTY,
        comments: VecList::EMPTY,
        selected: "a\"b".into(),
    })
    .unwrap();
    assert_eq!(out.top, "<header>Signed in as <span class=\"user missing\">a&quot;b</span></header>");
}

/// The view is `Copy` and its getters take it by value, so a text borrows from the page, not
/// from the view: it outlives the view `settle` returned.
#[test]
fn an_output_outlives_the_view() {
    let mut p = page();
    let top: &str = p.settle().top();
    assert!(top.starts_with("<header>"));
}

#[test]
fn an_update_gives_several_inputs_at_once() {
    let mut p = page();
    p.settle();
    p.update(|i| {
        i.selected = "u3".into();
        i.comments = pairs(&[("u3", "Hi")]);
    });
    let s = p.settle();
    assert!(s.top_changed() && s.talk_changed());
    assert!(s.top().contains("Cy") && s.talk().contains("Cy"));
    let i = p.to_inputs();
    assert_eq!(i.users, pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]));
    assert_eq!((i.selected.as_str(), i.comments.len()), ("u3", 1));
    // the users given back as they are: nothing to do
    p.update(|i| i.users = pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]));
    assert!(!p.is_stale());
}
