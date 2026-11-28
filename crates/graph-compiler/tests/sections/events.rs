//! The event runtime (`book::events`): the cases of `DESIGN_EVENTS.md`, section 6, handed
//! events one at a time and checked against what the program shows and sends. The views of
//! the cases are left out here (a page needs `html.graph`; `graph-html`'s tests run those).

use graph_compiler::book::events::App;
use graph_compiler::Source;

fn app(src: &str) -> App {
    match App::new(src) {
        Ok((a, _)) => a,
        Err(e) => panic!("{e}"),
    }
}

fn show(app: &mut App, path: &str) -> String {
    app.show(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn handle(app: &mut App, event: &str) -> Vec<String> {
    app.handle(event).unwrap_or_else(|e| panic!("{event}: {e}")).iter().map(|s| s.to_string()).collect()
}

/// The value of `expr` in a plain compile of `src` (no runtime).
#[allow(dead_code)]
fn value(src: &str, expr: &str) -> String {
    let p = Source::text(&format!("{src}\nasked: {expr};")).evaluate().unwrap_or_else(|e| panic!("{e}"));
    p.show("asked").unwrap_or_else(|e| panic!("{expr}: {e}"))
}

// ------------------------------------------------------------------ 1. a click counter

const COUNTER: &str = r#"
OnClick: { id };
Counter: Receiver: { count: events_in.len };
counter: Counter: { id };
"#;

#[test]
fn case_1_a_click_counter_counts_what_it_receives() {
    let mut a = app(COUNTER);
    assert_eq!(show(&mut a, "counter.count"), "0");
    assert!(handle(&mut a, "OnClick: { to: counter }").is_empty());
    assert_eq!(show(&mut a, "counter.count"), "1");
    handle(&mut a, "OnClick: { to: counter }");
    assert_eq!(show(&mut a, "counter.count"), "2");
    // an event to a channel nobody hears changes nothing
    handle(&mut a, "OnClick: { to: \"elsewhere\" }");
    assert_eq!(show(&mut a, "counter.count"), "2");
}

// ------------------------------------------------------------------ 2 and 3. a panel, a log

const PANEL: &str = r#"
OnClick: { id };
Increment: { id };
Counter: Receiver: { count: events_in.len };
counter: Counter: { id };
Panel: Receiver: Sender: {
    target:     Address,
    events_out: match events_in[-1] { _: OnClick => [Increment: { to: target }], _ => [] },
};
panel: Panel: { id, target: counter };
log: Receiver: { listens_to: ["all", panel], lines: [e.id for e in events_in] };
"#;

#[test]
fn case_2_a_panel_turns_clicks_into_increments() {
    let mut a = app(PANEL);
    assert!(handle(&mut a, "OnClick: { to: panel }").is_empty());
    assert_eq!(show(&mut a, "counter.count"), "1");
    handle(&mut a, "OnClick: { to: panel }");
    assert_eq!(show(&mut a, "counter.count"), "2");
    assert_eq!(
        a.log(),
        vec![
            "host → Start: { to: \"start\" }",
            "host → OnClick: { to: panel }",
            "panel → Increment: { to: counter }",
            "host → OnClick: { to: panel }",
            "panel → Increment: { to: counter }",
        ]
    );
}

#[test]
fn case_3_a_log_hears_a_channel_and_a_panel() {
    let mut a = app(PANEL);
    handle(&mut a, "OnClick: { to: panel }");
    handle(&mut a, "Increment: { to: \"all\" }");
    // the panel's click and the channel's event; not the Increment the panel sends on
    assert_eq!(show(&mut a, "log.lines"), "[OnClick, Increment]");
    assert_eq!(show(&mut a, "counter.count"), "1");
}

// ------------------------------------------------------------------ 4. a door

const DOOR: &str = r#"
Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: Machine: {
    on: [Push, Lock, Unlock],
    { state: Closed | Open | Locked }: match [before.state, event] {
        [_, Init]        => { state: Closed },
        [Closed, Push]   => { state: Open },
        [Open,   Push]   => { state: Closed },
        [Closed, Lock]   => { state: Locked },
        [Locked, Unlock] => { state: Closed },
        _                => before,
    },
};
front_door: Door: Receiver: { id };
back_door:  Door: Receiver: { id };
"#;

#[test]
fn case_4_a_door_given_its_history_by_hand() {
    assert_eq!(value(DOOR, "(Door: { events_in: [Push, Push, Lock] }).state"), "Locked");
    assert_eq!(value(DOOR, "(Door: { events_in: [] }).state"), "Closed");
    assert_eq!(value(DOOR, "(Door: { events_in: [Push] }).before.state"), "Closed");
    // a Push while locked changes nothing
    assert_eq!(value(DOOR, "(Door: { events_in: [Lock, Push] }).state"), "Locked");
    // the check written as two statements about one name
    let checked = format!("{DOOR}\ncheck: (Door: {{ events_in: [Push, Push, Lock] }}).state;\ncheck: Locked;");
    assert!(Source::text(&checked).evaluate().is_ok());
}

#[test]
fn case_4_doors_step_on_their_own_events() {
    let mut a = app(DOOR);
    assert_eq!(show(&mut a, "front_door.state"), "Closed");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "front_door.state"), "Open");
    assert_eq!(show(&mut a, "back_door.state"), "Closed");
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Lock: { to: front_door }");
    assert_eq!(show(&mut a, "front_door.state"), "Locked");
    assert_eq!(show(&mut a, "front_door.before.state"), "Closed");
    assert_eq!(show(&mut a, "front_door.states[-3].state"), "Open");
    assert_eq!(show(&mut a, "front_door.states[0].state"), "Closed");
    assert_eq!(show(&mut a, "front_door.states.len"), "4");
    // a copy is the same thing
    assert_eq!(show(&mut a, "front_door.before.id == front_door.id"), "true");
}

