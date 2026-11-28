//! The programs on events (the design of 2026-11-28: `EventHandler`, `Changed`) run
//! three ways and compared event by event: the Rust `graph!` writes for the program, the
//! hand-written target it is to match (`graph-codegen/tests/targets/events/`), and the
//! evaluator's runtime (`graph_compiler::book::events::App`). Each is handed the same events;
//! what each sends must be the same, and so must every value the program keeps (the generated
//! `App` against the target's, field by field as `Debug` shows them, and against the
//! evaluator's value of the same expression).
//!
//! Each program is a file (`tests/programs/events/`), which `graph!` includes; the test checks
//! it is the target's `PROGRAM`, which the evaluator runs.

use graph_compiler::book::events::{App as Evaluated, Sent};
use std::fmt::Debug;

#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/counter.rs"]
mod counter_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/log.rs"]
mod log_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/door.rs"]
mod door_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/filter.rs"]
mod filter_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/form.rs"]
mod form_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/viewer.rs"]
mod viewer_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/http.rs"]
mod http_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/timer.rs"]
mod timer_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/alarm.rs"]
mod alarm_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/router.rs"]
mod router_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/search.rs"]
mod search_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/knob.rs"]
mod knob_target;

/// `App::new()`, and what the program sends before any event: nothing, or (`start`) what
/// `start` sends; as the harness reads them, with what is sent collected.
macro_rules! made {
    ($app:ty) => {
        || (<$app>::new(), Vec::new())
    };
    ($app:ty, start) => {
        || {
            let mut a = <$app>::new();
            let mut sent = Vec::new();
            a.start(&mut |o| sent.push(o));
            (a, sent)
        }
    };
}

/// `handle(e, out)`, what it sends collected from its callback.
macro_rules! handled {
    ($app:ty) => {
        |a: &mut $app, e| {
            let mut sent = Vec::new();
            a.handle(e, &mut |o| sent.push(o));
            sent
        }
    };
}

/// The input of a step that answers the newest `After` the program sent (a clock's `Tick`).
const AFTER: &str = "(the clock)";

