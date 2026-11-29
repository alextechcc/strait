//! Target for quantities of different units added, compared and converted while the program
//! runs (book, "Case study: units", "At run time"; tour 11's `trip + walk`, `walk < trip` and
//! `convert`, with the amounts arriving from Rust). The program is `PROGRAM` below, after the
//! units library (`crates/graph/examples/units/units.graph`).
//!
//! Every unit, dimension and the choice of each operator field are known when compiling, so
//! what runs is the library's arithmetic on the amounts with the units' numbers folded in:
//!
//! - `whole: distance + walk` is `add`: `a.amount + (b.amount * b.unit.scale + b.unit.offset
//!   - a.unit.offset) / a.unit.scale`, in kilometres, with `b` the walk in metres.
//! - `longer: walk < distance` is `cmp`'s `(a - b).amount < 0`, which for floats is `walk <
//!   distance * 1000.0` exactly (a difference of two floats is below zero exactly when the
//!   first is below the second, and both are false where one is NaN).
//! - `convert` is `(from.amount * from.unit.scale + from.unit.offset - to.offset) / to.scale`.
//!
//! **Folding a known number into float arithmetic keeps exactly what IEEE keeps.** `x * 1.0`,
//! `x / 1.0` and `x - 0.0` are `x` for every float, so they go; `x + 0.0` is not (`-0.0 +
//! 0.0` is `0.0`), so the walk's `+ b.unit.offset` (0) stays where it can reach an output
//! (`whole`, `in_metres`) and goes where it cannot (`longer`: the sign of a zero does not
//! change `<`). A known operand reached through a name is a `const` named by the path to it
//! (rule 6): `DISTANCE_UNIT_SCALE`, `OUTSIDE_UNIT_OFFSET`, both read off the units'
//! constants.
//!
//! As in `pace.rs`, the units and dimensions are associated `const`s with getters, the one
//! struct output (`whole`, a `Quantity` of its amount) has a cell and is lent, and the three
//! numbers are worked out at each read.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

/// Exact numbers are graph-std's `rational` feature: named, so that a crate
/// without it is told which to switch on.
const _: graph_std::RationalFeature = graph_std::RationalFeature;

pub use trip::{Dims, Quantity, Trip, TripInputs, TripOutputs, Unit};

/// The program this is the target of, after the units library.
pub const PROGRAM: &str = r#"trip: {
    distance:  Kilometres: { amount: F64 },
    walk:      Metres: { amount: F64 },
    outside:   DegreesC: { amount: F64 },
    whole:     distance + walk,
    longer:    walk < distance,
    in_metres: (convert: { from: whole, to: metre }).value.amount,
    in_kelvin: (convert: { from: outside, to: kelvin }).value.amount,
};
trip.build.visible: true;
"#;

mod trip {
    use core::cell::OnceCell;
    use core::convert::Infallible;
    use graph_std::Ratio;

