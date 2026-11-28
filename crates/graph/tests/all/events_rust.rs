//! Programs on events in the Rust `graph!` (book: State, "In Rust"): the generated `App`
//! and the evaluator's runtime (`graph_compiler::book::events::App`) are handed the same
//! events and send the same, event by event. The same scenarios run on the hand-written
//! targets (`graph-codegen/tests/targets/events_*.rs`).

// Written with the earlier pieces of the event system (`Receiver`, `Machine`, …): waits for
// these programs to move to the new design (inputs, `On`, `Series`), and for the generator to
// lower it. Built only with the feature `earlier-events`.
#![cfg(feature = "earlier-events")]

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

program! { todos {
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
}
    fn to_text(to: &To) -> String {
        match to {
            To::Todos => "todos".into(),
            To::TodosRow(n) => format!("todos.rows.at[{n}]"),
            To::Topic(t) => format!("{t:?}"),
        }
    }

    fn text(e: &In) -> String {
        match e {
            In::Add { to, title } => format!("Add: {{ to: {}, title: {title:?} }}", to_text(to)),
            In::Toggle { to } => format!("Toggle: {{ to: {} }}", to_text(to)),
            In::Delete { to } => format!("Delete: {{ to: {} }}", to_text(to)),
        }
    }

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            In::Add { to: To::Todos, title: "milk".into() },
            In::Add { to: To::Todos, title: "eggs".into() },
            In::Add { to: To::Todos, title: "tea".into() },
            In::Toggle { to: To::TodosRow(1) },
            In::Delete { to: To::TodosRow(0) },
            In::Add { to: To::Todos, title: "jam".into() },
            In::Toggle { to: To::TodosRow(3) },
            In::Toggle { to: To::TodosRow(3) },
            In::Toggle { to: To::TodosRow(0) },
            In::Add { to: To::TodosRow(2), title: "x".into() },
            In::Toggle { to: To::Todos },
            In::Delete { to: To::TodosRow(2) },
            In::Delete { to: To::TodosRow(0) },
            In::Delete { to: To::TodosRow(2) },
            In::Add { to: To::Topic("all".into()), title: "y".into() },
        ];
        for rust in script {
            let t = text(&rust);
            assert!(app.handle(rust).is_empty());
            assert!(ev.handle(&t).unwrap_or_else(|e| panic!("{t}: {e}")).is_empty());
            // `todos.shown`, worked out from the rows as the program says
            let shown: Vec<String> = app.todos_rows.iter().filter(|r| !r.deleted).map(|r| format!("{:?}", r.title)).collect();
            assert_eq!(format!("[{}]", shown.join(", ")), ev.show("todos.shown").unwrap(), "{t}");
            assert_eq!(app.todos_rows.len().to_string(), ev.show("todos.rows.values.len").unwrap(), "{t}");
            for (n, row) in app.todos_rows.iter().enumerate() {
                assert_eq!(row.done.to_string(), ev.show(&format!("todos.rows.at[{n}].done")).unwrap(), "{t}: row {n}");
                assert_eq!(row.deleted.to_string(), ev.show(&format!("todos.rows.at[{n}].deleted")).unwrap(), "{t}: row {n}");
                assert_eq!(format!("{:?}", row.title), ev.show(&format!("todos.rows.values[{n}].title")).unwrap(), "{t}: row {n}");
            }
        }
        assert_eq!(app.todos_rows.len(), 4);
        // a key with no row: nobody hears it (the evaluator cannot write such an address)
        assert!(app.handle(In::Toggle { to: To::TodosRow(9) }).is_empty());
    }
}

// ---- events that answer events: a run-time queue, in the log's order, with the limit

