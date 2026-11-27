//! Programs on events in the Rust `graph!` (book: State, "In Rust"): the generated `App`
//! and the evaluator's runtime (`graph_compiler::book::events::App`) are handed the same
//! events and send the same, event by event. The same scenarios run on the hand-written
//! targets (`graph-codegen/tests/targets/events_*.rs`).

/// A program written once: `graph!` makes its Rust, and `PROGRAM` is its text for the
/// evaluator. The scenarios are a module inside, where the app's fields can be read.
macro_rules! program {
    ($m:ident { $($t:tt)* } $($tests:tt)*) => {
        mod $m {
            graph::graph! { $($t)* }
            #[allow(dead_code)]
            pub const PROGRAM: &str = stringify!($($t)*);
            #[cfg(test)]
            mod scenarios {
                #[allow(unused_imports)]
                use super::*;
                #[allow(unused_imports)]
                use graph_compiler::book::events::{App as Evaluated, Sent};
                #[allow(dead_code)]
                fn evaluated(out: &[Sent]) -> Vec<String> {
                    out.iter().map(|s| s.to_string()).collect()
                }
                $($tests)*
            }
        }
    };
}

program! { counter {
    OnClick: { id };
    Increment: { id };
    Counter: Receiver: { count: events_in.len };
    counter: Counter: { id };
    Panel: Receiver: Sender: {
        target:     Address,
        events_out: match events_in[-1] { _: OnClick => [Increment: { to: target }], _ => [] },
    };
    panel: Panel: { id, target: counter };
    CountChanged: { id, old: Int | None, new: Int };
    Show: { id, count: Int };
    display: Entity: { id };
    shown: Receiver: Sender: {
        id,
        watch:      Watch: { value: counter.count, on_change: CountChanged },
        events_out: match events_in[-1] { c: CountChanged => [Show: { to: display, count: c.new }], _ => [] },
    };
}
    fn shown(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Show { count }| format!("Show: {{ to: display, count: {count} }}")).collect()
    }

    #[test]
    fn the_app_and_the_evaluator_send_the_same() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(shown(&start), evaluated(&first));
        assert_eq!(shown(&start), vec!["Show: { to: display, count: 0 }"]);
        let script = [
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::Increment { to: To::Panel }, "Increment: { to: panel }"),
            (In::Increment { to: To::Counter }, "Increment: { to: counter }"),
            (In::OnClick { to: To::Topic("all".into()) }, "OnClick: { to: \"all\" }"),
            (In::CountChanged { to: To::Shown, old: None, new: 7 }, "CountChanged: { to: shown, old: None, new: 7 }"),
        ];
        for (rust, text) in script {
            let a = shown(&app.handle(rust));
            let b = evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        assert_eq!(app.counter_count, 3);
        assert_eq!(ev.show("counter.count").unwrap(), "3");
    }
}

program! { door {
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

    pager: Entity: { id };
    DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
    door_log: Receiver: Sender: {
        id,
        watch:      Watch: { value: front_door.state, on_change: DoorMoved },
        events_out: match events_in[-1] { m: DoorMoved => [{ ..m, to: pager }], _ => [] },
    };
}
    fn state(s: Option<DoorState>) -> &'static str {
        match s {
            None => "None",
            Some(DoorState::Closed) => "Closed",
            Some(DoorState::Open) => "Open",
            Some(DoorState::Locked) => "Locked",
        }
    }

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|Out::DoorMoved { old, new }| format!("DoorMoved: {{ to: pager, old: {}, new: {} }}", state(*old), state(Some(*new))))
            .collect()
    }

    #[test]
    fn a_step_is_the_definitions_match() {
        use DoorEvent::*;
        let mut s = DoorState::INIT;
        for e in [Push, Push, Lock] {
            s = s.step(e);
        }
        assert_eq!(s, DoorState::Locked);
    }

    #[test]
    fn the_app_and_the_evaluator_send_the_same() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        let script = [
            (In::Push { to: To::FrontDoor }, "Push: { to: front_door }"),
            (In::Push { to: To::BackDoor }, "Push: { to: back_door }"),
            (In::Lock { to: To::FrontDoor }, "Lock: { to: front_door }"),
            (In::Push { to: To::FrontDoor }, "Push: { to: front_door }"),
            (In::Lock { to: To::FrontDoor }, "Lock: { to: front_door }"),
            (In::Push { to: To::FrontDoor }, "Push: { to: front_door }"),
            (In::Unlock { to: To::FrontDoor }, "Unlock: { to: front_door }"),
            (In::DoorMoved { to: To::FrontDoor, old: None, new: DoorState::Open }, "DoorMoved: { to: front_door, old: None, new: Open }"),
            (In::DoorMoved { to: To::DoorLog, old: None, new: DoorState::Open }, "DoorMoved: { to: door_log, old: None, new: Open }"),
        ];
        for (rust, text) in script {
            let a = texts(&app.handle(rust));
            let b = evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        assert_eq!(ev.show("back_door.state").unwrap(), "Open");
        assert_eq!(app.back_door, DoorState::Open);
    }
}