// ------------------------------------------------------------------ a fold, written plainly

// DESIGN_EVENTS.md, section 5: each step copies the value before and reads it by name inside
// the copy (OPEN_QUESTIONS 101: `before` after `..` keeps its outer meaning in the braces)
const TILL: &str = r#"
Paid: { id, amount: Int };
Refund: { id };
Till: Machine: {
    on: [Paid, Refund],
    { total: Int, count: Int }: match event {
        Init      => { total: 0, count: 0 },
        p: Paid   => { ..before, total: before.total + p.amount, count: before.count + 1 },
        _: Refund => { ..before, total: 0 },
    },
};
till: Till: Receiver: { id };
"#;

#[test]
fn a_fold_copies_the_value_before_and_reads_it_by_name() {
    let given = "(Till: { events_in: [Paid: { amount: 3 }, Paid: { amount: 4 }, Paid: { amount: 5 }] })";
    assert_eq!(value(TILL, &format!("{given}.total")), "12");
    assert_eq!(value(TILL, &format!("{given}.count")), "3");
    assert_eq!(value(TILL, &format!("{given}.before.total")), "7");
    // a field the arm does not write is copied
    let refunded = "(Till: { events_in: [Paid: { amount: 3 }, Refund, Paid: { amount: 4 }] })";
    assert_eq!(value(TILL, &format!("{refunded}.total")), "4");
    assert_eq!(value(TILL, &format!("{refunded}.count")), "2");
    let mut a = app(TILL);
    assert_eq!(show(&mut a, "till.total"), "0");
    for amount in [2, 3, 4] {
        handle(&mut a, &format!("Paid: {{ to: till, amount: {amount} }}"));
    }
    assert_eq!(show(&mut a, "till.total"), "9");
    assert_eq!(show(&mut a, "till.count"), "3");
    assert_eq!(show(&mut a, "till.states[1].total"), "2");
}

