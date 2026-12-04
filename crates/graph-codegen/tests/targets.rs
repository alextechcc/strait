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

#[path = "targets/events_monitor.rs"]
mod events_monitor;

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

#[path = "targets/parallel.rs"]
mod parallel;

#[path = "targets/answers.rs"]
mod answers;
#[path = "targets/answers_itself.rs"]
mod answers_itself;

#[path = "targets/rule_answers.rs"]
mod rule_answers;
#[path = "targets/rule_folds.rs"]
mod rule_folds;
#[path = "targets/rule_list_folds.rs"]
mod rule_list_folds;

#[path = "targets/rule_list_window.rs"]
mod rule_list_window;

#[path = "targets/rule_list_struct.rs"]
mod rule_list_struct;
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

#[path = "targets/slices.rs"]
mod slices;

#[path = "targets/reversed.rs"]
mod reversed;

#[path = "targets/list_fields.rs"]
mod list_fields;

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
    pub mod events {
        use crate::events_monitor as notebook;
        include!("targets/runners/events.rs");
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

    /// An input no struct Rust sees takes is a parameter all the same, named once with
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

    /// A program on events fits Events, read from its expansion: it has an `App`.
    #[test]
    fn the_events_cell_matches_its_target() {
        let file = syn::parse_file(include_str!("targets/events_monitor.rs")).unwrap();
        let facts = runner::facts(&file);
        assert_eq!(facts.app, Some(runner::AppRun { refuses: false }));
        let r = runner::runs_of(&file);
        assert!(r.is_empty());
        same(runner::cell(Some(Kind::Events), &r, &facts, &[], ""), include_str!("targets/runners/events.rs"));
        assert_eq!(runner::auto(&runner::kinds(&r, &facts)), Some(Kind::Events));
        // a program with no `App` fits no kind
        let plain = syn::parse_file(include_str!("targets/thermostat_ui.rs")).unwrap();
        let k = runner::kinds(&runner::runs_of(&plain), &runner::facts(&plain));
        assert!(matches!(&k[0], (Kind::Events, Fit::No(_))));
        assert_eq!(runner::auto(&k), None);
    }

    /// The runners built over the targets run: the events cell keeps the program and hands it
    /// each event, the plain cell keeps each struct, giving it each run's inputs at once.
    #[test]
    fn the_runner_cells_run() {
        use crate::runners::{events, plain};
        let mut app = events::App::default();
        let e = |counts: &str| Json::parse(&format!(r#"{{"event":{{"Adc":{{"counts":{counts}}}}}}}"#)).unwrap();
        let first = app.run_json(&e("[2110,2114,2109]")).unwrap().to_string();
        assert!(first.starts_with(r#"{"Ok":[{"Measured":{"pressure":49.82"#), "{first}");
        // the program is kept: the smoothing goes on from where it was, and crosses the limit
        let sent: String = (0..6).map(|_| app.run_json(&e("[4095]")).unwrap().to_string()).collect();
        assert_eq!(sent.matches(r#""Log":{"level":"warn""#).count(), 1, "{sent}");
        assert_eq!(app.ran_json(), None);

        let mut app = plain::App::default();
        let i = Json::parse(r#"{"target":21,"celsius":20,"mode":"Heat","total":1,"clicks":[1,2],"step":3}"#).unwrap();
        let a = app.run_json(&i).unwrap();
        assert_eq!(app.run_json(&i).unwrap(), a);
        assert!(a.to_string().starts_with(r#"{"Ok":{"thermostat":{"error":1,"fahrenheit":68,"on":true}"#), "{a}");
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

#[path = "targets/events_panel.rs"]
mod events_panel;

#[path = "targets/events_todos.rs"]
mod events_todos;

#[path = "targets/events_page.rs"]
mod events_page;

#[path = "targets/order.rs"]
mod order;

#[path = "targets/port_parser.rs"]
mod port_parser;

#[path = "targets/trip.rs"]
mod trip;


// ---- the event targets of the design as rewritten on 2026-11-27 (inputs, topics, `EventMapping`,
// `EventOnChange`, the keep policy): `targets/events/`, README "Targets for the new
// design". They replace the `events_*` targets above that are marked so there.

#[path = "targets/events/counter.rs"]
mod ev_counter;

#[path = "targets/events/panel.rs"]
mod ev_panel;

#[path = "targets/events/log.rs"]
mod ev_log;

#[path = "targets/events/log_all.rs"]
mod ev_log_all;

#[path = "targets/events/door.rs"]
mod ev_door;

#[path = "targets/events/filter.rs"]
mod ev_filter;

#[path = "targets/events/form.rs"]
mod ev_form;

#[path = "targets/events/viewer.rs"]
mod ev_viewer;

#[path = "targets/events/todos.rs"]
mod ev_todos;

#[path = "targets/events/http.rs"]
mod ev_http;

#[path = "targets/events/timer.rs"]
mod ev_timer;

#[path = "targets/events/search.rs"]
mod ev_search;

#[path = "targets/events/alarm.rs"]
mod ev_alarm;

#[path = "targets/events/router.rs"]
mod ev_router;

#[path = "targets/events/page.rs"]
mod ev_page;

#[path = "targets/events/knob.rs"]
mod ev_knob;

#[path = "targets/events/elements.rs"]
mod ev_elements;

#[path = "targets/events/readout.rs"]
mod ev_readout;

#[path = "targets/events/rally.rs"]
mod ev_rally;

#[path = "targets/events/board.rs"]
mod ev_board;

#[path = "targets/events/nested.rs"]
mod ev_nested;

#[path = "targets/events/watching.rs"]
mod ev_watching;

#[path = "targets/events/todomvc.rs"]
mod ev_todomvc;

#[path = "targets/events/order.rs"]
mod ev_order;

#[path = "targets/events/mirror.rs"]
mod ev_mirror;

#[path = "targets/events/lines.rs"]
mod ev_lines;

#[path = "targets/events/text.rs"]
mod ev_text;