fn texts(s: &[Sent]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// One event, handed to the three: the generated `In`, the target's, and the input and text
/// the evaluator is given (the input `AFTER`: the answer to the newest `After` sent, as the
/// clock's).
struct Step<G, T> {
    gen: G,
    target: T,
    input: &'static str,
    text: String,
}

/// The three apps of one program.
struct Three<'p, GA, TA, GI, TI, GO, TO> {
    program: &'p str,
    gen: (fn() -> (GA, Vec<GO>), fn(&mut GA, GI) -> Vec<GO>),
    target: (fn() -> (TA, Vec<TO>), fn(&mut TA, TI) -> Vec<TO>),
    /// An event the generated app sent, as the evaluator writes it.
    said: fn(&GO) -> String,
    /// The values the generated app keeps, each with the expression the evaluator works out
    /// for it.
    shown: fn(&GA) -> Vec<(&'static str, String)>,
    /// The generated app and the target keep the same fields (by `Debug`); `false` where the
    /// target keeps a value in another form (checked by `shown`).
    same_fields: bool,
}

impl<GA: Debug, TA: Debug, GI, TI, GO: Debug, TO: Debug> Three<'_, GA, TA, GI, TI, GO, TO> {
    fn run(&self, steps: Vec<Step<GI, TI>>) {
        // (the generated app and the target are compared at each step even where the
        // evaluator cannot run the program; that it cannot is said at the end)
        let mut ev = Evaluated::new(self.program).map_err(|e| e.to_string());
        let (mut g, g_first) = (self.gen.0)();
        let (mut t, t_first) = (self.target.0)();
        let first = match &ev {
            Ok((_, first)) => Some(texts(first)),
            Err(_) => None,
        };
        self.check("Start", ev.as_mut().ok().map(|(e, _)| e), &g, &t, first.as_deref(), &g_first, &t_first);
        let mut after: Option<Sent> = None;
        for s in steps {
            let out = ev.as_mut().ok().map(|(ev, _)| {
                let out = if s.input == AFTER {
                    let to = after.clone().expect("an `After` to answer");
                    ev.reply(&to, &s.text)
                } else {
                    ev.handle_into(s.input, &s.text)
                };
                out.unwrap_or_else(|e| panic!("{} ← {}: {e}", s.input, s.text))
            });
            if let Some(a) = out.as_ref().and_then(|out| out.iter().rev().find(|x| x.kind() == "After")) {
                after = Some(a.clone());
            }
            let go = (self.gen.1)(&mut g, s.gen);
            let to = (self.target.1)(&mut t, s.target);
            let what = format!("{} ← {}", s.input, s.text);
            let said = out.as_ref().map(|o| texts(o));
            self.check(&what, ev.as_mut().ok().map(|(e, _)| e), &g, &t, said.as_deref(), &go, &to);
        }
        if let Err(e) = ev {
            panic!("the generated app and the target agree, but the evaluator cannot run the program: {e}");
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check(&self, what: &str, ev: Option<&mut Evaluated>, g: &GA, t: &TA, said: Option<&[String]>, go: &[GO], to: &[TO]) {
        assert_eq!(format!("{go:?}"), format!("{to:?}"), "{what}: the generated app and the target send");
        if self.same_fields {
            assert_eq!(format!("{g:?}"), format!("{t:?}"), "{what}: the generated app and the target keep");
        }
        let (Some(ev), Some(said)) = (ev, said) else { return };
        let g_said: Vec<String> = go.iter().map(self.said).collect();
        assert_eq!(g_said, said, "{what}: the generated app and the evaluator send");
        for (expr, value) in (self.shown)(g) {
            let e = ev.show(expr).unwrap_or_else(|e| panic!("{what}: {expr}: {e}"));
            assert!(same_value(&e, &value), "{what}: `{expr}` is {e} in the evaluator, {value} in the generated app");
        }
    }
}

/// Two values as the language writes them: an `F64` (`29.6f64`) as the number it is.
fn same_value(a: &str, b: &str) -> bool {
    let num = |s: &str| s.trim_end_matches("f64").parse::<f64>().ok();
    match (num(a), num(b)) {
        (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
        _ => a == b,
    }
}

/// A text as the language writes it.
fn quoted(s: &str) -> String {
    format!("{s:?}")
}

fn float(x: f64) -> String {
    format!("{x}")
}

// ------------------------------------------------------------------ 1. a click counter

mod counter {
    use super::*;
    graph::graph! { include "tests/programs/events/counter.graph"; }
    use super::counter_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/counter.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| vec![("counter.count", a.counter_count.to_string())],
            same_fields: true,
        };
        let steps = (0..3).map(|_| Step { gen: self::In::Counter(self::OnClick), target: target::In::Counter(target::OnClick), input: "counter", text: "OnClick".into() }).collect();
        three.run(steps);
    }
}

// ------------------------------------------------------------------ 3. a log of a topic

mod log {
    use super::*;
    graph::graph! { include "tests/programs/events/log.graph"; }
    use super::log_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/log.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| vec![("log.lines", format!("{:?}", a.log_lines))],
            same_fields: true,
        };
        // past the hundred: the oldest leave
        let steps = (0..103)
            .map(|n| Step {
                gen: self::In::Notices(self::Notice { text: format!("n{n}") }),
                target: target::In::Notices(target::Notice { text: format!("n{n}") }),
                input: "notices",
                text: format!("Notice: {{ text: \"n{n}\" }}"),
            })
            .collect();
        three.run(steps);
    }
}

// ------------------------------------------------------------------ 4. a door, several doors

mod door {
    use super::*;
    graph::graph! { include "tests/programs/events/door.graph"; }
    use super::door_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/door.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| vec![("front_door.state", format!("{:?}", a.front_door)), ("back_door.state", format!("{:?}", a.back_door))],
            same_fields: true,
        };
        macro_rules! step {
            ($door:ident, $input:literal, $e:ident) => {
                Step { gen: self::In::$door(self::DoorEvent::$e), target: target::In::$door(target::DoorEvent::$e), input: $input, text: stringify!($e).into() }
            };
        }
        three.run(vec![
            step!(FrontDoor, "front_door", Push),
            step!(BackDoor, "back_door", Lock),
            step!(BackDoor, "back_door", Push),
            step!(FrontDoor, "front_door", Lock),
            step!(FrontDoor, "front_door", Push),
            step!(BackDoor, "back_door", Unlock),
            step!(FrontDoor, "front_door", Unlock),
            step!(FrontDoor, "front_door", Lock),
        ]);
    }
}

