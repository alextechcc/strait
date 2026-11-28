//! Target: the htmx demo's board without its page (`crates/htmx-demo/src/board.graph`: the
//! list, its rows and the count of viewers; the elements left out), on the events design of
//! 2026-11-28 (`EventHandler`, `Recurrence`, topics). Hand-written first; the generator is to
//! be changed to match.
//!
//! - **An `OrderedMap` whose keys are a list the board's `Recurrence` keeps, each value made
//!   from its key, is one `Vec` of the values in the keys' order, each holding its key.**
//!   `items` is `[[k, Item: { id: id[k], n: k, words: said[k] }] for k in order]`: the key is
//!   the item's `n`, so `order` is `items.iter().map(|i| i.n)` and is not kept apart. The steps
//!   of `order` (`order_step`) are done on the items: `Add` pushes one, `Up` swaps two,
//!   `Delete` `retain`s. Unlike `events_todos`, a key is no place in the `Vec` (rows move and
//!   go), so a row is found by its key, a walk of the rows (they are shown on a page: a few).
//!   Not a `HashMap` beside the `Vec`: nothing reads a row by key often enough to pay for one.
//! - **`moved` is a walk, done in place.** The struct that names itself (`moved: { order:
//!   [second, ..later], which }`) finds the first place after the first with `which` and
//!   swaps it with the place before: `position` then `swap`.
//! - **`said[k]` is kept in the row it made** (`words`): the first three are the program's
//!   texts, borrowed (`Cow::Borrowed`); each later one is an `Add`'s trimmed words, made once.
//!   `said` itself is not kept: nothing else reads it. `made` is the state's, an `i32`.
//! - **A row (`Item`) keeps what its readers need of its events** (`done`, an odd number of
//!   `Toggle`s, a `bool` flipped), and is reached by `To::BoardItem(k)`, `board.items.at[k]`,
//!   the key chosen at run time. A key with no row (deleted, or never made) takes nothing:
//!   the evaluator cannot be handed such an event at all (`board.items.at[0]` after `0` is
//!   deleted is `E-NO-FIELD`), so the test does not.
//! - **A topic is a `To` of its own**: the board steps over `moves` (`Add`, `Up`, `Delete`),
//!   and `viewers.now` is the newest `Watching` handed into `watching`, `0` before any: an
//!   `i32` set by each. The board itself takes no event (a `Recurrence` has no input), and
//!   each input takes only the kinds it says (`moves` no `Toggle`, a row only `Toggle`s):
//!   anything else is refused by the runtime, and is not handed in here.

use std::borrow::Cow;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Add:      { id, value: Str };
Up:       { id, which: Int32 };
Delete:   { id, which: Int32 };
Toggle:   { id };
Watching: { id, now: Int32 };
moves:    [Add | Up | Delete; _];
watching: [Watching; _];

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

Item: EventHandler: {
    receive: None | Toggle,
    n:       Int32,
    words:   Str,
    done:    received.len % 2 == 1,
};

first_words: ["Write the page as structs", "Run it on events", "Open it in two windows"];

order_step: {
    before: { order: [Int32; _], made: Int32 },
    move:   Add | Up | Delete,
    after: match move {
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

Board: Recurrence: {
    steps: [Add | Up | Delete; _],
    state: match steps {
        []      => { order: [0, 1, 2], made: 3 },
        [m, ..] => (order_step: { before: history[1].state, move: m }).after,
    },
    order: state.order,
    made:  state.made,
};

board: Board: {
    id,
    steps: moves,
    said: [
        ..first_words,
        ..[
            w.value.trim for w: Add in steps.reversed,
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

viewers: { now: match watching { [w, ..] => w.now, [] => 0 } };
"#;

/// `first_words`.
const FIRST_WORDS: [&str; 3] = ["Write the page as structs", "Run it on events", "Open it in two windows"];

/// The inputs of the program an event can be handed into.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    /// The topic `moves`, which the board steps over.
    Moves,
    /// The topic `watching`, whose newest is `viewers.now`.
    Watching,
    /// `board.items.at[k]`: the row of key `k`.
    BoardItem(i32),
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
    /// The program before any event: the board's first three rows; nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let board_items = (0..)
            .zip(FIRST_WORDS)
            .map(|(n, words)| Item { n, words: Cow::Borrowed(words), done: false })
            .collect();
        (Self { board_items, board_made: 3, viewers_now: 0 }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside. (An
    /// event an input does not take is refused by the runtime: it is not handed in.)
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Add { to: To::Moves, value } => {
                let typed = value.trim();
                if !typed.is_empty() {
                    let n = self.board_made;
                    self.board_items.push(Item { n, words: Cow::Owned(typed.to_string()), done: false });
                    self.board_made += 1;
                }
            }
            In::Up { to: To::Moves, which } => {
                if let Some(i) = self.board_items.iter().skip(1).position(|item| item.n == which) {
                    self.board_items.swap(i, i + 1);
                }
            }
            In::Delete { to: To::Moves, which } => self.board_items.retain(|item| item.n != which),
            In::Toggle { to: To::BoardItem(k) } => {
                if let Some(item) = self.board_items.iter_mut().find(|item| item.n == k) {
                    item.done = !item.done;
                }
            }
            In::Watching { to: To::Watching, now } => self.viewers_now = now,
            other => unreachable!("refused by the runtime: {other:?}"),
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
            To::Moves => "moves".into(),
            To::Watching => "watching".into(),
            To::BoardItem(k) => format!("board.items.at[{k}]"),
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
            let script = [
                In::Add { to: To::Moves, value: "  Buy milk ".into() },
                In::Toggle { to: To::BoardItem(1) },
                In::Up { to: To::Moves, which: 3 },
                In::Up { to: To::Moves, which: 3 },
                In::Up { to: To::Moves, which: 3 },
                In::Up { to: To::Moves, which: 3 },
                In::Delete { to: To::Moves, which: 0 },
                In::Add { to: To::Moves, value: "  ".into() },
                In::Add { to: To::Moves, value: "Sweep".into() },
                In::Toggle { to: To::BoardItem(4) },
                In::Toggle { to: To::BoardItem(4) },
                In::Toggle { to: To::BoardItem(3) },
                In::Up { to: To::Moves, which: 2 },
                In::Up { to: To::Moves, which: 7 },
                In::Delete { to: To::Moves, which: 7 },
                In::Watching { to: To::Watching, now: 2 },
                In::Watching { to: To::Watching, now: 5 },
                In::Watching { to: To::Watching, now: 1 },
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
            // what no input takes is refused, and changes nothing: the board takes no event
            // (it steps over `moves`), a row only its `Toggle`s, a topic only its kinds
            for e in ["Add: { to: board, value: \"y\" }", "Toggle: { to: moves }", "Add: { to: board.items.at[2], value: \"x\" }", "Delete: { to: watching, which: 2 }"] {
                assert!(ev.handle(e).is_err(), "{e}");
            }
            assert_eq!(ev.show("board.order").unwrap(), "[3, 2, 1, 4]");
        }
    }
}