program! { order {
    Go: { id }; Ping: { id }; Pong: { id }; Note: { id };
    starter: Receiver: Sender: { id, events_out: match events_in[-1] { _: Go => [Ping: { to: echo }, Note: { to: rec }], _ => [] } };
    echo: Receiver: Sender: { id, events_out: match events_in[-1] { _: Ping => [Pong: { to: rec }], _ => [] } };
    rec: Receiver: { id, lines: [e.id for e in events_in] };
}
    fn lines(app: &App) -> String {
        let kinds: Vec<String> = app.rec_lines.iter().map(|k| format!("{k:?}")).collect();
        format!("[{}]", kinds.join(", "))
    }

    /// `Note` was sent after `Ping`, so `rec` hears it before `Ping`'s answer `Pong`: all the
    /// answers to one event come before any answer to those answers. Every answer is known
    /// when compiling and none leads back to its sender, so the log's order is worked out
    /// when compiling: no run-time queue, and `handle` cannot fail.
    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        for (rust, text) in [
            (In::Go { to: To::Starter }, "Go: { to: starter }"),
            (In::Ping { to: To::Rec }, "Ping: { to: rec }"),
            (In::Go { to: To::Starter }, "Go: { to: starter }"),
        ] {
            assert!(app.handle(rust).is_empty());
            assert!(ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")).is_empty());
            assert_eq!(lines(&app), ev.show("rec.lines").unwrap(), "{text}");
        }
        assert_eq!(lines(&app), "[Note, Pong, Ping, Note, Pong]");
    }
}

program! { rally {
    Ball: { id, n: Int };
    left: Receiver: Sender: { id, events_out: match events_in[-1] { b: Ball => match b.n > 0 { true => [Ball: { to: right, n: b.n - 1 }], false => [] }, _ => [] } };
    right: Receiver: Sender: { id, events_out: match events_in[-1] { b: Ball => match b.n > 0 { true => [Ball: { to: left, n: b.n - 1 }], false => [] }, _ => [] } };
    hits: Receiver: { listens_to: [left, right], count: events_in.len };
}
    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        /// Two things that answer each other: each event to one is answered while `n` lasts; past
        /// the limit for one handed-in event, `handle` stops with an error naming it, as the
        /// evaluator does.
        #[test]
        #[ignore = "slow: the full tier"]
        fn the_app_and_the_evaluator_agree() {
            let (mut ev, _) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
            let (mut app, _) = App::new();
            assert!(app.handle(In::Ball { to: To::Left, n: 3 }).unwrap().is_empty());
            assert!(ev.handle("Ball: { to: left, n: 3 }").unwrap().is_empty());
            assert_eq!(app.hits_count.to_string(), ev.show("hits.count").unwrap());
            assert_eq!(app.hits_count, 4);
            // a limit of its own: a run of 6 events fits 6, not 5
            app.set_limit(6);
            ev.set_limit(6);
            assert!(app.handle(In::Ball { to: To::Left, n: 5 }).is_ok());
            assert!(ev.handle("Ball: { to: left, n: 5 }").is_ok());
            assert_eq!(app.hits_count.to_string(), ev.show("hits.count").unwrap());
            app.set_limit(5);
            ev.set_limit(5);
            assert!(app.handle(In::Ball { to: To::Left, n: 5 }).is_err());
            assert!(ev.handle("Ball: { to: left, n: 5 }").is_err());
            // (after a cascade stops, what was left of it is in the evaluator's log, unhandled,
            // and dropped by the app: the two are compared afresh)
            let (mut ev, _) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
            let (mut app, _) = App::new();
            // the evaluator's limit and the app's are the same
            let stop = app.handle(In::Ball { to: To::Right, n: 1000 }).unwrap_err();
            let e = ev.handle("Ball: { to: right, n: 1000 }").unwrap_err();
            assert_eq!(e.code, "E-EVENTS-LIMIT");
            assert_eq!(stop.limit, graph_runtime::EVENT_LIMIT);
            assert_eq!(stop.event, "Ball { to: Right, n: 1000 }");
        }
    }
}

program! { mirror {
    Increment: { id }; Changed: { id, old: Int | None, new: Int }; Show: { id, n: Int };
    display: Entity: { id };
    a: Receiver: { id, count: events_in.len };
    b: Receiver: { id, count: events_in.len };
    mirror: Receiver: Sender: { id, watch: Watch: { value: a.count, on_change: Changed }, events_out: match events_in[-1] { c: Changed => [Increment: { to: b }], _ => [] } };
    shower: Receiver: Sender: { id, watch: Watch: { value: b.count, on_change: Changed }, events_out: match events_in[-1] { c: Changed => [Show: { to: display, n: c.new }], _ => [] } };
}
    fn texts(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Show { n }| format!("Show: {{ to: display, n: {n} }}")).collect()
    }

    /// A watch whose event changes another watched value: the watches look again until
    /// nothing changes, in place (no watch's event leads back to itself, so the looking
    /// ends: `handle` cannot fail).
    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        assert_eq!(texts(&start), vec!["Show: { to: display, n: 0 }", "Show: { to: display, n: 1 }"]);
        for (rust, text) in [
            (In::Increment { to: To::A }, "Increment: { to: a }"),
            (In::Increment { to: To::B }, "Increment: { to: b }"),
            (In::Show { to: To::A, n: 1 }, "Show: { to: a, n: 1 }"),
        ] {
            let a = texts(&app.handle(rust));
            let b = evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
            assert_eq!(app.b_count.to_string(), ev.show("b.count").unwrap(), "{text}");
        }
    }
}