// ------------------------------------------------------------------ 5. an exponential filter

mod filter {
    use super::*;
    graph::graph! { include "tests/programs/events/filter.graph"; }
    use super::filter_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/filter.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| vec![("room.value", float(a.room_value))],
            same_fields: true,
        };
        let steps = [30.0, 30.0, 10.0, -4.5, 0.25]
            .into_iter()
            .map(|v: f64| Step {
                gen: self::In::Kitchen(self::Reading { value: v }),
                target: target::In::Kitchen(target::Reading { value: v }),
                input: "kitchen",
                text: format!("Reading: {{ value: {v:?}f64 }}"),
            })
            .collect();
        three.run(steps);
    }
}

// ------------------------------------------------------------------ 6. a form with three fields

mod form {
    use super::*;
    graph::graph! { include "tests/programs/events/form.graph"; }
    use super::form_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/form.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| vec![("name.text", quoted(&a.name_text)), ("email.text", quoted(&a.email_text)), ("age.text", quoted(&a.age_text))],
            same_fields: true,
        };
        macro_rules! step {
            ($f:ident, $input:literal, $t:literal) => {
                Step {
                    gen: self::In::$f(self::Typed { text: $t.into() }),
                    target: target::In::$f(target::Typed { text: $t.into() }),
                    input: $input,
                    text: format!("Typed: {{ text: {:?} }}", $t),
                }
            };
        }
        three.run(vec![step!(Name, "name", "A"), step!(Email, "email", "a@b"), step!(Name, "name", "Ann"), step!(Age, "age", "7"), step!(Age, "age", "")]);
    }
}

// ------------------------------------------------------------------ 7. a file viewer

mod viewer {
    use super::*;
    graph::graph! { include "tests/programs/events/viewer.graph"; }
    use super::viewer_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/viewer.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match o {
                self::Out::Read(r) => format!("Read: {{ to: files, path: {:?} }}", r.path),
            },
            shown: |a| vec![("viewer.shown", quoted(&a.viewer_shown))],
            // the target keeps the newest event as its `match` reads it (`Body`)
            same_fields: false,
        };
        let load = |p: &str| Step {
            gen: self::In::Viewer(self::ViewerEvent::Load(self::Load { path: p.into() })),
            target: target::In::Viewer(target::ViewerEvent::Load(target::Load { path: p.into() })),
            input: "viewer",
            text: format!("Load: {{ path: {p:?} }}"),
        };
        let done = |p: &str, c: &str| Step {
            gen: self::In::Viewer(self::ViewerEvent::ReadCompleted(self::ReadCompleted { request: self::Read { path: p.into() }, contents: c.into() })),
            target: target::In::Viewer(target::ViewerEvent::ReadCompleted(target::ReadCompleted { request: target::Read { path: p.into() }, contents: c.into() })),
            input: "viewer",
            text: format!("ReadCompleted: {{ request: Read: {{ path: {p:?} }}, contents: {c:?} }}"),
        };
        let failed = |p: &str, err: &str| Step {
            gen: self::In::Viewer(self::ViewerEvent::ReadFailed(self::ReadFailed { request: self::Read { path: p.into() }, error: err.into() })),
            target: target::In::Viewer(target::ViewerEvent::ReadFailed(target::ReadFailed { request: target::Read { path: p.into() }, error: err.into() })),
            input: "viewer",
            text: format!("ReadFailed: {{ request: Read: {{ path: {p:?} }}, error: {err:?} }}"),
        };
        three.run(vec![load("a.txt"), done("a.txt", "hi"), load("b"), failed("b", "gone")]);
    }
}

// ------------------------------------------------------------------ 9. an HTTP endpoint

mod http {
    use super::*;
    graph::graph! { include "tests/programs/events/http.graph"; }
    use super::http_target as target;

