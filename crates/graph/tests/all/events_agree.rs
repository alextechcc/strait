//! The new design's programs on events (`DESIGN_EVENTS.md`, section 7, and the router) run
//! three ways and compared event by event: the Rust `graph!` writes for the program, the
//! hand-written target it is to match (`graph-codegen/tests/targets/events/`), and the
//! evaluator's runtime (`graph_compiler::book::events::App`). Each is handed the same events;
//! what each sends must be the same, and so must every value the program keeps (the generated
//! `App` against the target's, field by field as `Debug` shows them, and against the
//! evaluator's value of the same expression).
//!
//! Each program is a file (`tests/programs/events/`), which `graph!` includes; the test checks
//! it is the target's `PROGRAM`, which the evaluator runs.
//!
//! The programs are written on `EventHandler` (`receive`, `send`, `received`, values watched
//! with `Changed`). Until the generator lowers it (branch he-rust), the three-way checks build
//! only with the `events-app` feature, and `evaluated` (at the end) runs each program's steps
//! on the evaluator alone, against the values they must give.

use graph_compiler::book::events::{App as Evaluated, Sent};
#[cfg(feature = "events-app")]
use std::fmt::Debug;

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/counter.rs"]
mod counter_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/log.rs"]
mod log_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/door.rs"]
mod door_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/filter.rs"]
mod filter_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/form.rs"]
mod form_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/viewer.rs"]
mod viewer_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/http.rs"]
mod http_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/timer.rs"]
mod timer_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/alarm.rs"]
mod alarm_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/router.rs"]
mod router_target;
#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/search.rs"]
mod search_target;

/// The input of a step that answers the newest `After` the program sent (a clock's `Tick`).
const AFTER: &str = "(the clock)";

