//! Target: the htmx demo's board without its page (`crates/htmx-demo/src/board.graph`: the
//! list, its rows and the count of viewers; the elements left out), on the events design of
//! 2026-11-28 (`EventHandler`, `Recurrence`, topics). Hand-written first; the generator writes
//! it (README, rules R7–R10; branch `board-rows`).
//!
//! - **`In` by path**: the topics are variants by their names (`In::Moves(MovesEvent)`, an
//!   `enum` named for the list, and `In::Watching(Watching)`); a row, `board → items → k`, is
//!   `In::BoardItems(k, Toggle)`, its key first. Each kind is a struct of its fields (`Toggle`
//!   a unit struct). The arm of `moves` is one `match` on the event's kind, so it is one arm
//!   per kind (`In::Moves(MovesEvent::Add(adding))`), each binding what the program names it.
//! - **A kept struct is kept as its fields** (R7): the `Recurrence`'s `state`, `{ order, made
//!   }`, is `board_made` and the list below; the step is worked out once and each field written
//!   where it changes (`made += 1` in the arm whose words are not empty, nothing where the step
//!   gives `before` back).
//! - **An `OrderedMap` whose keys are a list the board's `Recurrence` keeps, each value made
//!   from its key, is one `Vec` of the values in the keys' order, each holding its key** (R10).
//!   `items` is `[[k, Item: { id: id[k], n: k, words: said[k] }] for k in order]`: the key is
//!   the item's `n`, so `order` is `items.iter().map(|row| row.n)` and is not kept apart. The
//!   steps of `order` (`order_step`) are done on the items in place (R8): `Add` pushes one,
//!   `Delete` `retain`s, `Up` swaps two. A key is no place in the `Vec` (rows move and go), so
//!   a row is found by its key, a walk of the rows (they are shown on a page: a few). Not a
//!   `HashMap` beside the `Vec`: nothing reads a row by key often enough to pay for one.
//! - **`moved` is a walk, done in place** (R9). The struct that names itself (`moved: { order:
//!   [second, ..later], which }`) finds the first place after the first with `which` and
//!   swaps it with the place before: `position` then `swap`.
//! - **`said[k]` is kept in the row it made** (`words`, R10): the first three are the
//!   program's texts; each later one is an `Add`'s trimmed words, made once (`typed`, the
//!   value the step's `match` names, is read once). That the new key's member of `said` is this
//!   `Add`'s words holds because `made` is `said.len` before every event: 3 at the start, and
//!   in each arm of the step one more exactly where `said` gains one (proved when compiling).
//!   `said` itself is not kept: nothing else reads it. `made` is the state's, an `i32`.
//! - **A row (`Item`) keeps what its readers need of its events** (`done`, an odd number of
//!   `Toggle`s, a `bool` flipped). A key with no row (deleted, or never made) takes nothing:
//!   the evaluator cannot be handed such an event at all (`board.items.at[0]` after `0` is
//!   deleted is `E-NO-FIELD`), so the arm does nothing for it.
//! - **`viewers.now`** is the newest `Watching`, `0` before any: an `i32` set by each.
//! - **Nothing goes outside**: `Outputs` is empty, and `new` is no `const fn` (the first rows
//!   are a `Vec`). `board.order`, `left` and `all` are worked out where they are read, from the
//!   rows (nothing reads them here).
//! - **A text is a `String`**, as every text the program keeps (the first three rows' words
//!   could be borrowed, a `Cow<'static, str>`; not worth a second kind of text here).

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

/// `Add`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Add {
    pub value: String,
}

/// `Up`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Up {
    pub which: i32,
}

/// `Delete`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Delete {
    pub which: i32,
}

/// `Toggle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Toggle;

/// `Watching`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Watching {
    pub now: i32,
}