    /// The evaluator has no host-made entity to write in an event's text, so the program is
    /// run there with a client it names; the generated app and the target are given the host's
    /// numbers.
    #[test]
    fn the_generated_app_and_the_target_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/http.graph"));
        let (mut g, mut t) = (self::App::new(), target::App::new());
        let (gh, th) = (handled!(self::App), handled!(target::App));
        for (conn, path) in [(7, "/a"), (9, "/b?x=1"), (7, "")] {
            let go = gh(&mut g, self::In::Http(self::Request { conn: self::Entity(conn), method: "GET".into(), path: path.into() }));
            let to = th(&mut t, target::In::Http(target::Request { conn: target::Entity(conn), method: "GET".into(), path: path.into() }));
            assert_eq!(format!("{go:?}"), format!("{to:?}"));
        }
        let (mut ev, _) = Evaluated::new(&format!("{}client: Entity: {{ id }};\n", target::PROGRAM)).unwrap_or_else(|e| panic!("{e}"));
        let mut g = self::App::new();
        for path in ["/a", ""] {
            let out = ev.handle_into("http", &format!("Request: {{ conn: client, method: \"GET\", path: {path:?} }}")).unwrap();
            let go = gh(&mut g, self::In::Http(self::Request { conn: self::Entity(1), method: "GET".into(), path: path.into() }));
            let said: Vec<String> = go.iter().map(|self::Out::Reply(_, r)| format!("Reply: {{ to: client, status: {}, body: {:?} }}", r.status, r.body)).collect();
            assert_eq!(said, texts(&out));
        }
    }
}

// ------------------------------------------------------------------ 10. a timer while a door is open

mod timer {
    use super::*;
    graph::graph! { include "tests/programs/events/timer.graph"; }
    use super::timer_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/timer.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App, start), handled!(self::App)),
            target: (made!(target::App, start), handled!(target::App)),
            said: |o| match o {
                self::Out::StartTimer(s) => format!("StartTimer: {{ to: clock, every_ms: {} }}", s.every_ms),
                self::Out::StopTimer(_) => "StopTimer: { to: clock }".into(),
            },
            shown: |a| vec![("garage.state", format!("{:?}", a.garage))],
            same_fields: true,
        };
        macro_rules! step {
            ($e:ident) => {
                Step { gen: self::In::Garage(self::DoorEvent::$e), target: target::In::Garage(target::DoorEvent::$e), input: "garage", text: stringify!($e).into() }
            };
        }
        let tick = || Step { gen: self::In::Timer(self::Tick), target: target::In::Timer(target::Tick), input: "timer", text: "Tick".into() };
        three.run(vec![step!(Push), tick(), step!(Lock), tick(), step!(Push), step!(Lock), step!(Push), step!(Unlock), step!(Push)]);
    }
}

// ------------------------------------------------------------------ 12. an alarm and a door log

mod alarm {
    use super::*;
    graph::graph! { include "tests/programs/events/alarm.graph"; }
    use super::alarm_target as target;

    fn state(s: Option<self::State>) -> String {
        s.map_or("None".into(), |s| format!("{s:?}"))
    }

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/alarm.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App, start), handled!(self::App)),
            target: (made!(target::App, start), handled!(target::App)),
            said: |o| match o {
                self::Out::TooHot(_) => "TooHot: { to: pager }".into(),
                self::Out::Cooled(_) => "Cooled: { to: pager }".into(),
            },
            shown: |a| {
                let moves: Vec<String> = a.log_moves.iter().map(|m| format!("[{}, {}]", state(m.old), state(Some(m.new)))).collect();
                vec![
                    ("room.value", float(a.room_value)),
                    ("front_door.state", format!("{:?}", a.front_door)),
                    ("[[m.old, m.new] for m in log.moves]", format!("[{}]", moves.join(", "))),
                ]
            },
            same_fields: true,
        };
        let reading = |v: f64| Step {
            gen: self::In::Kitchen(self::Reading { value: v }),
            target: target::In::Kitchen(target::Reading { value: v }),
            input: "kitchen",
            text: format!("Reading: {{ value: {v:?}f64 }}"),
        };
        macro_rules! door {
            ($e:ident) => {
                Step { gen: self::In::FrontDoor(self::DoorEvent::$e), target: target::In::FrontDoor(target::DoorEvent::$e), input: "front_door", text: stringify!($e).into() }
            };
        }
        let moved = Step {
            gen: self::In::Notices(self::DoorMoved { old: None, new: self::State::Locked }),
            target: target::In::Notices(target::DoorMoved { old: None, new: target::State::Locked }),
            input: "notices",
            text: "DoorMoved: { old: None, new: Locked }".into(),
        };
        three.run(vec![reading(30.0), reading(38.0), reading(46.0), reading(26.0), door!(Push), door!(Unlock), door!(Push), moved, door!(Lock), reading(31.0)]);
    }
}

