//! The programs on events among the examples (`examples/events/`, the sensor), each run on the
//! evaluator's runtime (`graph_compiler::book::events::App`) as a host would: events handed
//! into their inputs, what goes outside read, and the values the notebook's prose says.

use graph_compiler::book::events::{App, Sent};
use graph_compiler::book::include::Files;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The app of a program file (a notebook's program beside it), and what it sent at the start.
fn start(file: &str) -> (App, Vec<String>) {
    let path = root().join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
    match App::with_files(&text, path.parent().map(Path::to_path_buf), Files::Read) {
        Ok((a, first)) => (a, texts(&first)),
        Err(e) => panic!("{file}: {e}"),
    }
}

fn texts(s: &[Sent]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// What was sent outside but the page's commands.
fn not_page(s: &[String]) -> Vec<String> {
    s.iter().filter(|x| !x.starts_with("Patch:")).cloned().collect()
}

fn handle(app: &mut App, event: &str) -> Vec<String> {
    not_page(&texts(&app.handle(event).unwrap_or_else(|e| panic!("{event}: {e}"))))
}

fn show(app: &mut App, expr: &str) -> String {
    app.show(expr).unwrap_or_else(|e| panic!("{expr}: {e}"))
}

/// A browser's event (`html.graph`'s `Click`, `InputEvent`, `Submit`, …) as the host hands it in:
/// to the element `to`, with what was typed.
fn browser(kind: &str, to: &str, typed: &str) -> String {
    format!("{kind}: {{ to: {to}, target: {{ value: {typed:?}, checked: false }}, time_ms: 0 }}")
}

#[test]
fn events_1_inputs_and_topics() {
    let (mut a, first) = start("examples/events/01_inputs.graph");
    assert!(first.iter().any(|s| s.contains("apples: 0")), "{first:?}");
    handle(&mut a, &browser("Click", "apples", ""));
    handle(&mut a, &browser("Click", "apples", ""));
    handle(&mut a, "Increment: { to: apples }");
    // the button for the apples sends them an `Increment` for its click
    handle(&mut a, &browser("Click", "more_apples", ""));
    assert_eq!(show(&mut a, "apples.count"), "4");
    handle(&mut a, "Increment: { to: apples }");
    assert_eq!(show(&mut a, "[apples.count, pears.count]"), "[5, 0]");
    handle(&mut a, "Notice: { to: notices, text: \"hello\" }");
    handle(&mut a, "Notice: { to: notices, text: \"bye\" }");
    // newest first
    assert_eq!(show(&mut a, "[n.text for n in notices[0..100]]"), r#"["bye", "hello"]"#);
}

#[test]
fn events_2_sending_with_send() {
    let (mut a, _) = start("examples/events/02_on.graph");
    handle(&mut a, &browser("Click", "bonus", ""));
    handle(&mut a, &browser("Click", "bonus", ""));
    assert_eq!(show(&mut a, "score.points"), "2");
    // the echo steps over the bonus's events: each click gave the bell a ding too
    assert_eq!(show(&mut a, "bell.dings"), "2");
    // the bell sends itself one `Ding`, which sends nothing
    handle(&mut a, &browser("Click", "bell", ""));
    assert_eq!(show(&mut a, "bell.dings"), "3");
    assert_eq!(show(&mut a, "bonus.sent.len"), "2");
    // the desk sends each order to the kitchen and each complaint to the manager
    handle(&mut a, "Order: { to: inbox, dish: \"soup\" }");
    handle(&mut a, "Complaint: { to: inbox, text: \"cold\" }");
    handle(&mut a, "Order: { to: inbox, dish: \"tea\" }");
    assert_eq!(show(&mut a, "[kitchen.events.len, manager.events.len]"), "[2, 1]");
    // the order buttons send into the topic too
    handle(&mut a, &browser("Click", "orders.soup", ""));
    assert_eq!(show(&mut a, "kitchen.events.len"), "3");
    // an event with no `to` goes to the nearest thing around its sender that takes it
    handle(&mut a, &browser("Click", "panel.up", ""));
    handle(&mut a, &browser("Click", "panel.up", ""));
    handle(&mut a, &browser("Click", "panel.down", ""));
    assert_eq!(show(&mut a, "panel.level"), "1");
}

#[test]
fn events_3_a_series_a_door_and_a_smoothed_reading() {
    let (mut a, _) = start("examples/events/03_series.graph");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "[front_door.status, front_door.state.status, back_door.status]"), "[Open, Closed, Closed]");
    // a door must be closed to lock, and a push while locked changes nothing
    handle(&mut a, "Lock: { to: front_door }");
    handle(&mut a, "Push: { to: front_door }");
    handle(&mut a, "Lock: { to: front_door }");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "front_door.status"), "Locked");
    assert_eq!(show(&mut a, "front_door.states[-1].status"), "Closed");
    handle(&mut a, "Lock: { to: back_door }");
    // what the page lists: each door's moves, the first look of each included
    assert_eq!(
        show(&mut a, "[[m.door, m.new] for m in moves.reversed]"),
        r#"[["front", Closed], ["back", Closed], ["front", Open], ["front", Closed], ["front", Locked], ["back", Locked]]"#
    );
    handle(&mut a, "Reading: { to: kitchen, value: 25f64 }");
    assert_eq!(show(&mut a, "room.value"), "21f64");
}

