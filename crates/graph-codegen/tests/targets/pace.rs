//! Target for `pace` (book section 11, `crates/graph/examples/units_book/pace.graph`).
//!
//! Units, dimensions and the choice of `Quantity.div` are all known when compiling, so what
//! runs is one `f64` division. Every function is `const`: a pace known when compiling is
//! worked out by Rust in a `const` block, the same code.
//!
//! The struct's items are in a private module named as the program names the struct
//! (`mod pace`), re-exported (README, "Where the items go"). The division is one
//! operation, so it is written where it is worked out, in `new` and in `settle`, with no
//! helper `fn` for it.
//!
//! The quantities' units and dimensions are known: each is one associated `const` of a
//! plain struct, `Unit` or `Dims`, the library's own names, one type for every quantity
//! (`Pace::SPEED_UNIT`, a `Unit` of `short_name: "km/h"`), read through a getter of the
//! settled view like the other outputs. A constant adds nothing to a `Pace` and is not
//! copied into `PaceOutputs`. A value equal to a part of one written before is named
//! (`dims: Self::SPEED_DIMS`).
//!
//! `speed` is a struct output: the `Quantity` is kept whole and read by reference
//! (`speed() -> &Quantity`), its `amount` assigned in `settle`.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]


pub use pace::{Dims, Pace, PaceInputs, PaceOutputs, PaceSettled, Quantity, Unit};

mod pace {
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
        distance_amount: f64,
        taken_amount: f64,
        speed: Quantity,
        stale: bool,
        speed_amount_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct PaceSettled<'a> {
        g: &'a Pace,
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

        /// `speed.amount` is `distance.amount / taken.amount`: km / h, both amounts already
        /// in the units of the result.
        #[must_use]
        pub const fn new(inputs: PaceInputs) -> Self {
            let PaceInputs { distance_amount, taken_amount } = inputs;
            Self {
                distance_amount,
                taken_amount,
                speed: Quantity { amount: distance_amount / taken_amount },
                stale: false,
                speed_amount_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> PaceInputs {
            PaceInputs { distance_amount: self.distance_amount, taken_amount: self.taken_amount }
        }

        /// Changes several inputs at once: `f` is given the inputs as they are, and each it
        /// changes is set as its setter sets it (nothing here can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut PaceInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_distance_amount(next.distance_amount);
            self.set_taken_amount(next.taken_amount);
        }

        /// Sets `distance_amount`; the next `settle` reports what it reaches.
        pub const fn set_distance_amount(&mut self, v: f64) {
            if self.distance_amount.to_bits() != v.to_bits() {
                self.distance_amount = v;
                self.stale = true;
            }
        }

        /// Sets `taken_amount`; the next `settle` reports what it reaches.
        pub const fn set_taken_amount(&mut self, v: f64) {
            if self.taken_amount.to_bits() != v.to_bits() {
                self.taken_amount = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> PaceSettled<'_> {
            self.speed_amount_changed = false;
            if self.stale {
                let v = self.distance_amount / self.taken_amount;
                self.speed_amount_changed = v.to_bits() != self.speed.amount.to_bits();
                self.speed.amount = v;
                self.stale = false;
            }
            PaceSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> PaceSettled<'_> {
            PaceSettled { g: self }
        }
    }

    impl<'a> PaceSettled<'a> {
        pub const fn distance_dims(self) -> Dims {
            Pace::DISTANCE_DIMS
        }
        pub const fn distance_unit(self) -> Unit {
            Pace::DISTANCE_UNIT
        }
        pub const fn taken_dims(self) -> Dims {
            Pace::TAKEN_DIMS
        }
        pub const fn taken_unit(self) -> Unit {
            Pace::TAKEN_UNIT
        }
        pub const fn speed(self) -> &'a Quantity {
            &self.g.speed
        }
        /// Whether `speed` changed in the last settle.
        pub const fn speed_changed(self) -> bool {
            self.g.speed_amount_changed
        }
        pub const fn speed_dims(self) -> Dims {
            Pace::SPEED_DIMS
        }
        pub const fn speed_unit(self) -> Unit {
            Pace::SPEED_UNIT
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> PaceOutputs {
            PaceOutputs { speed: self.g.speed }
        }
    }

    graph_runtime::impl_graph!(Pace, PaceInputs, PaceOutputs, PaceSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

/// `examples/units_book.rs`.
#[test]
fn pace_runs_the_units_book_example() {
    let mut pace = Pace::new(PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    assert_eq!(pace.settle().speed().amount, 50.0);
    pace.set_taken_amount(0.5);
    {
        let s = pace.settle();
        assert_eq!(s.speed().amount, 25.0);
        assert!(s.speed_changed());
    }
    pace.set_distance_amount(42.195);
    pace.set_taken_amount(2.0);
    assert_eq!(pace.settle().speed().amount, 42.195 / 2.0);
    // nothing given: nothing changes
    assert!(!pace.is_stale());
    assert!(!pace.settle().speed_changed());
    // two inputs at once
    pace.update(|i| {
        i.distance_amount = 10.0;
        i.taken_amount = 4.0;
    });
    assert_eq!(pace.to_inputs(), PaceInputs { distance_amount: 10.0, taken_amount: 4.0 });
    assert_eq!(pace.settle().speed().amount, 2.5);
    // given back as they were: nothing to do
    pace.update(|i| i.taken_amount = 4.0);
    assert!(!pace.is_stale());
}

#[test]
fn pace_is_const_capable() {
    const SPEED: f64 = {
        let mut p = Pace::new(PaceInputs { distance_amount: 10.0, taken_amount: 0.5 });
        p.set_taken_amount(0.25);
        p.settle().speed().amount
    };
    assert_eq!(SPEED, 40.0);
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
    let mut p = Pace::new(PaceInputs { distance_amount: 1.0, taken_amount: 1.0 });
    let s = p.settle();
    assert_eq!(s.distance_unit().short_name, "km");
    assert_eq!(s.taken_unit().scale, Ratio::from_integer(3600));
    assert_eq!(s.speed_unit(), UNIT);
    assert_eq!(s.taken_dims().s, 1);
    // nothing of them is kept in each value
    assert_eq!(core::mem::size_of::<Pace>(), 3 * 8 + 8);
}
