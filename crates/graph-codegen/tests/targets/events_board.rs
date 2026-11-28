//! Target: the htmx demo's board without its page (`crates/htmx-demo/src/board.graph`: the
//! list, its rows and the count of viewers; the elements left out). Hand-written first; the
//! generator is to be changed to match.
//!
//! - **An `OrderedMap` whose keys are a list the `Machine` keeps, each value made from its
//!   key, is one `Vec` of the values in the keys' order, each holding its key.** `items` is
//!   `[[k, Item: { id: id[k], n: k, words: said[k] }] for k in order]`: the key is the
//!   item's `n`, so `order` is `items.iter().map(|i| i.n)` and is not kept apart. The steps
//!   of `order` are done on the items: `Add` pushes one, `Up` swaps two, `Delete` `retain`s.
//!   Unlike `events_todos`, a key is no place in the `Vec` (rows move and go), so a row is
//!   found by its key, a walk of the rows (they are shown on a page: a few). Not a `HashMap`
//!   beside the `Vec`: nothing reads a row by key often enough to pay for one.
//! - **`moved` is a walk, done in place.** The struct that names itself (`moved: { order:
//!   [second, ..later], which }`) finds the first place after the first with `which` and
//!   swaps it with the place before: `position` then `swap`.
//! - **`said[k]` is kept in the row it made** (`words`): the first three are the program's
//!   texts, borrowed (`Cow::Borrowed`); each later one is an `Add`'s trimmed words, made once.
//!   `said` itself is not kept: nothing else reads it. `made` is the `Machine`'s, an `i32`.
//! - **A row (`Item`) keeps what its readers need of its events** (`done`, an odd number of
//!   `Toggle`s, a `bool` flipped: rule 14), and is reached by `To::BoardItem(k)`,
//!   `board.items.at[k]`, the key chosen at run time (rule 9). A key with no row (deleted,
//!   or never made) is heard by nobody here; the evaluator cannot be handed such an event at
//!   all (`board.items.at[0]` after `0` is deleted is `E-NO-FIELD`), so the test does not.
//! - **A channel is a `To::Topic` compared as text** (rule 7): the board hears `"order"`,
//!   `viewers` hears `"watching"` (it has no id: a channel is the only way to it).
//!   `viewers.now` is `[…][-1] ?? 0`: an `i32` set by each `Watching`, starting at 0 (rule 11).

use std::borrow::Cow;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Add:      { id, value: Str };
Up:       { id, which: Int32 };
Delete:   { id, which: Int32 };
Toggle:   { id };
Watching: { id, now: Int32 };

moved: {
    order: [Int32; _],
    which: Int32,
    list: [Int32; _]: match order {
        [first, second, ..later] => match second == which {
            true  => [second, first, ..later],
            false => [first, ..(moved: { order: [second, ..later], which }).list],
        },
        short => short,
    },
};

Item: Receiver: {
    n:     Int32,
    words: Str,
    done:  [t for t: Toggle in events_in].len % 2 == 1,
};

first_words: ["Write the page as structs", "Run it on events", "Open it in two windows"];

Board: Machine: {
    on: [Add, Up, Delete],
    { order: [Int32; _], made: Int32 }: match event {
        Init => { order: [0, 1, 2], made: 3 },
        adding: Add => match adding.value.trim {
            ""    => before,
            typed => { order: [..before.order, before.made], made: before.made + 1 },
        },
        moving: Up => {
            order: (moved: { order: before.order, which: moving.which }).list,
            made:  before.made,
        },
        gone: Delete => {
            order: [
                k for k in before.order,
                keep in match k == gone.which { true => [], false => [k] },
            ],
            made: before.made,
        },
    },
};

board: Board: Receiver: {
    id,
    listens_to: ["order"],
    said: [
        ..first_words,
        ..[
            w.value.trim for w: Add in events_in,
            keep in match w.value.trim { "" => [], _ => [w] },
        ],
    ],
    items: OrderedMap: { pairs: [
        [k, Item: { id: id[k], n: k, words: said[k] }]
        for k in order
    ] },
    left: [one for one: { done: false } in items.values].len,
    all:  items.values.len,
};

viewers: Receiver: {
    listens_to: ["watching"],
    now:        [w.now for w: Watching in events_in][-1] ?? 0,
};
"#;

/// `first_words`.
const FIRST_WORDS: [&str; 3] = ["Write the page as structs", "Run it on events", "Open it in two windows"];

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Board,
    /// `board.items.at[k]`: the row of key `k`.
    BoardItem(i32),
    /// A channel: the board hears `"order"`, `viewers` hears `"watching"`.
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Add { to: To, value: String },
    Up { to: To, which: i32 },
    Delete { to: To, which: i32 },
    Toggle { to: To },
    Watching { to: To, now: i32 },
}

/// An event the program sends outside: none here.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// An `Item`: its key, its words, and what it keeps of its events.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    pub n: i32,
    pub words: Cow<'static, str>,
    /// An odd number of `Toggle`s heard.
    pub done: bool,
}

/// The program running: the board's rows in order, how many it has made, and the viewers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `board.items`, in `board.order`.
    board_items: Vec<Item>,
    /// `board.made`.
    board_made: i32,
    /// `viewers.now`.
    viewers_now: i32,
}

