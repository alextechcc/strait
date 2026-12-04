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
//!
//! The programs are written on `EventHandler` (`match event`, `send`, `events`, values watched
//! with `Changed`); `evaluated` (at the end) also runs each program's steps on the evaluator
//! alone, against the values they must give.

use graph_compiler::book::events::{App as Evaluated, Sent};
use std::fmt::Debug;

#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/counter.rs"]
mod counter_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/log.rs"]
mod log_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/log_all.rs"]
mod log_all_target;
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
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/elements.rs"]
mod elements_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/readout.rs"]
mod readout_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/rally.rs"]
mod rally_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/nested.rs"]
mod nested_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/watching.rs"]
mod watching_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/todos.rs"]
mod todos_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/page.rs"]
mod page_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/board.rs"]
mod board_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/order.rs"]
mod order_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/mirror.rs"]
mod mirror_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/scale_counter.rs"]
mod scale_counter_target;
#[allow(dead_code)]
#[path = "../../../graph-codegen/tests/targets/events/lines.rs"]
mod lines_target;

#[path = "../../../graph-codegen/tests/targets/events/text.rs"]
mod text_target;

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

/// The input of a step that answers the newest `TickRequest` the program sent (a clock's `Tick`).
const AFTER: &str = "(the clock)";

fn texts(s: &[Sent]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// One event, handed to the three: the generated `In`, the target's, and the input and text
/// the evaluator is given (the input `AFTER`: the answer to the newest `TickRequest` sent, as the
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
                    let to = after.clone().expect("a `TickRequest` to answer");
                    ev.reply(&to, &s.text)
                } else {
                    ev.handle_into(s.input, &s.text)
                };
                out.unwrap_or_else(|e| panic!("{} ← {}: {e}", s.input, s.text))
            });
            if let Some(a) = out.as_ref().and_then(|out| out.iter().rev().find(|x| x.kind() == "TickRequest")) {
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

// ------------------------------------------------------------------ 3b. a log of every notice

mod log_all {
    use super::*;
    graph::graph! { include "tests/programs/events/log_all.graph"; }
    use super::log_all_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/log_all.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| vec![("log.lines", format!("{:?}", a.log_lines))],
            same_fields: true,
        };
        // every notice stays
        let steps = (0..12)
            .map(|n| Step {
                gen: self::In::Notices(self::Notice { text: format!("n{n}") }),
                target: target::In::Notices(target::Notice { text: format!("n{n}") }),
                input: "notices",
                text: format!("Notice: {{ text: \"n{n}\" }}"),
            })
            .collect();
        three.run(steps);
    }

    #[test]
    fn the_keep_policy_warns_that_every_notice_is_kept() {
        let program = graph_syntax::book::parse_program_str(target::PROGRAM).unwrap();
        let ws = graph_codegen::app_warnings(&program).expect("the app is written");
        let codes: Vec<&str> = ws.iter().map(|w| w.code).collect();
        assert_eq!(codes, ["W-KEEPS-ALL"], "{ws:?}");
        assert_eq!(ws[0].line(), 3, "at `lines`, the field that walks the topic: {ws:?}");
        assert!(ws[0].message.contains("`log.lines`"), "{}", ws[0].message);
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
            shown: |a| vec![("front_door.status", format!("{:?}", a.front_door)), ("back_door.status", format!("{:?}", a.back_door))],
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

// ------------------------------------------------------------------ a file's lines (140)

mod lines {
    use super::*;
    graph::graph! { include "tests/programs/events/lines.graph"; }
    use super::lines_target as target;

    /// The library's `FileLines` asks for the file at its first look and counts the lines
    /// the file answers with; a read that fails says why. (The answers are handed in as a
    /// host hands them: into `log`, the value that asked.)
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/lines.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App, start), handled!(self::App)),
            target: (made!(target::App, start), handled!(target::App)),
            said: |o| match o {
                self::Out::ReadLines(r) => format!("ReadLines: {{ to: files, path: {:?} }}", r.path),
            },
            shown: |a| {
                vec![
                    ("log.count", a.log_count.to_string()),
                    ("log.status", format!("{:?}", a.log_status)),
                    ("log.reason", a.log_reason.map_or("None".to_string(), |r| format!("{r:?}"))),
                ]
            },
            same_fields: true,
        };
        macro_rules! step {
            ($gen:expr, $target:expr, $text:expr) => {
                Step { gen: self::In::Log($gen), target: target::In::Log($target), input: "log", text: $text.into() }
            };
        }
        let line = |t: &str| {
            step!(
                self::FileLinesEvent::Line(self::Line { text: t.into() }),
                target::FileLinesEvent::Line(target::Line { text: t.into() }),
                format!("Line: {{ text: {t:?} }}")
            )
        };
        three.run(vec![
            step!(self::FileLinesEvent::Opened(self::Opened { size: 8 }), target::FileLinesEvent::Opened(target::Opened { size: 8 }), "Opened: { size: 8 }"),
            line("one"),
            line("two"),
            step!(self::FileLinesEvent::Ended, target::FileLinesEvent::Ended, "Ended"),
        ]);
        // a read that fails
        three.run(vec![
            line("one"),
            step!(
                self::FileLinesEvent::Failed(self::Failed { reason: self::Reason::Denied, message: "no".into() }),
                target::FileLinesEvent::Failed(target::Failed { reason: target::Reason::Denied, message: "no".into() }),
                "Failed: { reason: Denied, message: \"no\" }"
            ),
        ]);
    }
}

// ------------------------------------------------------------------ a file's whole text (140)

mod text {
    use super::*;
    graph::graph! { include "tests/programs/events/text.graph"; }
    use super::text_target as target;