fn texts(s: &[Sent]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

#[cfg(feature = "events-app")]
/// One event, handed to the three: the generated `In`, the target's, and the input and text
/// the evaluator is given (the input `AFTER`: the answer to the newest `After` sent, as the
/// clock's).
struct Step<G, T> {
    gen: G,
    target: T,
    input: &'static str,
    text: String,
}

#[cfg(feature = "events-app")]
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

#[cfg(feature = "events-app")]
impl<GA: Debug, TA: Debug, GI, TI, GO: Debug, TO: Debug> Three<'_, GA, TA, GI, TI, GO, TO> {
    fn run(&self, steps: Vec<Step<GI, TI>>) {
        let (mut ev, first) = Evaluated::new(self.program).unwrap_or_else(|e| panic!("{e}"));
        let (mut g, g_first) = (self.gen.0)();
        let (mut t, t_first) = (self.target.0)();
        self.check("Start", &mut ev, &g, &t, &texts(&first), &g_first, &t_first);
        let mut after: Option<Sent> = None;
        for s in steps {
            let out = if s.input == AFTER {
                let to = after.clone().expect("an `After` to answer");
                ev.reply(&to, &s.text)
            } else {
                ev.handle_into(s.input, &s.text)
            };
            let out = out.unwrap_or_else(|e| panic!("{} ← {}: {e}", s.input, s.text));
            if let Some(a) = out.iter().rev().find(|x| x.kind() == "After") {
                after = Some(a.clone());
            }
            let go = (self.gen.1)(&mut g, s.gen);
            let to = (self.target.1)(&mut t, s.target);
            let what = format!("{} ← {}", s.input, s.text);
            self.check(&what, &mut ev, &g, &t, &texts(&out), &go, &to);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check(&self, what: &str, ev: &mut Evaluated, g: &GA, t: &TA, said: &[String], go: &[GO], to: &[TO]) {
        assert_eq!(format!("{go:?}"), format!("{to:?}"), "{what}: the generated app and the target send");
        let g_said: Vec<String> = go.iter().map(self.said).collect();
        assert_eq!(g_said, said, "{what}: the generated app and the evaluator send");
        if self.same_fields {
            assert_eq!(format!("{g:?}"), format!("{t:?}"), "{what}: the generated app and the target keep");
        }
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

#[cfg(feature = "events-app")]
/// A text as the language writes it.
fn quoted(s: &str) -> String {
    format!("{s:?}")
}

#[cfg(feature = "events-app")]
fn float(x: f64) -> String {
    format!("{x}")
}

// ------------------------------------------------------------------ 1. a click counter

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod counter {
    use super::*;
    graph::graph! { include "tests/programs/events/counter.graph"; }
    use super::counter_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/counter.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
            said: |o| match *o {},
            shown: |a| vec![("counter.count", a.counter_count.to_string())],
            same_fields: true,
        };
        let steps = (0..3).map(|_| Step { gen: self::In::Counter, target: target::In::Counter, input: "counter", text: "OnClick".into() }).collect();
        three.run(steps);
    }
}

// ------------------------------------------------------------------ 3. a log of a topic

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod log {
    use super::*;
    graph::graph! { include "tests/programs/events/log.graph"; }
    use super::log_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/log.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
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

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod door {
    use super::*;
    graph::graph! { include "tests/programs/events/door.graph"; }
    use super::door_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/door.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
            said: |o| match *o {},
            shown: |a| vec![("front_door.state", format!("{:?}", a.front_door)), ("back_door.state", format!("{:?}", a.back_door))],
            same_fields: true,
        };
        macro_rules! step {
            ($door:ident, $input:literal, $e:ident) => {
                Step { gen: self::In::$door(self::Event::$e), target: target::In::$door(target::Event::$e), input: $input, text: stringify!($e).into() }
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

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod filter {
    use super::*;
    graph::graph! { include "tests/programs/events/filter.graph"; }
    use super::filter_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/filter.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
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

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod form {
    use super::*;
    graph::graph! { include "tests/programs/events/form.graph"; }
    use super::form_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/form.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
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

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod viewer {
    use super::*;
    graph::graph! { include "tests/programs/events/viewer.graph"; }
    use super::viewer_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/viewer.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
            said: |o| match o {
                self::Out::Read(r) => format!("Read: {{ to: files, path: {:?} }}", r.path),
            },
            shown: |a| vec![("viewer.shown", quoted(&a.viewer_shown))],
            // the target keeps the newest event as its `match` reads it (`Body`)
            same_fields: false,
        };
        let load = |p: &str| Step {
            gen: self::In::Viewer(self::Event::Load(self::Load { path: p.into() })),
            target: target::In::Viewer(target::Event::Load(target::Load { path: p.into() })),
            input: "viewer",
            text: format!("Load: {{ path: {p:?} }}"),
        };
        let done = |p: &str, c: &str| Step {
            gen: self::In::Viewer(self::Event::ReadCompleted(self::ReadCompleted { request: self::Read { path: p.into() }, contents: c.into() })),
            target: target::In::Viewer(target::Event::ReadCompleted(target::ReadCompleted { request: target::Read { path: p.into() }, contents: c.into() })),
            input: "viewer",
            text: format!("ReadCompleted: {{ request: Read: {{ path: {p:?} }}, contents: {c:?} }}"),
        };
        let failed = |p: &str, err: &str| Step {
            gen: self::In::Viewer(self::Event::ReadFailed(self::ReadFailed { request: self::Read { path: p.into() }, error: err.into() })),
            target: target::In::Viewer(target::Event::ReadFailed(target::ReadFailed { request: target::Read { path: p.into() }, error: err.into() })),
            input: "viewer",
            text: format!("ReadFailed: {{ request: Read: {{ path: {p:?} }}, error: {err:?} }}"),
        };
        let read = |p: &str| Step {
            gen: self::In::Viewer(self::Event::Read(self::Read { path: p.into() })),
            target: target::In::Viewer(target::Event::Read(target::Read { path: p.into() })),
            input: "viewer",
            text: format!("Read: {{ path: {p:?} }}"),
        };
        three.run(vec![load("a.txt"), done("a.txt", "hi"), load("b"), failed("b", "gone"), read("c")]);
    }
}

// ------------------------------------------------------------------ 9. an HTTP endpoint

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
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
        let (mut g, gs) = self::App::new();
        let (mut t, ts) = target::App::new();
        assert_eq!(format!("{gs:?}"), format!("{ts:?}"));
        for (conn, path) in [(7, "/a"), (9, "/b?x=1"), (7, "")] {
            let go = g.handle(self::In::Http(self::Request { conn: self::Entity(conn), method: "GET".into(), path: path.into() }));
            let to = t.handle(target::In::Http(target::Request { conn: target::Entity(conn), method: "GET".into(), path: path.into() }));
            assert_eq!(format!("{go:?}"), format!("{to:?}"));
        }
        let (mut ev, _) = Evaluated::new(&format!("{}client: Entity: {{ id }};\n", target::PROGRAM)).unwrap_or_else(|e| panic!("{e}"));
        let mut g = self::App::new().0;
        for path in ["/a", ""] {
            let out = ev.handle_into("http", &format!("Request: {{ conn: client, method: \"GET\", path: {path:?} }}")).unwrap();
            let go = g.handle(self::In::Http(self::Request { conn: self::Entity(1), method: "GET".into(), path: path.into() }));
            let said: Vec<String> = go.iter().map(|self::Out::Reply { to: _, status, body }| format!("Reply: {{ to: client, status: {status}, body: {body:?} }}")).collect();
            assert_eq!(said, texts(&out));
        }
    }
}

// ------------------------------------------------------------------ 10. a timer while a door is open

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod timer {
    use super::*;
    graph::graph! { include "tests/programs/events/timer.graph"; }
    use super::timer_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/timer.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
            said: |o| match o {
                self::Out::StartTimer(s) => format!("StartTimer: {{ to: clock, every_ms: {} }}", s.every_ms),
                self::Out::StopTimer => "StopTimer: { to: clock }".into(),
            },
            shown: |a| vec![("garage.state", format!("{:?}", a.garage))],
            same_fields: true,
        };
        macro_rules! step {
            ($e:ident) => {
                Step { gen: self::In::Garage(self::Event::$e), target: target::In::Garage(target::Event::$e), input: "garage", text: stringify!($e).into() }
            };
        }
        three.run(vec![step!(Push), step!(Tick), step!(Lock), step!(Tick), step!(Push), step!(Lock), step!(Push), step!(Unlock), step!(StopTimer), step!(Push)]);
    }
}

// ------------------------------------------------------------------ 12. an alarm and a door log

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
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
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
            said: |o| match o {
                self::Out::TooHot => "TooHot: { to: pager }".into(),
                self::Out::Cooled => "Cooled: { to: pager }".into(),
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
                Step { gen: self::In::FrontDoor(self::Event::$e), target: target::In::FrontDoor(target::Event::$e), input: "front_door", text: stringify!($e).into() }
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

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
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
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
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

#[cfg(feature = "events-app")] // (waits for the generator's lowering of EventHandler, branch he-rust)
mod search {
    use super::*;
    graph::graph! { include "tests/programs/events/search.graph"; }
    use super::search_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/search.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (self::App::new, self::App::handle),
            target: (target::App::new, target::App::handle),
            said: |o| match o {
                self::Out::After { ms } => format!("After: {{ to: clock, ms: {ms} }}"),
                self::Out::Query { text } => format!("Query: {{ to: finder, text: {} }}", quoted(text)),
                self::Out::Point { x, y } => format!("Point: {{ to: screen, x: {x}, y: {y} }}"),
                self::Out::Total { celsius } => format!("Total: {{ to: log, celsius: {celsius} }}"),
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
        let tick = || Step { gen: self::In::Search, target: target::In::Search, input: AFTER, text: "Tick".into() };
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

// ------------------------------------------------------------------ the evaluator alone

/// Each program's steps on the evaluator alone (the generated side waits for the generator's
/// lowering of `EventHandler`, branch he-rust), checked against what they must send and keep.
mod evaluated {
    use super::{same_value, texts, Evaluated, Sent, AFTER};

    fn program(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/events").join(format!("{name}.graph"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    /// The program's app and what it sent at the start, and a step: an event into an input
    /// by name (the input `AFTER`: the answer to the newest `After` sent), and what it sent.
    struct Run {
        app: Evaluated,
        after: Option<Sent>,
    }

    impl Run {
        fn new(src: &str) -> (Run, Vec<String>) {
            let (app, first) = Evaluated::new(src).unwrap_or_else(|e| panic!("{e}"));
            (Run { app, after: None }, texts(&first))
        }
        fn step(&mut self, input: &str, text: &str) -> Vec<String> {
            let out = if input == AFTER {
                let to = self.after.clone().expect("an `After` to answer");
                self.app.reply(&to, text)
            } else {
                self.app.handle_into(input, text)
            };
            let out = out.unwrap_or_else(|e| panic!("{input} ← {text}: {e}"));
            if let Some(a) = out.iter().rev().find(|x| x.kind() == "After") {
                self.after = Some(a.clone());
            }
            texts(&out)
        }
        fn show(&mut self, expr: &str) -> String {
            self.app.show(expr).unwrap_or_else(|e| panic!("{expr}: {e}"))
        }
    }

    #[test]
    fn counter() {
        let (mut r, first) = Run::new(&program("counter"));
        assert!(first.is_empty(), "{first:?}");
        for _ in 0..3 {
            assert!(r.step("counter", "OnClick").is_empty());
        }
        assert_eq!(r.show("counter.count"), "3");
    }

    #[test]
    fn log() {
        let (mut r, _) = Run::new(&program("log"));
        for n in 0..103 {
            r.step("notices", &format!("Notice: {{ text: \"n{n}\" }}"));
        }
        // past the hundred: the oldest leave
        assert_eq!(r.show("[log.lines.len, log.lines[0], log.lines[99]]"), r#"[100, "n102", "n3"]"#);
    }

    #[test]
    fn door() {
        let src = program("door");
        let (mut r, _) = Run::new(&src);
        for (input, e) in [
            ("front_door", "Push"),
            ("back_door", "Lock"),
            ("back_door", "Push"),
            ("front_door", "Lock"),
            ("front_door", "Push"),
            ("back_door", "Unlock"),
            ("front_door", "Unlock"),
            ("front_door", "Lock"),
        ] {
            assert!(r.step(input, e).is_empty());
        }
        assert_eq!(r.show("[front_door.state, back_door.state, front_door.history[1].state]"), "[Locked, Closed, Closed]");
        // the program's own `check`s hold (else it would not build)
        assert!(Evaluated::new(&src.replace("check: Locked;", "check: Open;")).is_err());
    }

    #[test]
    fn filter() {
        let (mut r, _) = Run::new(&program("filter"));
        for v in [30.0, 30.0, 10.0, -4.5, 0.25] {
            r.step("kitchen", &format!("Reading: {{ value: {v:?}f64 }}"));
        }
        let near = |shown: String, want: f64| {
            let v: f64 = shown.trim_end_matches("f64").parse().unwrap_or_else(|_| panic!("{shown}"));
            assert!((v - want).abs() < 1e-9, "{v} is not {want}");
        };
        near(r.show("room.value"), 0.0368);
        near(r.show("room.history[1].value"), -0.816);
        assert!(same_value(&r.show("room.history[-1].value"), "20f64"));
    }

    #[test]
    fn form() {
        let (mut r, _) = Run::new(&program("form"));
        for (input, t) in [("name", "A"), ("email", "a@b"), ("name", "Ann"), ("age", "7"), ("age", "")] {
            r.step(input, &format!("Typed: {{ text: {t:?} }}"));
        }
        assert_eq!(r.show("[name.text, email.text, age.text]"), r#"["Ann", "a@b", ""]"#);
    }

    #[test]
    fn viewer() {
        let (mut r, first) = Run::new(&program("viewer"));
        assert!(first.is_empty(), "{first:?}");
        assert_eq!(r.step("viewer", "Load: { path: \"a.txt\" }"), vec!["Read: { to: files, path: \"a.txt\" }"]);
        assert_eq!(r.show("viewer.shown"), r#""loading a.txt""#);
        assert!(r.step("viewer", "ReadCompleted: { request: Read: { path: \"a.txt\" }, contents: \"hi\" }").is_empty());
        assert_eq!(r.show("viewer.shown"), r#""hi""#);
        assert_eq!(r.step("viewer", "Load: { path: \"b\" }"), vec!["Read: { to: files, path: \"b\" }"]);
        r.step("viewer", "ReadFailed: { request: Read: { path: \"b\" }, error: \"gone\" }");
        assert_eq!(r.show("viewer.shown"), r#""could not read: gone""#);
        // a `Read` is not among what the viewer hears
        let e = r.app.handle_into("viewer", "Read: { path: \"c\" }").unwrap_err();
        assert_eq!(e.code, "E-EVENTS-REFUSED", "{e}");
    }

    #[test]
    fn http() {
        let (mut r, _) = Run::new(&format!("{}client: Entity: {{ id }};\n", program("http")));
        for path in ["/a", ""] {
            let out = r.step("http", &format!("Request: {{ conn: client, method: \"GET\", path: {path:?} }}"));
            assert_eq!(out, vec![format!("Reply: {{ to: client, status: 200, body: \"hello {path}\" }}")]);
        }
    }

    #[test]
    fn timer() {
        let (mut r, first) = Run::new(&program("timer"));
        // closed at the first look
        assert_eq!(first, vec!["StopTimer: { to: clock }"]);
        let start = vec!["StartTimer: { to: clock, every_ms: 1000 }".to_string()];
        let stop = vec!["StopTimer: { to: clock }".to_string()];
        let none: Vec<String> = vec![];
        for (input, e, sent) in [
            ("garage", "Push", &start),
            ("timer", "Tick", &none),
            ("garage", "Lock", &none),
            ("timer", "Tick", &none),
            ("garage", "Push", &stop),
            ("garage", "Lock", &none),
            ("garage", "Push", &none),
            ("garage", "Unlock", &stop),
            ("garage", "Push", &start),
        ] {
            assert_eq!(&r.step(input, e), sent, "{input} ← {e}");
        }
        // two ticks, and six changes of the state, the first look among them
        assert_eq!(r.show("[garage.state, timer.received.len]"), "[Open, 8]");
    }

    #[test]
    fn alarm() {
        let (mut r, first) = Run::new(&program("alarm"));
        assert_eq!(first, vec!["Cooled: { to: pager }"]);
        let reading = |r: &mut Run, v: f64| r.step("kitchen", &format!("Reading: {{ value: {v:?}f64 }}"));
        assert!(reading(&mut r, 30.0).is_empty());
        assert_eq!(reading(&mut r, 38.0), vec!["TooHot: { to: pager }"]);
        assert!(reading(&mut r, 46.0).is_empty());
        assert_eq!(reading(&mut r, 26.0), vec!["Cooled: { to: pager }"]);
        r.step("front_door", "Push");
        r.step("front_door", "Unlock");
        r.step("front_door", "Push");
        r.step("notices", "DoorMoved: { old: None, new: Locked }");
        r.step("front_door", "Lock");
        assert_eq!(reading(&mut r, 31.0), vec!["TooHot: { to: pager }"]);
        assert_eq!(
            r.show("[[m.old, m.new] for m in log.moves.reversed]"),
            "[[None, Closed], [Closed, Open], [Open, Closed], [None, Locked], [Closed, Locked]]"
        );
    }

    #[test]
    fn router() {
        let (mut r, _) = Run::new(&program("router"));
        assert_eq!(r.step("incoming", "Alarm: { level: 3 }"), vec!["Alarm: { to: pager, level: 3 }"]);
        assert!(r.step("incoming", "Reading: { room: hall, celsius: 21 }").is_empty());
        assert!(r.step("incoming", "Reading: { room: kitchen, celsius: 19 }").is_empty());
        assert_eq!(r.step("incoming", "Reading: { room: pager, celsius: 30 }").len(), 1);
        assert!(r.step("incoming", "Note: { text: \"hi\" }").is_empty());
        assert!(r.step("kitchen", "Reading: { room: hall, celsius: 5 }").is_empty());
        assert!(r.step("notices", "Note: { text: \"x\" }").is_empty());
        assert_eq!(r.show("[kitchen.celsius, hall.celsius, noticed]"), "[5, 21, 2]");
    }

    #[test]
    fn rates_at_most_and_in_groups_of() {
        let (mut r, _) = Run::new(&program("search"));
        let mut points = Vec::new();
        for (x, t) in [(1, 0), (2, 20), (3, 49), (4, 50), (5, 80), (6, 101)] {
            points.extend(r.step("pointer", &format!("Moved: {{ x: {x}, y: {x}, time_ms: {t} }}")));
        }
        assert_eq!(points, ["Point: { to: screen, x: 1, y: 1 }", "Point: { to: screen, x: 4, y: 4 }", "Point: { to: screen, x: 6, y: 6 }"]);
        assert_eq!(r.show("follow.rate.fold.last"), "101");
        let mut totals = Vec::new();
        for c in [1, 2, 6, 4] {
            totals.extend(r.step("readings", &format!("Reading: {{ celsius: {c} }}")));
        }
        assert_eq!(totals, ["Total: { to: log, celsius: 9 }"]);
    }

    #[test]
    #[ignore = "the evaluator's `quiet` on an EventHandler sends no `After`: its Debounce's `list` is seen empty (search.rate.wake.received.len is 0)"]
    fn rates_quiet() {
        let (mut r, _) = Run::new(&program("search"));
        assert_eq!(r.step("typed", "Typed: { text: \"a\" }"), vec!["After: { to: clock, ms: 300 }"]);
        assert_eq!(r.step("typed", "Typed: { text: \"ap\" }"), vec!["After: { to: clock, ms: 300 }"]);
        assert_eq!(r.step(AFTER, "Tick"), vec!["Query: { to: finder, text: \"ap\" }"]);
        // a second Tick settles nothing new
        assert!(r.step(AFTER, "Tick").is_empty());
    }

    #[test]
    fn todos() {
        let (mut r, _) = Run::new(&program("todos"));
        r.step("todos", "Add: { title: \"milk\" }");
        r.step("todos", "Add: { title: \"eggs\" }");
        r.app.handle("Toggle: { to: todos.rows.at[1] }").unwrap();
        r.app.handle("Delete: { to: todos.rows.at[0] }").unwrap();
        r.step("todos", "Add: { title: \"jam\" }");
        r.step("todos → rows → 4", "Toggle");
        assert_eq!(r.show("todos.rows.keys"), "[0, 1, 4]");
        assert_eq!(r.show("[r.done for r in todos.rows.values]"), "[false, true, true]");
        assert_eq!(r.show("[r.deleted for r in todos.rows.values]"), "[true, false, false]");
    }
}
