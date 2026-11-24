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

#[path = "targets/shares.rs"]
mod shares;

#[path = "targets/thermostat_ui.rs"]
mod thermostat_ui;

#[path = "targets/sets.rs"]
mod sets;

#[path = "targets/members.rs"]
mod members;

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