/// `Add | Up | Delete`: what `moves` holds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MovesEvent {
    Add(Add),
    Up(Up),
    Delete(Delete),
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `board → items → k`: the row of key `k`.
    BoardItems(i32, Toggle),
    /// Into `moves`, which the board steps over.
    Moves(MovesEvent),
    /// Into `watching`, whose newest is `viewers.now`.
    Watching(Watching),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// An `Item`: its key, its words, and what it keeps of its events.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    pub n: i32,
    pub words: String,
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
    /// The program before any event: the board's first three rows.
    #[must_use]
    pub fn new() -> Self {
        let board_items = vec![
            Item { n: 0, words: "Write the page as structs".to_string(), done: false },
            Item { n: 1, words: "Run it on events".to_string(), done: false },
            Item { n: 2, words: "Open it in two windows".to_string(), done: false },
        ];
        Self { board_items, board_made: 3, viewers_now: 0 }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        match e {
            In::BoardItems(k, Toggle) => {
                if let Some(row) = self.board_items.iter_mut().find(|row| row.n == k) {
                    row.done = !row.done;
                }
            }
            In::Moves(MovesEvent::Add(adding)) => {
                let typed = adding.value.trim();
                if !typed.is_empty() {
                    let n = self.board_made;
                    self.board_items.push(Item { n, words: typed.to_string(), done: false });
                    self.board_made += 1;
                }
            }
            In::Moves(MovesEvent::Up(moving)) => {
                if let Some(i) = self.board_items.iter().skip(1).position(|row| row.n == moving.which) {
                    self.board_items.swap(i, i + 1);
                }
            }
            In::Moves(MovesEvent::Delete(gone)) => self.board_items.retain(|row| row.n != gone.which),
            In::Watching(w) => self.viewers_now = w.now,
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    /// The event as the evaluator is handed it.
    fn text(e: &In) -> String {
        match e {
            In::BoardItems(k, Toggle) => format!("Toggle: {{ to: board.items.at[{k}] }}"),
            In::Moves(MovesEvent::Add(a)) => format!("Add: {{ to: moves, value: {:?} }}", a.value),
            In::Moves(MovesEvent::Up(u)) => format!("Up: {{ to: moves, which: {} }}", u.which),
            In::Moves(MovesEvent::Delete(d)) => format!("Delete: {{ to: moves, which: {} }}", d.which),
            In::Watching(w) => format!("Watching: {{ to: watching, now: {} }}", w.now),
        }
    }

    /// `board.order`: the rows' keys, in order.
    fn board_order(app: &App) -> impl Iterator<Item = i32> + '_ {
        app.board_items.iter().map(|row| row.n)
    }

    /// `board.left`: the rows not done.
    fn board_left(app: &App) -> usize {
        app.board_items.iter().filter(|row| !row.done).count()
    }

    /// `board.all`.
    fn board_all(app: &App) -> usize {
        app.board_items.len()
    }

    fn list(xs: impl Iterator<Item = String>) -> String {
        format!("[{}]", xs.collect::<Vec<_>>().join(", "))
    }

    fn add(value: &str) -> In {
        In::Moves(MovesEvent::Add(Add { value: value.into() }))
    }

    fn up(which: i32) -> In {
        In::Moves(MovesEvent::Up(Up { which }))
    }

    /// The moves on the board: an `Add` with words is a new row last, `Up` moves a row up
    /// (not the first), `Delete` takes it out; a row toggles itself.
    #[test]
    fn the_board_follows_its_moves() {
        let mut app = App::new();
        for e in [add("  Buy milk "), In::BoardItems(1, Toggle), up(3), up(3), up(3), up(3), In::Moves(MovesEvent::Delete(Delete { which: 0 })), add("  ")] {
            app.handle(e, &mut ());
        }
        assert_eq!(board_order(&app).collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!((app.board_made, board_left(&app), board_all(&app)), (4, 2, 3));
        assert_eq!(app.board_items[0].words, "Buy milk");
        // a key with no row takes nothing
        app.handle(In::BoardItems(0, Toggle), &mut ());
        app.handle(In::Watching(Watching { now: 2 }), &mut |o: Out| match o {});
        assert_eq!((board_left(&app), app.viewers_now), (2, 2));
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
            let mut app = App::new();
            assert!(first.is_empty());
            let script = [
                add("  Buy milk "),
                In::BoardItems(1, Toggle),
                up(3),
                up(3),
                up(3),
                up(3),
                In::Moves(MovesEvent::Delete(Delete { which: 0 })),
                add("  "),
                add("Sweep"),
                In::BoardItems(4, Toggle),
                In::BoardItems(4, Toggle),
                In::BoardItems(3, Toggle),
                up(2),
                up(7),
                In::Moves(MovesEvent::Delete(Delete { which: 7 })),
                In::Watching(Watching { now: 2 }),
                In::Watching(Watching { now: 5 }),
                In::Watching(Watching { now: 1 }),
            ];
            for rust in script {
                let e = text(&rust);
                app.handle(rust, &mut ());
                assert!(ev.handle(&e).unwrap_or_else(|err| panic!("{e}: {err}")).is_empty());
                let mut show = |path: &str| ev.show(path).unwrap_or_else(|err| panic!("{e}: {path}: {err}"));
                assert_eq!(list(board_order(&app).map(|k| k.to_string())), show("board.order"), "{e}");
                assert_eq!(app.board_made.to_string(), show("board.made"), "{e}");
                assert_eq!(board_left(&app).to_string(), show("board.left"), "{e}");
                assert_eq!(board_all(&app).to_string(), show("board.all"), "{e}");
                assert_eq!(app.viewers_now.to_string(), show("viewers.now"), "{e}");
                for (i, item) in app.board_items.iter().enumerate() {
                    let at = format!("board.items.values[{i}]");
                    assert_eq!(item.n.to_string(), show(&format!("{at}.n")), "{e}: row {i}");
                    assert_eq!(format!("{:?}", item.words), show(&format!("{at}.words")), "{e}: row {i}");
                    assert_eq!(item.done.to_string(), show(&format!("{at}.done")), "{e}: row {i}");
                }
            }
            assert_eq!(list(board_order(&app).map(|k| k.to_string())), "[3, 2, 1, 4]");
            // what no input takes is refused, and changes nothing: the board takes no event
            // (it steps over `moves`), a row only its `Toggle`s, a topic only its kinds
            for e in ["Add: { to: board, value: \"y\" }", "Toggle: { to: moves }", "Add: { to: board.items.at[2], value: \"x\" }", "Delete: { to: watching, which: 2 }"] {
                assert!(ev.handle(e).is_err(), "{e}");
            }
            assert_eq!(ev.show("board.order").unwrap(), "[3, 2, 1, 4]");
        }
    }
}
