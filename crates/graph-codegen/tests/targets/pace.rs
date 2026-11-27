//! Target for `pace` (book section 11, `crates/graph/examples/units_book/pace.graph`).
//!
//! Units, dimensions and the choice of `Quantity.div` are all known when compiling, so what
//! runs is one `f64` division, written where it is worked out (the init of `speed`'s cell),
//! with no helper `fn` for it.
//!
//! The struct keeps its inputs as given, in one `PaceInputs`, and one cell per step a
//! getter needs: here `speed`, a struct output lent by reference (`speed() -> &Quantity`).
//! Nothing is worked out until it is read (`new` only stores the inputs); `update` forgets
//! `speed` exactly when an input it reads changed. A `Pace` is `!Sync` (its cell is a
//! `OnceCell`); a `Sync` variant would hold a `std::sync::OnceLock`, with the same code.
//!
//! The struct's items are in a private module named as the program names the struct
//! (`mod pace`), re-exported (README, "Where the items go").
//!
//! The quantities' units and dimensions are known: each is one associated `const` of a
//! plain struct, `Unit` or `Dims`, the library's own names, one type for every quantity
//! (`Pace::SPEED_UNIT`, a `Unit` of `short_name: "km/h"`), read through a getter like the
//! other outputs. A constant adds nothing to a `Pace` and is not copied into `PaceOutputs`.
//! A value equal to a part of one written before is named (`dims: Self::SPEED_DIMS`).

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

/// Exact numbers are graph-std's `rational` feature: named, so that a crate
/// without it is told which to switch on.
const _: graph_std::RationalFeature = graph_std::RationalFeature;


pub use pace::{Dims, Pace, PaceInputs, PaceOutputs, Quantity, Unit};

mod pace {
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