    /// The library's `Dims`: the power of each SI base unit.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Dims {
        pub m: i32,
        pub kg: i32,
        pub s: i32,
        pub a: i32,
        pub k: i32,
        pub mol: i32,
        pub cd: i32,
    }

    /// The library's `Unit`. Every `scale` of the program is whole; a Celsius `offset` is
    /// 273.15, a `Ratio`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Unit {
        pub dims: Dims,
        pub scale: i32,
        pub offset: Ratio<i32>,
        pub short_name: &'static str,
    }

    /// The fields of a `Quantity` worked out as the program runs: its `unit` and `dims` are
    /// known, constants of `Trip`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Quantity {
        pub amount: f64,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct TripInputs {
        pub distance_amount: f64,
        pub walk_amount: f64,
        pub outside_amount: f64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct TripOutputs {
        pub whole: Quantity,
        pub longer: bool,
        pub in_metres: f64,
        pub in_kelvin: f64,
    }

    #[derive(Clone, Debug)]
    pub struct Trip {
        inputs: TripInputs,
        whole: OnceCell<Quantity>,
    }

    /// `distance.unit.scale`, a kilometre in metres, as the float it divides and multiplies.
    const DISTANCE_UNIT_SCALE: f64 = Trip::DISTANCE_UNIT.scale as f64;
    /// `outside.unit.offset`, 273.15: the `f64` nearest to it, as the exact number meets a
    /// float.
    const OUTSIDE_UNIT_OFFSET: f64 = 273.15;

    impl Trip {
        /// `distance.dims`, known.
        pub const DISTANCE_DIMS: Dims = Dims { m: 1, kg: 0, s: 0, a: 0, k: 0, mol: 0, cd: 0 };
        /// `distance.unit`, known.
        pub const DISTANCE_UNIT: Unit =
            Unit { dims: Self::DISTANCE_DIMS, scale: 1000, offset: Ratio::new_raw(0, 1), short_name: "km" };
        /// `walk.dims`, known: a length, as `distance`'s.
        pub const WALK_DIMS: Dims = Self::DISTANCE_DIMS;
        /// `walk.unit`, known.
        pub const WALK_UNIT: Unit =
            Unit { dims: Self::DISTANCE_DIMS, scale: 1, offset: Ratio::new_raw(0, 1), short_name: "m" };
        /// `outside.dims`, known.
        pub const OUTSIDE_DIMS: Dims = Dims { m: 0, kg: 0, s: 0, a: 0, k: 1, mol: 0, cd: 0 };
        /// `outside.unit`, known.
        pub const OUTSIDE_UNIT: Unit =
            Unit { dims: Self::OUTSIDE_DIMS, scale: 1, offset: Ratio::new_raw(5463, 20), short_name: "°C" };
        /// `whole.dims`, known: `add` keeps the left side's.
        pub const WHOLE_DIMS: Dims = Self::DISTANCE_DIMS;
        /// `whole.unit`, known: `add` keeps the left side's.
        pub const WHOLE_UNIT: Unit = Self::DISTANCE_UNIT;

        /// Nothing to test, and nothing is worked out until it is read.
        #[must_use]
        pub const fn new(inputs: TripInputs) -> Self {
            Self { inputs, whole: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &TripInputs {
            &self.inputs
        }

        /// Changes the inputs at once: a new distance or walk forgets `whole`.
        pub fn update(&mut self, f: impl FnOnce(&mut TripInputs)) {
            let old = self.inputs;
            f(&mut self.inputs);
            if old.distance_amount.to_bits() != self.inputs.distance_amount.to_bits()
                || old.walk_amount.to_bits() != self.inputs.walk_amount.to_bits()
            {
                self.whole.take();
            }
        }

        /// `update(|i| i.distance_amount = v)`.
        pub fn set_distance_amount(&mut self, v: f64) {
            self.update(|i| i.distance_amount = v);
        }
        /// `update(|i| i.walk_amount = v)`.
        pub fn set_walk_amount(&mut self, v: f64) {
            self.update(|i| i.walk_amount = v);
        }
        /// `update(|i| i.outside_amount = v)`.
        pub fn set_outside_amount(&mut self, v: f64) {
            self.update(|i| i.outside_amount = v);
        }

        /// `distance + walk`, in kilometres. (`+ 0.0` is the walk's offset, 0: it makes a
        /// `-0.0` walk `0.0`, as the library's `add` does.)
        pub fn whole(&self) -> &Quantity {
            self.whole.get_or_init(|| Quantity {
                amount: self.inputs.distance_amount + (self.inputs.walk_amount + 0.0) / DISTANCE_UNIT_SCALE,
            })
        }

        /// `walk < distance`, compared in metres.
        pub fn longer(&self) -> bool {
            self.inputs.walk_amount < self.inputs.distance_amount * DISTANCE_UNIT_SCALE
        }

        /// `whole` in metres (`+ 0.0`: `whole`'s offset, as in `whole`).
        pub fn in_metres(&self) -> f64 {
            self.whole().amount * DISTANCE_UNIT_SCALE + 0.0
        }

        /// `outside` in kelvins.
        pub fn in_kelvin(&self) -> f64 {
            self.inputs.outside_amount + OUTSIDE_UNIT_OFFSET
        }

        pub const fn distance_dims(&self) -> Dims {
            Self::DISTANCE_DIMS
        }
        pub const fn distance_unit(&self) -> Unit {
            Self::DISTANCE_UNIT
        }
        pub const fn walk_dims(&self) -> Dims {
            Self::WALK_DIMS
        }
        pub const fn walk_unit(&self) -> Unit {
            Self::WALK_UNIT
        }
        pub const fn outside_dims(&self) -> Dims {
            Self::OUTSIDE_DIMS
        }
        pub const fn outside_unit(&self) -> Unit {
            Self::OUTSIDE_UNIT
        }
        pub const fn whole_dims(&self) -> Dims {
            Self::WHOLE_DIMS
        }
        pub const fn whole_unit(&self) -> Unit {
            Self::WHOLE_UNIT
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> TripOutputs {
            TripOutputs {
                whole: *self.whole(),
                longer: self.longer(),
                in_metres: self.in_metres(),
                in_kelvin: self.in_kelvin(),
            }
        }
    }
    graph_runtime::impl_graph!(Trip, TripInputs, TripOutputs, Infallible, ok, cells [whole]);
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_std::text::repr_f64;

    const UNITS: &str = include_str!("../../../graph/examples/units/units.graph");

    /// A float as the language writes it, a value to state: `-0.0` and the ones with no
    /// literal written as operations.
    fn written(f: f64) -> String {
        if f == 0.0 && f.is_sign_negative() {
            "-(0f64)".into()
        } else if f.is_nan() || f.is_infinite() {
            repr_f64(f)
        } else if f < 0.0 {
            format!("-({})", repr_f64(-f))
        } else {
            repr_f64(f)
        }
    }

    fn evaluated(i: TripInputs, field: &str) -> String {
        let facts = format!(
            "trip: {{ distance: {{ amount: {} }}, walk: {{ amount: {} }}, outside: {{ amount: {} }} }};\n",
            written(i.distance_amount),
            written(i.walk_amount),
            written(i.outside_amount)
        );
        let src = format!("{UNITS}\n{PROGRAM}{facts}");
        let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{facts}: {e}"));
        p.show(&format!("trip.{field}")).unwrap_or_else(|e| panic!("{facts}{field}: {e}"))
    }

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        /// The Rust and the evaluator agree on every output, the sign of a zero included.
        #[test]
        #[ignore = "slow: the full tier"]
        fn the_target_and_the_evaluator_agree() {
            let cases = [
                (12.5, 500.0, 21.0),
                (0.25, 300.0, -40.0),
                (0.3, 300.0, 0.0),
                (-0.0, -0.0, -0.0),
                (-0.0, -5e-324, -273.15),
                (1e308, 1e308, 1e308),
                (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY),
                (f64::NAN, 1.0, f64::NAN),
                (0.1, 0.2, 0.3),
            ];
            for (d, w, o) in cases {
                let i = TripInputs { distance_amount: d, walk_amount: w, outside_amount: o };
                let g = Trip::new(i);
                assert_eq!(repr_f64(g.whole().amount), evaluated(i, "whole.amount"), "{i:?}");
                assert_eq!(g.longer().to_string(), evaluated(i, "longer"), "{i:?}");
                assert_eq!(repr_f64(g.in_metres()), evaluated(i, "in_metres"), "{i:?}");
                assert_eq!(repr_f64(g.in_kelvin()), evaluated(i, "in_kelvin"), "{i:?}");
            }
        }
    }

    #[test]
    fn the_units_are_constants_and_whole_is_kept() {
        let mut g = Trip::new(TripInputs { distance_amount: 12.5, walk_amount: 500.0, outside_amount: 20.0 });
        assert_eq!(g.whole().amount, 13.0);
        assert_eq!((Trip::WHOLE_UNIT.short_name, Trip::WALK_UNIT.short_name), ("km", "m"));
        g.set_outside_amount(25.0);
        assert_eq!(g.in_kelvin(), 298.15);
        assert_eq!(g.to_outputs().in_metres, 13000.0);
        assert!(g.longer());
        g.set_walk_amount(13_000.0);
        assert!(!g.longer());
        assert_eq!(g.whole().amount, 25.5);
    }
}
