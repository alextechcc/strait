//! Target for the reactive page (book section 15,
//! `crates/graph/examples/reactive_page/page.graph`).
//!
//! Everything about the HTML is known: the tags, the attributes, the classes, the order.
//! What is left is the database (a `HashMap`, since the ids arrive at run time), the
//! lookups, and the escaping. Each part is `Html`, given to Rust as its `html`: each is
//! written with one `write!` into one `String`, escaping as it goes.
//!
//! The struct keeps its inputs once, as given, and works its outputs out when they are read.
//! Rendering is not cheap, so each part is a cell of its own, and so is the map the users are
//! read through:
//!
//! - `db`: from each id to its place in the users list, so a name is stored once;
//! - `top`, `side`: the selected user's class and name;
//! - `talk`: the comments, each with its author's class and name;
//! - `shown`: the page's top element, `top`, `side` and `talk` put together.
//!
//! `update` forgets only what reads what changed: another user selected forgets `top` and
//! `side`, other comments `talk`, and both `shown`. New users are not enough by themselves: if
//! the map was worked out, the new one is too, and it asks one lookup for the selected user
//! and one per comment author whether the new map answers differently. Renaming a user nobody
//! shows forgets nothing.
//!
//! The cells are `OnceCell`s, so a `Page` is `Send` but not `Sync`; a `Sync` one would have a
//! `std::sync::OnceLock` per step, with the same code.
//!
//! What belongs to `page` (the lookup, the escaping table, the writers) is in a private
//! module of that name, re-exported (README, "Where the items go").

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use graph_std::VecList;

pub use page::{Page, PageInputs, PageOutputs};

mod page {
    use super::VecList;
    use core::cell::OnceCell;
    use core::convert::Infallible;
    use graph_std::text::CharMap;
    use std::collections::hash_map::{Entry, HashMap};
    use std::fmt::Write as _;
    #[cfg(test)]
    use std::{cell::Cell, thread::LocalKey};

    // ---------------------------------------------------------------- the component

