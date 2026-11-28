//! The Rust examples print what their `.out` files say (`examples/*.out`): each example's
//! `run` is what its `main` prints.

#[cfg(feature = "earlier-events")] // (written with the earlier event pieces: waits for the examples to move)
#[path = "../../examples/tour_rust.rs"]
#[allow(dead_code)]
mod tour_rust;

#[path = "../../examples/units_book.rs"]
#[allow(dead_code)]
mod units_book;

#[cfg(feature = "earlier-events")] // (written with the earlier event pieces: waits for the examples to move)
#[path = "../../examples/sensor.rs"]
#[allow(dead_code)]
mod sensor;

#[path = "../../examples/state.rs"]
#[allow(dead_code)]
mod state;

#[path = "../../examples/reactive_page.rs"]
#[allow(dead_code)]
mod reactive_page;

#[track_caller]
fn same(name: &str, got: &str, want: &str) {
    if got != want {
        for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
            assert_eq!(g, w, "{name}: line {} differs", i + 1);
        }
        panic!(
            "{name}: printed {} lines, its .out has {}",
            got.lines().count(),
            want.lines().count()
        );
    }
}

#[cfg(feature = "earlier-events")] // (written with the earlier event pieces: waits for the examples to move)
#[test]
fn tour_rust_prints_its_out_file() {
    same(
        "tour_rust",
        &tour_rust::run(),
        include_str!("../../examples/tour_rust.out"),
    );
}

#[test]
fn units_book_prints_its_out_file() {
    same(
        "units_book",
        &units_book::run(),
        include_str!("../../examples/units_book.out"),
    );
}

#[cfg(feature = "earlier-events")] // (written with the earlier event pieces: waits for the examples to move)
#[test]
fn sensor_prints_its_out_file() {
    same(
        "sensor",
        &sensor::run(),
        include_str!("../../examples/sensor.out"),
    );
}

#[test]
fn reactive_page_prints_its_out_file() {
    same(
        "reactive_page",
        &reactive_page::run(),
        include_str!("../../examples/reactive_page.out"),
    );
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn state_prints_its_out_file() {
        same("state", &state::run(), include_str!("../../examples/state.out"));
    }
}
