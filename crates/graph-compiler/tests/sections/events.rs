//! The event runtime (`book::events`): the twelve cases of `DESIGN_EVENTS.md`, section 7, and
//! the router, handed events one at a time and checked against what the program shows and
//! sends; the run's order, what a step sees, where an event with no `to` goes, replies,
//! `EventOnChange`, the limit. The views of the cases are left out here (a page needs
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
Counter: { steps: [OnClick; _], count: steps.len };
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
    // each arrived event has its place: Start 0, its RunDone 1, the clicks 2 and 4
    assert_eq!(show(&mut a, "[e.place for e in counter.steps]"), "[4, 2]");
}

// ------------------------------------------------------------------ 2. a button on another counter

const PANEL: &str = r#"
OnClick: { id };
Increment: { id };
Counter: { steps: [OnClick | Increment; _], count: steps.len };
counter: Counter: { id };
panel: { id, steps: [OnClick; _], plus: EventMapping: { each: steps, send: Increment: { to: counter } } };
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
            "host → Start: { to: start }",
            "host → RunDone: { to: runs }",
            "host → OnClick: { to: panel }",
            "panel → Increment: { to: counter }",
            "host → RunDone: { to: runs }",
            "host → OnClick: { to: panel }",
            "panel → Increment: { to: counter }",
            "host → RunDone: { to: runs }",
        ]
    );
}

