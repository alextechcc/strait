//! The sensor example (`examples/sensor/sensor.graph`) on events: the generated `App` and the
//! evaluator's runtime are handed the same windows and send the same, event by event; what
//! does not build; and that everything known when compiling is folded.

// Waits for the generator to lower `EventHandler`, `Changed` and the rule `monitor` (the program is on the new
// design; its `In`s here are still the earlier `App`'s, to be written as the generated one
// names them). Built only with the feature `events-app`.
#![cfg(feature = "events-app")]

use graph::graph_std::{ListStore, PoolVec};
use graph_compiler::book::events::{App as Evaluated, Sent};

mod sensor {
    graph::graph! {
        include "examples/sensor/sensor.graph";
    }
}

use sensor::*;

fn window(xs: &[u16]) -> Window {
    PoolVec::from_members(xs.iter().copied())
}

/// What the app sent, as the evaluator writes it.
fn texts(out: &[Out]) -> Vec<String> {
    out.iter()
        .map(|o| match o {
            Out::Measured { pressure, smooth, rate } => format!(
                "Measured: {{ to: display, pressure: {pressure}f64, smooth: {smooth}f64, rate: {rate}f64 }}"
            ),
            Out::Log { level, message } => format!("Log: {{ to: console, level: {level:?}, message: {message:?} }}"),
        })
        .collect()
}

fn evaluated(out: &[Sent]) -> Vec<String> {
    out.iter().map(|s| s.to_string()).collect()
}

fn evaluator() -> (Evaluated, Vec<Sent>) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/sensor");
    let source = std::fs::read_to_string(dir.join("sensor.graph")).unwrap();
    Evaluated::with_files(&source, Some(dir), graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"))
}

/// The pressure the program gives for a mean count, worked out here by hand: calibration of
/// channel 0, the converter, and the sensor.
fn by_hand(mean: f64) -> f64 {
    let volts = (mean - 12.0) * (1.0021 * 3.3 / 4096.0);
    (volts - 0.2) / 0.03
}

/// The Rust and the evaluator agree, window by window: the same pressures, smoothed the same,
/// and the same log lines at the same windows; an empty window changes nothing.
#[test]
fn the_app_and_the_evaluator_send_the_same() {
    let (mut ev, first) = evaluator();
    let (mut app, start) = App::new();
    assert_eq!(texts(&start), evaluated(&first));
    let windows: [&[u16]; 14] = [
        &[2110, 2114, 2109],
        &[2112, 2108],
        &[3900, 3910, 3895, 3905],
        &[],
        &[3905, 3900],
        &[3910],
        &[3902, 3899, 3904],
        &[3900],
        &[1500, 1490],
        &[4095, 4095, 4095, 4095, 4095, 4095, 4095, 4095],
        &[0],
        &[1495],
        &[1500, 1505, 1498],
        &[1497],
    ];
    let mut logs = 0;
    for w in windows {
        let text = format!("Samples: {{ to: \"adc\", counts: {w:?} }}");
        let a = texts(&app.handle(In::Samples { to: To::Topic("adc".into()), counts: window(w) }));
        let b = evaluated(&ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}")));
        assert_eq!(a, b, "{text}");
        logs += a.iter().filter(|t| t.starts_with("Log")).count();
    }
    assert_eq!(logs, 4);
    // a window on another channel is heard by nobody
    let a = app.handle(In::Samples { to: To::Topic("other".into()), counts: window(&[1]) });
    let b = ev.handle("Samples: { to: \"other\", counts: [1] }").unwrap();
    assert!(a.is_empty() && b.is_empty());
}

#[test]
fn the_pressure_follows_the_counts() {
    let (mut app, _) = App::new();
    let out = app.handle(In::Samples { to: To::Topic("adc".into()), counts: window(&[2730, 2734, 2729]) });
    let [Out::Measured { pressure, smooth, rate }] = out.as_slice() else { panic!("{out:?}") };
    let p = by_hand((2730.0 + 2734.0 + 2729.0) / 3.0);
    assert!((pressure - p).abs() < 1e-9, "{pressure} {p}");
    // smoothing: a quarter of the way from where it starts, 50 kPa
    assert!((smooth - (50.0 + (p - 50.0) * 0.25)).abs() < 1e-9);
    assert!((rate - (p - 50.0)).abs() < 1e-9);
}

#[test]
fn a_log_line_once_per_crossing() {
    let (mut app, start) = App::new();
    assert!(start.is_empty());
    let mut log = Vec::new();
    for w in [&[2730u16][..], &[4095, 4095], &[4095], &[4095], &[4095], &[4095], &[1000], &[1000], &[1000], &[1000], &[1000]] {
        for o in app.handle(In::Samples { to: To::Topic("adc".into()), counts: window(w) }) {
            if let Out::Log { level, message } = o {
                log.push((level.to_string(), message.to_string()));
            }
        }
    }
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0].0, "warn");
    assert!(log[0].1.starts_with("pressure ") && log[0].1.ends_with("kPa is above 80 kPa"), "{log:?}");
    assert_eq!(log[1], ("info".to_string(), "pressure is back below the limit".to_string()));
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
    // the rule of `operators.add` gives no value: the dims do not agree, so the sum is `never`, and
    // reading it does not build
    let code = expand(&with_sensor(
        "bad: { v: Volts: { amount: F64 }, t: Quantity: { unit: kelvin, amount: F64 }, total: (v + t).amount };\nbad.build.visible: true;",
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

#[test]
fn the_calibration_is_folded_into_one_constant() {
    let code = expand(&with_sensor(""));
    // channel 0's gain times the volts per count, worked out when compiling
    use graph_compiler::value::{rat, rat_to_f64};
    let k = format!("{}", rat_to_f64(&(rat(10021) / rat(10000) * rat(33) / rat(10) / rat(4096))));
    assert!(code.contains(&k), "no `{k}` in the code");
    // and nothing about units is left: no operator field, no scale division
    assert!(!code.contains("NotMine"));
}
