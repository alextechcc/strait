//! Hand-written targets for the code `graph!` generates: what a good Rust programmer would
//! write for each program, with the same public API as the generated code and the same
//! scenarios as its tests. See `targets/README.md`.

// the public API, as generated, is more than the scenarios use
#![allow(dead_code)]

// ---- the targets

#[path = "targets/pace.rs"]
mod pace;

#[path = "targets/step_run.rs"]
mod step_run;

#[path = "targets/monitor.rs"]
mod monitor;

#[path = "targets/page.rs"]
mod page;

#[path = "targets/card.rs"]
mod card;

#[path = "targets/scale_counter.rs"]
mod scale_counter;

#[path = "targets/clamp.rs"]
mod clamp;

#[path = "targets/lists.rs"]
mod lists;

#[path = "targets/choices.rs"]
mod choices;

#[path = "targets/parser_result.rs"]
mod parser_result;

#[path = "targets/shares.rs"]
mod shares;

#[path = "targets/thermostat_ui.rs"]
mod thermostat_ui;

#[path = "targets/sets.rs"]
mod sets;

#[path = "targets/price.rs"]
mod price;
#[path = "targets/members.rs"]
mod members;

#[path = "targets/picks.rs"]
mod picks;

#[path = "targets/listed_struct.rs"]
mod listed_struct;

#[path = "targets/file_inputs.rs"]
mod file_inputs;

#[path = "targets/overlap.rs"]
mod overlap;

#[path = "targets/positions.rs"]
mod positions;

#[path = "targets/fields_by_name.rs"]
mod fields_by_name;

#[path = "targets/unique.rs"]
mod unique;

#[path = "targets/tagged.rs"]
mod tagged;

#[path = "targets/ordered_map.rs"]
mod ordered_map;