// ------------------------------------------------------------------ 5. an exponential filter

const FILTER: &str = r#"
Reading: { id, value: Number | F64 };
ExpFilter: Machine: {
    on:        [Reading],
    smoothing: Rational: >= 0: <= 1,
    initial:   Number | F64,
    { value: Number | F64 }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20 };
"#;

#[test]
fn case_5_an_exponential_filter() {
    assert_eq!(
        value(FILTER, "(ExpFilter: { smoothing: 0.2, initial: 0, events_in: [Reading: { value: 1 }, Reading: { value: 1 }] }).value"),
        "0.96"
    );
    let mut a = app(FILTER);
    assert_eq!(show(&mut a, "room.value"), "20");
    handle(&mut a, "Reading: { to: \"sensor\", value: 30 }");
    assert_eq!(show(&mut a, "room.value"), "28");
    handle(&mut a, "Reading: { to: \"sensor\", value: 30 }");
    assert_eq!(show(&mut a, "room.value"), "29.6");
}

// ------------------------------------------------------------------ 6. three fields

const FORM: &str = r#"
Typed: { id, text: Str };
Field: Receiver: { text: events_in[-1].text ?? "" };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
"#;

#[test]
fn case_6_a_form_with_three_independent_fields() {
    let mut a = app(FORM);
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
Open:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };

Viewer: Receiver: Sender: {
    events_out: match events_in[-1] {
        o: Open => [Read: { to: files, path: o.path }],
        _       => [],
    },
    shown: match events_in[-1] {
        o: Open          => f"loading {o.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        _                => "",
    },
};
viewer: Viewer: { id };
"#;

#[test]
fn case_7_a_file_viewer_asks_files_and_shows_the_answer() {
    let mut a = app(VIEWER);
    let out = a.handle("Open: { to: viewer, path: \"a.txt\" }").unwrap();
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].to_string(), "Read: { to: files, path: \"a.txt\" }");
    assert_eq!(out[0].to(), "files");
    assert_eq!(out[0].from.as_ref().and_then(|f| f.id_name()).as_deref(), Some("viewer"));
    assert_eq!(show(&mut a, "viewer.shown"), "\"loading a.txt\"");
    // the host answers to whoever sent the request
    let back = a.reply(&out[0], "ReadCompleted: { request, contents: \"hello\" }").unwrap();
    assert!(back.is_empty(), "{back:?}");
    assert_eq!(show(&mut a, "viewer.shown"), "\"hello\"");
    assert_eq!(show(&mut a, "viewer.events_in[-1].request.path"), "\"a.txt\"");
    let out = a.handle("Open: { to: viewer, path: \"b.txt\" }").unwrap();
    a.reply(&out[0], "ReadFailed: { request, error: \"no such file\" }").unwrap();
    assert_eq!(show(&mut a, "viewer.shown"), "\"could not read: no such file\"");
}

// ------------------------------------------------------------------ 8. a todo list

const TODOS: &str = r#"
Add: { id, title: Str };
Toggle: { id };
Delete: { id };