// ---- whole numbers are exact: Rust's arithmetic where the operands' ranges say the result
// is an `Int64`, else a checked one that refuses (the evaluator's number has no `Int64`)

program! { arithmetic {
    Add: { id, a: Int, b: Int }; Count: { id, n: Int }; Sum: { id, total: Int };
    display: Entity: { id };
    adder: Receiver: Sender: { id, events_out: match events_in[-1] {
        x: Add => [Sum: { to: display, total: x.a + x.b }],
        c: Count => match c.n > 0 { true => [Sum: { to: display, total: c.n - 1 }], false => [] },
        _ => [],
    } };
}
    fn texts(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Sum { total }| format!("Sum: {{ to: display, total: {total} }}")).collect()
    }

    #[test]
    fn a_sum_past_int64_is_refused_where_the_evaluator_has_no_int64() {
        let (mut ev, _) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, _) = App::new();
        for (rust, text) in [
            (In::Add { to: To::Adder, a: 1, b: 2 }, "Add: { to: adder, a: 1, b: 2 }"),
            (In::Add { to: To::Adder, a: i64::MIN, b: i64::MAX }, "Add: { to: adder, a: -9223372036854775808, b: 9223372036854775807 }"),
            // `n > 0` chose the arm: `n - 1` is an `Int64`, Rust's own subtraction
            (In::Count { to: To::Adder, n: i64::MAX }, "Count: { to: adder, n: 9223372036854775807 }"),
            (In::Count { to: To::Adder, n: i64::MIN }, "Count: { to: adder, n: -9223372036854775808 }"),
        ] {
            let a = texts(&app.handle(rust).unwrap_or_else(|e| panic!("{text}: {e}")));
            let b = evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        // past `Int64`: the evaluator's sum is exact, which no `i64` holds, so Rust refuses
        let sent = evaluated(&ev.handle("Add: { to: adder, a: 9223372036854775807, b: 1 }").unwrap());
        assert_eq!(sent, vec!["Sum: { to: display, total: 9223372036854775808 }"]);
        let refused = app.handle(In::Add { to: To::Adder, a: i64::MAX, b: 1 }).unwrap_err();
        assert_eq!((refused.set, refused.inputs), ("adder", "events_out"));
        // and it goes on with the next event
        assert_eq!(texts(&app.handle(In::Add { to: To::Adder, a: 2, b: 2 }).unwrap()), vec!["Sum: { to: display, total: 4 }"]);
    }
}

// ---- a list of a set the program gives no store: a pool of as many as the set holds at most

program! { pool {
    Window: [UInt16; <= 4];
    Samples: { id, counts: Window }; Seen: { id, n: Int };
    display: Entity: { id };
    seen: Receiver: Sender: { listens_to: ["adc"], events_out: match events_in[-1] {
        s: Samples => [Seen: { to: display, n: s.counts.len }],
        _ => [],
    } };
}
    #[test]
    fn the_window_is_a_pool_of_four() {
        use graph::graph_std::ListStore;
        let _: graph::graph_std::PoolVec<u16, 4> = Window::from_members([1, 2, 3].into_iter());
        assert_eq!(WINDOW_LEN, 4);
        let (mut ev, _) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, _) = App::new();
        let counts = Window::from_members([7u16, 8, 9].into_iter());
        let a: Vec<String> = app.handle(In::Samples { to: To::Topic("adc".into()), counts }).iter().map(|Out::Seen { n }| format!("Seen: {{ to: display, n: {n} }}")).collect();
        let b = evaluated(&ev.handle("Samples: { to: \"adc\", counts: [7, 8, 9] }").unwrap());
        assert_eq!(a, b);
    }
}