program! { panel {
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
}
    fn lines(app: &App) -> String {
        let kinds: Vec<&str> = app
            .log_lines
            .iter()
            .map(|k| match k {
                Kind::OnClick => "OnClick",
                Kind::Increment => "Increment",
            })
            .collect();
        format!("[{}]", kinds.join(", "))
    }

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::Increment { to: To::Topic("all".into()) }, "Increment: { to: \"all\" }"),
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::Increment { to: To::Panel }, "Increment: { to: panel }"),
            (In::Increment { to: To::Counter }, "Increment: { to: counter }"),
            (In::OnClick { to: To::Counter }, "OnClick: { to: counter }"),
            (In::OnClick { to: To::Topic("all".into()) }, "OnClick: { to: \"all\" }"),
            (In::OnClick { to: To::Topic("elsewhere".into()) }, "OnClick: { to: \"elsewhere\" }"),
        ];
        for (rust, text) in script {
            let sent = app.handle(rust);
            let e = ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert!(sent.is_empty() && e.is_empty(), "{text}");
            assert_eq!(app.counter_count.to_string(), ev.show("counter.count").unwrap(), "{text}");
            assert_eq!(lines(&app), ev.show("log.lines").unwrap(), "{text}");
        }
        assert_eq!(app.counter_count, 4);
    }
}

program! { form {
    Typed: { id, text: Str };
    Field: Receiver: { text: events_in[-1].text ?? "" };
    name:  Field: { id };
    email: Field: { id };
    age:   Field: { id };
}
    fn typed(to: To, text: &str) -> (In, String) {
        let name = match &to {
            To::Name => "name".to_string(),
            To::Email => "email".to_string(),
            To::Age => "age".to_string(),
            To::Topic(t) => format!("{t:?}"),
        };
        (In::Typed { to, text: text.into() }, format!("Typed: {{ to: {name}, text: {text:?} }}"))
    }

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            typed(To::Name, "Ann"),
            typed(To::Email, "ann@x"),
            typed(To::Name, "Anna"),
            typed(To::Topic("all".into()), "nobody"),
            typed(To::Age, "41"),
            typed(To::Age, ""),
        ];
        for (rust, text) in script {
            assert!(app.handle(rust).is_empty());
            assert!(ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}")).is_empty());
            assert_eq!(format!("{:?}", app.name_text), ev.show("name.text").unwrap(), "{text}");
            assert_eq!(format!("{:?}", app.email_text), ev.show("email.text").unwrap(), "{text}");
            assert_eq!(format!("{:?}", app.age_text), ev.show("age.text").unwrap(), "{text}");
        }
    }
}

program! { timer {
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
        events_out: match [events_in[-1] is (in on), before.state, state] {
            [true, Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
            [true, Open, Closed] => [StopTimer: { to: clock }],
            _                    => [],
        },
    };
    garage: TimedDoor: { id };
}
    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|o| match o {
                Out::StartTimer { every_ms } => format!("StartTimer: {{ to: clock, every_ms: {every_ms} }}"),
                Out::StopTimer => "StopTimer: { to: clock }".to_string(),
            })
            .collect()
    }

    fn state(s: DoorState) -> &'static str {
        match s {
            DoorState::Closed => "Closed",
            DoorState::Open => "Open",
            DoorState::Locked => "Locked",
        }
    }

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Tick { to: To::Garage }, "Tick: { to: garage }"),
            (In::StartTimer { to: To::Garage, every_ms: 5 }, "StartTimer: { to: garage, every_ms: 5 }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Lock { to: To::Garage }, "Lock: { to: garage }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Unlock { to: To::Garage }, "Unlock: { to: garage }"),
            (In::Push { to: To::Topic("all".into()) }, "Push: { to: \"all\" }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Lock { to: To::Garage }, "Lock: { to: garage }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
        ];
        for (rust, text) in script {
            let a = app.handle(rust);
            let b = ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(texts(&a), evaluated(&b), "{text}");
            for (o, s) in a.iter().zip(&b) {
                assert_eq!(o.from(), To::Garage);
                assert_eq!(s.from.as_ref().and_then(|f| f.id_name()).as_deref(), Some("garage"), "{text}");
            }
            assert_eq!(state(app.garage), ev.show("garage.state").unwrap(), "{text}");
        }
    }
}