#[test]
fn an_input_refuses_an_event_outside_its_set() {
    // case 2 as first written: case 1's counter takes only clicks
    let src = PANEL.replace("[OnClick | Increment; _], count", "[OnClick; _], count");
    let (mut a, _) = app(&src);
    let e = a.handle("OnClick: { to: panel }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-REFUSED", "{e}");
    assert!(e.message.contains("Increment") && e.message.contains("counter"), "{e}");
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

Door: Recurrence: {
    steps: [Event; _],
    state: match steps {
        []      => Closed,
        [e, ..] => match [history[1].state, e] {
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

check: (Door: { steps: [Lock, Push, Push] }).state;
check: Locked;
"#;

#[test]
fn case_4_a_door_given_its_steps_by_hand() {
    // newest first: Push, Push, then Lock
    assert_eq!(value(DOOR, "(Door: { steps: [Lock, Push, Push] }).state"), "Locked");
    assert_eq!(value(DOOR, "(Door: { steps: [] }).state"), "Closed");
    assert_eq!(value(DOOR, "(Door: { steps: [Push] }).history[1].state"), "Closed");
    assert_eq!(value(DOOR, "(Door: { steps: [Push, Push] }).history[-1].state"), "Closed");
    assert_eq!(value(DOOR, "(Door: { steps: [Push, Push] }).history.len"), "3");
    // a Push while locked changes nothing
    assert_eq!(value(DOOR, "(Door: { steps: [Push, Lock] }).state"), "Locked");
    // the program's own `check`s hold (else it would not build)
    assert!(Source::text(DOOR).evaluate().is_ok());
    let wrong = DOOR.replace("check: Locked;", "check: Open;");
    assert!(Source::text(&wrong).evaluate().is_err());
}

#[test]
fn case_4_doors_step_on_their_own_inputs() {
    let (mut a, _) = app(DOOR);
    assert_eq!(show(&mut a, "front_door.state"), "Closed");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "front_door.state"), "Open");
    assert_eq!(show(&mut a, "back_door.state"), "Closed");
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Lock: { to: front_door }");
    assert_eq!(show(&mut a, "front_door.state"), "Locked");
    assert_eq!(show(&mut a, "front_door.history[1].state"), "Closed");
    assert_eq!(show(&mut a, "front_door.history[2].state"), "Open");
    assert_eq!(show(&mut a, "front_door.history[-1].state"), "Closed");
    assert_eq!(show(&mut a, "front_door.history.len"), "4");
    // a copy is the same thing
    assert_eq!(show(&mut a, "front_door.history[1].id == front_door.id"), "true");
}

// ------------------------------------------------------------------ 5. an exponential filter

const FILTER: &str = r#"
Reading: { id, value: Number | F64 };
ExpFilter: Recurrence: {
    smoothing: Rational: >= 0: <= 1,
    initial:   Number | F64,
    value: match steps {
        []      => initial,
        [r, ..] => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
room:    ExpFilter: { steps: kitchen, smoothing: 0.2, initial: 20 };

check: (ExpFilter: { smoothing: 0.2, initial: 0, steps: [Reading: { value: 1 }, Reading: { value: 1 }] }).value;
check: 0.96;
"#;

#[test]
fn case_5_an_exponential_filter_over_a_topic() {
    assert_eq!(value(FILTER, "(ExpFilter: { smoothing: 0.2, initial: 0, steps: [Reading: { value: 1 }, Reading: { value: 1 }] }).value"), "0.96");
    let (mut a, _) = app(FILTER);
    assert_eq!(show(&mut a, "room.value"), "20");
    handle(&mut a, "Reading: { to: kitchen, value: 30 }");
    assert_eq!(show(&mut a, "room.value"), "28");
    handle_into(&mut a, "kitchen", "Reading: { value: 30 }");
    assert_eq!(show(&mut a, "room.value"), "29.6");
    assert_eq!(show(&mut a, "room.history[1].value"), "28");
}

// ------------------------------------------------------------------ 6. three fields

const FORM: &str = r#"
Typed: { id, text: Str };
Field: { steps: [Typed; _], text: match steps { [t, ..] => t.text, [] => "" } };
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

Viewer: {
    steps: [Event; _],
    read:  EventMapping: { each: steps, send: match event { l: Load => Read: { to: files, path: l.path }, _ => None } },
    shown: match steps {
        [l: Load, ..]          => f"loading {l.path}",
        [r: ReadCompleted, ..] => r.contents,
        [f: ReadFailed, ..]    => f"could not read: {f.error}",
        _                       => "",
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
    assert_eq!(show(&mut a, "viewer.steps[0].request.path"), "\"a.txt\"");
    let out = a.handle("Load: { to: viewer, path: \"b.txt\" }").unwrap();
    a.reply(&out[0], "ReadFailed: { request, error: \"no such file\" }").unwrap();
    assert_eq!(show(&mut a, "viewer.shown"), "\"could not read: no such file\"");
    // an answer is no `Load`: it sends nothing
    assert_eq!(show(&mut a, "viewer.steps.len"), "4");
}

// ------------------------------------------------------------------ 8. a todo list

const TODOS: &str = r#"
Add: { id, title: Str };
Toggle: { id };
Delete: { id };

Row: {
    steps:   [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in steps].len % 2 == 1,
    deleted: steps is [.., Delete, ..],
};
Todos: {
    steps: [Add; _],
    rows:  OrderedMap: { pairs: [[a.place, Row: { id: id[a.place], title: a.title }] for a in steps.reversed] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
"#;

#[test]
fn case_8_a_todo_list_whose_rows_have_their_own_identity() {
    let (mut a, _) = app(TODOS);
    // places: Start 0 and its RunDone 1; each Add then its RunDone
    handle(&mut a, "Add: { to: todos, title: \"milk\" }"); // 2
    handle(&mut a, "Add: { to: todos, title: \"eggs\" }"); // 4
    handle(&mut a, "Add: { to: todos, title: \"tea\" }"); // 6
    assert_eq!(show(&mut a, "todos.shown"), r#"["milk", "eggs", "tea"]"#);
    assert_eq!(show(&mut a, "todos.rows.keys"), "[2, 4, 6]");
    handle(&mut a, "Toggle: { to: todos.rows.at[4] }");
    assert_eq!(show(&mut a, "todos.rows.at[4].done"), "true");
    assert_eq!(show(&mut a, "todos.rows.at[2].done"), "false");
    // into a row's input by its name
    handle_into(&mut a, "todos → rows → 2", "Delete");
    assert_eq!(show(&mut a, "todos.shown"), r#"["eggs", "tea"]"#);
    // a row keeps its own steps when another is added
    handle(&mut a, "Add: { to: todos, title: \"jam\" }");
    assert_eq!(show(&mut a, "todos.rows.at[4].done"), "true");
    assert_eq!(show(&mut a, "todos.shown"), r#"["eggs", "tea", "jam"]"#);
}

// ------------------------------------------------------------------ 9. an HTTP endpoint

const HELLO: &str = r#"
Request: { id, conn: Entity, method: Str, path: Str };
Reply:   { id, status: Int32, body: Str };
client:  Entity: { id };

http:  [Request; _];
hello: EventMapping: { each: http, send: match event {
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

TimedDoor: Door: {
    start_timer: EventOnChange: { value: state, send: match new { Open   => StartTimer: { to: clock, every_ms: 1000 }, _ => None } },
    stop_timer:  EventOnChange: { value: state, send: match new { Closed => StopTimer: { to: clock }, _ => None } },
};
garage: TimedDoor: { id };
"#;

#[test]
fn case_10_a_timer_that_runs_only_while_a_door_is_open() {
    let (mut a, first) = app(&format!("{DOOR}{TIMED}"));
    // closed at the start: `stop_timer`'s condition holds the first time it is looked at
    assert_eq!(first, vec!["StopTimer: { to: clock }"]);
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StartTimer: { to: clock, every_ms: 1000 }"]);
    // a tick changes no state: nothing is sent
    assert!(handle(&mut a, "Tick: { to: garage }").is_empty());
    assert!(handle(&mut a, "Tick: { to: garage }").is_empty());
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StopTimer: { to: clock }"]);
    assert!(handle(&mut a, "Lock: { to: garage }").is_empty());
    assert!(handle(&mut a, "Push: { to: garage }").is_empty());
    assert_eq!(show(&mut a, "garage.state"), "Locked");
}

// ------------------------------------------------------------------ 12. an alarm

const ALARM: &str = r#"
TooHot: { id }; Cooled: { id };
pager: Entity: { id };

hot_alert: EventOnChange: { value: room.value > 30,  send: match new { true => TooHot: { to: pager }, _ => None } };
cooled:    EventOnChange: { value: room.value <= 30, send: match new { true => Cooled: { to: pager }, _ => None } };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log:  EventOnChange: { value: front_door.state, send: DoorMoved: { to: notices, old, new } };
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
    // cool at the start: `cooled` holds the first time it is looked at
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
Room:    { steps: [Reading; _], last: match steps { [r, ..] => r.value, [] => 0 } };
hall:    Room: { id };
notices: [Event; _];

incoming: [Event; _];
route: EventMapping: { each: incoming, send: match event {
    None       => None,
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
first:  { id, steps: [Go; _], send: EventMapping: { each: steps, send: A: { to: second } },
          also: EventMapping: { each: steps, send: B: { to: third } } };
second: { id, steps: [A; _], send: EventMapping: { each: steps, send: C: { to: third } } };
third:  { id, steps: [B | C; _], seen: [e.id for e in steps.reversed] };
"#;
    let (mut a, _) = app(src);
    handle(&mut a, "Go: { to: first }");
    // the pieces of one thing in written order, and each answer's answers after them
    assert_eq!(show(&mut a, "third.seen"), "[B, C]");
    assert_eq!(show(&mut a, "[e.place for e in third.steps.reversed]"), "[4, 5]");
}

#[test]
fn a_step_sees_the_program_just_after_the_event_before_its_own() {
    let src = r#"
Go: { id }; Bump: { id }; Saw: { id, count: Int32 };
counter: { id, steps: [Bump; _], count: steps.len };
outside: Entity: { id };
watcher: { id, steps: [Go; _], tell: EventMapping: { each: steps, send: Saw: { to: outside, count: counter.count } } };
panel: { id, steps: [Go; _], press: EventMapping: { each: steps, send: Bump: { to: counter } } };
both: { id, steps: [Go; _], fan: EventMapping: { each: steps, send: Go: { to: panel } },
        fan_too: EventMapping: { each: steps, send: Go: { to: watcher } } };
"#;
    let (mut a, _) = app(src);
    // `both` sends Go to the panel, then to the watcher; the panel's Bump comes after both,
    // so the watcher's step sees the counter before it
    assert_eq!(handle(&mut a, "Go: { to: both }"), vec!["Saw: { to: outside, count: 0 }"]);
    assert_eq!(show(&mut a, "counter.count"), "1");
    assert_eq!(handle(&mut a, "Go: { to: watcher }"), vec!["Saw: { to: outside, count: 1 }"]);
}

#[test]
fn an_event_with_no_to_goes_into_the_nearest_thing_around() {
    let src = r#"
Go: { id }; Again: { id };
echo: { id, steps: [Go | Again; _], n: steps.len, back: EventMapping: { each: steps, send: match event { _: Go => Again, _ => None } } };
"#;
    let (mut a, _) = app(src);
    handle(&mut a, "Go: { to: echo }");
    assert_eq!(show(&mut a, "echo.n"), "2");
    assert_eq!(show(&mut a, "echo.steps[0].id == Again.id"), "true");
    // a piece with no thing around it has nowhere to send an event with no `to`
    let lost = r#"
Go: { id }; Again: { id };
go: [Go; _];
back: EventMapping: { each: go, send: Again };
"#;
    let (mut a, _) = app(lost);
    let e = a.handle("Go: { to: go }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS", "{e}");
}

#[test]
fn places_count_the_events_that_go_inside() {
    let (mut a, _) = app(VIEWER);
    assert_eq!(a.log(), vec!["host → Start: { to: start }", "host → RunDone: { to: runs }"]);
    // the Load takes place 2 and the run's RunDone 3; the Read sent outside takes none
    let out = a.handle("Load: { to: viewer, path: \"a.txt\" }").unwrap();
    assert_eq!(show(&mut a, "viewer.steps[0].place"), "2");
    assert_eq!(show(&mut a, "runs[0].place"), "3");
    a.reply(&out[0], "ReadCompleted: { request, contents: \"x\" }").unwrap();
    assert_eq!(show(&mut a, "viewer.steps[0].place"), "4");
    // a run of only events sent outside adds no RunDone
    let before = a.log_len();
    assert!(a.handle("Read: { to: files, path: \"z\" }").unwrap().len() == 1);
    assert_eq!(a.log_len(), before + 1);
    assert_eq!(show(&mut a, "runs.len"), "3");
}

#[test]
fn a_thing_with_two_inputs_is_sent_to_by_naming_the_list() {
    let src = r#"
Push: { id }; Ring: { id };
door: { id, pushes: [Push; _], rings: [Ring; _], n: pushes.len * 10 + rings.len };
"#;
    let (mut a, _) = app(src);
    handle(&mut a, "Push: { to: door.pushes }");
    handle(&mut a, "Ring: { to: door.rings }");
    handle_into(&mut a, "door → rings", "Ring");
    assert_eq!(show(&mut a, "door.n"), "12");
    let e = a.handle("Push: { to: door }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-TWO-INPUTS", "{e}");
    assert!(e.message.contains("door.pushes") && e.message.contains("door.rings"), "{e}");
}

#[test]
fn a_change_into_true_sends_at_the_end_of_a_run() {
    let src = r#"
Bump: { id }; Big: { id }; Small: { id };
outside: Entity: { id };
counter: { id, steps: [Bump; _], count: steps.len };
big:   EventOnChange: { value: counter.count >= 2, send: match new { true => Big: { to: outside }, _ => None } };
small: EventOnChange: { value: counter.count < 2,  send: match new { true => Small: { to: outside }, _ => None } };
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
fn a_change_is_looked_at_at_the_end_of_each_run_not_at_each_event() {
    let src = r#"
Go: { id }; Bump: { id }; Changed: { id, old: _, new: _ };
outside: Entity: { id };
counter: { id, steps: [Bump; _], count: steps.len };
twice: { id, steps: [Go; _], a: EventMapping: { each: steps, send: Bump: { to: counter } },
         b: EventMapping: { each: steps, send: Bump: { to: counter } } };
seen: EventOnChange: { value: counter.count, send: Changed: { to: outside, old, new } };
"#;
    let (mut a, first) = app(src);
    assert_eq!(first, vec!["Changed: { to: outside, old: None, new: 0 }"]);
    // two Bumps in one run: one change, from 0 to 2
    assert_eq!(handle(&mut a, "Go: { to: twice }"), vec!["Changed: { to: outside, old: 0, new: 2 }"]);
    assert_eq!(show(&mut a, "seen.seen.now"), "2");
}

#[test]
fn a_cascade_that_never_ends_stops_at_the_limit() {
    let src = r#"
Ping: { id };
echo: { id, steps: [Ping; _], back: EventMapping: { each: steps, send: Ping } };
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
    agree(PANEL, &[H("OnClick: { to: panel }"), H("OnClick: { to: panel }"), H("Increment: { to: counter }")], &["counter.count", "panel.steps.len"]);
    agree(LOG, &[H("Notice: { to: notices, text: \"a\" }"), I("notices", "Notice: { text: \"b\" }"), H("Notice: { to: notices, text: \"c\" }")], &["log.lines"]);
    agree(
        DOOR,
        &[H("Push: { to: front_door }"), H("Push: { to: back_door }"), H("Push: { to: front_door }"), H("Lock: { to: front_door }"), H("Push: { to: front_door }"), H("Unlock: { to: front_door }")],
        &["front_door.state", "back_door.state", "front_door.history[1].state", "front_door.history.len", "front_door.history[-1].state", "front_door.steps.len"],
    );
    agree(FILTER, &[H("Reading: { to: kitchen, value: 30 }"), I("kitchen", "Reading: { value: 30 }"), H("Reading: { to: kitchen, value: 3 }")], &["room.value", "room.history[1].value"]);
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
            H("Toggle: { to: todos.rows.at[4] }"),
            H("Delete: { to: todos.rows.at[2] }"),
            H("Add: { to: todos, title: \"jam\" }"),
            I("todos → rows → 4", "Toggle"),
        ],
        &["todos.shown", "todos.rows.at[4].done", "todos.rows.at[2].deleted"],
    );
    agree(HELLO, &[H("Request: { to: http, conn: client, method: \"GET\", path: \"/x\" }"), I("http", "Request: { conn: client, method: \"GET\", path: \"/y\" }")], &[]);
    agree(
        &format!("{DOOR}{TIMED}"),
        &[H("Push: { to: garage }"), H("Tick: { to: garage }"), H("Push: { to: garage }"), H("Tick: { to: garage }"), H("Lock: { to: garage }"), H("Push: { to: garage }")],
        &["garage.state", "garage.history[1].state", "garage.start_timer.seen.now"],
    );
    agree(
        &alarm(),
        &[H("Reading: { to: kitchen, value: 25 }"), H("Reading: { to: kitchen, value: 35 }"), H("Push: { to: front_door }"), H("Reading: { to: kitchen, value: 36 }"), H("Reading: { to: kitchen, value: 20 }"), H("Push: { to: front_door }")],
        &["room.value", "hot_alert.seen.now", "log.moves.len", "[m.new for m in log.moves]"],
    );
    agree(
        ROUTER,
        &[H("Alarm: { to: incoming, level: 3 }"), H("Reading: { to: incoming, room: hall, value: 21 }"), H("Notice: { to: incoming, text: \"hi\" }")],
        &["hall.last", "notices.len"],
    );
}

// ------------------------------------------------------------------ a Recurrence read while its steps are not known

/// A `Recurrence` field worked out from `history[1]`, read where its steps are not known (when
/// the program is checked, before any event), waits for its steps, as any field reading an
/// input not given yet: `history[1]` of a value whose steps are not known is the value being
/// worked out, not a new one to work out again.
const COUNT_SERIES: &str = r#"
Click: { id, n: Int32 };
Counter: Recurrence: { steps: [Click; _], count: match steps { [] => 0, [c, ..] => (history[1].count + c.n) % 100 } };
counter: Counter: { id };
"#;

#[test]
fn a_series_of_ints_read_before_its_steps() {
    if let Err(e) = Source::text(COUNT_SERIES).evaluate() {
        panic!("{e}");
    }
    assert_eq!(value(COUNT_SERIES, "(Counter: { steps: [Click: { n: 60 }, Click: { n: 50 }, Click: { n: 3 }] }).count"), "13");
    let (mut a, _) = app(COUNT_SERIES);
    assert_eq!(show(&mut a, "counter.count"), "0");
    handle(&mut a, "Click: { to: counter, n: 70 }");
    handle(&mut a, "Click: { to: counter, n: 45 }");
    assert_eq!(show(&mut a, "counter.count"), "15");
    assert_eq!(show(&mut a, "counter.history[1].count"), "70");
}

#[test]
fn a_statement_reading_a_series_waits_while_compiling() {
    let src = format!("{DOOR}\nx: front_door.state == Open;\n");
    let p = Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    match p.show("x") {
        Err(e) => assert_eq!(e.code, "E-NOT-KNOWN", "{e}"),
        Ok(x) => panic!("x is not known while compiling: {x}"),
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
T: Recurrence: { steps: [Push; _], n: match steps { [] => 0, [_, ..] => history[1].n + 1 }, big: n > 3 };
t: T: { id };
"#;

#[test]
fn a_field_beside_a_series_count_reads_it() {
    if let Err(e) = Source::text(BIG_SERIES).evaluate() {
        panic!("{e}");
    }
    assert_eq!(value(BIG_SERIES, "(T: { steps: [Push, Push, Push, Push] }).big"), "true");
    let (mut a, _) = app(BIG_SERIES);
    assert_eq!(show(&mut a, "[t.n, t.big]"), "[0, false]");
    for _ in 0..4 {
        handle(&mut a, "Push: { to: t }");
    }
    assert_eq!(show(&mut a, "[t.n, t.big]"), "[4, true]");
}