    /// The library's `Unit`. `scale` and `offset` are `Rational`s: a `Ratio` holds every
    /// unit's of the program (a Celsius `offset` is 273.15).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Unit {
        pub dims: Dims,
        pub scale: Ratio<i32>,
        pub offset: Ratio<i32>,
        pub short_name: &'static str,
    }

    /// The fields of a `Quantity` worked out as the program runs: its `unit` and `dims` are
    /// known, constants of `Pace`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Quantity {
        pub amount: f64,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct PaceInputs {
        pub distance_amount: f64,
        pub taken_amount: f64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct PaceOutputs {
        pub speed: Quantity,
    }

    #[derive(Clone, Debug)]
    pub struct Pace {
        inputs: PaceInputs,
        speed: OnceCell<Quantity>,
    }

    // How many times `speed` was worked out on this thread, for the tests.
    #[cfg(test)]
    thread_local! {
        pub(super) static SPEED_RUNS: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    }

    impl Pace {
        /// `distance.dims`, known.
        pub const DISTANCE_DIMS: Dims = Dims {
            m: 1,
            kg: 0,
            s: 0,
            a: 0,
            k: 0,
            mol: 0,
            cd: 0,
        };
        /// `distance.unit`, known.
        pub const DISTANCE_UNIT: Unit = Unit {
            dims: Self::DISTANCE_DIMS,
            scale: Ratio::new_raw(1000, 1),
            offset: Ratio::new_raw(0, 1),
            short_name: "km",
        };
        /// `taken.dims`, known.
        pub const TAKEN_DIMS: Dims = Dims {
            m: 0,
            kg: 0,
            s: 1,
            a: 0,
            k: 0,
            mol: 0,
            cd: 0,
        };
        /// `taken.unit`, known.
        pub const TAKEN_UNIT: Unit = Unit {
            dims: Self::TAKEN_DIMS,
            scale: Ratio::new_raw(3600, 1),
            offset: Ratio::new_raw(0, 1),
            short_name: "h",
        };
        /// `speed.dims`, known: a length over a time.
        pub const SPEED_DIMS: Dims = Dims {
            m: 1,
            kg: 0,
            s: -1,
            a: 0,
            k: 0,
            mol: 0,
            cd: 0,
        };
        /// `speed.unit`, known: the library's `div` made it from the two units.
        pub const SPEED_UNIT: Unit = Unit {
            dims: Self::SPEED_DIMS,
            scale: Ratio::new_raw(5, 18),
            offset: Ratio::new_raw(0, 1),
            short_name: "km/h",
        };

        /// Nothing to test, and nothing is worked out until it is read.
        #[must_use]
        pub const fn new(inputs: PaceInputs) -> Self {
            Self { inputs, speed: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PaceInputs {
            &self.inputs
        }

        /// Changes the inputs at once: `f` changes any of them (nothing here can be
        /// refused). What reads an input that changed is forgotten, to be worked out again
        /// when read.
        pub fn update(&mut self, f: impl FnOnce(&mut PaceInputs)) {
            let old = self.inputs;
            f(&mut self.inputs);
            if old.distance_amount.to_bits() != self.inputs.distance_amount.to_bits()
                || old.taken_amount.to_bits() != self.inputs.taken_amount.to_bits()
            {
                self.speed.take();
            }
        }

        /// `update(|i| i.distance_amount = v)`.
        pub fn set_distance_amount(&mut self, v: f64) {
            self.update(|i| i.distance_amount = v);
        }

        /// `update(|i| i.taken_amount = v)`.
        pub fn set_taken_amount(&mut self, v: f64) {
            self.update(|i| i.taken_amount = v);
        }

        /// `speed.amount` is `distance.amount / taken.amount`: km / h, both amounts already
        /// in the units of the result. Worked out on first read, then kept until an input
        /// changes.
        pub fn speed(&self) -> &Quantity {
            self.speed.get_or_init(|| {
                #[cfg(test)]
                SPEED_RUNS.with(|r| r.set(r.get() + 1));
                Quantity { amount: self.inputs.distance_amount / self.inputs.taken_amount }
            })
        }

        pub const fn distance_dims(&self) -> Dims {
            Self::DISTANCE_DIMS
        }
        pub const fn distance_unit(&self) -> Unit {
            Self::DISTANCE_UNIT
        }
        pub const fn taken_dims(&self) -> Dims {
            Self::TAKEN_DIMS
        }
        pub const fn taken_unit(&self) -> Unit {
            Self::TAKEN_UNIT
        }
        pub const fn speed_dims(&self) -> Dims {
            Self::SPEED_DIMS
        }
        pub const fn speed_unit(&self) -> Unit {
            Self::SPEED_UNIT
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> PaceOutputs {
            PaceOutputs { speed: *self.speed() }
        }
    }

    graph_runtime::impl_graph!(Pace, PaceInputs, PaceOutputs, Infallible, ok, cells [speed]);
}

// ---------------------------------------------------------------- the scenarios

/// `examples/units_book.rs`.
#[test]
fn pace_runs_the_units_book_example() {
    let mut pace = Pace::new(PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    assert_eq!(pace.speed().amount, 50.0);
    pace.set_taken_amount(0.5);
    assert_eq!(pace.speed().amount, 25.0);
    pace.set_distance_amount(42.195);
    pace.set_taken_amount(2.0);
    assert_eq!(pace.speed().amount, 42.195 / 2.0);
    // two inputs at once
    pace.update(|i| {
        i.distance_amount = 10.0;
        i.taken_amount = 4.0;
    });
    assert_eq!(*pace.inputs(), PaceInputs { distance_amount: 10.0, taken_amount: 4.0 });
    assert_eq!(pace.speed().amount, 2.5);
}

/// Reading `speed` works it out once; reading it again, reading a known output, or an
/// `update` that changes nothing works nothing out; an input that changed makes the next
/// read work it out again, once.
#[test]
fn pace_works_out_only_what_is_read() {
    let start = pace::SPEED_RUNS.with(core::cell::Cell::get);
    let runs = || pace::SPEED_RUNS.with(core::cell::Cell::get) - start;
    let mut p = Pace::new(PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    assert_eq!(p.speed_unit().short_name, "km/h");
    assert_eq!(runs(), 0, "`new` and a known output work nothing out");
    assert_eq!(p.speed().amount, 50.0);
    assert_eq!(p.speed().amount, 50.0);
    assert_eq!(runs(), 1, "kept after the first read");
    // given as they are: nothing is forgotten
    p.update(|i| i.taken_amount = 0.25);
    p.set_distance_amount(12.5);
    assert_eq!(p.speed().amount, 50.0);
    assert_eq!(runs(), 1);
    // changed twice before a read: forgotten, and worked out once when read
    p.set_taken_amount(1.0);
    p.set_taken_amount(0.5);
    assert_eq!(runs(), 1, "forgetting works nothing out");
    assert_eq!(p.speed().amount, 25.0);
    assert_eq!(p.to_outputs().speed.amount, 25.0);
    assert_eq!(runs(), 2);
}

#[test]
fn pace_is_made_in_a_const() {
    // `new` only stores the inputs; the division is done when `speed` is read
    let p = const { Pace::new(PaceInputs { distance_amount: 10.0, taken_amount: 0.25 }) };
    assert_eq!(p.speed().amount, 40.0);
}

#[test]
fn pace_through_the_graph_trait() {
    use graph_runtime::Graph;
    let out = Pace::eval(PaceInputs { distance_amount: 3.0, taken_amount: 1.5 }).unwrap();
    assert_eq!(out.speed.amount, 2.0);
}

#[test]
fn pace_units_are_constants() {
    use graph_std::Ratio;
    const UNIT: Unit = Pace::SPEED_UNIT;
    assert_eq!(UNIT.short_name, "km/h");
    assert_eq!(UNIT.scale, Ratio::new(5, 18));
    assert_eq!(UNIT.dims, Pace::SPEED_DIMS);
    assert_eq!((UNIT.dims.m, UNIT.dims.s), (1, -1));
    let p = Pace::new(PaceInputs { distance_amount: 1.0, taken_amount: 1.0 });
    assert_eq!(p.distance_unit().short_name, "km");
    assert_eq!(p.taken_unit().scale, Ratio::from_integer(3600));
    assert_eq!(p.speed_unit(), UNIT);
    assert_eq!(p.taken_dims().s, 1);
    // nothing of them is kept in each value: the two inputs and the cell of `speed`
    assert_eq!(core::mem::size_of::<Pace>(), 2 * 8 + 16);
}