Row: Receiver: {
    title:   Str,
    done:    [t for t: Toggle in events_in].len % 2 == 1,
    deleted: events_in is [.._, Delete, .._],
};
Todos: Receiver: {
    adds: [a for a: Add in events_in],
    rows: OrderedMap: { pairs: [[n, Row: { id: id[n], title: adds[n].title }] for n in 0..adds.len] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
"#;

#[test]
fn case_8_a_todo_list_whose_rows_have_their_own_identity() {
    let mut a = app(TODOS);
    handle(&mut a, "Add: { to: todos, title: \"milk\" }");
    handle(&mut a, "Add: { to: todos, title: \"eggs\" }");
    handle(&mut a, "Add: { to: todos, title: \"tea\" }");
    assert_eq!(show(&mut a, "todos.shown"), r#"["milk", "eggs", "tea"]"#);
    handle(&mut a, "Toggle: { to: todos.rows.at[1] }");
    assert_eq!(show(&mut a, "todos.rows.at[1].done"), "true");
    assert_eq!(show(&mut a, "todos.rows.at[0].done"), "false");
    handle(&mut a, "Delete: { to: todos.rows.values[0] }");
    assert_eq!(show(&mut a, "todos.shown"), r#"["eggs", "tea"]"#);
    // a row keeps what it heard when another is added
    handle(&mut a, "Add: { to: todos, title: \"jam\" }");
    assert_eq!(show(&mut a, "todos.rows.at[1].done"), "true");
    assert_eq!(show(&mut a, "todos.shown"), r#"["eggs", "tea", "jam"]"#);
}

// ------------------------------------------------------------------ 9. an HTTP endpoint

const HELLO: &str = r#"
Request: { id, conn: Id, method: Str, path: Str };
Reply:   { id, status: Int32, body: Str };
client:  Entity: { id };

hello: Receiver: Sender: {
    listens_to: ["http"],
    events_out: match events_in[-1] {
        r: Request => [Reply: { to: r.conn, status: 200, body: f"hello {r.path}" }],
        _          => [],
    },
};
"#;

#[test]
fn case_9_an_http_endpoint_answers_the_client_that_asked() {
    let mut a = app(HELLO);
    let out = handle(&mut a, "Request: { to: \"http\", conn: client.id, method: \"GET\", path: \"/x\" }");
    assert_eq!(out, vec!["Reply: { to: client, status: 200, body: \"hello /x\" }"]);
}

// ------------------------------------------------------------------ 10. a timer while a door is open

const TIMED: &str = r#"
Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;
Door: Machine: {
    on: [Push, Lock, Unlock],
    { state: Closed | Open | Locked }: match [before.state, event] {
        [_, Init]        => { state: Closed },
        [Closed, Push]   => { state: Open },
        [Open,   Push]   => { state: Closed },
        [Closed, Lock]   => { state: Locked },
        [Locked, Unlock] => { state: Closed },
        _                => before,
    },
};
Tick:       { id };
StartTimer: { id, every_ms: Int64 };
StopTimer:  { id };

TimedDoor: Door: Receiver: Sender: {
    // a `Machine` sends for each step: a `Tick` it hears is not one, and sends nothing
    events_out: match [before.state, state] {
        [Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
        [Open, Closed] => [StopTimer: { to: clock }],
        _              => [],
    },
};
garage: TimedDoor: { id };
"#;

#[test]
fn case_10_a_timer_that_runs_only_while_a_door_is_open() {
    let mut a = app(TIMED);
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StartTimer: { to: clock, every_ms: 1000 }"]);
    // not a step: nothing is sent, though `before.state` and `state` still differ
    assert!(handle(&mut a, "Tick: { to: garage }").is_empty());
    assert!(handle(&mut a, "Tick: { to: garage }").is_empty());
    assert_eq!(handle(&mut a, "Push: { to: garage }"), vec!["StopTimer: { to: clock }"]);
    assert!(handle(&mut a, "Tick: { to: garage }").is_empty());
    assert!(handle(&mut a, "Lock: { to: garage }").is_empty());
    assert!(handle(&mut a, "Push: { to: garage }").is_empty());
}

const STEPPER: &str = r#"
Go: { id }; Noise: { id }; Hello: { id }; Went: { id, n: Int32 };
Stepper: Machine: Receiver: Sender: {
    on: [Go],
    { n: Int32 }: match event { Init => { n: 0 }, _: Go => { n: before.n + 1 } },
    events_out: match event {
        Init  => [Hello: { to: outside }],
        _: Go => [Went: { to: outside, n }],
    },
};
outside: Entity: { id };
stepper: Stepper: { id };
"#;

const READS_OTHER: &str = r#"
Bump: { id }; Go: { id };
counter: Receiver: { id, count: events_in.len };
Seen: Machine: { on: [Go], { at: Int32 }: match event { Init => { at: 0 }, _: Go => { at: counter.count } } };
seen: Seen: Receiver: { id };
"#;

#[test]
fn a_machine_that_sends_answers_each_step_and_init_first() {
    let src = STEPPER;
    let (mut a, first) = App::new(src).unwrap_or_else(|e| panic!("{e}"));
    // `Init` is its first step, taken when the program starts
    let first: Vec<String> = first.iter().map(|s| s.to_string()).collect();
    assert_eq!(first, vec!["Hello: { to: outside }"]);
    assert_eq!(handle(&mut a, "Go: { to: stepper }"), vec!["Went: { to: outside, n: 1 }"]);
    // heard, but not a step: not answered
    assert!(handle(&mut a, "Noise: { to: stepper }").is_empty());
    assert_eq!(handle(&mut a, "Go: { to: stepper }"), vec!["Went: { to: outside, n: 2 }"]);
    assert_eq!(show(&mut a, "stepper.handled.len"), "3");
    assert_eq!(show(&mut a, "stepper.events_in.len"), "3");
}

// ------------------------------------------------------------------ 12. an alarm

const ALARM: &str = r#"
Reading: { id, value: Number | F64 };
ExpFilter: Machine: {
    on:        [Reading],
    smoothing: Rational: >= 0: <= 1,
    initial:   Number | F64,
    { value: Number | F64 }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0, initial: 20 };

TooHot: { id }; Cooled: { id };
pager: Entity: { id };

hot_alert: When: { id, condition: room.value > 30,  send: TooHot: { to: pager } };
cooled:    When: { id, condition: room.value <= 30, send: Cooled: { to: pager } };
"#;

#[test]
fn case_12_an_alarm_when_the_room_gets_too_hot() {
    let mut a = app(ALARM);
    assert!(handle(&mut a, "Reading: { to: \"sensor\", value: 25 }").is_empty());
    assert_eq!(handle(&mut a, "Reading: { to: \"sensor\", value: 35 }"), vec!["TooHot: { to: pager }"]);
    // still hot: nothing new
    assert!(handle(&mut a, "Reading: { to: \"sensor\", value: 36 }").is_empty());
    assert_eq!(handle(&mut a, "Reading: { to: \"sensor\", value: 20 }"), vec!["Cooled: { to: pager }"]);
}

const DOOR_LOG: &str = r#"
DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
door_log: Receiver: Sender: {
    id,
    watch:      Watch: { value: front_door.state, on_change: DoorMoved },
    events_out: match events_in[-1] { m: DoorMoved => [{ ..m, to: "all" }], _ => [] },
};
log: Receiver: { listens_to: ["all"], lines: [[e.old, e.new] for e: DoorMoved in events_in] };
"#;

#[test]
fn case_12_a_watch_on_any_value() {
    let mut a = app(&format!("{DOOR}{DOOR_LOG}"));
    assert_eq!(show(&mut a, "log.lines"), "[[None, Closed]]");
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Push: { to: back_door }");
    handle(&mut a, "Lock: { to: front_door }");
    handle(&mut a, "Push: { to: front_door }");
    // the back door, and a Lock while open, move nothing the watch sees
    assert_eq!(show(&mut a, "log.lines"), "[[None, Closed], [Closed, Open], [Open, Closed]]");
}

// ------------------------------------------------------------------ the run

#[test]
fn answers_come_before_answers_to_answers() {
    let src = r#"
Go: { id }; A: { id }; B: { id }; C: { id };
first: Receiver: Sender: { id, events_out: match events_in[-1] { _: Go => [A: { to: second }, B: { to: third }], _ => [] } };
second: Receiver: Sender: { id, events_out: match events_in[-1] { _: A => [C: { to: third }], _ => [] } };
third: Receiver: { id, seen: [e.id for e in events_in] };
"#;
    let mut a = app(src);
    handle(&mut a, "Go: { to: first }");
    assert_eq!(show(&mut a, "third.seen"), "[B, C]");
}

#[test]
fn a_step_sees_what_came_before_it_in_the_log() {
    let src = r#"
OnClick: { id }; Increment: { id }; Clicked: { id };
counter: Receiver: { id, count: events_in.len };
stats: Receiver: { id, seen: [counter.count for _ in events_in] };
panel: Receiver: Sender: { id, events_out: match events_in[-1] {
    _: OnClick => [Increment: { to: counter }, Clicked: { to: stats }], _ => [] } };
"#;
    let mut a = app(src);
    handle(&mut a, "OnClick: { to: panel }");
    assert_eq!(show(&mut a, "counter.count"), "1");
}

#[test]
fn an_event_with_no_to_goes_back_to_its_sender() {
    let src = r#"
Go: { id }; Again: { id };
echo: Receiver: Sender: { id, n: events_in.len, events_out: match events_in[-1] { _: Go => [Again], _ => [] } };
"#;
    let mut a = app(src);
    handle(&mut a, "Go: { to: echo }");
    assert_eq!(show(&mut a, "echo.n"), "2");
}

#[test]
fn a_cascade_that_never_ends_stops_at_the_limit() {
    let src = r#"
Ping: { id };
loop_: Receiver: Sender: { id, events_out: [Ping] };
"#;
    let mut a = app(src);
    a.set_limit(20);
    let e = a.handle("Ping: { to: loop_ }").unwrap_err();
    assert_eq!(e.code, "E-EVENTS-LIMIT", "{e}");
    assert!(e.message.contains("Ping: { to: loop_ }"), "{e}");
}

// ------------------------------------------------------------------ the kept program agrees

/// One thing handed in: an event, or the answer to the first event the step before sent.
enum Step<'a> {
    Handle(&'a str),
    Reply(&'a str),
}
use Step::{Handle as H, Reply as Rp};

/// The program kept for the whole run (the log growing in it) and the program compiled
/// again for each event give the same: what is sent, the log, and each of `reads`, after
/// each step.
fn agree(src: &str, steps: &[Step], reads: &[&str]) {
    let shown = |a: &mut App, r: &str| a.show(r).map_err(|e| e.code.to_string());
    let (mut kept, first_k) = App::new(src).unwrap_or_else(|e| panic!("{e}"));
    let (mut again, first_a) = App::recompiling(src, None, graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
    let text = |s: &[graph_compiler::book::events::Sent]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(text(&first_k), text(&first_a), "what the start sends");
    let (mut last_k, mut last_a) = (first_k, first_a);
    for (i, step) in steps.iter().enumerate() {
        let (k, a) = match step {
            H(e) => (kept.handle(e), again.handle(e)),
            Rp(e) => (kept.reply(&last_k[0], e), again.reply(&last_a[0], e)),
        };
        let (k, a) = (k.unwrap_or_else(|e| panic!("step {i}: {e}")), a.unwrap_or_else(|e| panic!("step {i}, compiled again: {e}")));
        assert_eq!(text(&k), text(&a), "what step {i} sends");
        assert_eq!(kept.log(), again.log(), "the log after step {i}");
        for r in reads {
            assert_eq!(shown(&mut kept, r), shown(&mut again, r), "`{r}` after step {i}");
        }
        (last_k, last_a) = (k, a);
    }
}

#[test]
fn the_kept_program_agrees_with_compiling_again_for_each_case() {
    agree(COUNTER, &[H("OnClick: { to: counter }"), H("OnClick: { to: counter }"), H("OnClick: { to: \"elsewhere\" }")], &["counter.count"]);
    agree(
        PANEL,
        &[H("OnClick: { to: panel }"), H("Increment: { to: \"all\" }"), H("OnClick: { to: panel }")],
        &["counter.count", "log.lines"],
    );
    agree(PANEL, &[H("OnClick: { to: panel }"), H("OnClick: { to: panel }"), H("OnClick: { to: panel }")], &["counter.count", "log.lines", "panel.events_in.len"]);
    agree(
        DOOR,
        &[H("Push: { to: front_door }"), H("Push: { to: back_door }"), H("Push: { to: front_door }"), H("Lock: { to: front_door }"), H("Push: { to: front_door }"), H("Unlock: { to: front_door }")],
        &["front_door.state", "back_door.state", "front_door.before.state", "front_door.states.len", "front_door.states[0].state", "front_door.before.events_in.len", "front_door.events_in.len"],
    );
    agree(
        FILTER,
        &[H("Reading: { to: \"sensor\", value: 30 }"), H("Reading: { to: \"sensor\", value: 30 }"), H("Reading: { to: \"elsewhere\", value: 3 }")],
        &["room.value", "room.before.value"],
    );
    agree(FORM, &[H("Typed: { to: name, text: \"Ann\" }"), H("Typed: { to: email, text: \"ann@x\" }"), H("Typed: { to: name, text: \"Anna\" }")], &["name.text", "email.text", "age.text"]);
    agree(
        VIEWER,
        &[H("Open: { to: viewer, path: \"a.txt\" }"), Rp("ReadCompleted: { request, contents: \"hello\" }"), H("Open: { to: viewer, path: \"b.txt\" }"), Rp("ReadFailed: { request, error: \"no such file\" }")],
        &["viewer.shown"],
    );
    agree(
        TODOS,
        &[
            H("Add: { to: todos, title: \"milk\" }"),
            H("Add: { to: todos, title: \"eggs\" }"),
            H("Toggle: { to: todos.rows.at[1] }"),
            H("Delete: { to: todos.rows.values[0] }"),
            H("Add: { to: todos, title: \"jam\" }"),
            H("Toggle: { to: todos.rows.at[1] }"),
        ],
        &["todos.shown", "todos.rows.at[1].done", "todos.rows.at[0].deleted"],
    );
    agree(HELLO, &[H("Request: { to: \"http\", conn: client.id, method: \"GET\", path: \"/x\" }"), H("Request: { to: \"http\", conn: client.id, method: \"GET\", path: \"/y\" }")], &[]);
    agree(
        TIMED,
        &[H("Push: { to: garage }"), H("Tick: { to: garage }"), H("Push: { to: garage }"), H("Tick: { to: garage }"), H("Lock: { to: garage }"), H("Push: { to: garage }")],
        &["garage.state", "garage.before.state"],
    );
    agree(
        ALARM,
        &[H("Reading: { to: \"sensor\", value: 25 }"), H("Reading: { to: \"sensor\", value: 35 }"), H("Reading: { to: \"sensor\", value: 36 }"), H("Reading: { to: \"sensor\", value: 20 }")],
        &["room.value", "hot_alert.events_in.len"],
    );
    agree(
        STEPPER,
        &[H("Go: { to: stepper }"), H("Noise: { to: stepper }"), H("Go: { to: stepper }"), H("Go: { to: stepper }")],
        &["stepper.n", "stepper.before.n", "stepper.states.len", "stepper.handled.len"],
    );
    // a step that reads another thing (as built: what compiling again gives)
    agree(
        READS_OTHER,
        &[H("Bump: { to: counter }"), H("Go: { to: seen }"), H("Bump: { to: counter }"), H("Bump: { to: counter }"), H("Go: { to: seen }")],
        &["seen.at", "seen.before.at", "counter.count"],
    );
    agree(
        &format!("{DOOR}{DOOR_LOG}"),
        &[H("Push: { to: front_door }"), H("Push: { to: back_door }"), H("Lock: { to: front_door }"), H("Push: { to: front_door }")],
        &["log.lines", "door_log.events_in.len"],
    );
}