// ---- a machine whose state is a list (TodoMVC's model, `targets/events_todomvc.rs`)

program! { todomvc {
    Todo:   { number: Int32, title: Str, done: Bool };
    Filter: in ["all", "active", "completed"];
    Nobody: id;

    NewTodo:        { id, value: Str };
    Toggle:         { id, which: Int32 };
    ToggleAll:      { id };
    StartEdit:      { id, which: Int32 };
    SaveEdit:       { id, which: Int32, value: Str };
    EditKey:        { id, which: Int32, value: Str };
    Destroy:        { id, which: Int32 };
    ShowOnly:       { id, filter: Filter };
    ClearCompleted: { id };
    SwitchTheme:    { id };

    TodoMvc: Machine: {
        on: [NewTodo, Toggle, ToggleAll, SaveEdit, Destroy, ClearCompleted],
        { todos: [Todo; _] }: match event {
            Init => { todos: [] },
            typed: NewTodo => match typed.value.trim {
                "" => before,
                words => { todos: [
                    ..before.todos,
                    { number: steps.len - 1, title: words, done: false },
                ] },
            },
            tick: Toggle => { todos: [
                match one.number == tick.which {
                    true  => { ..one, done: not one.done },
                    false => one,
                }
                for one in before.todos
            ] },
            _: ToggleAll => { todos: [
                { ..one, done: before.left > 0 }
                for one in before.todos
            ] },
            save: SaveEdit => { todos: match save.value.trim {
                "" => [one for one: .number != save.which in before.todos],
                words => [
                    match one.number == save.which {
                        true  => { ..one, title: words },
                        false => one,
                    }
                    for one in before.todos
                ],
            } },
            gone: Destroy => { todos: [one for one: .number != gone.which in before.todos] },
            _: ClearCompleted => { todos: [one for one: { done: false } in before.todos] },
        },

        filter: [show.filter for show: ShowOnly in events_in][-1] ?? "all",
        edited: match [
            e
            for e: StartEdit | SaveEdit | (EditKey: { value: "Escape" }) in events_in
        ][-1] { edit: StartEdit => edit.which, _ => Nobody },
        theme: match [flip for flip: SwitchTheme in events_in].len % 2 {
            0 => "light",
            _ => "dark",
        },

        left:      [1 for { done: false } in todos].len,
        completed: todos.len - left,
        shown: match filter {
            "active"    => [one for one: { done: false } in todos],
            "completed" => [one for one: { done: true } in todos],
            _           => todos,
        },
    };
    todomvc: TodoMvc: Receiver: { id };
}
    fn todos(ts: &[Todo]) -> String {
        let shown: Vec<String> = ts.iter().map(|t| format!("{{ done: {}, number: {}, title: {:?} }}", t.done, t.number, t.title)).collect();
        format!("[{}]", shown.join(", "))
    }

    fn to_text(to: &To) -> String {
        match to {
            To::Todomvc => "todomvc".into(),
            To::Topic(t) => format!("{t:?}"),
        }
    }

    fn text(e: &In) -> String {
        match e {
            In::NewTodo { to, value } => format!("NewTodo: {{ to: {}, value: {value:?} }}", to_text(to)),
            In::Toggle { to, which } => format!("Toggle: {{ to: {}, which: {which} }}", to_text(to)),
            In::ToggleAll { to } => format!("ToggleAll: {{ to: {} }}", to_text(to)),
            In::StartEdit { to, which } => format!("StartEdit: {{ to: {}, which: {which} }}", to_text(to)),
            In::SaveEdit { to, which, value } => format!("SaveEdit: {{ to: {}, which: {which}, value: {value:?} }}", to_text(to)),
            In::EditKey { to, which, value } => format!("EditKey: {{ to: {}, which: {which}, value: {value:?} }}", to_text(to)),
            In::Destroy { to, which } => format!("Destroy: {{ to: {}, which: {which} }}", to_text(to)),
            In::ShowOnly { to, filter } => format!("ShowOnly: {{ to: {}, filter: {:?} }}", to_text(to), filter.as_str()),
            In::ClearCompleted { to } => format!("ClearCompleted: {{ to: {} }}", to_text(to)),
            In::SwitchTheme { to } => format!("SwitchTheme: {{ to: {} }}", to_text(to)),
        }
    }

    /// The list's state, the filter, the todo being edited and the theme, event by event,
    /// as the evaluator has them (the script of `targets/events_todomvc.rs`).
    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let t = || To::Todomvc;
        let script = [
            In::NewTodo { to: t(), value: "  Buy milk ".into() },
            In::NewTodo { to: t(), value: "Walk the dog".into() },
            In::NewTodo { to: t(), value: "   ".into() },
            In::Toggle { to: t(), which: 1 },
            In::ShowOnly { to: t(), filter: Filter::Active },
            In::StartEdit { to: t(), which: 2 },
            In::EditKey { to: t(), which: 2, value: "a".into() },
            In::SaveEdit { to: t(), which: 2, value: "Walk the cat".into() },
            In::NewTodo { to: t(), value: "Read".into() },
            In::SwitchTheme { to: t() },
            In::ToggleAll { to: t() },
            In::ShowOnly { to: t(), filter: Filter::Completed },
            In::Toggle { to: t(), which: 6 },
            In::StartEdit { to: t(), which: 6 },
            In::EditKey { to: t(), which: 6, value: "Escape".into() },
            In::ToggleAll { to: t() },
            In::ToggleAll { to: t() },
            In::Toggle { to: t(), which: 6 },
            In::ClearCompleted { to: t() },
            In::SwitchTheme { to: t() },
            In::NewTodo { to: t(), value: "Write".into() },
            In::NewTodo { to: t(), value: "Post".into() },
            In::StartEdit { to: t(), which: 14 },
            In::SaveEdit { to: t(), which: 14, value: "  ".into() },
            In::Toggle { to: t(), which: 99 },
            In::Destroy { to: t(), which: 1 },
            In::ShowOnly { to: t(), filter: Filter::All },
            In::NewTodo { to: To::Topic("all".into()), value: "nobody hears".into() },
            In::SwitchTheme { to: To::Topic("all".into()) },
        ];
        for rust in script {
            let e = text(&rust);
            assert!(app.handle(rust).unwrap_or_else(|err| panic!("{e}: {err}")).is_empty());
            assert!(ev.handle(&e).unwrap_or_else(|err| panic!("{e}: {err}")).is_empty());
            let show = |ev: &mut Evaluated, path: &str| ev.show(path).unwrap_or_else(|err| panic!("{e}: {path}: {err}"));
            assert_eq!(todos(&app.todomvc.todos), show(&mut ev, "todomvc.todos"), "{e}");
            assert_eq!(format!("{:?}", app.todomvc_filter.as_str()), show(&mut ev, "todomvc.filter"), "{e}");
            assert_eq!(app.todomvc_edited.map_or("Nobody".to_string(), |n| n.to_string()), show(&mut ev, "todomvc.edited"), "{e}");
            assert_eq!(format!("{:?}", if app.todomvc_theme { "dark" } else { "light" }), show(&mut ev, "todomvc.theme"), "{e}");
        }
        assert_eq!(todos(&app.todomvc.todos), r#"[{ done: false, number: 2, title: "Walk the cat" }, { done: false, number: 13, title: "Write" }]"#);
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
        events_out: match [before.state, state] {
            [Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
            [Open, Closed] => [StopTimer: { to: clock }],
            _              => [],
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
            (In::Tick { to: To::Garage }, "Tick: { to: garage }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Tick { to: To::Garage }, "Tick: { to: garage }"),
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
    client:  Entity: { id };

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

/// A number as the language shows it (exact numbers in lowest terms as decimals that end,
/// floats with their kind).
#[cfg(test)]
fn shown(n: &graph::graph_std::Numeric) -> String {
    use graph::graph_std::{BigInt, BigRational, Numeric};
    match n {
        Numeric::Float64(f) => format!("{f}.float"),
        Numeric::Float32(f) => format!("{f}.float32"),
        Numeric::Rational(r) => {
            if r.is_integer() {
                return r.numer().to_string();
            }
            let mut d = r.denom().clone();
            let mut digits = 0u32;
            for p in [2, 5] {
                let mut k = 0;
                while (&d % p) == BigInt::from(0) {
                    d /= p;
                    k += 1;
                }
                digits = digits.max(k);
            }
            if d != BigInt::from(1) {
                return format!("{} / {}", r.numer(), r.denom());
            }
            let scaled = (r * BigRational::from_integer(BigInt::from(10).pow(digits))).to_integer();
            let s = format!("{:0>w$}", scaled.magnitude(), w = digits as usize + 1);
            let (int, frac) = s.split_at(s.len() - digits as usize);
            let sign = if scaled < BigInt::from(0) { "-" } else { "" };
            format!("{sign}{int}.{}", frac.trim_end_matches('0'))
        }
    }
}

program! { filter {
    Reading: { id, value: Numeric };
    ExpFilter: Machine: {
        on:        [Reading],
        smoothing: Numeric,
        initial:   Numeric,
        { value: Numeric }: match event {
            Init       => { value: initial },
            r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
        },
    };
    room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20 };
}
    use graph::graph_std::Numeric;

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        assert_eq!(crate::events_rust::shown(&app.room), ev.show("room.value").unwrap());
        let sensor = || To::Topic("sensor".into());
        let script = [
            (In::Reading { to: sensor(), value: Numeric::ratio(30, 1) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: sensor(), value: Numeric::ratio(30, 1) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: To::Topic("attic".into()), value: Numeric::ratio(5, 1) }, "Reading: { to: \"attic\", value: 5 }"),
            (In::Reading { to: sensor(), value: Numeric::ratio(-7, 4) }, "Reading: { to: \"sensor\", value: -1.75 }"),
            (In::Reading { to: sensor(), value: Numeric::Float64(1.5) }, "Reading: { to: \"sensor\", value: 1.5.float }"),
            (In::Reading { to: sensor(), value: Numeric::ratio(30, 1) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: sensor(), value: Numeric::Float32(2.5) }, "Reading: { to: \"sensor\", value: (2.5.float).float32 }"),
            (In::Reading { to: To::Topic("attic".into()), value: Numeric::ratio(2, 1) }, "Reading: { to: \"attic\", value: 2 }"),
        ];
        for (rust, text) in script {
            match (app.handle(rust), ev.handle(text)) {
                (Ok(a), Ok(b)) => {
                    assert!(a.is_empty() && b.is_empty(), "{text}");
                    assert_eq!(crate::events_rust::shown(&app.room), ev.show("room.value").unwrap(), "{text}");
                }
                (Err(r), Err(e)) => {
                    assert_eq!(e.code, "E-NEVER", "{text}: {e}");
                    assert_eq!(r, ROOM_VALUE_NONE);
                }
                (a, b) => panic!("{text}: the app gives {a:?}, the evaluator {b:?}"),
            }
        }
    }

    #[test]
    fn a_step_is_the_definitions_match() {
        // (it steps on one kind: that kind's field, lent)
        let one = Numeric::ratio(1, 1);
        let v = exp_filter_step(exp_filter_step(Numeric::ratio(0, 1), &one).unwrap(), &one).unwrap();
        assert_eq!(crate::events_rust::shown(&v), "0.96");
    }
}

program! { alarm {
    Reading: { id, value: Numeric };
    ExpFilter: Machine: {
        on:        [Reading],
        smoothing: Numeric,
        initial:   Numeric,
        { value: Numeric }: match event {
            Init       => { value: initial },
            r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
        },
    };
    room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0, initial: 20 };

    TooHot: { id }; Cooled: { id };
    pager: Entity: { id };

    hot_alert: When: { id, condition: room.value > 30,  send: TooHot: { to: pager } };
    cooled:    When: { id, condition: room.value <= 30, send: Cooled: { to: pager } };
}
    use graph::graph_std::Numeric;

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|o| match o {
                Out::TooHot => "TooHot: { to: pager }".to_string(),
                Out::Cooled => "Cooled: { to: pager }".to_string(),
            })
            .collect()
    }

    #[test]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        let sensor = || To::Topic("sensor".into());
        let exact = |n: i64| Numeric::ratio(n, 1);
        let script = [
            (In::Reading { to: sensor(), value: exact(25) }, "Reading: { to: \"sensor\", value: 25 }"),
            (In::Reading { to: sensor(), value: exact(35) }, "Reading: { to: \"sensor\", value: 35 }"),
            (In::Reading { to: sensor(), value: exact(36) }, "Reading: { to: \"sensor\", value: 36 }"),
            (In::TooHot { to: To::HotAlert }, "TooHot: { to: hot_alert }"),
            (In::Reading { to: sensor(), value: exact(30) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: To::Topic("attic".into()), value: exact(99) }, "Reading: { to: \"attic\", value: 99 }"),
            (In::Reading { to: sensor(), value: Numeric::Float64(30.5) }, "Reading: { to: \"sensor\", value: 30.5.float }"),
            (In::Cooled { to: To::Cooled }, "Cooled: { to: cooled }"),
            (In::Reading { to: sensor(), value: Numeric::Float64(f64::NAN) }, "Reading: { to: \"sensor\", value: 0.float / 0.float }"),
            (In::Reading { to: sensor(), value: Numeric::Float32(12.0) }, "Reading: { to: \"sensor\", value: 12.float32 }"),
            (In::Reading { to: sensor(), value: exact(40) }, "Reading: { to: \"sensor\", value: 40 }"),
        ];
        for (rust, text) in script {
            match (app.handle(rust), ev.handle(text)) {
                (Ok(a), Ok(b)) => {
                    assert_eq!(texts(&a), evaluated(&b), "{text}");
                    for (o, s) in a.iter().zip(&b) {
                        let name = match o.from() {
                            To::HotAlert => "hot_alert",
                            To::Cooled => "cooled",
                            To::Topic(_) => unreachable!(),
                        };
                        assert_eq!(s.from.as_ref().and_then(|f| f.id_name()).as_deref(), Some(name), "{text}");
                    }
                }
                (Err(r), Err(e)) => {
                    assert_eq!(e.code, "E-NEVER", "{text}: {e}");
                    assert_eq!(r, ROOM_VALUE_NONE);
                }
                (a, b) => panic!("{text}: the app gives {a:?}, the evaluator {b:?}"),
            }
        }
    }
}