program! { viewer {
    Open:          { id, path: Str };
    Read:          { id, path: Str };
    ReadCompleted: { id, request: Read, contents: Str };
    ReadFailed:    { id, request: Read, error: Str };

    Viewer: Receiver: Sender: {
        events_out: match events_in[-1] {
            o: Open => [Read: { to: files, path: o.path }],
            _       => [],
        },
        // `f"loading {o.path}"`, written long: Rust's tokens have no `f"…"`
        shown: match events_in[-1] {
            o: Open          => (format: { text: "loading {}", with: [o.path] }).value,
            r: ReadCompleted => r.contents,
            f: ReadFailed    => (format: { text: "could not read: {}", with: [f.error] }).value,
            _                => "",
        },
    };
    viewer: Viewer: { id };
}
    fn texts(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Read { path }| format!("Read: {{ to: files, path: {path:?} }}")).collect()
    }

    fn same_shown(app: &App, ev: &mut Evaluated, what: &str) {
        assert_eq!(format!("{:?}", app.viewer_shown), ev.show("viewer.shown").unwrap(), "{what}");
    }

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        for (path, answer) in [("a.txt", Ok("hello")), ("b.txt", Err("no such file"))] {
            let sent = app.handle(In::Open { to: To::Viewer, path: path.into() });
            let text = format!("Open: {{ to: viewer, path: {path:?} }}");
            let e_sent = ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(texts(&sent), evaluated(&e_sent), "{text}");
            assert_eq!(sent[0].from(), To::Viewer);
            same_shown(&app, &mut ev, &text);
            let to = sent[0].from();
            let Out::Read { path } = sent.into_iter().next().unwrap();
            let request = Read { path };
            let (rust, reply) = match answer {
                Ok(contents) => (
                    In::ReadCompleted { to, request, contents: contents.into() },
                    format!("ReadCompleted: {{ request, contents: {contents:?} }}"),
                ),
                Err(error) => (In::ReadFailed { to, request, error: error.into() }, format!("ReadFailed: {{ request, error: {error:?} }}")),
            };
            assert!(app.handle(rust).is_empty());
            assert!(ev.reply(&e_sent[0], &reply).unwrap_or_else(|e| panic!("{reply}: {e}")).is_empty());
            same_shown(&app, &mut ev, &reply);
        }
        let script = [
            (In::Read { to: To::Viewer, path: "q".into() }, "Read: { to: viewer, path: \"q\" }"),
            (In::Open { to: To::Topic("all".into()), path: "c".into() }, "Open: { to: \"all\", path: \"c\" }"),
        ];
        for (rust, text) in script {
            assert_eq!(texts(&app.handle(rust)), evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"))), "{text}");
            same_shown(&app, &mut ev, text);
        }
    }
}

program! { http {
    Request: { id, conn: Id, method: Str, path: Str };
    Reply:   { id, status: Int32, body: Str };
    client:  { id };

    hello: Receiver: Sender: {
        listens_to: ["http"],
        events_out: match events_in[-1] {
            r: Request => [Reply: { to: r.conn, status: 200, body: (format: { text: "hello {}", with: [r.path] }).value }],
            _          => [],
        },
    };
}
    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|Out::Reply { to, status, body }| {
                let to = match to {
                    Id::Client => "client".to_string(),
                    Id::Host(n) => format!("host {n}"),
                    other => format!("{other:?}"),
                };
                format!("Reply: {{ to: {to}, status: {status}, body: {body:?} }}")
            })
            .collect()
    }

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let http = || To::Topic("http".into());
        let script = [
            (
                In::Request { to: http(), conn: Id::Client, method: "GET".into(), path: "/x".into() },
                "Request: { to: \"http\", conn: client.id, method: \"GET\", path: \"/x\" }",
            ),
            (In::Reply { to: http(), status: 1, body: "b".into() }, "Reply: { to: \"http\", status: 1, body: \"b\" }"),
            (
                In::Request { to: To::Topic("ftp".into()), conn: Id::Client, method: "GET".into(), path: "/x".into() },
                "Request: { to: \"ftp\", conn: client.id, method: \"GET\", path: \"/x\" }",
            ),
        ];
        for (rust, text) in script {
            let a = texts(&app.handle(rust));
            let b = evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        let out = app.handle(In::Request { to: http(), conn: Id::Host(7), method: "GET".into(), path: "/".into() });
        assert_eq!(out, vec![Out::Reply { to: Id::Host(7), status: 200, body: "hello /".into() }]);
    }
}