// ------------------------------------------------------------------ choosing where per event

mod router {
    use super::*;
    graph::graph! { include "tests/programs/events/router.graph"; }
    use super::router_target as target;

    fn room(e: self::Entity) -> String {
        match e {
            self::Entity::Kitchen => "kitchen".into(),
            self::Entity::Hall => "hall".into(),
            self::Entity::Pager => "pager".into(),
            self::Entity::Host(n) => format!("host {n}"),
        }
    }

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/router.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match o {
                self::Out::Alarm(a) => format!("Alarm: {{ to: pager, level: {} }}", a.level),
                self::Out::Reading(r) => format!("Reading: {{ to: {}, room: {{ id: {} }}, celsius: {} }}", room(r.room), room(r.room), r.celsius),
            },
            shown: |a| {
                let c = |x: Option<i32>| x.map_or("None".into(), |v| v.to_string());
                vec![("kitchen.celsius", c(a.kitchen_celsius)), ("hall.celsius", c(a.hall_celsius)), ("noticed", a.noticed.to_string())]
            },
            same_fields: true,
        };
        let incoming_reading = |r: self::Entity, t: target::Entity, name: &str, c: i32| Step {
            gen: self::In::Incoming(self::Event::Reading(self::Reading { room: r, celsius: c })),
            target: target::In::Incoming(target::Event::Reading(target::Reading { room: t, celsius: c })),
            input: "incoming",
            text: format!("Reading: {{ room: {name}, celsius: {c} }}"),
        };
        let steps = vec![
            Step {
                gen: self::In::Incoming(self::Event::Alarm(self::Alarm { level: 3 })),
                target: target::In::Incoming(target::Event::Alarm(target::Alarm { level: 3 })),
                input: "incoming",
                text: "Alarm: { level: 3 }".into(),
            },
            incoming_reading(self::Entity::Hall, target::Entity::Hall, "hall", 21),
            incoming_reading(self::Entity::Kitchen, target::Entity::Kitchen, "kitchen", 19),
            incoming_reading(self::Entity::Pager, target::Entity::Pager, "pager", 30),
            Step {
                gen: self::In::Incoming(self::Event::Note(self::Note { text: "hi".into() })),
                target: target::In::Incoming(target::Event::Note(target::Note { text: "hi".into() })),
                input: "incoming",
                text: "Note: { text: \"hi\" }".into(),
            },
            Step {
                gen: self::In::Kitchen(self::Reading { room: self::Entity::Hall, celsius: 5 }),
                target: target::In::Kitchen(target::Reading { room: target::Entity::Hall, celsius: 5 }),
                input: "kitchen",
                text: "Reading: { room: hall, celsius: 5 }".into(),
            },
            Step {
                gen: self::In::Notices(self::Event::Note(self::Note { text: "x".into() })),
                target: target::In::Notices(target::Event::Note(target::Note { text: "x".into() })),
                input: "notices",
                text: "Note: { text: \"x\" }".into(),
            },
        ];
        three.run(steps);
    }
}

// ------------------------------------------------------------------ rates: quiet, at_most, in_groups_of