program! { acc {
    scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
    export scale;

    Add: { id, step: Int32 };
    Total: { id, total: Int64, big: Bool };
    display: Entity: { id };
    Acc: Machine: Sender: {
        on: [Add],
        { total: Int64 }: match event {
            Init   => { total: 0 },
            a: Add => { total: match before.total + a.step { t: Int64 => t, _ => 0 } },
        },
        big:        total > 5,
        events_out: [Total: { to: display, total, big }],
    };
    acc: Acc: Receiver: { id };
}
    fn texts(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Total { total, big }| format!("Total: {{ to: display, total: {total}, big: {big} }}")).collect()
    }

    /// The total is exact: past `Int64` it is 0, as the `match` says, from `checked_add`.
    #[test]
    fn the_app_and_the_evaluator_send_the_same() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        let script = [
            (In::Add { to: To::Acc, step: 2 }, "Add: { to: acc, step: 2 }".to_string()),
            (In::Add { to: To::Acc, step: 4 }, "Add: { to: acc, step: 4 }".to_string()),
            (In::Add { to: To::Acc, step: -7 }, "Add: { to: acc, step: -7 }".to_string()),
            (In::Add { to: To::Topic("acc".into()), step: 9 }, "Add: { to: \"acc\", step: 9 }".to_string()),
            (In::Add { to: To::Acc, step: i32::MAX }, format!("Add: {{ to: acc, step: {} }}", i32::MAX)),
        ];
        for (rust, text) in script {
            let a = texts(&app.handle(rust));
            let b = evaluated(&ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        // past `Int64`: 0
        for _ in 0..3 {
            app.acc = i64::MAX - 1;
            assert_eq!(texts(&app.handle(In::Add { to: To::Acc, step: 5 })), vec!["Total: { to: display, total: 0, big: false }"]);
        }
    }

    /// `scale` is a plain struct beside the app.
    #[test]
    fn scale_gives_what_its_inputs_say() {
        let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
        assert_eq!((g.double(), g.triple()), (2.0, 3.0));
        g.set_a(4.0);
        assert_eq!(g.to_outputs(), ScaleOutputs { double: 8.0, triple: 3.0 });
    }
}