/// The generator derives `Interface` for the same types as the target does by hand.
#[test]
fn derives_match_the_generator() {
    fn derived(items: &[syn::Item], out: &mut Vec<String>) {
        for it in items {
            let (attrs, name) = match it {
                syn::Item::Struct(s) => (&s.attrs, s.ident.to_string()),
                syn::Item::Enum(e) => (&e.attrs, e.ident.to_string()),
                syn::Item::Mod(m) => {
                    if let Some((_, inner)) = &m.content {
                        derived(inner, out);
                    }
                    continue;
                }
                _ => continue,
            };
            let text = quote::quote!(#(#attrs)*).to_string();
            if text.contains("graph_ui :: Interface") {
                out.push(name);
            }
        }
    }
    let target = syn::parse_file(include_str!("targets/thermostat_ui.rs")).unwrap();
    let mut by_hand = Vec::new();
    derived(&target.items, &mut by_hand);
    let ts: proc_macro2::TokenStream = thermostat_ui::PROGRAM.parse().unwrap();
    let expansion = graph_codegen::expand(graph_codegen::Source::tokens(ts), graph_codegen::Tooling::Without);
    let (with, names) = graph_codegen::interface::with_interface(expansion);
    let generated = syn::parse2::<syn::File>(with).unwrap();
    let mut by_generator = Vec::new();
    derived(&generated.items, &mut by_generator);
    assert_eq!(by_generator, by_hand);
    assert_eq!(names, by_hand);
    assert!(by_hand.contains(&"ThermostatInputs".to_string()) && by_hand.contains(&"Mode".to_string()));
    assert!(!by_hand.contains(&"Thermostat".to_string()), "the struct that runs keeps its own fields");
}

#[path = "targets/counter.rs"]
mod counter;

// ---- the runner cells (`graph_codegen::runner`), each over its target's API

mod runners {
    pub mod plain {
        use crate::thermostat_ui as notebook;
        include!("targets/runners/plain.rs");
    }
    pub mod steps {
        use crate::monitor as notebook;
        include!("targets/runners/steps.rs");
    }
    pub mod messages {
        use crate::counter as notebook;
        include!("targets/runners/messages.rs");
    }
    pub mod plain_cells {
        use crate::monitor as notebook;
        include!("targets/runners/plain_cells.rs");
    }
    // (an extra input is only named: it must build with no warning)
    #[deny(warnings)]
    pub mod plain_extra {
        use crate::thermostat_ui as notebook;
        include!("targets/runners/plain_extra.rs");
    }
}

mod runner_cells {
    use graph_codegen::runner::{self, Facts, Fit, Kind};
    use graph_ui::{Interface, Json, Runner};

    fn runs(target: &str) -> Vec<runner::Runs> {
        runner::runs_of(&syn::parse_file(target).unwrap())
    }

    fn same(generated: Result<String, String>, target: &str) {
        let generated = generated.unwrap();
        let target = runner::laid_out(target).unwrap();
        assert!(generated == target, "generated:\n{generated}\ntarget:\n{target}");
    }

    #[test]
    fn the_plain_cell_matches_its_target() {
        let r = runs(include_str!("targets/thermostat_ui.rs"));
        same(runner::cell(None, &r, &Facts::default(), &[], ""), include_str!("targets/runners/plain.rs"));
    }

    /// An input no exported struct takes is a parameter all the same, named once with
    /// nothing around it (`let _ = (&users);` would warn of its parentheses).
    #[test]
    fn the_plain_cell_with_an_extra_input_matches_its_target() {
        let r = runs(include_str!("targets/thermostat_ui.rs"));
        let users = runner::Extra { name: "users".into(), ty: "graph_ui::Written".into() };
        same(runner::cell(None, &r, &Facts::default(), &[users.clone()], ""), include_str!("targets/runners/plain_extra.rs"));
        // two are named as a tuple, which has its parentheses
        let ids = runner::Extra { name: "ids".into(), ty: "graph_ui::Written".into() };
        let two = runner::cell(None, &r, &Facts::default(), &[users, ids], "").unwrap();
        assert!(two.contains("let _ = (&users, &ids);"), "{two}");
    }

    /// Over a struct with cells, the plain cell says what each run worked out.
    #[test]
    fn the_plain_cell_with_cells_matches_its_target() {
        let r = runs(include_str!("targets/monitor.rs"));
        assert_eq!(r[0].cells, ["sensor", "smooth", "events"]);
        same(runner::cell(None, &r, &Facts::default(), &[], ""), include_str!("targets/runners/plain_cells.rs"));
    }

    #[test]
    fn the_steps_cell_matches_its_target() {
        let r = runs(include_str!("targets/monitor.rs"));
        let facts = Facts { kept: vec![("monitor".into(), vec!["alarm".into(), "avg".into(), "last".into()])], updates: vec![] };
        same(runner::cell(Some(Kind::Steps), &r, &facts, &[], ""), include_str!("targets/runners/steps.rs"));
        assert_eq!(runner::auto(&runner::kinds(&r, &facts)), Some(Kind::Steps));
    }

    #[test]
    fn the_messages_cell_matches_its_target() {
        let r = runs(include_str!("targets/counter.rs"));
        let facts = Facts { kept: vec![], updates: vec!["step".into()] };
        same(runner::cell(Some(Kind::Messages), &r, &facts, &[], ""), include_str!("targets/runners/messages.rs"));
        assert_eq!(runner::auto(&runner::kinds(&r, &facts)), Some(Kind::Messages));
    }

    /// The kinds are read from what the compiler says: `acc` keeps `total` (its `next`
    /// names it), and the counter's `step` is in the prelude's `run.update`; `thermostat` is
    /// neither.
    #[test]
    fn the_facts_come_from_the_compiler() {
        let files = graph_compiler::book::include::Files::Refused;
        let r = runs(include_str!("targets/thermostat_ui.rs"));
        let f = runner::facts(crate::thermostat_ui::PROGRAM, files, &r);
        assert_eq!(f.kept, vec![("acc".to_string(), vec!["total".to_string()])]);
        assert!(f.updates.is_empty(), "{f:?}");
        let k = runner::kinds(&r, &f);
        assert_eq!(runner::auto(&k), Some(Kind::Steps));
        assert!(matches!(&k.iter().find(|(k, _)| *k == Kind::Messages).unwrap().1, Fit::No(_)));
        let r = runs(include_str!("targets/counter.rs"));
        let f = runner::facts(crate::counter::PROGRAM, files, &r);
        assert_eq!(f.updates, vec!["step".to_string()]);
        assert!(f.kept.is_empty());
    }

    /// The runners built over the targets run: a step keeps the monitor, a message keeps the
    /// model, and the plain cell keeps each struct, giving it each run's inputs at once.
    #[test]
    fn the_runner_cells_run() {
        use crate::runners::{messages, plain, steps};
        let mut app = messages::App::default();
        let m = |msg: &str| Json::parse(&format!(r#"{{"message":"{msg}","was":5}}"#)).unwrap();
        assert_eq!(app.run_json(&m("Inc")).unwrap().to_string(), r#"{"Ok":{"step":{"now":6}}}"#);
        assert_eq!(app.run_json(&m("Inc")).unwrap().to_string(), r#"{"Ok":{"step":{"now":7}}}"#);
        // the state is the model alone: the struct kept beside it is not shown
        assert_eq!(app.state_json().unwrap().to_string(), r#"{"model":{"some":7}}"#);
        app.restore_json(&Json::parse(r#"{"model":{"some":998}}"#).unwrap()).unwrap();
        assert_eq!(app.run_json(&m("Inc")).unwrap().to_string(), r#"{"Ok":{"step":{"now":999}}}"#);
        assert_eq!(app.run_json(&m("Reset")).unwrap().to_string(), r#"{"Ok":{"step":{"now":0}}}"#);
        // (a struct with no cell: nothing to say of what a run worked out)
        assert_eq!(app.ran_json(), None);

        let mut app = steps::App::default();
        let s = Json::parse(r#"{"alarm":false,"avg":0,"last":0,"samples":[3000]}"#).unwrap();
        let first = app.run_json(&s).unwrap();
        assert_eq!(app.ran_json().unwrap().to_string(), r#"{"monitor":["sensor","smooth","events"]}"#);
        let second = app.run_json(&s).unwrap();
        let rate = |o: &Json| o.get("Ok").and_then(|o| o.get("monitor")).and_then(|o| o.get("rate")).cloned().unwrap();
        assert_ne!(rate(&first), Json::Num("0".into()));
        assert_eq!(rate(&second), Json::Num("0".into()), "the kept `last` carried over: {second}");
        // the step moved `avg` on (the window is the same): the smoothing and the events are
        // worked out again, the reading of the window is not
        assert_eq!(app.ran_json().unwrap().to_string(), r#"{"monitor":["smooth","events"]}"#);

        let mut app = plain::App::default();
        let i = Json::parse(r#"{"target":21,"celsius":20,"mode":"Heat","total":1,"clicks":[1,2],"step":3}"#).unwrap();
        let a = app.run_json(&i).unwrap();
        assert_eq!(app.run_json(&i).unwrap(), a);
        assert_eq!(a.to_string(), r#"{"Ok":{"thermostat":{"error":1,"fahrenheit":68,"on":true},"acc":{"total":7,"big":true,"grown":7}}}"#);
        let i = Json::parse(r#"{"target":21,"celsius":22,"mode":"Cool","total":1,"clicks":[],"step":3}"#).unwrap();
        assert_eq!(
            app.run_json(&i).unwrap().to_string(),
            r#"{"Ok":{"thermostat":{"error":-1,"fahrenheit":71.6,"on":true},"acc":{"total":1,"big":false,"grown":1}}}"#
        );
    }

    /// The plain cell over the monitor: the same inputs again work nothing out; a new input
    /// works out again only the cells that read it.
    #[test]
    fn a_run_works_out_only_what_its_changed_inputs_reach() {
        use crate::runners::plain_cells::App;
        let mut app = App::default();
        let run = |app: &mut App, avg: f64, last: f64, samples: &str| {
            let i = Json::parse(&format!(r#"{{"alarm":false,"avg":{avg},"last":{last},"samples":{samples}}}"#)).unwrap();
            let out = app.run_json(&i).unwrap();
            (out, app.ran_json().unwrap().to_string())
        };
        let (first, ran) = run(&mut app, 50.0, 50.0, "[2110,2114]");
        assert_eq!(ran, r#"{"monitor":["sensor","smooth","events"]}"#);
        // the same inputs: the same outputs, nothing worked out
        let (again, ran) = run(&mut app, 50.0, 50.0, "[2110,2114]");
        assert_eq!((again, ran.as_str()), (first.clone(), r#"{"monitor":[]}"#));
        // `last` is read only by `rate`, which has no cell
        let (out, ran) = run(&mut app, 50.0, 40.0, "[2110,2114]");
        assert_eq!(ran, r#"{"monitor":[]}"#);
        assert_ne!(out, first);
        // `avg` reaches the smoothing and the events, not the reading of the window
        let (_, ran) = run(&mut app, 90.0, 40.0, "[2110,2114]");
        assert_eq!(ran, r#"{"monitor":["smooth","events"]}"#);
        // a new window reaches every cell
        let (_, ran) = run(&mut app, 90.0, 40.0, "[3000]");
        assert_eq!(ran, r#"{"monitor":["sensor","smooth","events"]}"#);
        // and the outputs are those of a struct made anew for the inputs
        let fresh = crate::monitor::Monitor::new(crate::monitor::MonitorInputs {
            alarm: false,
            avg: 90.0,
            last: 40.0,
            samples: graph_std::PoolVec::from_array([3000u16]),
        });
        let (out, _) = run(&mut app, 90.0, 40.0, "[3000]");
        assert_eq!(out.get("Ok").and_then(|o| o.get("monitor")).unwrap(), &graph_ui::Interface::to_json(&fresh.to_outputs()));
    }

    /// The editor made from each input's set writes values the input's Rust type reads: its
    /// start, and each of its choices.
    #[test]
    fn the_editors_values_are_read_by_the_rust_types() {
        fn check<T: Interface>(program: &str, name: &str) {
            let p = graph_codegen::Source::text(program).evaluate().unwrap();
            let fields = p.fields_to_give(name).unwrap();
            assert!(!fields.is_empty(), "{name}");
            let mut start: Vec<(String, Json)> = Vec::new();
            let mut options: Vec<(usize, Vec<Json>)> = Vec::new();
            for f in &fields {
                let t = p.tree(&format!("{name}.{f}"), 1, 50).unwrap();
                let ui = runner::editor(t.shape.as_ref().unwrap_or_else(|| panic!("{name}.{f} has no editor")));
                start.push((f.clone(), runner::start_of(&ui)));
                let all = match &ui {
                    graph_ui::Ui::Enum { variants, .. } => variants.iter().map(|(l, _)| Json::Str(l.clone())).collect(),
                    graph_ui::Ui::OneOf { values, .. } => values.clone(),
                    _ => vec![],
                };
                options.push((start.len() - 1, all));
            }
            T::from_json(&Json::Obj(start.clone())).unwrap_or_else(|e| panic!("{name}: {e} in {}", Json::Obj(start.clone())));
            for (k, all) in options {
                for v in all {
                    let mut one = start.clone();
                    one[k].1 = v;
                    T::from_json(&Json::Obj(one.clone())).unwrap_or_else(|e| panic!("{name}: {e} in {}", Json::Obj(one)));
                }
            }
        }
        check::<crate::thermostat_ui::ThermostatInputs>(crate::thermostat_ui::PROGRAM, "thermostat");
        check::<crate::thermostat_ui::AccInputs>(crate::thermostat_ui::PROGRAM, "acc");
        check::<crate::counter::StepInputs>(crate::counter::PROGRAM, "step");
    }
}

#[path = "targets/typed.rs"]
mod typed;

#[path = "targets/span.rs"]
mod span;

#[path = "targets/events_counter.rs"]
mod events_counter;

#[path = "targets/events_door.rs"]
mod events_door;

#[path = "targets/events_panel.rs"]
mod events_panel;

#[path = "targets/events_form.rs"]
mod events_form;

#[path = "targets/events_viewer.rs"]
mod events_viewer;

#[path = "targets/events_todos.rs"]
mod events_todos;

#[path = "targets/events_http.rs"]
mod events_http;

#[path = "targets/events_timer.rs"]
mod events_timer;

#[path = "targets/events_filter.rs"]
mod events_filter;

#[path = "targets/events_alarm.rs"]
mod events_alarm;

#[path = "targets/events_page.rs"]
mod events_page;

#[path = "targets/order.rs"]
mod order;

#[path = "targets/port_parser.rs"]
mod port_parser;

#[path = "targets/trip.rs"]
mod trip;

#[path = "targets/events_todomvc.rs"]
mod events_todomvc;

#[path = "targets/events_board.rs"]
mod events_board;

#[path = "targets/events_watching.rs"]
mod events_watching;