    /// The library's `FileText` adds each chunk to the text it had one step ago (`f"{state.text}
    /// {c.text}"`, read in an arm after `Init`): the generated `App`, its hand-written target
    /// (`push_str` on the kept `String`) and the evaluator agree chunk by chunk, and on a read
    /// that fails.
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/text.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App, start), handled!(self::App)),
            target: (made!(target::App, start), handled!(target::App)),
            said: |o| match o {
                self::Out::ReadFile(r) => format!("ReadFile: {{ to: files, path: {:?} }}", r.path),
            },
            shown: |a| {
                vec![
                    ("settings.text", format!("{:?}", a.settings_text)),
                    ("settings.status", format!("{:?}", a.settings_status)),
                    ("settings.reason", a.settings_reason.map_or("None".to_string(), |r| format!("{r:?}"))),
                ]
            },
            same_fields: true,
        };
        macro_rules! step {
            ($gen:expr, $target:expr, $text:expr) => {
                Step { gen: self::In::Settings($gen), target: target::In::Settings($target), input: "settings", text: $text.into() }
            };
        }
        let chunk = |t: &str| {
            step!(
                self::FileTextEvent::Chunk(self::Chunk { text: t.into() }),
                target::FileTextEvent::Chunk(target::Chunk { text: t.into() }),
                format!("Chunk: {{ text: {t:?} }}")
            )
        };
        three.run(vec![
            step!(self::FileTextEvent::Opened(self::Opened { size: 5 }), target::FileTextEvent::Opened(target::Opened { size: 5 }), "Opened: { size: 5 }"),
            chunk("ab"),
            chunk("c"),
            chunk("{d}\""),
            chunk(""),
            step!(self::FileTextEvent::Ended, target::FileTextEvent::Ended, "Ended"),
        ]);
        // a read that fails keeps what came
        three.run(vec![
            chunk("ab"),
            step!(
                self::FileTextEvent::Failed(self::Failed { reason: self::Reason::Denied, message: "no".into() }),
                target::FileTextEvent::Failed(target::Failed { reason: target::Reason::Denied, message: "no".into() }),
                "Failed: { reason: Denied, message: \"no\" }"
            ),
        ]);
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
            shown: |a| vec![("garage.status", format!("{:?}", a.garage))],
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

// ------------------------------------------------------------------ a current readout (graph-embedded-gui)

mod readout {
    use super::*;
    graph::graph! { include "tests/programs/events/readout.graph"; }
    use super::readout_target as target;

    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/readout.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App, start), handled!(self::App)),
            target: (made!(target::App, start), handled!(target::App)),
            said: |o| match o {
                self::Out::Draw(d) => {
                    let previous = d.previous.as_deref().map_or("None".into(), quoted);
                    format!("Draw: {{ to: display, previous: {previous}, text: {} }}", quoted(&d.text))
                }
            },
            shown: |a| vec![("sensor.current", a.sensor_current.to_string())],
            same_fields: true,
        };
        let sample = |n: i32| Step {
            gen: self::In::Sensor(self::CurrentSample { milliamps: n }),
            target: target::In::Sensor(target::CurrentSample { milliamps: n }),
            input: "sensor",
            text: format!("CurrentSample: {{ milliamps: {n} }}"),
        };
        let repaint = || Step { gen: self::In::Screen(self::Repaint), target: target::In::Screen(target::Repaint), input: "screen", text: "Repaint".into() };
        three.run(vec![sample(125), sample(125), repaint(), sample(-9), sample(i32::MIN)]);
    }
}

// ------------------------------------------------------------------ 12. an alarm and a door log

mod alarm {
    use super::*;
    graph::graph! { include "tests/programs/events/alarm.graph"; }
    use super::alarm_target as target;

