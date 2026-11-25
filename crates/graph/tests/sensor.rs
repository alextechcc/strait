//! The sensor pipeline example (`examples/sensor/sensor.graph`): its run, what does not
//! build, and that everything known when compiling is folded.

use graph::graph_std::{ListStore, ListView, PoolVec};

mod sensor {
    graph::graph! {
        include "examples/sensor/sensor.graph";
    }
}

use sensor::*;

fn window(xs: &[u16]) -> PoolVec<u16, 8> {
    PoolVec::from_members(xs.iter().copied())
}

/// The pressure the program gives for a mean count, worked out here by hand: calibration of
/// channel 0, the converter, and the sensor.
fn by_hand(mean: f64) -> f64 {
    let volts = (mean - 12.0) * (1.0021 * 3.3 / 4096.0);
    (volts - 0.2) / 0.03
}

#[test]
fn the_pressure_follows_the_counts() {
    let s = Monitor::new(MonitorInputs {
        samples: window(&[2730, 2734, 2729]),
        avg: 50.0,
        last: 50.0,
        alarm: false,
    });
    let mean = (2730.0 + 2734.0 + 2729.0) / 3.0;
    assert!(
        (s.p() - by_hand(mean)).abs() < 1e-9,
        "{} {}",
        s.p(),
        by_hand(mean)
    );
    // smoothing: a quarter of the way from what was kept
    assert!((s.smooth() - (50.0 + (s.p() - 50.0) * 0.25)).abs() < 1e-9);
    assert!((s.rate() - (s.p() - 50.0)).abs() < 1e-9);
    assert!(s.events().view().is_empty());
}

#[test]
fn events_are_emitted_once_per_crossing() {
    let mut g = Monitor::new(MonitorInputs {
        samples: window(&[2730]),
        avg: 50.0,
        last: 50.0,
        alarm: false,
    });
    let mut log = Vec::new();
    for (i, r) in [
        &[2730u16][..],
        &[4095, 4095],
        &[4095],
        &[4095],
        &[4095],
        &[4095],
        &[1000],
        &[1000],
        &[1000],
        &[1000],
        &[1000],
    ]
    .into_iter()
    .enumerate()
    {
        if i > 0 {
            g.step();
        }
        g.set_samples(window(r));
        for e in g.events().view().iter() {
            log.push((e.level.to_string(), e.message.to_string()));
        }
    }
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0].0, "warn");
    assert!(
        log[0].1.starts_with("pressure ") && log[0].1.ends_with("kPa is above 80 kPa"),
        "{log:?}"
    );
    assert_eq!(
        log[1],
        (
            "info".to_string(),
            "pressure is back below the limit".to_string()
        )
    );
}

#[test]
fn the_kept_fields_carry_over() {
    let mut g = Monitor::new(MonitorInputs {
        samples: window(&[3000]),
        avg: 0.0,
        last: 0.0,
        alarm: false,
    });
    let p0 = g.p();
    g.step();
    g.set_samples(window(&[3000]));
    // the next instant sees the first one's pressure as `last`: no change
    assert!(g.rate().abs() < 1e-9);
    assert!(g.p() == p0);
    assert!(g.inputs().last == p0);
}

// ---------------------------------------------------------------- does not build

fn expand(src: &str) -> String {
    let src = src.to_string();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            graph_codegen::expand(
                graph_compiler::Source::tokens(ts).relative_to(Some(dir)),
                graph_codegen::Tooling::With,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap()
}

fn with_sensor(extra: &str) -> String {
    format!("include \"examples/sensor/sensor.graph\";\n{extra}")
}

#[test]
fn volts_and_kelvins_do_not_add() {
    // neither side's `add` gives a value: the dims do not agree, so the sum is `never`, and
    // reading it does not build
    let code = expand(&with_sensor(
        "bad: { v: Volts: { amount: Float64 }, t: Quantity: { unit: kelvin, amount: Float64 }, total: (v + t).amount };\nexport bad;",
    ));
    // either the program does not build, or `bad` gets no Rust item (and a note says why)
    let refused = code.contains("compile_error")
        || (!code.contains("pub struct Bad ") && code.contains("`bad`"));
    assert!(refused, "{code}");
}

#[test]
fn a_pressure_that_is_volts_does_not_build() {
    let code = expand(&with_sensor(
        "wrong: Pressure: sensor_zero;\nw: wrong.amount;",
    ));
    assert!(code.contains("compile_error"), "{code}");
}

// ---------------------------------------------------------------- folded

fn constant_steps(src: &str) -> Vec<String> {
    let src = src.to_string();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            let _ = std::env::set_current_dir(env!("CARGO_MANIFEST_DIR"));
            graph_codegen::constant_steps(ts).expect("builds")
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn no_run_time_step_reads_only_constants() {
    assert_eq!(constant_steps(&with_sensor("")), Vec::<String>::new());
}

#[test]
fn the_calibration_is_folded_into_one_constant() {
    let code = expand(&with_sensor(""));
    // channel 0's gain times the volts per count, worked out when compiling
    use graph_compiler::value::{rat, rat_to_f64};
    let k = rat_to_f64(&(rat(10021) / rat(10000) * rat(33) / rat(10) / rat(4096)));
    // (written as Rust spells a long literal: in digit groups)
    let (int, frac) = format!("{k}")
        .split_once('.')
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap();
    let frac: String = frac
        .chars()
        .enumerate()
        .flat_map(|(i, c)| (i > 0 && i % 3 == 0).then_some('_').into_iter().chain([c]))
        .collect();
    let k = format!("{int}.{frac}");
    assert!(code.contains(&k), "no `{k}` in the code");
    // and nothing about units is left: no operator field, no scale division
    assert!(!code.contains("NotMine"));
}