#[test]
fn events_5_a_file_read_and_a_timer() {
    let (mut a, first) = start("examples/events/05_outside.graph");
    assert_eq!(not_page(&first), vec!["StopTimer: { to: clock }"]);
    let out = a.handle(&browser("Submit", "viewer", "a.txt")).unwrap();
    let read: Vec<&Sent> = out.iter().filter(|s| s.kind() == "ReadFile").collect();
    assert_eq!(read.len(), 1, "{out:?}");
    assert_eq!(show(&mut a, "viewer.shown"), r#""loading a.txt""#);
    for answer in ["Opened: { size: 5 }", "Chunk: { text: \"hello\" }", "Ended"] {
        a.reply(read[0], answer).unwrap();
    }
    assert_eq!(show(&mut a, "viewer.shown"), r#""it has 5 bytes""#);
    // the timer runs while the garage is open, and counts the ticks that come back to it
    assert_eq!(handle(&mut a, &browser("Click", "garage", "")), vec!["StartTimer: { to: clock, every_ms: 1000 }"]);
    handle(&mut a, "Tick: { to: timer }");
    handle(&mut a, "Tick: { to: timer }");
    assert_eq!(handle(&mut a, &browser("Click", "garage", "")), vec!["StopTimer: { to: clock }"]);
    assert_eq!(show(&mut a, "timer.seconds"), "2");
}

#[test]
fn events_4_watching_values() {
    let (mut a, _) = start("examples/events/04_watching.graph");
    for _ in 0..3 {
        handle(&mut a, &browser("Click", "room.warmer", ""));
    }
    // 23°: too hot once
    assert_eq!(show(&mut a, "[room.temperature, alarm.events.len]"), "[23, 1]");
    handle(&mut a, &browser("Click", "room.cooler", ""));
    handle(&mut a, &browser("Click", "room.warmer", ""));
    assert_eq!(show(&mut a, "alarm.events.len"), "2");
    // every change the watcher heard, the first look with nothing before it
    assert_eq!(
        show(&mut a, "[[c.old, c.new] for c in temperatures.events.reversed]"),
        "[[None, 20], [20, 21], [21, 22], [22, 23], [23, 22], [22, 23]]"
    );
}

#[test]
fn events_6_a_form_of_three_boxes() {
    let (mut a, _) = start("examples/events/06_rows.graph");
    handle(&mut a, &browser("InputEvent", "name", "Ann"));
    handle(&mut a, &browser("InputEvent", "email", "ann@example.org"));
    handle(&mut a, &browser("InputEvent", "city", "Oslo"));
    assert_eq!(show(&mut a, "contact.html"), r#""<p>Ann &lt;ann@example.org&gt; lives in Oslo</p>""#);
}

#[test]
fn events_6_rows_of_their_own() {
    let (mut a, _) = start("examples/events/06_rows.graph");
    handle(&mut a, &browser("Submit", "todos", "milk"));
    handle(&mut a, &browser("Submit", "todos", "eggs"));
    let keys = show(&mut a, "todos.rows.keys");
    let first: String = keys.trim_matches(['[', ']']).split(',').next().unwrap().trim().to_string();
    // the row's box and its button each take their own clicks; the row reads them
    handle(&mut a, &browser("Click", &format!("todos.rows.at[{first}].box"), ""));
    assert_eq!(show(&mut a, "todos.left"), "1");
    handle(&mut a, &browser("Click", &format!("todos.rows.at[{first}].remove"), ""));
    assert_eq!(show(&mut a, "[r.words for r in todos.kept.values]"), r#"["eggs"]"#);
}

#[test]
fn events_7_a_thermostat_sends_its_alarms_to_the_log() {
    let (mut a, first) = start("examples/events/07_thermostat.graph");
    // the condition true at the start sends at once
    assert_eq!(not_page(&first), vec!["Alarm: { to: log, text: \"normal\", celsius: 20f64 }"]);
    handle(&mut a, "SetTarget: { to: hall, celsius: 22f64 }");
    handle(&mut a, "Reading: { to: hall, celsius: 19f64 }");
    assert_eq!(show(&mut a, "hall.heating"), "true");
    assert_eq!(handle(&mut a, "Reading: { to: hall, celsius: 31f64 }"), vec!["Alarm: { to: log, text: \"too hot\", celsius: 31f64 }"]);
    assert!(handle(&mut a, "Reading: { to: hall, celsius: 32f64 }").is_empty());
    assert_eq!(handle(&mut a, "Reading: { to: hall, celsius: 25f64 }"), vec!["Alarm: { to: log, text: \"normal\", celsius: 25f64 }"]);
    // the same alarms, newest first, in the topic the page lists
    assert_eq!(show(&mut a, "[alarm.text for alarm in alarms]"), r#"["normal", "too hot", "normal"]"#);
    // the buttons send the thermostat around them what they say, with no `to`
    handle(&mut a, &browser("Click", "hall.want_18", ""));
    assert_eq!(show(&mut a, "hall.target"), "18f64");
}

#[test]
fn events_8_rates_a_search_that_waits_a_trail_and_groups() {
    let (mut a, _) = start("examples/events/08_rate.graph");
    // the search box: a `TickRequest` per letter, the clock's `Tick` sends the newest text once
    let mut after = None;
    for t in ["a", "ap"] {
        let out = a.handle_into("search_box", &format!("InputEvent: {{ target: {{ value: {t:?}, checked: false }}, time_ms: 0 }}")).unwrap();
        assert_eq!(not_page(&texts(&out)), vec!["TickRequest: { to: clock, ms: 300 }"]);
        after = out.into_iter().find(|s| s.kind() == "TickRequest");
    }
    a.reply(&after.unwrap(), "Tick").unwrap();
    assert_eq!(show(&mut a, "[query.text for query in queries]"), r#"["ap"]"#);
    // the trail: at most one point each 50 ms, by the moves' own times
    for (x, t) in [(1, 0), (2, 20), (3, 60)] {
        a.handle_into("pointer", &format!("Moved: {{ x: {x}, y: {x}, time_ms: {t} }}")).unwrap();
    }
    assert_eq!(show(&mut a, "[point.x for point in trail]"), "[3, 1]");
    // readings in threes
    for c in [20, 18, 25, 21] {
        a.handle_into("readings", &format!("Reading: {{ celsius: {c} }}")).unwrap();
    }
    assert_eq!(show(&mut a, "[[group.low, group.high, group.total] for group in groups]"), "[[18, 25, 63]]");
}

#[test]
fn the_sensor_measures_each_window_and_logs_as_it_crosses_the_limit() {
    let (mut a, first) = start("crates/graph/examples/sensor/sensor.graph");
    assert_eq!(first, vec!["Log: { to: console, level: \"info\", message: \"pressure is below the limit\" }"]);
    let out = handle(&mut a, "Samples: { to: adc, counts: [2110, 2114, 2105] }");
    assert!(out.len() == 1 && out[0].starts_with("Measured: { to: display"), "{out:?}");
    // an empty window changes nothing, and is still answered
    let before = show(&mut a, "monitor.smooth");
    assert_eq!(handle(&mut a, "Samples: { to: adc, counts: [] }").len(), 1);
    assert_eq!(show(&mut a, "monitor.smooth"), before);
    // high windows: the smoothed pressure goes above the limit, once
    let mut logs = Vec::new();
    for _ in 0..6 {
        logs.extend(handle(&mut a, "Samples: { to: adc, counts: [3700, 3710] }").into_iter().filter(|s| s.starts_with("Log:")));
    }
    assert_eq!(logs.len(), 1, "{logs:?}");
    assert!(logs[0].contains("\"warn\"") && logs[0].contains("is above 80 kPa"), "{logs:?}");
}

/// Things that handle events on a page (`crates/graph/examples/state/counter.graph`): the page
/// works out its parts when the program is checked, where the counts wait for their events,
/// and sends what changed as they step.
#[test]
fn a_series_on_a_page_builds_and_updates() {
    let (mut a, first) = start("crates/graph/examples/state/counter.graph");
    assert!(first.iter().any(|s| s.starts_with("Patch:")), "{first:?}");
    let sent = texts(&a.handle("Inc: { to: apples }").unwrap_or_else(|e| panic!("{e}")));
    assert!(sent.iter().any(|s| s.starts_with("Patch:") && s.contains('1')), "{sent:?}");
    handle(&mut a, "Inc: { to: apples }");
    handle(&mut a, "Inc: { to: pears }");
    assert_eq!(show(&mut a, "[apples.count, pears.count, apples.state.count]"), "[2, 1, 1]");
    handle(&mut a, "Reset: { to: apples }");
    handle(&mut a, "Inc: { to: apples }");
    assert_eq!(show(&mut a, "[apples.count, pears.count]"), "[1, 1]");
}

/// The three values step by step that overflowed the stack when the program was checked (TODO.md,
/// "Found while writing the event examples"), as things that handle events, run on the
/// evaluator's runtime.
#[test]
fn series_read_before_their_steps_build_and_run() {
    fn app(src: &str) -> App {
        App::new(src).unwrap_or_else(|e| panic!("{e}")).0
    }
    let mut a = app("Click: { id, n: Int32 };\nCounter: EventHandler: { count: match event { Init => 0, c: Click => (state.count + c.n) % 100 } };\ncounter: Counter: { id };\n");
    assert_eq!(show(&mut a, "counter.count"), "0");
    handle(&mut a, "Click: { to: counter, n: 70 }");
    handle(&mut a, "Click: { to: counter, n: 45 }");
    assert_eq!(show(&mut a, "counter.count"), "15");
    let door = "Push: { id }; Closed: id; Open: id;\nDoor: EventHandler: { status: match event {\n    Init => Closed, e: Push => match [state.status, e] { [Closed, Push] => Open, [Open, Push] => Closed, [was, _] => was } } };\nfront_door: Door: { id };\nx: front_door.status == Open;\n";
    let mut a = app(door);
    assert_eq!(show(&mut a, "x"), "false");
    handle(&mut a, "Push: { to: front_door }");
    assert_eq!(show(&mut a, "x"), "true");
    let mut a = app("Push: { id };\nT: EventHandler: { n: match event { Init => 0, Push => state.n + 1 }, big: n > 3 };\nt: T: { id };\n");
    for _ in 0..4 {
        handle(&mut a, "Push: { to: t }");
    }
    assert_eq!(show(&mut a, "[t.n, t.big]"), "[4, true]");
}