impl App {
    /// Hands in `Start`: the board's first three rows; nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let board_items = (0..)
            .zip(FIRST_WORDS)
            .map(|(n, words)| Item { n, words: Cow::Borrowed(words), done: false })
            .collect();
        (Self { board_items, board_made: 3, viewers_now: 0 }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let board = |to: &To| matches!(to, To::Board) || matches!(to, To::Topic(t) if t == "order");
        match event {
            In::Add { to, value } if board(&to) => {
                let typed = value.trim();
                if !typed.is_empty() {
                    let n = self.board_made;
                    self.board_items.push(Item { n, words: Cow::Owned(typed.to_string()), done: false });
                    self.board_made += 1;
                }
            }
            In::Up { to, which } if board(&to) => {
                if let Some(i) = self.board_items.iter().skip(1).position(|item| item.n == which) {
                    self.board_items.swap(i, i + 1);
                }
            }
            In::Delete { to, which } if board(&to) => self.board_items.retain(|item| item.n != which),
            In::Toggle { to: To::BoardItem(k) } => {
                if let Some(item) = self.board_items.iter_mut().find(|item| item.n == k) {
                    item.done = !item.done;
                }
            }
            In::Watching { to: To::Topic(t), now } if t == "watching" => self.viewers_now = now,
            // heard and changing nothing (a row hears only `Toggle`s, the board none), or
            // heard by nobody
            _ => {}
        }
        Vec::new()
    }

    /// `board.order`.
    fn board_order(&self) -> impl Iterator<Item = i32> + '_ {
        self.board_items.iter().map(|item| item.n)
    }

    /// `board.left`: the rows not done.
    fn board_left(&self) -> usize {
        self.board_items.iter().filter(|item| !item.done).count()
    }

    /// `board.all`.
    fn board_all(&self) -> usize {
        self.board_items.len()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn to_text(to: &To) -> String {
        match to {
            To::Board => "board".into(),
            To::BoardItem(k) => format!("board.items.at[{k}]"),
            To::Topic(t) => format!("{t:?}"),
        }
    }

    fn text(e: &In) -> String {
        match e {
            In::Add { to, value } => format!("Add: {{ to: {}, value: {value:?} }}", to_text(to)),
            In::Up { to, which } => format!("Up: {{ to: {}, which: {which} }}", to_text(to)),
            In::Delete { to, which } => format!("Delete: {{ to: {}, which: {which} }}", to_text(to)),
            In::Toggle { to } => format!("Toggle: {{ to: {} }}", to_text(to)),
            In::Watching { to, now } => format!("Watching: {{ to: {}, now: {now} }}", to_text(to)),
        }
    }

    fn list(xs: impl Iterator<Item = String>) -> String {
        format!("[{}]", xs.collect::<Vec<_>>().join(", "))
    }

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        /// The Rust and the evaluator agree, event by event: nothing is sent, the board's order,
        /// counts and rows are the same, and so is the count of viewers.
        #[test]
        #[ignore = "slow: the full tier"]
        fn the_app_and_the_evaluator_agree() {
            let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
            let (mut app, start) = App::new();
            assert!(first.is_empty() && start.is_empty());
            let order = || To::Topic("order".into());
            let script = [
                In::Add { to: To::Board, value: "  Buy milk ".into() },
                In::Toggle { to: To::BoardItem(1) },
                In::Up { to: order(), which: 3 },
                In::Up { to: order(), which: 3 },
                In::Up { to: order(), which: 3 },
                In::Up { to: order(), which: 3 },
                In::Delete { to: order(), which: 0 },
                In::Add { to: order(), value: "  ".into() },
                In::Add { to: order(), value: "Sweep".into() },
                In::Toggle { to: To::BoardItem(4) },
                In::Toggle { to: To::BoardItem(4) },
                In::Toggle { to: To::BoardItem(3) },
                In::Up { to: To::Board, which: 2 },
                In::Up { to: To::Board, which: 7 },
                In::Delete { to: To::Board, which: 7 },
                In::Watching { to: To::Topic("watching".into()), now: 2 },
                In::Watching { to: To::Board, now: 5 },
                In::Watching { to: To::Topic("watching".into()), now: 1 },
                // heard and changing nothing, or heard by nobody
                In::Toggle { to: To::Board },
                In::Add { to: To::BoardItem(2), value: "x".into() },
                In::Add { to: To::Topic("all".into()), value: "y".into() },
                In::Delete { to: To::Topic("watching".into()), which: 2 },
            ];
            for rust in script {
                let e = text(&rust);
                assert!(app.handle(rust).is_empty());
                assert!(ev.handle(&e).unwrap_or_else(|err| panic!("{e}: {err}")).is_empty());
                let mut show = |path: &str| ev.show(path).unwrap_or_else(|err| panic!("{e}: {path}: {err}"));
                assert_eq!(list(app.board_order().map(|k| k.to_string())), show("board.order"), "{e}");
                assert_eq!(app.board_made.to_string(), show("board.made"), "{e}");
                assert_eq!(app.board_left().to_string(), show("board.left"), "{e}");
                assert_eq!(app.board_all().to_string(), show("board.all"), "{e}");
                assert_eq!(app.viewers_now.to_string(), show("viewers.now"), "{e}");
                for (i, item) in app.board_items.iter().enumerate() {
                    let at = format!("board.items.values[{i}]");
                    assert_eq!(item.n.to_string(), show(&format!("{at}.n")), "{e}: row {i}");
                    assert_eq!(format!("{:?}", item.words), show(&format!("{at}.words")), "{e}: row {i}");
                    assert_eq!(item.done.to_string(), show(&format!("{at}.done")), "{e}: row {i}");
                }
            }
            assert_eq!(list(app.board_order().map(|k| k.to_string())), "[3, 2, 1, 4]");
        }
    }
}