    fn state(s: Option<self::Status>) -> String {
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
                    ("front_door.status", format!("{:?}", a.front_door)),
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
            gen: self::In::Notices(self::DoorMoved { old: None, new: self::Status::Locked }),
            target: target::In::Notices(target::DoorMoved { old: None, new: target::Status::Locked }),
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
                self::Out::TickRequest(a) => format!("TickRequest: {{ to: clock, ms: {} }}", a.ms),
                self::Out::Query(q) => format!("Query: {{ to: finder, text: {} }}", quoted(&q.text)),
                self::Out::Point(p) => format!("Point: {{ to: screen, x: {}, y: {} }}", p.x, p.y),
                self::Out::Total(t) => format!("Total: {{ to: log, celsius: {} }}", t.celsius),
            },
            shown: |a| {
                vec![
                    ("follow.rate.last[follow.rate.list]", a.follow_last.map_or("None".into(), |t| t.to_string())),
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

// ------------------------------------------------------------------ two things that answer each other

mod rally {
    graph::graph! { include "tests/programs/events/rally.graph"; }
    use super::rally_target as target;

    /// A cycle of events, three ways: each rally's hits, and where a cascade goes past the
    /// limit, each stops (the generated app and the target with the event handed in).
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/rally.graph"));
        let (mut ev, first) = super::Evaluated::new(target::PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        assert!(first.is_empty());
        let (mut g, mut t) = (self::App::new(), target::App::new());
        // (the generated app keeps a count per thing, the target their sum)
        let hits = |g: &self::App| {
            let d = format!("{g:?}");
            let n = |f: &str| d.split(&format!("{f}: ")).nth(1).and_then(|r| r.split([',', ' ']).next()).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
            n("hits_count") + n("hits_count_2")
        };
        // (the evaluator's own limit, then smaller ones: a cascade past it stops early)
        for (limit, n, ok) in [(graph_runtime::EVENT_LIMIT, 3, true), (6, 5, true), (5, 5, false), (20, 1000, false)] {
            g.set_limit(limit);
            t.set_limit(limit);
            ev.set_limit(limit);
            let a = g.handle(self::In::Left(self::Ball { n }), &mut ());
            let b = t.handle(target::In::Left(target::Ball { n }), &mut ());
            let c = ev.handle(&format!("Ball: {{ to: left, n: {n} }}"));
            assert_eq!((a.is_ok(), b.is_ok(), c.is_ok()), (ok, ok, ok), "{n} within {limit}");
            if let (Err(a), Err(b)) = (&a, &b) {
                assert_eq!(a, b);
                assert_eq!(a.event, format!("Left(Ball {{ n: {n} }})"));
                assert_eq!(c.unwrap_err().code, "E-EVENTS-LIMIT");
            }
            if ok {
                let shown = ev.show("hits.count").unwrap();
                assert_eq!(hits(&g).to_string(), shown, "{n}");
                assert!(format!("{t:?}").contains(&format!("hits_count: {shown},")), "{t:?}");
            }
        }
    }
}

// ------------------------------------------------------------------ elements that hear

mod elements {
    graph::graph! { include "tests/programs/events/elements.graph"; }
    use super::elements_target as target;
    use graph_html::{app::reported, BrowserApp, Step};

    /// The browser's host (`html.graph`'s `browser: Host`), three ways: what the page script
    /// sends, read against the generated `LISTEN` and the target's (the same), routed by each,
    /// and the evaluator handed the same events into the same elements.
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/elements.graph"));
        let listen = <self::App as BrowserApp<()>>::LISTEN;
        assert_eq!(format!("{listen:?}"), format!("{:?}", <target::App as BrowserApp<()>>::LISTEN));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/events");
        let (mut ev, _) = super::Evaluated::with_files(target::PROGRAM, Some(dir), graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
        let (mut g, mut t) = (self::App::new(), target::App::new());
        let script = [
            (r#"{"at":["plus"],"type":"Click","fields":{}}"#, "plus", "Click: { target: { value: \"\", checked: false }, time_ms: 0 }"),
            (r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"Enter"}}"#, "title_box", "KeyDown: { key: \"Enter\", target: { value: \"\", checked: false }, time_ms: 0 }"),
            (r#"{"at":["plus"],"type":"Click","fields":{}}"#, "plus", "Click: { target: { value: \"\", checked: false }, time_ms: 0 }"),
        ];
        for (json, into, text) in script {
            let (at, e) = reported(listen, json).unwrap();
            g.browser(&at, e.clone(), &mut |_: &[Step], _| {}, &mut ());
            t.browser(&at, e, &mut |_: &[Step], _| {}, &mut ());
            ev.handle_into(into, text).unwrap_or_else(|e| panic!("{into} ← {text}: {e}"));
            assert_eq!(format!("{g:?}"), format!("{t:?}"), "{json}");
        }
        assert_eq!(ev.show("[count, entered]").unwrap(), "[2, 1]");
        assert_eq!(format!("{g:?}"), "App { count: 2, entered: 1 }");
        // another key never crosses
        assert_eq!(reported(listen, r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"a"}}"#), None);
    }
}

// ------------------------------------------------------------------ things inside things

mod nested {
    graph::graph! { include "tests/programs/events/nested.graph"; }
    use super::nested_target as target;
    use graph_html::{app::reported, BrowserApp, Step};

    /// Elements that hear, inside other structs, three ways: addressed by their paths of ids
    /// (`counter → plus`, `entry → title_box`), and only the fields read crossing
    /// (`target.value`, not the whole `target`).
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/nested.graph"));
        let listen = <self::App as BrowserApp<()>>::LISTEN;
        assert_eq!(format!("{listen:?}"), format!("{:?}", <target::App as BrowserApp<()>>::LISTEN));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/events");
        let (mut ev, _) = super::Evaluated::with_files(target::PROGRAM, Some(dir), graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(ev.show("[counter.plus.id, entry.title_box.id]").unwrap(), "[counter → plus, entry → title_box]");
        let (mut g, mut t) = (self::App::new(), target::App::new());
        let script = [
            (r#"{"at":["counter","plus"],"type":"Click","fields":{}}"#, "counter → plus", "Click: { target: { value: \"\", checked: false }, time_ms: 0 }"),
            (r#"{"at":["entry","title_box"],"type":"KeyDown","fields":{"key":"Enter","target.value":"tea","target.checked":true}}"#, "entry → title_box", "KeyDown: { key: \"Enter\", target: { value: \"tea\", checked: false }, time_ms: 0 }"),
            (r#"{"at":["counter","plus"],"type":"Click","fields":{}}"#, "counter → plus", "Click: { target: { value: \"\", checked: false }, time_ms: 0 }"),
        ];
        for (json, into, text) in script {
            let (at, e) = reported(listen, json).unwrap();
            g.browser(&at, e.clone(), &mut |_: &[Step], _| {}, &mut ());
            t.browser(&at, e, &mut |_: &[Step], _| {}, &mut ());
            ev.handle_into(into, text).unwrap_or_else(|e| panic!("{into} ← {text}: {e}"));
            assert_eq!(format!("{g:?}"), format!("{t:?}"), "{json}");
        }
        assert_eq!(ev.show("[counter.count, entry.title]").unwrap(), "[2, \"tea\"]");
        assert_eq!(format!("{g:?}"), "App { counter_count: 2, entry_title: \"tea\" }");
    }
}

// ------------------------------------------------------------------ 8. rows made while running

mod todos {
    use super::*;
    graph::graph! { include "tests/programs/events/todos.graph"; }
    use super::todos_target as target;

    /// Rows made while running, three ways: each `Add` makes a row keyed by its place, each row
    /// hears its own events by its path (`todos → rows → k`), and the rows not deleted are
    /// the same, in the same order, with the same titles and `done` (the evaluator keeps a
    /// deleted row, which nothing reads; the Rust drops it).
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/todos.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| {
                let rows: Vec<String> = a.todos_rows.iter().map(|(k, r)| format!("[{k}, {}, {}]", quoted(&r.title), r.done)).collect();
                vec![("[[k, r.title, r.done] for [k, r] in todos.rows.pairs for keep in match r.deleted { true => [], false => [k] }]", format!("[{}]", rows.join(", ")))]
            },
            same_fields: true,
        };
        let add = |t: &str| Step { gen: self::In::Todos(self::Add { title: t.into() }), target: target::In::Todos(target::Add { title: t.into() }), input: "todos", text: format!("Add: {{ title: {t:?} }}") };
        let toggle = |k: u64| Step { gen: self::In::TodosRows(k, self::RowEvent::Toggle), target: target::In::TodosRows(k, target::RowEvent::Toggle), input: Box::leak(format!("todos → rows → {k}").into_boxed_str()), text: "Toggle".into() };
        let delete = |k: u64| Step { gen: self::In::TodosRows(k, self::RowEvent::Delete), target: target::In::TodosRows(k, target::RowEvent::Delete), input: Box::leak(format!("todos → rows → {k}").into_boxed_str()), text: "Delete".into() };
        three.run(vec![add("milk"), add("eggs"), toggle(1), add("tea"), delete(0), toggle(1), toggle(3), add("jam"), toggle(7)]);
    }
}

// ------------------------------------------------------------------ rows made from a kept list

mod board {
    use super::*;
    graph::graph! { include "tests/programs/events/board.graph"; }
    use super::board_target as target;

    fn rows(a: &App) -> String {
        let rows: Vec<String> = a.board_items.iter().map(|r| format!("[{}, {}, {}]", r.n, quoted(&r.words), r.done)).collect();
        format!("[{}]", rows.join(", "))
    }

    /// The board, three ways: `arranged[moves].order` is the rows in order, stepped in place by
    /// each move (an `Add` with words a new row last, `Up` a swap, `Delete` a row taken out);
    /// each row hears its own `Toggle` by its key (`board → items → k`); `made`, the rows' words
    /// (`said[k]`, kept in the row), whether each is done, and the viewers are the same.
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/board.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| {
                let left = a.board_items.iter().filter(|r| !r.done).count();
                vec![
                    ("[[r.n, r.words, r.done] for r in board.items.values]", rows(a)),
                    ("board.order", format!("[{}]", a.board_items.iter().map(|r| r.n.to_string()).collect::<Vec<_>>().join(", "))),
                    ("board.made", a.board_made.to_string()),
                    ("board.left", left.to_string()),
                    ("board.all", a.board_items.len().to_string()),
                    ("viewers.now", a.viewers_now.to_string()),
                ]
            },
            same_fields: true,
        };
        let add = |t: &str| Step { gen: self::In::Moves(self::MovesEvent::Add(self::Add { value: t.into() })), target: target::In::Moves(target::MovesEvent::Add(target::Add { value: t.into() })), input: "moves", text: format!("Add: {{ value: {t:?} }}") };
        let up = |w: i32| Step { gen: self::In::Moves(self::MovesEvent::Up(self::Up { which: w })), target: target::In::Moves(target::MovesEvent::Up(target::Up { which: w })), input: "moves", text: format!("Up: {{ which: {w} }}") };
        let delete = |w: i32| Step { gen: self::In::Moves(self::MovesEvent::Delete(self::Delete { which: w })), target: target::In::Moves(target::MovesEvent::Delete(target::Delete { which: w })), input: "moves", text: format!("Delete: {{ which: {w} }}") };
        let toggle = |k: i32| Step { gen: self::In::BoardItems(k, self::Toggle), target: target::In::BoardItems(k, target::Toggle), input: Box::leak(format!("board → items → {k}").into_boxed_str()), text: "Toggle".into() };
        let watching = |n: i32| Step { gen: self::In::Watching(self::Watching { now: n }), target: target::In::Watching(target::Watching { now: n }), input: "watching", text: format!("Watching: {{ now: {n} }}") };
        three.run(vec![
            add("  Buy milk "),
            toggle(1),
            up(3),
            up(3),
            up(3),
            up(3),
            delete(0),
            add("  "),
            add("Sweep"),
            toggle(4),
            toggle(4),
            toggle(3),
            up(2),
            up(7),
            delete(7),
            watching(2),
            watching(5),
            watching(1),
        ]);
    }
}

// ------------------------------------------------------------------ a page

mod watching {
    graph::graph! { include "tests/programs/events/watching.graph"; }
    use super::watching_target as target;
    use graph_html::patch::Command;
    use graph_html::{BrowserApp, BrowserEvent, Click, Connected, Step};

    /// What the evaluator sent, as the commands each `Patch` holds, in order.
    pub(super) fn evaluated(ev: &mut super::Evaluated, sent: &[super::Sent]) -> Vec<Command> {
        let mut out = Vec::new();
        for s in sent {
            assert_eq!((s.kind().as_str(), s.to().as_str()), ("Patch", "browser"), "{s}");
            let changes = s.field("changes").unwrap().clone();
            let h = ev.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
            let p = ev.program().unwrap();
            out.extend(graph_html::commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")));
        }
        out
    }

    /// The page (`BrowserPage`), three ways: the generated app, the target and the evaluator
    /// send the browser the same commands, at the start and for each event, routed from what
    /// the browser reports.
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/watching.graph"));
        assert_eq!(format!("{:?}", <self::App as BrowserApp<()>>::LISTEN), format!("{:?}", <target::App as BrowserApp<()>>::LISTEN));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/events");
        let (mut ev, first) = super::Evaluated::with_files(target::PROGRAM, Some(dir), graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
        let (mut g, mut t) = (self::App::new(), target::App::new());
        let (mut gs, mut ts) = (Vec::new(), Vec::new());
        BrowserApp::<()>::start(&mut g, &mut |_: &[Step], c| gs.push(c), &mut ());
        BrowserApp::<()>::start(&mut t, &mut |_: &[Step], c| ts.push(c), &mut ());
        assert_eq!(gs, ts, "the start");
        assert_eq!(gs, evaluated(&mut ev, &first), "the start");
        const CLICK: &str = "Click: { target: { value: \"\", checked: false }, time_ms: 0 }";
        let script: Vec<(&[Step], BrowserEvent, &str, &str)> = vec![
            (&[Step::Name("warmer")], BrowserEvent::Click(Click::default()), "warmer", CLICK),
            (&[Step::Name("warmer")], BrowserEvent::Click(Click::default()), "warmer", CLICK),
            (&[Step::Name("warmer")], BrowserEvent::Click(Click::default()), "warmer", CLICK),
            (&[Step::Name("cooler")], BrowserEvent::Click(Click::default()), "cooler", CLICK),
            (&[Step::Name("warmer")], BrowserEvent::Click(Click::default()), "warmer", CLICK),
            (&[Step::Name("connected")], BrowserEvent::Connected(Connected {}), "connected", "Connected: { conn: page.id }"),
            (&[Step::Name("cooler")], BrowserEvent::Click(Click::default()), "cooler", CLICK),
            (&[Step::Name("cooler")], BrowserEvent::Click(Click::default()), "cooler", CLICK),
        ];
        for (at, e, into, text) in script {
            let (mut gs, mut ts) = (Vec::new(), Vec::new());
            g.browser(at, e.clone(), &mut |_: &[Step], c| gs.push(c), &mut ());
            t.browser(at, e, &mut |_: &[Step], c| ts.push(c), &mut ());
            let b = ev.handle_into(into, text).unwrap_or_else(|err| panic!("{into} ← {text}: {err}"));
            assert_eq!(gs, ts, "{into} ← {text}");
            assert_eq!(gs, evaluated(&mut ev, &b), "{into} ← {text}");
            assert_eq!(format!("{g:?}"), format!("{t:?}"), "{into} ← {text}");
        }
        assert_eq!(ev.show("room.temperature").unwrap(), "21");
    }
}

// ------------------------------------------------------------------ a page that holds rows

mod page {
    graph::graph! { include "tests/programs/events/page.graph"; }
    use super::page_target as target;
    use graph_html::patch::Command;
    use graph_html::{BrowserApp, BrowserEvent, Change, Click, Connected, KeyDown, Step, Target};

    /// What the evaluator sent, as the commands each `Patch` holds, in order.
    pub(super) fn evaluated(ev: &mut super::Evaluated, sent: &[super::Sent]) -> Vec<Command> {
        let mut out = Vec::new();
        for s in sent {
            if s.kind() != "Patch" {
                continue;
            }
            assert_eq!(s.to(), "browser", "{s}");
            let changes = s.field("changes").unwrap().clone();
            let h = ev.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
            let p = ev.program().unwrap();
            out.extend(graph_html::commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")));
        }
        out
    }

    /// The page a browser that connects builds from the commands it was sent (`cmds`) is the
    /// page the evaluator shows now (`page.inner`), after the same events.
    pub(super) fn sent_is_the_page_now(ev: &mut super::Evaluated, cmds: &[Command], what: &str) {
        use graph_html::patch::{Dom, Node};
        let mut sent = Dom::page::<Node>(&[]);
        sent.apply(cmds);
        let p = ev.program().unwrap();
        let h = p.eval_expr("page.inner", &[]).unwrap_or_else(|e| panic!("{what}: page.inner: {e}"));
        let now = Dom::page(&graph_html::commands::nodes(p, &h).unwrap_or_else(|e| panic!("{what}: {e}")));
        assert_eq!(sent.settled(), now.settled(), "{what}: the page sent to a browser that connects is the page now");
    }

    /// One step of the script: where the browser reports it, the event, and the input and text
    /// the evaluator is handed.
    type Script = Vec<(Vec<Step>, BrowserEvent, String, String)>;

    fn script() -> Script {
        const CLICK: &str = "Click: { target: { value: \"\", checked: false }, time_ms: 0 }";
        const CHANGE: &str = "Change: { target: { value: \"\", checked: true }, time_ms: 0 }";
        let click = |at: Vec<Step>, into: &str| (at, BrowserEvent::Click(Click::default()), into.to_string(), CLICK.to_string());
        let enter = |title: &str| {
            let e = BrowserEvent::KeyDown(KeyDown { key: "Enter".into(), target: Target { value: title.into(), checked: false }, time_ms: 0 });
            (vec![Step::Name("title_box")], e, "title_box".to_string(), format!("KeyDown: {{ key: \"Enter\", target: {{ value: {title:?}, checked: false }}, time_ms: 0 }}"))
        };
        let row = |k: u64, part: &'static str| vec![Step::Name("todos"), Step::Name("rows"), Step::Key(k), Step::Name(part)];
        let change = |k: u64| (row(k, "done_box"), BrowserEvent::Change(Change::default()), format!("todos → rows → {k} → done_box"), CHANGE.to_string());
        let connected = (vec![Step::Name("connected")], BrowserEvent::Connected(Connected {}), "connected".to_string(), "Connected: { conn: page.id }".to_string());
        let mut s: Script = Vec::new();
        for _ in 0..3 {
            s.push(click(vec![Step::Name("counter"), Step::Name("plus")], "counter → plus"));
        }
        s.extend([enter("milk"), enter("a<b"), change(1), connected.clone(), change(1), change(0)]);
        s.push(click(row(0, "remove"), "todos → rows → 0 → remove"));
        // to a row gone: nobody takes it
        s.push((row(0, "done_box"), BrowserEvent::Change(Change::default()), String::new(), String::new()));
        s.extend([enter("tea"), connected]);
        for _ in 0..8 {
            s.push(click(vec![Step::Name("counter"), Step::Name("plus")], "counter → plus"));
        }
        s
    }

    /// What one event sends: the browser's commands, and the rest.
    macro_rules! sent {
        ($app:expr, $at:expr, $e:expr) => {{
            let (mut cs, mut out) = (Vec::new(), Vec::new());
            $app.browser($at, $e, &mut |to: &[Step], c| {
                assert!(to.is_empty());
                cs.push(c);
            }, &mut |o| out.push(o));
            (cs, out)
        }};
    }

    /// The generated app and the target: the same `LISTEN`, the same page at the start, and for
    /// each event routed from what the browser reports, the same commands (a row put in, its
    /// box ticked, taken out; the page as it is now for a browser that connects), the same
    /// milestone, and the same rows kept.
    #[test]
    fn the_generated_app_and_the_target_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/page.graph"));
        assert_eq!(format!("{:?}", <self::App as BrowserApp<fn(self::Out)>>::LISTEN), format!("{:?}", <target::App as BrowserApp<fn(target::Out)>>::LISTEN));
        let (mut g, mut t) = (self::App::new(), target::App::new());
        let (mut gs, mut ts) = (Vec::new(), Vec::new());
        g.start(&mut |_: &[Step], c| gs.push(c), &mut |_: self::Out| {});
        t.start(&mut |_: &[Step], c| ts.push(c), &mut |_: target::Out| {});
        assert_eq!(gs, ts, "the start");
        for (at, e, into, text) in script() {
            let (gs, go) = sent!(g, &at, e.clone());
            let (ts, to) = sent!(t, &at, e);
            assert_eq!(gs, ts, "{into} ← {text}");
            assert_eq!(format!("{go:?}"), format!("{to:?}"), "{into} ← {text}");
            assert_eq!(format!("{g:?}"), format!("{t:?}"), "{into} ← {text}");
        }
    }

    /// The three: the evaluator sends the browser the same commands, at the start and for each
    /// event.
    #[test]
    #[ignore = "the rows typed, ticked and taken out agree; a browser that connects does not yet: the evaluator's `todos.html` is a `format` of a list made a member at a time, which `need` makes the set it is in (TODO, \"Components (133): what is left\")"]
    fn the_three_agree() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/events");
        let (mut ev, first) = super::Evaluated::with_files(target::PROGRAM, Some(dir), graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
        let mut g = self::App::new();
        let mut gs = Vec::new();
        g.start(&mut |_: &[Step], c| gs.push(c), &mut |_: self::Out| {});
        assert_eq!(gs, evaluated(&mut ev, &first), "the start");
        for (at, e, into, text) in script() {
            let (gs, _) = sent!(g, &at, e.clone());
            if into.is_empty() {
                assert!(gs.is_empty());
                continue;
            }
            let b = ev.handle_into(&into, &text).unwrap_or_else(|err| panic!("{into} ← {text}: {err}"));
            let evs = evaluated(&mut ev, &b);
            assert_eq!(gs, evs, "{into} ← {text}");
            if matches!(e, BrowserEvent::Connected(_)) {
                sent_is_the_page_now(&mut ev, &evs, &format!("{into} ← {text}"));
            }
        }
    }
}

// ------------------------------------------------------------------ TodoMVC

/// TodoMVC (`crates/graph-web/examples/todomvc.graph`): its list and its page. Its elements take
/// the browser's events (the list the form's `Submit`, each tab, the theme box and each row's
/// box, words, button, edit box and edit form their own), and a row's elements send the row its
/// own kinds, which go to the nearest value around that takes them (OPEN_QUESTIONS 133).
///
/// Run two ways: the Rust `graph!` writes against the evaluator. The hand-written target of
/// this program (`targets/events/todomvc.rs`) is compared with the generated Rust by its
/// lines and what it writes (cargo-graph's `targets_compare`), and runs scenarios of its own.
mod todomvc {
    graph::graph! { include "../graph-web/examples/todomvc.graph"; }
    use graph_html::patch::Command;
    use graph_html::{Click, Connected, DblClick, KeyDown, Step, Submit, Target};

    /// One event of the script, as each of the two is handed it.
    #[derive(Clone, Copy)]
    enum E {
        New(&'static str),
        Show(&'static str),
        Theme,
        Row(u64, R),
        MarkAll(bool),
        Clear,
        Connect,
    }

    #[derive(Clone, Copy)]
    enum R {
        Toggle,
        Mark(bool),
        StartEdit,
        SaveEdit(&'static str),
        EditKey(&'static str),
        Destroy,
    }

    fn click() -> Click {
        Click { target: Target::default(), time_ms: 0 }
    }

    fn generated(e: E) -> self::In {
        use self::{EveryTodoEvent as V, TodoEvent as T, TodomvcAddedEditBoxEvent as B, TodosEvent as L};
        let submitted = |w: &str| Submit { target: Target { value: w.into(), checked: false }, time_ms: 0 };
        match e {
            E::New(w) => self::In::Todomvc(L::Submit(submitted(w))),
            E::Show("all") => self::In::TodomvcAllTab(click()),
            E::Show("active") => self::In::TodomvcActiveTab(click()),
            E::Show(_) => self::In::TodomvcCompletedTab(click()),
            E::Theme => self::In::TodomvcThemeBox(click()),
            E::Row(k, R::Toggle) => self::In::TodomvcAddedDoneBox(k, click()),
            E::Row(k, R::Mark(d)) => self::In::TodomvcAdded(k, T::Mark(self::Mark { done: d })),
            E::Row(k, R::StartEdit) => self::In::TodomvcAddedWordsShown(k, DblClick { target: Target::default(), time_ms: 0 }),
            E::Row(k, R::SaveEdit(w)) => self::In::TodomvcAddedEditForm(k, submitted(w)),
            E::Row(k, R::EditKey(w)) => self::In::TodomvcAddedEditBox(k, B::KeyDown(KeyDown { key: w.into(), target: Target::default(), time_ms: 0 })),
            E::Row(k, R::Destroy) => self::In::TodomvcAddedDestroy(k, click()),
            E::MarkAll(d) => self::In::EveryTodo(V::MarkAll(self::MarkAll { done: d })),
            E::Clear => self::In::EveryTodo(V::ClearCompleted),
            E::Connect => self::In::Connected(Connected {}),
        }
    }

    /// The input the evaluator is handed the event into, and the event as it writes it.
    fn text(e: E) -> (String, String) {
        let q = |s: &str| format!("{s:?}");
        let browser = |kind: &str, fields: &str| format!("{kind}: {{ {fields}target: {{ value: \"\", checked: false }}, time_ms: 0 }}");
        let typed = |kind: &str, w: &str| format!("{kind}: {{ target: {{ value: {}, checked: false }}, time_ms: 0 }}", q(w));
        let row = |k: u64, part: &str| format!("todomvc → added → {k} → {part}");
        match e {
            E::New(w) => ("todomvc".into(), typed("Submit", w)),
            E::Show(f) => (format!("todomvc → {f}_tab"), browser("Click", "")),
            E::Theme => ("todomvc → theme_box".into(), browser("Click", "")),
            E::Row(k, R::Toggle) => (row(k, "done_box"), browser("Click", "")),
            E::Row(k, R::Mark(d)) => (format!("todomvc → added → {k}"), format!("Mark: {{ done: {d} }}")),
            E::Row(k, R::StartEdit) => (row(k, "words_shown"), browser("DblClick", "")),
            E::Row(k, R::SaveEdit(w)) => (row(k, "edit_form"), typed("Submit", w)),
            E::Row(k, R::EditKey(w)) => (row(k, "edit_box"), browser("KeyDown", &format!("key: {}, ", q(w)))),
            E::Row(k, R::Destroy) => (row(k, "destroy"), browser("Click", "")),
            E::MarkAll(d) => ("every_todo".into(), format!("MarkAll: {{ done: {d} }}")),
            E::Clear => ("every_todo".into(), "ClearCompleted".into()),
            E::Connect => ("connected".into(), "Connected: { conn: page.id }".into()),
        }
    }

    /// Todos added (one with no words), ticked, edited (kept, forgotten with Escape, saved
    /// with words to escape, saved empty), shown by each filter, all marked done and not,
    /// cleared, deleted, the theme switched, and browsers that connect.
    fn script() -> Vec<E> {
        use E::*;
        use R::*;
        vec![
            New("  Buy milk "), New("Walk the dog"), New("   "),
            Row(0, Toggle), Row(0, Toggle), Row(1, StartEdit), Row(1, EditKey("a")), Row(1, EditKey("Escape")),
            Row(1, StartEdit), Row(1, SaveEdit(" Walk the <cat> ")), Row(1, SaveEdit("Walk \"the\" cat")),
            Row(0, Toggle), Connect, Show("active"), Show("completed"), Row(0, Toggle), New("Read"), Show("all"),
            MarkAll(true), Show("active"), MarkAll(false), Theme, Row(0, Mark(true)), Row(5, Toggle), Connect,
            // (a todo is keyed by the place of its `Submit` among the list's events, the
            // filters' among them: "Write" is the ninth, 8)
            Clear, New("Write"), Row(8, StartEdit), Row(8, SaveEdit("  ")), Row(1, Destroy), Row(1, Toggle),
            Show("completed"), New("Last"), Theme, Connect,
        ]
    }

    /// Two lists of commands the same, the first that differs said where they do not.
    fn same(a: &[Command], b: &[Command], what: &str) {
        for (n, (x, y)) in a.iter().zip(b).enumerate() {
            assert_eq!(x, y, "{what}: command {n}");
        }
        assert_eq!(a.len(), b.len(), "{what}: {a:?} against {b:?}");
    }

    /// What one event sends the browser.
    macro_rules! sent {
        ($app:expr, $e:expr) => {{
            let mut cs = Vec::new();
            $app.handle($e, &mut |to: &[Step], c| {
                assert!(to.is_empty());
                cs.push(c);
            }, &mut ());
            cs
        }};
    }

    /// The two: the evaluator sends the browser the same commands, at the start and for each
    /// event; a browser that connects is sent the page the evaluator shows now.
    #[test]
    fn the_generated_app_and_the_evaluator_agree() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph-web/examples");
        let program = include_str!("../../../graph-web/examples/todomvc.graph");
        let (mut ev, first) = super::Evaluated::with_files(program, Some(dir), graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
        let mut g = self::App::new();
        let mut gs = Vec::new();
        g.start(&mut |_: &[Step], c| gs.push(c), &mut ());
        assert_eq!(gs, super::page::evaluated(&mut ev, &first), "the start");
        for e in script() {
            let (input, text) = text(e);
            let gs: Vec<Command> = sent!(g, generated(e));
            let b = ev.handle_into(&input, &text).unwrap_or_else(|err| panic!("{input} ← {text}: {err}"));
            let evs = super::page::evaluated(&mut ev, &b);
            same(&gs, &evs, &format!("{input} ← {text}"));
            if matches!(e, E::Connect) {
                super::page::sent_is_the_page_now(&mut ev, &evs, &format!("{input} ← {text}"));
            }
        }
    }
}

// ------------------------------------------------------------------ answers in the log's order

mod order {
    use super::*;
    graph::graph! { include "tests/programs/events/order.graph"; }
    use super::order_target as target;

    /// `rec` takes the answers to a `Go` in the log's order (`Note`, then `echo`'s `Pong`),
    /// and anything handed to it.
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/order.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| vec![("rec.lines", format!("{:?}", a.rec_lines))],
            same_fields: true,
        };
        macro_rules! step {
            ($input:literal, $gen:expr, $target:expr, $text:literal) => {
                Step { gen: $gen, target: $target, input: $input, text: $text.into() }
            };
        }
        three.run(vec![
            step!("starter", self::In::Starter(self::Go), target::In::Starter(target::Go), "Go"),
            step!("rec", self::In::Rec(self::RecEvent::Ping), target::In::Rec(target::RecEvent::Ping), "Ping"),
            step!("echo", self::In::Echo(self::Ping), target::In::Echo(target::Ping), "Ping"),
            step!("starter", self::In::Starter(self::Go), target::In::Starter(target::Go), "Go"),
            step!("rec", self::In::Rec(self::RecEvent::Note), target::In::Rec(target::RecEvent::Note), "Note"),
        ]);
    }
}

// ------------------------------------------------------------------ watches that look again

mod mirror {
    use super::*;
    graph::graph! { include "tests/programs/events/mirror.graph"; }
    use super::mirror_target as target;

    /// `mirror`'s `Increment` changes what `shower` watches: the watches look again, at the
    /// start and after each event.
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/mirror.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App, start), handled!(self::App)),
            target: (made!(target::App, start), handled!(target::App)),
            said: |o| match o {
                self::Out::Show(s) => format!("Show: {{ to: display, n: {} }}", s.n),
            },
            shown: |a| vec![("a.count", a.a_count.to_string()), ("b.count", a.b_count.to_string())],
            same_fields: true,
        };
        let a = || Step { gen: self::In::A(self::Increment), target: target::In::A(target::Increment), input: "a", text: "Increment".into() };
        let b = || Step { gen: self::In::B(self::Increment), target: target::In::B(target::Increment), input: "b", text: "Increment".into() };
        three.run(vec![a(), b(), a(), a(), b()]);
    }
}

// ------------------------------------------------------------------ a plain struct beside a handler

mod scale_counter {
    use super::*;
    graph::graph! { include "tests/programs/events/scale_counter.graph"; }
    use super::scale_counter_target as target;

    /// `acc`'s totals, the start's and past `Int64`'s included (the generated app's total set
    /// by hand near the end, as the target's is: a run of steps that long is no test).
    #[test]
    fn the_three_agree() {
        assert_eq!(target::PROGRAM, include_str!("../programs/events/scale_counter.graph"));
        let three = Three {
            program: target::PROGRAM,
            gen: (made!(self::App, start), handled!(self::App)),
            target: (made!(target::App, start), handled!(target::App)),
            said: |o| match o {
                self::Out::Total(t) => format!("Total: {{ to: display, total: {}, big: {} }}", t.total, t.big),
            },
            shown: |a| vec![("acc.total", a.acc_total.to_string())],
            same_fields: true,
        };
        let steps = [2, 4, -7, i32::MAX, i32::MAX, i32::MIN, 1]
            .into_iter()
            .map(|n| Step { gen: self::In::Acc(self::Add { step: n }), target: target::In::Acc(target::Add { step: n }), input: "acc", text: format!("Add: {{ step: {n} }}") })
            .collect();
        three.run(steps);
        // past `Int64`, the total is 0
        let mut g = self::App::new();
        g.acc_total = i64::MAX - 1;
        let mut sent = Vec::new();
        g.handle(self::In::Acc(self::Add { step: 5 }), &mut |o| sent.push(o));
        assert_eq!(sent, [self::Out::Total(self::Total { total: 0, big: false })]);
    }
}

// ------------------------------------------------------------------ the evaluator alone

/// Each program's steps on the evaluator alone, checked against what they must send and keep.
mod evaluated {
    use super::{same_value, texts, Evaluated, Sent, AFTER};

    fn program(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/events").join(format!("{name}.graph"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    /// The program's app and what it sent at the start, and a step: an event into an input
    /// by name (the input `AFTER`: the answer to the newest `TickRequest` sent), and what it sent.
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
                let to = self.after.clone().expect("a `TickRequest` to answer");
                self.app.reply(&to, text)
            } else {
                self.app.handle_into(input, text)
            };
            let out = out.unwrap_or_else(|e| panic!("{input} ← {text}: {e}"));
            if let Some(a) = out.iter().rev().find(|x| x.kind() == "TickRequest") {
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
        assert_eq!(r.show("[front_door.status, back_door.status, front_door.state.status]"), "[Locked, Closed, Closed]");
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
        near(r.show("room.state.value"), -0.816);
        assert!(same_value(&r.show("room.states[-1].value"), "20f64"));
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
        assert_eq!(r.show("[garage.status, timer.events.len]"), "[Open, 8]");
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
        assert_eq!(r.show("follow.rate.last[follow.rate.list]"), "101");
        let mut totals = Vec::new();
        for c in [1, 2, 6, 4] {
            totals.extend(r.step("readings", &format!("Reading: {{ celsius: {c} }}")));
        }
        assert_eq!(totals, ["Total: { to: log, celsius: 9 }"]);
    }

    #[test]
    fn rates_quiet() {
        let (mut r, _) = Run::new(&program("search"));
        assert_eq!(r.step("typed", "Typed: { text: \"a\" }"), vec!["TickRequest: { to: clock, ms: 300 }"]);
        assert_eq!(r.step("typed", "Typed: { text: \"ap\" }"), vec!["TickRequest: { to: clock, ms: 300 }"]);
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

// ------------------------------------------------------------------ the keep policy off: `Debug`

mod todos_debug {
    use super::*;
    graph::graph! { include ["tests/programs/events/todos.graph", "tests/programs/events/debug.graph"]; }
    use super::todos_target as target;

    /// The todos with `mode: Debug;`: the keep policy keeps what each field reads as written
    /// (`done` a count, not a flipped `bool`; a deleted row stays, its flag set), and the app
    /// still agrees with the evaluator and with the target in what it sends.
    #[test]
    fn the_three_agree() {
        let a = App::new();
        assert_eq!(format!("{a:?}"), "App { todos_rows: {}, next_place: 0 }");
        let three = Three {
            program: concat!(include_str!("../programs/events/todos.graph"), include_str!("../programs/events/debug.graph")),
            gen: (made!(self::App), handled!(self::App)),
            target: (made!(target::App), handled!(target::App)),
            said: |o| match *o {},
            shown: |a| {
                let rows: Vec<String> = a
                    .todos_rows
                    .iter()
                    .filter(|(_, r)| !r.deleted)
                    .map(|(k, r)| format!("[{k}, {}, {}]", quoted(&r.title), r.done % 2 == 1))
                    .collect();
                vec![("[[k, r.title, r.done] for [k, r] in todos.rows.pairs for keep in match r.deleted { true => [], false => [k] }]", format!("[{}]", rows.join(", ")))]
            },
            same_fields: false,
        };
        let add = |t: &str| Step { gen: self::In::Todos(self::Add { title: t.into() }), target: target::In::Todos(target::Add { title: t.into() }), input: "todos", text: format!("Add: {{ title: {t:?} }}") };
        let toggle = |k: u64| Step { gen: self::In::TodosRows(k, self::RowEvent::Toggle), target: target::In::TodosRows(k, target::RowEvent::Toggle), input: Box::leak(format!("todos → rows → {k}").into_boxed_str()), text: "Toggle".into() };
        let delete = |k: u64| Step { gen: self::In::TodosRows(k, self::RowEvent::Delete), target: target::In::TodosRows(k, target::RowEvent::Delete), input: Box::leak(format!("todos → rows → {k}").into_boxed_str()), text: "Delete".into() };
        three.run(vec![add("milk"), add("eggs"), toggle(1), add("tea"), delete(0), toggle(1), toggle(3), add("jam"), toggle(7)]);
    }
}
