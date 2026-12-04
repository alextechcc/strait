//! The event runtime (`book::events`): the twelve cases of `DESIGN_EVENTS.md`, section 7, and
//! the router, handed events one at a time and checked against what the program shows and
//! sends; the run's order, what a step sees, where an event with no `to` goes, replies,
//! values watched with `Changed`, the limit. The views of the cases are left out here (a page needs
//! `html.graph`; `graph-html`'s tests run case 11 and the clicks).
//!
//! Lists of events are newest first; `[e, ..]` is the newest and the rest (the design's bare
//! `[e, ..]` comes with the syntax for it).

use graph_compiler::book::events::{App, Sent};
use graph_compiler::Source;

fn app(src: &str) -> (App, Vec<String>) {
    match App::new(src) {
        Ok((a, first)) => (a, texts(&first)),
        Err(e) => panic!("{e}"),
    }
}

fn texts(s: &[Sent]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

fn show(app: &mut App, path: &str) -> String {
    app.show(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn handle(app: &mut App, event: &str) -> Vec<String> {
    texts(&app.handle(event).unwrap_or_else(|e| panic!("{event}: {e}")))
}

fn handle_into(app: &mut App, input: &str, event: &str) -> Vec<String> {
    texts(&app.handle_into(input, event).unwrap_or_else(|e| panic!("{input} ← {event}: {e}")))
}

/// The value of `expr` in a plain compile of `src` (no runtime).
fn value(src: &str, expr: &str) -> String {
    let p = Source::text(&format!("{src}\nasked: {expr};")).evaluate().unwrap_or_else(|e| panic!("{e}"));
    p.show("asked").unwrap_or_else(|e| panic!("{expr}: {e}"))
}

// ------------------------------------------------------------------ 1. a click counter

const COUNTER: &str = r#"
OnClick: { id };
Counter: EventHandler: { event: Init | OnClick, count: events.len };
counter: Counter: { id };
"#;

#[test]
fn case_1_a_click_counter_counts_its_input() {
    let (mut a, first) = app(COUNTER);
    assert!(first.is_empty(), "{first:?}");
    assert_eq!(show(&mut a, "counter.count"), "0");
    assert!(handle(&mut a, "OnClick: { to: counter }").is_empty());
    assert_eq!(show(&mut a, "counter.count"), "1");
    // into the input by its name, as a host hands it in
    assert!(handle_into(&mut a, "counter", "OnClick").is_empty());
    assert_eq!(show(&mut a, "counter.count"), "2");
    assert!(a.inputs().contains(&"counter".to_string()), "{:?}", a.inputs());
    // each arrived event has its place, newest first
    assert_eq!(show(&mut a, "[e.place for e in counter.events]"), "[1, 0]");
}

// ------------------------------------------------------------------ 2. a button on another counter

const PANEL: &str = r#"
OnClick: { id };
Increment: { id };
Counter: EventHandler: { event: Init | OnClick | Increment, count: events.len };
counter: Counter: { id };
panel: EventHandler: { id, send: match event { _: OnClick => Increment: { to: counter }, _ => None } };
"#;

#[test]
fn case_2_a_button_that_counts_on_another_counter() {
    let (mut a, _) = app(PANEL);
    assert!(handle(&mut a, "OnClick: { to: panel }").is_empty());
    assert_eq!(show(&mut a, "counter.count"), "1");
    handle(&mut a, "OnClick: { to: panel }");
    assert_eq!(show(&mut a, "counter.count"), "2");
    assert_eq!(
        a.log(),
        vec![
            "host → OnClick: { to: panel }",
            "panel → Increment: { to: counter }",
            "host → OnClick: { to: panel }",
            "panel → Increment: { to: counter }",
        ]
    );
}

#[test]
fn an_input_refuses_an_event_outside_its_set() {
    // case 2 as first written: case 1's counter takes only clicks
    let src = PANEL.replace("event: Init | OnClick | Increment, count", "event: Init | OnClick, count");
    let (mut a, _) = app(&src);
    let e = a.handle("OnClick: { to: panel }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-REFUSED", "{e}");
    assert!(e.message.contains("Increment") && e.message.contains("counter"), "{e}");
}

/// What a value takes is what its `match event`s name (OPEN_QUESTIONS 134, option 3): no list
/// says it a second time. Several `match event`s take what they name together; an event of a
/// kind none names is refused; a bare name that names no kind does not build.
const CLICKS: &str = r#"
Click: { id }; Reset: { id }; Shout: { id }; Bump: { id };
Clicks: EventHandler: {
    count: match event { Init => 0, Click => state.count + 1, Reset => 0, _ => state.count },
    heard: match event { Init => "", Shout => "shout", _ => state.heard },
};
clicks: Clicks: { id };
"#;

#[test]
fn a_value_takes_the_kinds_its_arms_name() {
    let (mut a, _) = app(CLICKS);
    handle(&mut a, "Click: { to: clicks }");
    handle(&mut a, "Click: { to: clicks }");
    assert_eq!(show(&mut a, "clicks.count"), "2");
    handle(&mut a, "Reset: { to: clicks }");
    assert_eq!(show(&mut a, "clicks.count"), "0");
    // the other `match event` names `Shout`: the value takes it too
    handle(&mut a, "Shout: { to: clicks }");
    assert_eq!(show(&mut a, "clicks.heard"), "\"shout\"");
    assert_eq!(show(&mut a, "clicks.events.len"), "4");
    // no arm names `Bump`: refused
    let e = a.handle("Bump: { to: clicks }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-REFUSED", "{e}");
}

#[test]
fn a_bare_name_in_an_event_match_that_names_no_kind_does_not_build() {
    // a misspelt kind would otherwise be a new name, taking every event
    let typo = CLICKS.replace("Reset => 0", "Rest => 0");
    let e = Source::text(&typo).evaluate().err().expect("`Rest` names no kind");
    assert_eq!(e.code, "E-EVENT-KIND", "{e}");
    assert!(e.message.contains("`Rest`") && e.to_string().contains("Reset"), "{e}");
    // a name in scope that is no kind of event
    let number = CLICKS.replace("Reset => 0", "limit => 0").replace("Clicks: EventHandler", "limit: 3;\nClicks: EventHandler");
    let e = Source::text(&number).evaluate().err().expect("`limit` is no kind");
    assert_eq!(e.code, "E-EVENT-KIND", "{e}");
}

#[test]
fn a_value_says_what_it_takes_by_narrowing_event() {
    // OPEN_QUESTIONS 154: `event: Init | OnClick` says it, for a value that only counts
    let src = "OnClick: { id };\nOther: { id };\nCounter: EventHandler: { event: Init | OnClick, count: events.len };\ncounter: Counter: { id };\n";
    let (mut a, _) = app(src);
    handle(&mut a, "OnClick: { to: counter }");
    handle(&mut a, "OnClick: { to: counter }");
    assert_eq!(show(&mut a, "counter.count"), "2");
    let e = a.handle("Other: { to: counter }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-REFUSED", "{e}");
    // the old form, the set of its `events`, is refused with the new one as help
    let old = src.replace("event: Init | OnClick,", "events: [OnClick; _],");
    let e = Source::text(&old).evaluate().err().expect("the old form is refused");
    assert_eq!(e.code, "E-EVENTS-LIST", "{e}");
    assert!(e.to_string().contains("event: Init | OnClick"), "{e}");
    // `Init` left out: its event at the start is `Init`
    let no_init = src.replace("event: Init | OnClick,", "event: OnClick,");
    let e = Source::text(&no_init).evaluate().err().expect("no `Init`");
    assert_eq!(e.code, "E-EVENT-KIND", "{e}");
    // an arm that names a kind outside the set
    let outside = src.replace("count: events.len", "count: match event { Init => 0, Other => 1, _ => state.count + 1 }");
    let e = Source::text(&outside).evaluate().err().expect("`Other` is outside");
    assert_eq!(e.code, "E-EVENT-KIND", "{e}");
}

#[test]
fn a_watch_is_named_by_its_arm() {
    // `Changed: { watched: … }` in an arm watches that value; the arm takes its changes
    let src = r#"
Bump: { id }; Big: { id };
outside: Entity: { id };
counter: EventHandler: { id, event: Init | Bump, count: events.len };
big: EventHandler: { id, send: match event { Changed: { watched: counter.count >= 2, new: true } => Big: { to: outside }, _ => None } };
"#;
    let (mut a, first) = app(src);
    assert!(first.is_empty(), "{first:?}");
    assert!(handle(&mut a, "Bump: { to: counter }").is_empty());
    assert_eq!(handle(&mut a, "Bump: { to: counter }"), vec!["Big: { to: outside }"]);
    assert!(handle(&mut a, "Bump: { to: counter }").is_empty());
}

// ------------------------------------------------------------------ 3. a log of a topic

const LOG: &str = r#"
Notice: { id, text: Str };
notices: [Notice; _];
log: { lines: [n.text for n in notices[0..2]] };
"#;

#[test]
fn case_3_a_log_reads_the_newest_of_a_topic() {
    let (mut a, _) = app(LOG);
    assert_eq!(show(&mut a, "log.lines"), "[]");
    handle(&mut a, "Notice: { to: notices, text: \"a\" }");
    handle_into(&mut a, "notices", "Notice: { text: \"b\" }");
    handle(&mut a, "Notice: { to: notices, text: \"c\" }");
    // newest first: the newest two are a slice from the front
    assert_eq!(show(&mut a, "log.lines"), r#"["c", "b"]"#);
    assert_eq!(show(&mut a, "notices.len"), "3");
}

// ------------------------------------------------------------------ 4. a door, several doors

const DOOR: &str = r#"
Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: EventHandler: {
    status: match event {
        Init                    => Closed,
        e: Push | Lock | Unlock => match [state.status, e] {
            [Closed, Push]   => Open,
            [Open,   Push]   => Closed,
            [Closed, Lock]   => Locked,
            [Locked, Unlock] => Closed,
            [s, _]           => s,
        },
    },
};
front_door: Door: { id };
back_door:  Door: { id };

check: (Door: { events: [Lock, Push, Push] }).status;
check: Locked;
"#;

#[test]
fn case_4_a_door_given_its_steps_by_hand() {
    // newest first: Push, Push, then Lock
    assert_eq!(value(DOOR, "(Door: { events: [Lock, Push, Push] }).status"), "Locked");
    assert_eq!(value(DOOR, "(Door: { events: [] }).status"), "Closed");
    assert_eq!(value(DOOR, "(Door: { events: [Push] }).state.status"), "Closed");
    assert_eq!(value(DOOR, "(Door: { events: [Push, Push] }).states[-1].status"), "Closed");
    assert_eq!(value(DOOR, "(Door: { events: [Push, Push] }).states.len"), "2");
    // a Push while locked changes nothing
    assert_eq!(value(DOOR, "(Door: { events: [Push, Lock] }).status"), "Locked");
    // the program's own `check`s hold (else it would not build)
    assert!(Source::text(DOOR).evaluate().is_ok());
    let wrong = DOOR.replace("check: Locked;", "check: Open;");
    assert!(Source::text(&wrong).evaluate().is_err());
}

/// `Init` is every handler's first event (OPEN_QUESTIONS 135): nobody writes `None` in what a
/// handler takes, and start values go in an `Init =>` arm. A `match event` with no arm for
/// `Init` has no value at the start: given its steps it has one, given none it has none, and
/// a program holding such a handler does not start.
#[test]
fn init_is_every_handlers_first_event() {
    let src = "Typed: { id, text: Str };\nField: EventHandler: { text: match event { Init => \"\", t: Typed => t.text } };";
    assert_eq!(value(src, r#"(Field: { events: [Typed: { text: "Ann" }] }).text"#), r#""Ann""#);
    assert_eq!(value(src, "(Field: { events: [] }).text"), r#""""#);
    // the event at the start is `Init`, never among `events`
    assert_eq!(value(src, "(Field: { events: [] }).event is Init"), "true");
    assert_eq!(value(src, "(Field: { events: [] }).events.len"), "0");
    // a bare kind in a pattern is matched as that set, as `_: Init` is
    let bare = "Typed: { id, text: Str };\nField: EventHandler: { n: match event { _: Init => 0, Typed => 1 } };";
    assert_eq!(value(bare, "(Field: { events: [] }).n"), "0");
    assert_eq!(value(bare, r#"(Field: { events: [Typed: { text: "a" }] }).n"#), "1");
    // with no `Init` arm, the arms do not cover what `event` may be: refused when checked
    let partial = "Typed: { id, text: Str };\nField: EventHandler: { text: match event { t: Typed => t.text } };";
    let e = Source::text(partial).evaluate().err().expect("an `Init` left out");
    assert!(e.code == "E-MATCH" && e.to_string().contains("{ id: Init }"), "{e}");
    // the door's start and its steps in one `match`; `state` (the door before this event)
    // is read only in the arms after `Init`
    assert_eq!(value(DOOR, "(Door: { events: [] }).event is Init"), "true");
    assert_eq!(value(DOOR, "(Door: { events: [Push] }).state.event is Init"), "true");
    // a program that holds a handler with no `Init` arm does not start
    let lonely = r#"
Ping: { id }; Pong: { id };
pager: Entity: { id };
echo: EventHandler: { id, send: match event { _: Ping => Pong: { to: pager } } };
"#;
    assert!(App::new(lonely).is_err());
    let (mut a, first) = app(&lonely.replace("} } };", "}, Init => None } };"));
    assert!(first.is_empty(), "{first:?}");
    assert_eq!(handle(&mut a, "Ping: { to: echo }").len(), 1);
    if let Err(e) = Source::text(&lonely.replace("} } };", "}, Init => None } };")).lower() {
        panic!("{e}");
    }
}

#[test]
fn a_watcher_takes_its_changes_and_init_when_compiled() {
    // with no event (`cargo graph lint`), a watcher's `event` is a `Changed` or `Init`, so
    // an arm for each covers it (the `Changed`s it steps on are about the value as it was)
    let src = r#"
Push: { id };
Closed: id; Open: id;
Door: EventHandler: {
    status: match event {
        Init => Closed,
        Push => match state.status { Closed => Open, Open => Closed },
    },
};
front_door: Door: { id };
DoorMoved: { id, old: Closed | Open | None, new: Closed | Open };
notices:   [DoorMoved; _];
door_log:  EventHandler: { id,
    send: match event { c: Changed: { watched: front_door.status } => DoorMoved: { to: notices, old: c.old, new: c.new }, Init => None } };
"#;
    if let Err(e) = Source::text(src).lower() {
        panic!("{e}");
    }
    let (mut a, _) = app(src);
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "notices[0].new"), "Open");
}

#[test]
fn a_watchers_received_holds_the_changes_of_what_it_watches_when_compiled() {
    // with no event (`cargo graph lint`), what a watcher took is a list of the `Changed`s
    // of the value it watches (each with `old` and `new`), as its `event` says: walked whole
    // or in part (`events[0..100]`, a part as the program runs)
    let src = r#"
Warmer: { id };
room: EventHandler: { id, event: Init | Warmer, temperature: 20 + [w for w: Warmer in events].len };
temperatures: EventHandler: { id, event: Init | (Changed: { watched: room.temperature }) };
log:    [f"{c.old or \"nothing\"} to {c.new}" for c in temperatures.events];
newest: [f"{c.old or \"nothing\"} to {c.new}" for c in temperatures.events[0..100]];
"#;
    if let Err(e) = Source::text(src).lower() {
        panic!("{e}");
    }
    let (mut a, _) = app(src);
    handle(&mut a, "Warmer: { to: room }");
    assert_eq!(show(&mut a, "newest[0]"), "\"20 to 21\"");
}

#[test]
fn case_4_doors_step_on_their_own_inputs() {
    let (mut a, _) = app(DOOR);
    assert_eq!(show(&mut a, "front_door.status"), "Closed");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "front_door.status"), "Open");
    assert_eq!(show(&mut a, "back_door.status"), "Closed");
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Lock: { to: front_door }");
    assert_eq!(show(&mut a, "front_door.status"), "Locked");
    assert_eq!(show(&mut a, "front_door.state.status"), "Closed");
    assert_eq!(show(&mut a, "front_door.states[1].status"), "Open");
    assert_eq!(show(&mut a, "front_door.states[-1].status"), "Closed");
    assert_eq!(show(&mut a, "front_door.states.len"), "3");
    // a copy is the same thing
    assert_eq!(show(&mut a, "front_door.state.id == front_door.id"), "true");
}

// ------------------------------------------------------------------ 5. an exponential filter

const FILTER: &str = r#"
Reading: { id, value: Number | F64 };
ExpFilter: {
    smoothing: Rational: >= 0: <= 1,
    initial:   Number | F64,
    smoothed[readings: [Reading; _]]: Number | F64: match readings {
        []          => initial,
        [r, ..rest] => smoothed[rest] * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
filter:  ExpFilter: { smoothing: 0.2, initial: 20 };
room:    filter.smoothed[kitchen];

check: (ExpFilter: { smoothing: 0.2, initial: 0 }).smoothed[[Reading: { value: 1 }, Reading: { value: 1 }]];
check: 0.96;
"#;

#[test]
fn case_5_an_exponential_filter_over_a_topic() {
    assert_eq!(value(FILTER, "(ExpFilter: { smoothing: 0.2, initial: 0 }).smoothed[[Reading: { value: 1 }, Reading: { value: 1 }]]"), "0.96");
    let (mut a, _) = app(FILTER);
    assert_eq!(show(&mut a, "room"), "20");
    handle(&mut a, "Reading: { to: kitchen, value: 30 }");
    assert_eq!(show(&mut a, "room"), "28");
    handle_into(&mut a, "kitchen", "Reading: { value: 30 }");
    assert_eq!(show(&mut a, "room"), "29.6");
    // the member one reading back: the filter at the readings but the newest
    assert_eq!(show(&mut a, "filter.smoothed[kitchen[1..]]"), "28");
}

// ------------------------------------------------------------------ 6. three fields

const FORM: &str = r#"
Typed: { id, text: Str };
Field: EventHandler: { text: match event { t: Typed => t.text, Init => "" } };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
"#;

#[test]
fn case_6_a_form_with_three_independent_fields() {
    let (mut a, _) = app(FORM);
    assert_eq!(show(&mut a, "name.text"), "\"\"");
    handle(&mut a, "Typed: { to: name, text: \"Ann\" }");
    handle(&mut a, "Typed: { to: email, text: \"ann@x\" }");
    handle(&mut a, "Typed: { to: name, text: \"Anna\" }");
    assert_eq!(show(&mut a, "name.text"), "\"Anna\"");
    assert_eq!(show(&mut a, "email.text"), "\"ann@x\"");
    assert_eq!(show(&mut a, "age.text"), "\"\"");
}

// ------------------------------------------------------------------ 7. a file viewer

const VIEWER: &str = r#"
Load:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };

Viewer: EventHandler: {
    send:    match event { l: Load => Read: { to: files, path: l.path }, _ => None },
    shown:   match event {
        l: Load          => f"loading {l.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        Init             => "",
    },
};
viewer: Viewer: { id };
"#;

#[test]
fn case_7_a_file_viewer_asks_files_and_shows_the_answer() {
    let (mut a, _) = app(VIEWER);
    let out = a.handle("Load: { to: viewer, path: \"a.txt\" }").unwrap();
    assert_eq!(texts(&out), vec!["Read: { to: files, path: \"a.txt\" }"]);
    assert_eq!(out[0].to(), "files");
    assert_eq!(out[0].from.as_ref().and_then(|f| f.id_name()).as_deref(), Some("viewer"));
    assert_eq!(show(&mut a, "viewer.shown"), "\"loading a.txt\"");
    // the host's answer goes back into the input of whoever sent the request
    let back = a.reply(&out[0], "ReadCompleted: { request, contents: \"hello\" }").unwrap();
    assert!(back.is_empty(), "{back:?}");
    assert_eq!(show(&mut a, "viewer.shown"), "\"hello\"");
    assert_eq!(show(&mut a, "viewer.events[0].request.path"), "\"a.txt\"");
    let out = a.handle("Load: { to: viewer, path: \"b.txt\" }").unwrap();
    a.reply(&out[0], "ReadFailed: { request, error: \"no such file\" }").unwrap();
    assert_eq!(show(&mut a, "viewer.shown"), "\"could not read: no such file\"");
    // an answer is no `Load`: it sends nothing
    assert_eq!(show(&mut a, "viewer.events.len"), "4");
}

/// A viewer that folds a file's chunks into one text, reading what it showed one step ago
/// (`state.shown`) in a hole of a text with holes: `state` is `None` at `Init` only, and the
/// arm is taken after `Init`, so the hole builds there as `state.shown` alone does, though
/// the text is worked out after the arm (found building 140).
const FOLDING_VIEWER: &str = r#"
Show: { id, value: Str };
Viewer: EventHandler: {
    event: Init | Show | Opened | Chunk | Ended | Failed,
    send:  match event { s: Show => files.read[{ path: s.value }], _ => None },
    shown: match event {
        s: Show   => f"loading {s.value}",
        Opened    => "",
        c: Chunk  => f"{state.shown}{c.text}",
        f: Failed => f"could not read: {f.message}",
        Init      => "",
        _         => state.shown,
    },
};
viewer: Viewer: { id };
"#;

#[test]
fn a_hole_reads_state_in_an_arm_after_init() {
    let (mut a, first) = app(FOLDING_VIEWER);
    assert!(first.is_empty(), "{first:?}");
    let out = a.handle("Show: { to: viewer, value: \"a.txt\" }").unwrap();
    assert_eq!(texts(&out), vec!["ReadFile: { to: files, path: \"a.txt\" }"]);
    for answer in ["Opened: { size: 5 }", "Chunk: { text: \"ab\" }", "Chunk: { text: \"c\" }", "Chunk: { text: \"de\" }", "Ended"] {
        a.reply(&out[0], answer).unwrap();
    }
    assert_eq!(show(&mut a, "viewer.shown"), "\"abcde\"");
    // the same where it is checked and lowered for Rust
    if let Err(e) = Source::text(FOLDING_VIEWER).lower() {
        panic!("{e}");
    }
    // a hole reading `state` in the `Init` arm still does not build: it is `None` there
    let at_init = FOLDING_VIEWER.replace("Init      => \"\",", "Init      => f\"{state.shown}\",");
    let e = Source::text(&at_init).evaluate().err().expect("`state` is `None` at `Init`");
    assert_eq!(e.code, "E-MAY-FAIL", "{e}");
}

/// A handler whose arms name only `Init` and `_` takes no kind: its `events` is `[]` alone,
/// and it looks once, at the start.
#[test]
fn a_handler_that_takes_nothing_looks_once() {
    let src = "X: { id };\nasker: EventHandler: { id, send: match event { Init => X, _ => None } };\n";
    let (mut a, first) = app(src);
    assert_eq!(first, vec!["X"]);
    assert_eq!(show(&mut a, "asker.events.len"), "0");
    assert_eq!(show(&mut a, "asker.event is Init"), "true");
    if let Err(e) = Source::text(src).lower() {
        panic!("{e}");
    }
}

// ------------------------------------------------------------------ 8. a todo list

const TODOS: &str = r#"
Add: { id, title: Str };
Toggle: { id };
Delete: { id };

Row: EventHandler: {
    event:   Init | Toggle | Delete,
    title:   Str,
    done:    [t for t: Toggle in events].len % 2 == 1,
    deleted: events is [.., Delete, ..],
};
Todos: EventHandler: {
    event:   Init | Add,
    rows:    OrderedMap: { pairs: [[a.place, Row: { id: id[a.place], title: a.title }] for a in events.reversed] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
"#;

#[test]
fn case_8_a_todo_list_whose_rows_have_their_own_identity() {
    let (mut a, _) = app(TODOS);
    // each row is known by the place of its Add
    handle(&mut a, "Add: { to: todos, title: \"milk\" }"); // 0
    handle(&mut a, "Add: { to: todos, title: \"eggs\" }"); // 1
    handle(&mut a, "Add: { to: todos, title: \"tea\" }"); // 2
    assert_eq!(show(&mut a, "todos.shown"), r#"["milk", "eggs", "tea"]"#);
    assert_eq!(show(&mut a, "todos.rows.keys"), "[0, 1, 2]");
    handle(&mut a, "Toggle: { to: todos.rows.at[1] }");
    assert_eq!(show(&mut a, "todos.rows.at[1].done"), "true");
    assert_eq!(show(&mut a, "todos.rows.at[0].done"), "false");
    // into a row's input by its name
    handle_into(&mut a, "todos → rows → 0", "Delete");
    assert_eq!(show(&mut a, "todos.shown"), r#"["eggs", "tea"]"#);
    // a row keeps its own steps when another is added
    handle(&mut a, "Add: { to: todos, title: \"jam\" }");
    assert_eq!(show(&mut a, "todos.rows.at[1].done"), "true");
    assert_eq!(show(&mut a, "todos.shown"), r#"["eggs", "tea", "jam"]"#);
}

// ------------------------------------------------------------------ 9. an HTTP endpoint

const HELLO: &str = r#"
Request: { id, conn: Entity, method: Str, path: Str };
Reply:   { id, status: Int32, body: Str };
client:  Entity: { id };

http:  [Request; _];
hello: EventHandler: { events: http, send: match event {
    r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
    _          => None,
} };
"#;

#[test]
fn case_9_an_http_endpoint_answers_the_client_that_asked() {
    let (mut a, _) = app(HELLO);
    let out = handle(&mut a, "Request: { to: http, conn: client, method: \"GET\", path: \"/x\" }");
    assert_eq!(out, vec!["Reply: { to: client, status: 200, body: \"hello /x\" }"]);
    let out = handle_into(&mut a, "http", "Request: { conn: client, method: \"GET\", path: \"/y\" }");
    assert_eq!(out, vec!["Reply: { to: client, status: 200, body: \"hello /y\" }"]);
}

// ------------------------------------------------------------------ 10. a timer while a door is open

const TIMED: &str = r#"
Tick:       { id };
StartTimer: { id, every_ms: Int64 };
StopTimer:  { id };

garage: Door: { id };
timer:  EventHandler: { id, send: match event {
    Changed: { watched: garage.status, new: Open }   => StartTimer: { to: clock, every_ms: 1000 },
    Changed: { watched: garage.status, new: Closed } => StopTimer: { to: clock },
    Tick                                        => None,
    _                                           => None,
} };
"#;

#[test]
fn case_10_a_timer_that_runs_only_while_a_door_is_open() {
    let (mut a, first) = app(&format!("{DOOR}{TIMED}"));
    // closed at the start: the first look at the state is a change from nothing to Closed
    assert_eq!(first, vec!["StopTimer: { to: clock }"]);
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StartTimer: { to: clock, every_ms: 1000 }"]);
    // a tick changes no state: nothing is sent
    assert!(handle(&mut a, "Tick: { to: timer }").is_empty());
    assert!(handle(&mut a, "Tick: { to: timer }").is_empty());
    assert_eq!(show(&mut a, "garage.status"), "Open");
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StopTimer: { to: clock }"]);
    assert!(handle(&mut a, "Lock: { to: garage }").is_empty());
    assert!(handle(&mut a, "Push: { to: garage }").is_empty());
    assert_eq!(show(&mut a, "garage.status"), "Locked");
}

// ------------------------------------------------------------------ 12. an alarm

const ALARM: &str = r#"
TooHot: { id }; Cooled: { id };
pager: Entity: { id };

alarm: EventHandler: { id, send: match event {
    Changed: { watched: room > 30, new: true }  => TooHot: { to: pager },
    Changed: { watched: room > 30, new: false } => Cooled: { to: pager },
    _                                            => None,
} };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log:  EventHandler: { id, send: match event {
    c: Changed: { watched: front_door.status } => DoorMoved: { to: notices, old: c.old, new: c.new },
    _                                     => None,
} };
log:       { moves: notices[0..100] };
"#;

fn alarm() -> String {
    let filter = FILTER.replace("smoothing: 0.2, initial: 20", "smoothing: 0, initial: 20");
    // (one `check` is the door's: the filter's is left out)
    let filter = filter.split("\ncheck:").next().unwrap().to_string();
    format!("{DOOR}{filter}{ALARM}")
}

#[test]
fn case_12_an_alarm_when_the_room_gets_too_hot() {
    let (mut a, first) = app(&alarm());
    // cool at the start: the first look is a change from nothing to false
    assert_eq!(first, vec!["Cooled: { to: pager }"]);
    assert!(handle(&mut a, "Reading: { to: kitchen, value: 25 }").is_empty());
    assert_eq!(handle(&mut a, "Reading: { to: kitchen, value: 35 }"), vec!["TooHot: { to: pager }"]);
    // still hot: nothing new
    assert!(handle(&mut a, "Reading: { to: kitchen, value: 36 }").is_empty());
    assert_eq!(handle(&mut a, "Reading: { to: kitchen, value: 20 }"), vec!["Cooled: { to: pager }"]);
}

#[test]
fn case_12_a_watch_on_a_door_writes_to_a_topic() {
    let (mut a, _) = app(&alarm());
    let moves = |a: &mut App| show(a, "[[m.old, m.new] for m in log.moves.reversed]");
    // the first look: from nothing to closed
    assert_eq!(moves(&mut a), "[[None, Closed]]");
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Push: { to: back_door }");
    handle(&mut a, "Lock: { to: front_door }");
    handle(&mut a, "Push: { to: front_door }");
    // the back door, and a Lock while open, move nothing the watch sees
    assert_eq!(moves(&mut a), "[[None, Closed], [Closed, Open], [Open, Closed]]");
}

// ------------------------------------------------------------------ choosing where per event

const ROUTER: &str = r#"
Alarm:   { id, level: Int32 };
Reading: { id, room: Entity, value: Int32 };
Notice:  { id, text: Str };
pager:   Entity: { id };
Room:    EventHandler: { last: match event { r: Reading => r.value, Init => 0 } };
hall:    Room: { id };
notices: [Event; _];

incoming: [Event; _];
route: EventHandler: { events: incoming, send: match event {
    Init       => None,
    a: Alarm   => { ..a, to: pager },
    r: Reading => { ..r, to: r.room },
    e          => { ..e, to: notices },
} };
"#;

#[test]
fn the_router_forwards_each_event_by_matching() {
    let (mut a, _) = app(ROUTER);
    assert_eq!(handle(&mut a, "Alarm: { to: incoming, level: 3 }"), vec!["Alarm: { to: pager, level: 3 }"]);
    assert!(handle(&mut a, "Reading: { to: incoming, room: hall, value: 21 }").is_empty());
    assert_eq!(show(&mut a, "hall.last"), "21");
    assert!(handle(&mut a, "Notice: { to: incoming, text: \"hi\" }").is_empty());
    assert_eq!(show(&mut a, "notices.len"), "1");
    assert_eq!(show(&mut a, "notices[0].text"), "\"hi\"");
}

// ------------------------------------------------------------------ the run

#[test]
fn answers_come_before_answers_to_answers() {
    let src = r#"
Go: { id }; A: { id }; B: { id }; C: { id };
first:  EventHandler: { id, send: match event { Init => None, Go => [A: { to: second }, B: { to: third }] } };
second: EventHandler: { id, send: match event { Init => None, A => C: { to: third } } };
third:  EventHandler: { id, event: Init | B | C, seen: [e.id for e in events.reversed] };
"#;
    let (mut a, _) = app(src);
    handle(&mut a, "Go: { to: first }");
    // a list sent in written order, and each answer's answers after them
    assert_eq!(show(&mut a, "third.seen"), "[B, C]");
    assert_eq!(show(&mut a, "[e.place for e in third.events.reversed]"), "[2, 3]");
}

#[test]
fn a_step_sees_the_program_just_after_the_event_before_its_own() {
    let src = r#"
Go: { id }; Bump: { id }; Saw: { id, count: Int32 };
counter: EventHandler: { id, event: Init | Bump, count: events.len };
outside: Entity: { id };
watcher: EventHandler: { id, send: match event { Init => None, Go => Saw: { to: outside, count: counter.count } } };
panel:   EventHandler: { id, send: match event { Init => None, Go => Bump: { to: counter } } };
both:    EventHandler: { id, send: match event { Init => None, Go => [Go: { to: panel }, Go: { to: watcher }] } };
"#;
    let (mut a, _) = app(src);
    // `both` sends Go to the panel, then to the watcher; the panel's Bump comes after both,
    // so the watcher's step sees the counter before it
    assert_eq!(handle(&mut a, "Go: { to: both }"), vec!["Saw: { to: outside, count: 0 }"]);
    assert_eq!(show(&mut a, "counter.count"), "1");
    assert_eq!(handle(&mut a, "Go: { to: watcher }"), vec!["Saw: { to: outside, count: 1 }"]);
}

#[test]
fn an_event_with_no_to_goes_outside() {
    let src = r#"
Go: { id }; Again: { id };
echo: EventHandler: { id, n: events.len, send: match event { _: Go => Again: { to: echo }, Again | Init => None } };
loud: EventHandler: { id, send: match event { _: Go => Again, _ => None } };
"#;
    let (mut a, _) = app(src);
    // to itself, by its name
    assert!(handle(&mut a, "Go: { to: echo }").is_empty());
    assert_eq!(show(&mut a, "echo.n"), "2");
    assert_eq!(show(&mut a, "echo.events[0].id == Again.id"), "true");
    // with no `to`: outside, to the host
    assert_eq!(handle(&mut a, "Go: { to: loud }"), vec!["Again"]);
}

/// An event sent outside is written with its fields where they are written: those a walk
/// gives (`fields[k for …]: v`) where the walk is, among the fields written beside it.
#[test]
fn the_fields_a_walk_writes_are_sent_where_the_walk_is_written() {
    let src = r#"
Go: { id }; Note: { id, body: _ };
loud: EventHandler: { id, send: match event {
    _: Go => Note: { body: { z: 0, fields[k for k in ["a", "b"]]: 1, c: 2 } },
    _     => None,
} };
"#;
    let (mut a, _) = app(src);
    assert_eq!(handle(&mut a, "Go: { to: loud }"), vec!["Note: { body: { z: 0, a: 1, b: 1, c: 2 } }"]);
    agree(src, &[H("Go: { to: loud }"), H("Go: { to: loud }")], &["loud.events.len"]);
}

#[test]
fn places_count_the_events_that_go_inside() {
    let (mut a, _) = app(VIEWER);
    assert!(a.log().is_empty(), "{:?}", a.log());
    // the Load takes place 0; the Read sent outside takes none
    let out = a.handle("Load: { to: viewer, path: \"a.txt\" }").unwrap();
    assert_eq!(show(&mut a, "viewer.events[0].place"), "0");
    a.reply(&out[0], "ReadCompleted: { request, contents: \"x\" }").unwrap();
    assert_eq!(show(&mut a, "viewer.events[0].place"), "1");
    // an event sent outside takes no place
    let before = a.log_len();
    assert!(a.handle("Read: { to: files, path: \"z\" }").unwrap().len() == 1);
    assert_eq!(a.log_len(), before + 1);
    let out = a.handle("Load: { to: viewer, path: \"b.txt\" }").unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(show(&mut a, "viewer.events[0].place"), "2");
}

#[test]
fn only_a_thing_that_handles_events_takes_them() {
    // an `id` is identity: a struct with one and a list nobody narrows takes nothing
    let src = r#"
Push: { id };
door:   { id, pushes: [Push; _] };
pager:  Entity: { id };
copier: EventHandler: { events: pushes, n: events.len };
pushes: [Push; _];
"#;
    let (mut a, _) = app(src);
    let e = a.handle("Push: { to: door }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-NOT-HANDLER", "{e}");
    // an `Entity` is outside the program: what is sent to it goes to the host
    assert_eq!(handle(&mut a, "Push: { to: pager }"), vec!["Push: { to: pager }"]);
    // a thing that steps over another list takes nothing of its own
    assert_eq!(a.handle("Push: { to: copier }").unwrap_err().code, "E-EVENTS");
    handle(&mut a, "Push: { to: pushes }");
    assert_eq!(show(&mut a, "copier.n"), "1");
}

#[test]
fn a_change_into_true_sends_once_everything_is_handled() {
    let src = r#"
Bump: { id }; Big: { id }; Small: { id };
outside: Entity: { id };
counter: EventHandler: { id, event: Init | Bump, count: events.len };
big:   EventHandler: { id, send: match event { Changed: { watched: counter.count >= 2, new: true } => Big: { to: outside }, _ => None } };
small: EventHandler: { id, send: match event { Changed: { watched: counter.count < 2, new: true } => Small: { to: outside }, _ => None } };
"#;
    let (mut a, first) = app(src);
    // true when first looked at: sent at the start
    assert_eq!(first, vec!["Small: { to: outside }"]);
    assert!(handle(&mut a, "Bump: { to: counter }").is_empty());
    assert_eq!(handle(&mut a, "Bump: { to: counter }"), vec!["Big: { to: outside }"]);
    // still true: nothing more
    assert!(handle(&mut a, "Bump: { to: counter }").is_empty());
}

#[test]
fn a_change_is_looked_at_once_everything_is_handled_not_at_each_event() {
    let src = r#"
Go: { id }; Bump: { id }; Saw: { id, old: _, new: _ };
outside: Entity: { id };
counter: EventHandler: { id, event: Init | Bump, count: events.len };
twice: EventHandler: { id, send: match event { Init => None, Go => [Bump: { to: counter }, Bump: { to: counter }] } };
seen: EventHandler: { id, send: match event {
    c: Changed: { watched: counter.count } => Saw: { to: outside, old: c.old, new: c.new },
    _                                 => None,
} };
"#;
    let (mut a, first) = app(src);
    assert_eq!(first, vec!["Saw: { to: outside, old: None, new: 0 }"]);
    // two Bumps for one event: one change, from 0 to 2
    assert_eq!(handle(&mut a, "Go: { to: twice }"), vec!["Saw: { to: outside, old: 0, new: 2 }"]);
    assert_eq!(show(&mut a, "seen.events[0].new"), "2");
    assert_eq!(show(&mut a, "seen.events.len"), "2");
}

#[test]
fn a_cascade_that_never_ends_stops_at_the_limit() {
    let src = r#"
Ping: { id };
echo: EventHandler: { id, send: match event { Init => None, Ping => Ping: { to: echo } } };
"#;
    let (mut a, _) = app(src);
    a.set_limit(20);
    let e = a.handle("Ping: { to: echo }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-LIMIT", "{e}");
    assert!(e.message.contains("Ping: { to: echo }"), "{e}");
}

// ------------------------------------------------------------------ the kept program agrees

/// One thing handed in: an event, one into an input by name, or the answer to the first
/// event the step before sent.
enum Step<'a> {
    Handle(&'a str),
    Into(&'a str, &'a str),
    Reply(&'a str),
}
use Step::{Handle as H, Into as I, Reply as Rp};

/// The program kept for the whole run (its inputs growing in it) and the program compiled
/// again for each event give the same: what is sent, the run, and each of `reads`, after each
/// step.
fn agree(src: &str, steps: &[Step], reads: &[&str]) {
    let shown = |a: &mut App, r: &str| a.show(r).map_err(|e| e.code.to_string());
    let (mut kept, first_k) = App::new(src).unwrap_or_else(|e| panic!("{e}"));
    let (mut again, first_a) = App::recompiling(src, None, graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(texts(&first_k), texts(&first_a), "what the start sends");
    let (mut last_k, mut last_a) = (first_k, first_a);
    for (i, step) in steps.iter().enumerate() {
        let (k, a) = match step {
            H(e) => (kept.handle(e), again.handle(e)),
            I(n, e) => (kept.handle_into(n, e), again.handle_into(n, e)),
            Rp(e) => (kept.reply(&last_k[0], e), again.reply(&last_a[0], e)),
        };
        let (k, a) = (k.unwrap_or_else(|e| panic!("step {i}: {e}")), a.unwrap_or_else(|e| panic!("step {i}, compiled again: {e}")));
        assert_eq!(texts(&k), texts(&a), "what step {i} sends");
        assert_eq!(kept.log(), again.log(), "the run after step {i}");
        for r in reads {
            assert_eq!(shown(&mut kept, r), shown(&mut again, r), "`{r}` after step {i}");
        }
        (last_k, last_a) = (k, a);
    }
}

#[test]
fn the_kept_program_agrees_with_compiling_again_for_each_case() {
    agree(COUNTER, &[H("OnClick: { to: counter }"), I("counter", "OnClick"), H("OnClick: { to: counter }")], &["counter.count"]);
    agree(PANEL, &[H("OnClick: { to: panel }"), H("OnClick: { to: panel }"), H("Increment: { to: counter }")], &["counter.count", "panel.events.len"]);
    agree(LOG, &[H("Notice: { to: notices, text: \"a\" }"), I("notices", "Notice: { text: \"b\" }"), H("Notice: { to: notices, text: \"c\" }")], &["log.lines"]);
    agree(
        DOOR,
        &[H("Push: { to: front_door }"), H("Push: { to: back_door }"), H("Push: { to: front_door }"), H("Lock: { to: front_door }"), H("Push: { to: front_door }"), H("Unlock: { to: front_door }")],
        &["front_door.status", "back_door.status", "front_door.state.status", "front_door.states.len", "front_door.states[-1].status", "front_door.events.len"],
    );
    agree(FILTER, &[H("Reading: { to: kitchen, value: 30 }"), I("kitchen", "Reading: { value: 30 }"), H("Reading: { to: kitchen, value: 3 }")], &["room", "filter.smoothed[kitchen[1..]]"]);
    agree(FORM, &[H("Typed: { to: name, text: \"Ann\" }"), H("Typed: { to: email, text: \"ann@x\" }"), H("Typed: { to: name, text: \"Anna\" }")], &["name.text", "email.text", "age.text"]);
    agree(
        VIEWER,
        &[H("Load: { to: viewer, path: \"a.txt\" }"), Rp("ReadCompleted: { request, contents: \"hello\" }"), H("Load: { to: viewer, path: \"b.txt\" }"), Rp("ReadFailed: { request, error: \"no such file\" }")],
        &["viewer.shown"],
    );
    agree(
        TODOS,
        &[
            H("Add: { to: todos, title: \"milk\" }"),
            H("Add: { to: todos, title: \"eggs\" }"),
            H("Toggle: { to: todos.rows.at[1] }"),
            H("Delete: { to: todos.rows.at[0] }"),
            H("Add: { to: todos, title: \"jam\" }"),
            I("todos → rows → 1", "Toggle"),
        ],
        &["todos.shown", "todos.rows.at[1].done", "todos.rows.at[0].deleted"],
    );
    agree(HELLO, &[H("Request: { to: http, conn: client, method: \"GET\", path: \"/x\" }"), I("http", "Request: { conn: client, method: \"GET\", path: \"/y\" }")], &[]);
    agree(
        &format!("{DOOR}{TIMED}"),
        &[H("Push: { to: garage }"), H("Tick: { to: timer }"), H("Push: { to: garage }"), H("Tick: { to: timer }"), H("Lock: { to: garage }"), H("Push: { to: garage }")],
        &["garage.status", "garage.state.status", "timer.events[0].new", "timer.events.len"],
    );
    agree(
        &alarm(),
        &[H("Reading: { to: kitchen, value: 25 }"), H("Reading: { to: kitchen, value: 35 }"), H("Push: { to: front_door }"), H("Reading: { to: kitchen, value: 36 }"), H("Reading: { to: kitchen, value: 20 }"), H("Push: { to: front_door }")],
        &["room.value", "alarm.events[0].new", "log.moves.len", "[m.new for m in log.moves]"],
    );
    agree(
        ROUTER,
        &[H("Alarm: { to: incoming, level: 3 }"), H("Reading: { to: incoming, room: hall, value: 21 }"), H("Notice: { to: incoming, text: \"hi\" }")],
        &["hall.last", "notices.len"],
    );
}

// ------------------------------------------------------------------ a value step by step read while its steps are not known

/// A field worked out from `state`, read where its steps are not known (when
/// the program is checked, before any event), waits for its steps, as any field reading an
/// input not given yet: `state` of a value whose steps are not known is the value being
/// worked out, not a new one to work out again.
const COUNT_SERIES: &str = r#"
Click: { id, n: Int32 };
Counter: EventHandler: { event: Init | Click, count: match steps { [] => 0, [c, ..] => (state.count + c.n) % 100 } };
counter: Counter: { id };
"#;

#[test]
fn a_series_of_ints_read_before_its_steps() {
    if let Err(e) = Source::text(COUNT_SERIES).evaluate() {
        panic!("{e}");
    }
    assert_eq!(value(COUNT_SERIES, "(Counter: { events: [Click: { n: 60 }, Click: { n: 50 }, Click: { n: 3 }] }).count"), "13");
    let (mut a, _) = app(COUNT_SERIES);
    assert_eq!(show(&mut a, "counter.count"), "0");
    handle(&mut a, "Click: { to: counter, n: 70 }");
    handle(&mut a, "Click: { to: counter, n: 45 }");
    assert_eq!(show(&mut a, "counter.count"), "15");
    assert_eq!(show(&mut a, "counter.state.count"), "70");
}

#[test]
fn a_statement_reading_a_series_waits_while_compiling() {
    let src = format!("{DOOR}\nx: front_door.status == Open;\n");
    let p = Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    match p.show("x") {
        Err(e) => assert_eq!(e.code, "E-MANY-VALUES", "{e}"),
        Ok(x) => panic!("x is a set of many values while compiling: {x}"),
    }
    let (mut a, _) = app(&src);
    assert_eq!(show(&mut a, "x"), "false");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "x"), "true");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "x"), "false");
}

const BIG_SERIES: &str = r#"
Push: { id };
T: EventHandler: { n: match event { Init => 0, Push => state.n + 1 }, big: n > 3 };
t: T: { id };
"#;

#[test]
fn a_field_beside_a_series_count_reads_it() {
    if let Err(e) = Source::text(BIG_SERIES).evaluate() {
        panic!("{e}");
    }
    assert_eq!(value(BIG_SERIES, "(T: { events: [Push, Push, Push, Push] }).big"), "true");
    let (mut a, _) = app(BIG_SERIES);
    assert_eq!(show(&mut a, "[t.n, t.big]"), "[0, false]");
    for _ in 0..4 {
        handle(&mut a, "Push: { to: t }");
    }
    assert_eq!(show(&mut a, "[t.n, t.big]"), "[4, true]");
}

#[test]
fn what_a_thing_sent_is_kept_newest_first() {
    let src = r#"
Go: { id }; Out: { id, n: Int32 };
sender: EventHandler: { id, send: match event { Init => None, Go => Out: { n: events.len } } };
"#;
    let (mut a, _) = app(src);
    for _ in 0..3 {
        handle(&mut a, "Go: { to: sender }");
    }
    // one step ago it had heard one event fewer, and sent what it sent then
    assert_eq!(show(&mut a, "[o.n for o in sender.sent]"), "[3, 2, 1]");
    assert_eq!(show(&mut a, "sender.state.events.len"), "2");
}

/// A thing inside a thing whose field reads its holder's field, which reads the thing
/// (`Counter: { plus: EventHandler: { …, body: f"{count}" }, count: plus.events.len }`):
/// `count` has a value, and so has `body` (TODO.md, "an element's field that reads its
/// holder's field").
#[test]
fn a_field_of_a_thing_inside_may_read_its_holder() {
    let src = r#"Click: { id };
Counter: { plus: EventHandler: { id, event: Init | Click, body: f"{count}" }, count: plus.events.len };
counter: Counter: { id };
"#;
    let (mut a, _) = app(src);
    assert_eq!(show(&mut a, "counter.count"), "0");
    handle_into(&mut a, "counter → plus", "Click");
    handle_into(&mut a, "counter → plus", "Click");
    assert_eq!(show(&mut a, "[counter.count, counter.plus.body]"), "[2, \"2\"]");
}

/// A page whose view is a thing, read through a definition that writes no `id` (`view: Shown`,
/// as `html.graph`'s `Diff` reads its `to`), sends a browser that connects the page as it is
/// now: the list met with `Shown` is the list still, at its place, so its rows are its own,
/// with what they heard. (Before, the meet took no place, its rows were made again with ids
/// of no place, `_ → rows → 0`, and heard nothing: the tick below was left out.)
#[test]
fn a_page_whose_view_is_a_thing_is_sent_as_it_is_now_to_a_browser_that_connects() {
    let src = r#"
Add: { id };
Tick: { id };
Connected: { id, conn: Id };
connected: [Connected; _];
Whole: { id, text: Str };
Shown: { text: Str };
Row: EventHandler: { event: Init | Tick };
List: EventHandler: {
    event:   Init | Add,
    rows:    [Row: { id: id[k] } for [k, _] in events.enumerated],
    ticks:   [tick for row in rows for tick in row.events].len,
    text:    f"{rows.len} rows, {ticks} ticks",
};
list: List: { id };
shown: { view: Shown, text: view.text };
Page: EventHandler: {
    view:    _,
    event:   Init | Add,
    whole:   Whole: { text: (shown: { view }).text },
    send:    match event { Init => whole, _ => None },
    joined:  EventHandler: { events: connected, send: match event { Init => None, _ => whole } },
};
page: Page: { id, view: list };
"#;
    let (mut a, first) = app(src);
    assert_eq!(first, vec!["Whole: { text: \"0 rows, 0 ticks\" }"]);
    handle_into(&mut a, "list", "Add");
    handle_into(&mut a, "list", "Add");
    handle_into(&mut a, "list → rows → 0", "Tick");
    assert_eq!(show(&mut a, "list.text"), "\"2 rows, 1 ticks\"");
    assert_eq!(show(&mut a, "[r.id for r in (shown: { view: list }).view.rows]"), "[list → rows → 0, list → rows → 1]");
    let sent = handle_into(&mut a, "connected", "Connected: { conn: page.id }");
    assert_eq!(sent, vec!["Whole: { text: \"2 rows, 1 ticks\" }"]);
}

// ------------------------------------------------------------------ a round cancelled (DESIGN_TYPES §8, decided F)

/// Each step is first handed in within flags that cut its work after more and more steps
/// (`Cancel::after_steps`), until one lets it end: each cut is answered `E-CANCELLED` and
/// leaves the runtime and its kept program as they were (with `read_between`, the values read
/// after a cut are those before the step), so that the step handed in whole gives what a run
/// with no cut gives: what is sent, the run, and each of `reads`. Gives how many cuts there
/// were.
fn cuts_agree(src: &str, steps: &[Step], reads: &[&str], read_between: bool) -> usize {
    use graph_compiler::book::cancel::Cancel;
    let shown = |a: &mut App, r: &str| a.show(r).map_err(|e| e.code.to_string());
    let (mut cut, first_c) = App::new(src).unwrap_or_else(|e| panic!("{e}"));
    let (mut whole, first_w) = App::new(src).unwrap_or_else(|e| panic!("{e}"));
    let (mut last_c, mut last_w) = (first_c, first_w);
    let mut cuts = 0;
    for (i, step) in steps.iter().enumerate() {
        let before: Vec<_> = reads.iter().map(|r| shown(&mut whole, r)).collect();
        let log_before = whole.log();
        let w = match step {
            H(e) => whole.handle(e),
            I(n, e) => whole.handle_into(n, e),
            Rp(e) => whole.reply(&last_w[0], e),
        };
        let w = w.unwrap_or_else(|e| panic!("step {i}: {e}"));
        // more steps of work each time, until the step is not cut
        let mut n = 0u64;
        let c = loop {
            let flag = Cancel::after_steps(n);
            let r = flag.within(|| match step {
                H(e) => cut.handle(e),
                I(n, e) => cut.handle_into(n, e),
                Rp(e) => cut.reply(&last_c[0], e),
            });
            match r {
                Err(e) if e.code == "E-CANCELLED" => {
                    cuts += 1;
                    assert_eq!(cut.log(), log_before, "the run after step {i} cut at {n}");
                    if read_between {
                        let now: Vec<_> = reads.iter().map(|r| shown(&mut cut, r)).collect();
                        assert_eq!(now, before, "{reads:?} after step {i} cut at {n}");
                    }
                }
                Err(e) => panic!("step {i} cut at {n}: {e}"),
                Ok(sent) => break sent,
            }
            n = n + n / 16 + 3;
        };
        assert_eq!(texts(&c), texts(&w), "what step {i} sends after its cuts");
        assert_eq!(cut.log(), whole.log(), "the run after step {i}");
        for r in reads {
            assert_eq!(shown(&mut cut, r), shown(&mut whole, r), "`{r}` after step {i}");
        }
        (last_c, last_w) = (c, w);
    }
    cuts
}

#[test]
fn a_cancelled_round_leaves_the_kept_program_as_it_was() {
    for read_between in [false, true] {
        let mut cuts = 0;
        cuts += cuts_agree(COUNTER, &[H("OnClick: { to: counter }"), I("counter", "OnClick"), H("OnClick: { to: counter }")], &["counter.count"], read_between);
        cuts += cuts_agree(
            DOOR,
            &[H("Push: { to: front_door }"), H("Push: { to: back_door }"), H("Push: { to: front_door }"), H("Lock: { to: front_door }"), H("Push: { to: front_door }")],
            &["front_door.status", "back_door.status", "front_door.state.status", "front_door.events.len"],
            read_between,
        );
        cuts += cuts_agree(
            VIEWER,
            &[H("Load: { to: viewer, path: \"a.txt\" }"), Rp("ReadCompleted: { request, contents: \"hello\" }"), H("Load: { to: viewer, path: \"b.txt\" }")],
            &["viewer.shown"],
            read_between,
        );
        cuts += cuts_agree(
            TODOS,
            &[
                H("Add: { to: todos, title: \"milk\" }"),
                H("Add: { to: todos, title: \"eggs\" }"),
                H("Toggle: { to: todos.rows.at[1] }"),
                H("Delete: { to: todos.rows.at[0] }"),
                H("Add: { to: todos, title: \"jam\" }"),
                I("todos → rows → 1", "Toggle"),
            ],
            &["todos.shown", "todos.rows.at[1].done", "todos.rows.at[0].deleted"],
            read_between,
        );
        cuts += cuts_agree(
            &alarm(),
            &[H("Reading: { to: kitchen, value: 25 }"), H("Reading: { to: kitchen, value: 35 }"), H("Push: { to: front_door }"), H("Reading: { to: kitchen, value: 36 }")],
            &["room.value", "alarm.events[0].new", "log.moves.len"],
            read_between,
        );
        cuts += cuts_agree(
            ROUTER,
            &[H("Alarm: { to: incoming, level: 3 }"), H("Reading: { to: incoming, room: hall, value: 21 }"), H("Notice: { to: incoming, text: \"hi\" }")],
            &["hall.last", "notices.len"],
            read_between,
        );
        // (every step was cut many times: the cuts fall all through its work)
        assert!(cuts > 200, "{cuts} cuts");
    }
}

/// A request of a plain program (no runtime) cut at many steps leaves it as it was: asked
/// again whole, each value is what a program never cut gives. (The structs the questions make
/// are the same struct each time they are asked, `twins.rs`, met half worked out after a cut.)
#[test]
fn a_cancelled_request_keeps_nothing_it_found_after() {
    use graph_compiler::book::cancel::Cancel;
    let asks = [
        "[x * x for x in 1..60].sum",
        "(Stats: { xs: [1, 2, 3, 40] }).total",
        "[(Stats: { xs: [1, 2, 3, 40] }).squares, (Stats: { xs: [5, 6] }).squares]",
        "(Counter: { events: [Click: { n: 60 }, Click: { n: 50 }, Click: { n: 3 }] }).count",
        "(Counter: { events: [Click: { n: 7 }, Click: { n: 60 }, Click: { n: 50 }, Click: { n: 3 }] }).state.count",
    ];
    let src = format!("{TODOS}{COUNT_SERIES}\nStats: {{ xs: [Int; _], squares: [x * x for x in xs], total: squares.sum }};\n");
    let ask = |p: &graph_compiler::book::BookProgram| -> Vec<Result<String, &'static str>> {
        asks.iter().map(|a| p.eval_expr(a, &[]).and_then(|h| p.literal(&h)).map_err(|e| e.code)).collect()
    };
    let whole = Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    let want = ask(&whole);
    assert!(want.iter().all(|w| w.is_ok()), "{want:?}");
    let p = Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    let mut n = 0u64;
    let mut cuts = 0;
    loop {
        let flag = Cancel::after_steps(n);
        let got = flag.within(|| ask(&p));
        if !flag.is_cancelled() {
            assert_eq!(got, want);
            break;
        }
        assert!(got.iter().any(|g| *g == Err("E-CANCELLED")), "cut at {n}: {got:?}");
        cuts += 1;
        n = n + n / 8 + 5;
    }
    assert_eq!(ask(&p), want);
    assert!(cuts > 20, "{cuts} cuts");
}

/// A handler's `state` and `states` hold copies of it at its earlier steps; the tree view of
/// it (the notebook's Values pane, with a topic given a value as the Inputs pane gives it)
/// writes each such copy `Self`, as the hover card does, and does not work it out again field
/// by field, copy after copy.
#[test]
fn the_tree_of_a_handler_writes_its_earlier_steps_self() {
    let src = r#"
SetTarget: { id, celsius: F64 };
Reading:   { id, celsius: F64 };
Thermostat: EventHandler: {
    target:  match event { t: SetTarget => t.celsius, Init => 20f64, _ => state.target },
    reading: match event { r: Reading => r.celsius, Init => 20f64, _ => state.reading },
    heating: reading < target,
};
Alarm:  { id, text: Str };
alarms: [Alarm; _];
hall:   Thermostat: { id };
watch:  EventHandler: { id,
    send: match event { Changed: { watched: hall.reading > 30f64, new: true } => Alarm: { to: alarms, text: "hot" }, _ => None } };
alarms: [];
"#;
    let p = Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    let t = p.tree("hall", 1, 50).unwrap_or_else(|e| panic!("{e}"));
    let text = |f: &str| t.children.iter().find(|(n, _)| n == f).map(|(_, x)| x.text.clone()).unwrap_or_else(|| panic!("no {f}: {t:?}"));
    assert_eq!(text("state"), "None | Self");
    assert_eq!(text("states"), "[Self; _]");
    assert_eq!(text("target"), "F64 | 20f64");
}

/// Events 7 (the thermostat) as the Inputs pane compiles it with `alarms` given `[]`: `hall`
/// is a `Div` and a handler, and its buttons are handlers too (`html.graph` in place of its
/// `include`).
fn events7_given() -> String {
    const HTML: &str = include_str!("../../../graph-html/html.graph");
    const NOTEBOOK: &str = include_str!("../../../../examples/events/07_thermostat.notebook");
    let program: String = NOTEBOOK.lines().filter(|l| !l.starts_with("include ")).map(|l| format!("{l}\n")).collect();
    format!("{HTML}\n{program}\nalarms: [];\n")
}

/// Whether the tree of `name` (six levels, as the Values pane asks it) is worked out within
/// `budget` steps, in a program compiled afresh (what a request cut short finished is kept).
fn tree_within(src: &str, name: &str, budget: u64) -> bool {
    use graph_compiler::book::cancel::Cancel;
    let p = Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    match Cancel::after_steps(budget).within(|| p.tree(name, 6, 50)) {
        Ok(_) => true,
        Err(e) if e.code == "E-CANCELLED" => false,
        Err(e) => panic!("{name}: {e}"),
    }
}

/// The Values pane's tree of a handler that is an element: its `state` (`None | Self`, a
/// run-time choice between `None` and the handler one step back) has no start that Rust's
/// `Default` gives, found without comparing each candidate (`0`, `""`, …) with the whole
/// handler, whose `eq` is read through every rule an element has. That cost a third of a
/// second and some 25 MB for each `state` the tree showed: the Inputs pane's `/api/tree` job
/// for Events 7 ran out of the worker's 1 GB (graph-web `inspect`). Steps before: `hall` 598 k,
/// `page` 2.16 M; after: 137 k and 1.38 M.
#[test]
fn the_tree_of_an_element_handler_decides_its_states_start_without_comparing_the_handler() {
    let src = events7_given();
    let p = Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    let t = p.tree("hall", 6, 50).unwrap_or_else(|e| panic!("{e}"));
    let (_, state) = t.children.iter().find(|(n, _)| n == "state").unwrap_or_else(|| panic!("no state: {t:?}"));
    assert_eq!(state.text, "None | Self");
    assert_eq!(state.default, None);
    assert!(tree_within(&src, "hall", 300_000), "hall's tree took more than 300 k steps");
    assert!(tree_within(&src, "page", 1_800_000), "page's tree took more than 1.8 M steps");
}