mod search {
    use super::*;
    graph::graph! { include "tests/programs/events/search.graph"; }
    use super::search_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/search.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match o {
                self::Out::After(a) => format!("After: {{ to: clock, ms: {} }}", a.ms),
                self::Out::Query(q) => format!("Query: {{ to: finder, text: {} }}", quoted(&q.text)),
                self::Out::Point(p) => format!("Point: {{ to: screen, x: {}, y: {} }}", p.x, p.y),
                self::Out::Total(t) => format!("Total: {{ to: log, celsius: {} }}", t.celsius),
            },
            shown: |a| {
                vec![
                    ("follow.rate.fold.last", a.follow_last.map_or("None".into(), |t| t.to_string())),
                    ("readings.len % 3", a.batched_len.to_string()),
                ]
            },
            same_fields: true,
        };
        let typed = |text: &str| Step {
            gen: self::In::Typed(self::Typed { text: text.into() }),
            target: target::In::Typed(target::Typed { text: text.into() }),
            input: "typed",
            text: format!("Typed: {{ text: {} }}", quoted(text)),
        };
        let tick = || Step { gen: self::In::Search(self::Tick), target: target::In::Search(target::Tick), input: AFTER, text: "Tick".into() };
        let moved = |x: i32, time_ms: i64| Step {
            gen: self::In::Pointer(self::Moved { x, y: x, time_ms }),
            target: target::In::Pointer(target::Moved { x, y: x, time_ms }),
            input: "pointer",
            text: format!("Moved: {{ x: {x}, y: {x}, time_ms: {time_ms} }}"),
        };
        let reading = |celsius: i64| Step {
            gen: self::In::Readings(self::Reading { celsius }),
            target: target::In::Readings(target::Reading { celsius }),
            input: "readings",
            text: format!("Reading: {{ celsius: {celsius} }}"),
        };
        three.run(vec![
            typed("a"),
            typed("ap"),
            tick(),
            tick(),
            typed("app"),
            moved(1, 0),
            tick(),
            moved(2, 20),
            moved(3, 49),
            moved(4, 50),
            reading(1),
            reading(2),
            moved(5, 80),
            reading(6),
            moved(6, 101),
            reading(4),
        ]);
    }
}

// ------------------------------------------------------------------ a device library's host

mod device {
    // the device library's crate, as the target writes it by hand
    use super::knob_target::knob;
    graph::graph! { include "tests/programs/events/device.graph"; }
    use super::knob_target as target;

    /// The generated `impl knob::DeviceApp` and the target's: the same `LISTEN`, and for each
    /// event at a path the same commands and outputs (the evaluator has no host to send a
    /// command to a thing of: TODO).
    #[test]
    fn the_generated_app_and_the_target_agree() {
        use knob::DeviceApp;
        assert_eq!(target::LIBRARY, include_str!("../programs/events/knob.graph"));
        assert_eq!(target::PROGRAM, include_str!("../programs/events/device.graph"));
        assert_eq!(format!("{:?}", <self::App as DeviceApp<fn(self::Out)>>::LISTEN), format!("{:?}", <target::App as DeviceApp<fn(target::Out)>>::LISTEN));
        let (mut g, mut t) = (self::App::new(), target::App::new());
        let (mut gc, mut tc, mut go, mut to) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        DeviceApp::start(&mut g, &mut |at: &[knob::Step], c| gc.push((at.to_vec(), c)), &mut |o: self::Out| go.push(format!("{o:?}")));
        DeviceApp::start(&mut t, &mut |at: &[knob::Step], c| tc.push((at.to_vec(), c)), &mut |o: target::Out| to.push(format!("{o:?}")));
        assert_eq!((&gc, &go), (&tc, &to), "the first look");
        let volume = [knob::Step::Name("volume")];
        let turn = |position| knob::KnobEvent::Turned(knob::Turned { position });
        for e in [knob::KnobEvent::Pressed, turn(50), turn(90), knob::KnobEvent::Pressed, turn(95), turn(10), turn(81)] {
            DeviceApp::device(&mut g, &volume, e, &mut |at: &[knob::Step], c| gc.push((at.to_vec(), c)), &mut |o: self::Out| go.push(format!("{o:?}")));
            DeviceApp::device(&mut t, &volume, e, &mut |at: &[knob::Step], c| tc.push((at.to_vec(), c)), &mut |o: target::Out| to.push(format!("{o:?}")));
            assert_eq!((&gc, &go), (&tc, &to), "{e:?}");
        }
        assert_eq!(go.len(), 2, "two pages: past 80 twice");
        // (what is kept differs in form: the generator counts the presses where the target
        // flips a `bool`, TODO "the generator")
    }
}