    /// `UserProfile: { db, user_id }`: `user` is the lookup (`Missing` is `None`).
    #[derive(Clone, Copy)]
    struct Who<'a> {
        user_id: &'a str,
        user: Option<&'a str>,
    }

    impl<'a> Who<'a> {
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

    /// The map from id to name the page reads the users through: an id's place in the list,
    /// so each name is stored once, in the inputs. The map is `{}` when an id is given two
    /// names (`NotUnique`).
    #[derive(Clone, Debug, Default)]
    struct Db {
        at: HashMap<String, usize>,
    }

    impl Db {
        fn new(users: &[(String, String)]) -> Self {
            #[cfg(test)]
            ran(&DB_RUNS);
            let mut at = HashMap::with_capacity(users.len());
            for (i, (id, name)) in users.iter().enumerate() {
                match at.entry(id.clone()) {
                    Entry::Vacant(e) => {
                        e.insert(i);
                    }
                    Entry::Occupied(e) if users[*e.get()].1 != *name => {
                        at = HashMap::new();
                        break;
                    }
                    Entry::Occupied(_) => {}
                }
            }
            Self { at }
        }

        /// The component for `user_id`: its name in `users` (the list this map was made
        /// from), or `None` (`Missing`).
        fn who<'a>(&self, users: &'a [(String, String)], user_id: &'a str) -> Who<'a> {
            let user = self.at.get(user_id).map(|&i| users[i].1.as_str());
            Who { user_id, user }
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
        pub shown: String,
    }

    #[derive(Clone, Debug)]
    pub struct Page {
        inputs: PageInputs,
        db: OnceCell<Db>,
        top: OnceCell<String>,
        side: OnceCell<String>,
        talk: OnceCell<String>,
        shown: OnceCell<String>,
    }

    // How many times each step was worked out on this thread, for the tests.
    #[cfg(test)]
    thread_local! {
        pub(super) static DB_RUNS: Cell<u32> = const { Cell::new(0) };
        pub(super) static TOP_RUNS: Cell<u32> = const { Cell::new(0) };
        pub(super) static SIDE_RUNS: Cell<u32> = const { Cell::new(0) };
        pub(super) static TALK_RUNS: Cell<u32> = const { Cell::new(0) };
        pub(super) static VIEW_RUNS: Cell<u32> = const { Cell::new(0) };
    }

    #[cfg(test)]
    fn ran(step: &'static LocalKey<Cell<u32>>) {
        step.with(|n| n.set(n.get() + 1));
    }

    impl Page {
        /// Nothing to test; works nothing out.
        #[must_use]
        pub const fn new(inputs: PageInputs) -> Self {
            Self {
                inputs,
                db: OnceCell::new(),
                top: OnceCell::new(),
                side: OnceCell::new(),
                talk: OnceCell::new(),
                shown: OnceCell::new(),
            }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PageInputs {
            &self.inputs
        }

        /// Changes the inputs at once: `f` changes any of them. What reads an input that
        /// changed is forgotten, to be worked out again when read. New users reach the
        /// selected user if their entry changed and the comments if any author's did: one
        /// lookup each in the old and the new map, not a rendering.
        pub fn update(&mut self, f: impl FnOnce(&mut PageInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            let new = &self.inputs;
            let mut who = old.selected != new.selected;
            let mut talk = old.comments != new.comments;
            // The parts read the users only through the map: with no map, none is worked out.
            // With one, and something left to keep, the new map is made to compare with.
            if old.users != new.users {
                if let Some(was) = self.db.take().filter(|_| !(who && talk)) {
                    let db = Db::new(new.users.as_slice());
                    let differs = |id: &str| was.who(old.users.as_slice(), id).user != db.who(new.users.as_slice(), id).user;
                    // (what is forgotten anyway is not asked)
                    who = who || differs(&new.selected);
                    talk = talk || new.comments.iter().any(|(author, _)| differs(author));
                    let _ = self.db.set(db);
                }
            }
            if who {
                self.top.take();
                self.side.take();
            }
            if talk {
                self.talk.take();
            }
            if who || talk {
                self.shown.take();
            }
        }

        /// `update(|i| i.users = v)`.
        pub fn set_users(&mut self, v: impl Into<VecList<(String, String)>>) {
            self.update(|i| i.users = v.into());
        }

        /// `update(|i| i.selected = v)`.
        pub fn set_selected(&mut self, v: impl Into<String>) {
            self.update(|i| i.selected = v.into());
        }

        /// `update(|i| i.comments = v)`.
        pub fn set_comments(&mut self, v: impl Into<VecList<(String, String)>>) {
            self.update(|i| i.comments = v.into());
        }

        fn db(&self) -> &Db {
            self.db.get_or_init(|| Db::new(self.inputs.users.as_slice()))
        }

        /// The selected user.
        fn who(&self) -> Who<'_> {
            self.db().who(self.inputs.users.as_slice(), &self.inputs.selected)
        }

        pub fn top(&self) -> &str {
            self.top.get_or_init(|| {
                #[cfg(test)]
                ran(&TOP_RUNS);
                let w = self.who();
                format!("<header>Signed in as <span class=\"{}\">{}</span></header>", w.class(), esc(w.shown()))
            })
        }

        pub fn side(&self) -> &str {
            self.side.get_or_init(|| {
                #[cfg(test)]
                ran(&SIDE_RUNS);
                let w = self.who();
                format!(
                    "<aside class=\"profile\">Profile: <span class=\"{}\">{}</span></aside>",
                    w.class(),
                    esc(w.shown())
                )
            })
        }

        pub fn talk(&self) -> &str {
            self.talk.get_or_init(|| {
                #[cfg(test)]
                ran(&TALK_RUNS);
                let (db, users) = (self.db(), self.inputs.users.as_slice());
                let mut s = String::from("<ul class=\"comments\">");
                for (author, words) in self.inputs.comments.iter() {
                    let w = db.who(users, author);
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
            })
        }

        /// `shown`'s `html`: its parts, in one `String` of the length it will have.
        pub fn shown(&self) -> &str {
            self.shown.get_or_init(|| {
                #[cfg(test)]
                ran(&VIEW_RUNS);
                ["<main>", self.top(), "<div class=\"body\">", self.side(), self.talk(), "</div></main>"].concat()
            })
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> PageOutputs {
            PageOutputs {
                side: self.side().to_owned(),
                talk: self.talk().to_owned(),
                top: self.top().to_owned(),
                shown: self.shown().to_owned(),
            }
        }
    }

    graph_runtime::impl_graph!(Page, PageInputs, PageOutputs, Infallible, ok, cells [db, top, side, talk, shown]);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/reactive_page.rs`

use std::cell::Cell;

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

/// How many times each step was worked out on this thread: `(db, top, side, talk, shown)`.
fn runs() -> (u32, u32, u32, u32, u32) {
    use page::{DB_RUNS, SIDE_RUNS, TALK_RUNS, TOP_RUNS, VIEW_RUNS};
    let n = |k: &'static std::thread::LocalKey<Cell<u32>>| k.with(Cell::get);
    (n(&DB_RUNS), n(&TOP_RUNS), n(&SIDE_RUNS), n(&TALK_RUNS), n(&VIEW_RUNS))
}

#[test]
fn the_page_shows_each_user_by_name() {
    let p = page();
    assert_eq!(p.top(), "<header>Signed in as <span class=\"user\">Ann</span></header>");
    assert_eq!(
        p.side(),
        "<aside class=\"profile\">Profile: <span class=\"user\">Ann</span></aside>"
    );
    assert_eq!(
        p.talk(),
        "<ul class=\"comments\">\
         <li><span class=\"user\">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>\
         <li><span class=\"user\">Ann</span>Thanks.</li>\
         <li><span class=\"user missing\">u9</span>Who am I?</li></ul>"
    );
    assert!(p.shown().starts_with("<main><header>"));
    assert_eq!(
        p.shown(),
        format!("<main>{}<div class=\"body\">{}{}</div></main>", p.top(), p.side(), p.talk())
    );
}

/// Reading one part works out only the steps it reads; `shown` reads them all.
#[test]
fn reading_a_part_works_out_only_its_steps() {
    let p = page();
    assert_eq!(runs(), (0, 0, 0, 0, 0), "`new` works nothing out");
    p.top();
    assert_eq!(runs(), (1, 1, 0, 0, 0), "`top` reads the map and the selected user");
    p.talk();
    assert_eq!(runs(), (1, 1, 0, 1, 0), "the map is worked out once");
    p.shown();
    assert_eq!(runs(), (1, 1, 1, 1, 1), "`shown` works out `side`, the one part not yet read");
    let _ = p.to_outputs();
    assert_eq!(runs(), (1, 1, 1, 1, 1));
}

#[test]
fn an_update_forgets_only_what_reads_what_changed() {
    let mut p = page();
    let _ = p.to_outputs();
    assert_eq!(runs(), (1, 1, 1, 1, 1));
    // a user with no comment and not selected: the new map is made, nothing shown is redone
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    let _ = p.to_outputs();
    assert_eq!(runs(), (2, 1, 1, 1, 1));
    // the author of a comment: the comments are written again, the header is not
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    assert!(p.talk().contains("Bob"));
    let _ = p.to_outputs();
    assert_eq!(runs(), (3, 1, 1, 2, 2));
    // another user selected: the header and the sidebar, not the comments
    p.set_selected("u2");
    assert!(p.top().contains("Bob"));
    let _ = p.to_outputs();
    assert_eq!(runs(), (3, 2, 2, 2, 3));
    // the comments given as they are: nothing
    p.set_comments(p.inputs().comments.clone());
    let _ = p.to_outputs();
    assert_eq!(runs(), (3, 2, 2, 2, 3));
}

/// New users before anything was read: nothing was worked out, so nothing is compared.
#[test]
fn new_users_before_a_read_make_no_map() {
    let mut p = page();
    p.set_users(pairs(&[("u1", "Annie")]));
    assert_eq!(runs(), (0, 0, 0, 0, 0));
    assert!(p.top().contains(">Annie<"));
}

#[test]
fn an_id_given_twice_with_two_names_leaves_nobody_known() {
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Annie")]));
    assert!(p.top().contains("user missing"));
    // the same name twice is one entry
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Ann")]));
    assert!(p.top().contains("\"user\">Ann<"));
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

/// A text output borrows from the page, which keeps it until an update forgets it.
#[test]
fn an_output_is_lent_by_the_page() {
    let p = page();
    let (top, shown): (&str, &str) = (p.top(), p.shown());
    assert!(shown.starts_with("<main>") && shown.contains(top));
}

#[test]
fn an_update_gives_several_inputs_at_once() {
    let mut p = page();
    let _ = p.to_outputs();
    p.update(|i| {
        i.selected = "u3".into();
        i.comments = pairs(&[("u3", "Hi")]);
    });
    assert!(p.top().contains("Cy") && p.talk().contains("Cy"));
    let i = p.inputs();
    assert_eq!(i.users, pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]));
    assert_eq!((i.selected.as_str(), i.comments.len()), ("u3", 1));
    let _ = p.to_outputs();
    let before = runs();
    // the users given back as they are: nothing is forgotten
    p.update(|i| i.users = pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]));
    let _ = p.to_outputs();
    assert_eq!(runs(), before);
}
