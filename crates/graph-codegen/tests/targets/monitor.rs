//! Target for the sensor's `monitor` (book section 14,
//! `crates/graph/examples/sensor/sensor.graph`).
//!
//! Units, the calibration of channel 0 and the converter fold into `const`s; what runs
//! is a mean of at most eight counts and a handful of float operations. So there is one
//! `stale` flag, not one per output: a settle works out every float, and compares each with
//! its old value for `…_changed`. The samples are read only through their mean, so the mean
//! is what a settle reads; the window is kept beside it only for `to_inputs`, and a new
//! window with the same mean leaves the struct not stale. The events list is a `PoolVec` (the
//! program chose that store); the two known lists are `const`s built by `PoolVec`'s `const
//! fn`s, and only a warning is built as the program runs.
//!
//! `Event`, `Window` and `Events` are the program's data, at the top; what belongs to
//! `monitor` is in a private module of that name, re-exported (README, "Where the items go").
//!
//! The parts of the sensor known as a whole, its calibration and its quantities' units and
//! dimensions, are associated `const`s of plain structs with the library's names
//! (`Monitor::SENSOR_CAL: Calibration`, `SENSOR_PRESSURE_UNIT: Unit`), read through getters
//! like the other outputs; nothing of them is stored in a `Monitor` or copied into
//! `MonitorOutputs`.
//!
//! `sensor`, a struct output, is kept whole as a `Channel` and read by reference
//! (`sensor() -> &Channel`). `update` changing a kept field (`alarm`, `avg`, `last`) sets
//! the value the next settle reads, as if given anew.
//!
//! What crosses the door (`Event`, `MonitorInputs`, `MonitorOutputs`) also derives
//! `::graph_ui::Interface`, as a runner's crate has it (`thermostat_ui.rs`), so that the Steps
//! runner cell (`runners/steps.rs`) runs over this.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use graph_std::{PoolVec, Store};
use std::borrow::Cow;

/// `Event: { level: Str, message: Str }`. The texts are `Cow`: the known ones are borrowed
/// from the program, with no allocation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, ::graph_ui::Interface)]
pub struct Event {
    pub level: Cow<'static, str>,
    pub message: Cow<'static, str>,
}

/// A look at an event, whichever store keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EventLook<'a> {
    pub level: &'a str,
    pub message: &'a str,
}

/// The program keeps events in a `PoolVec`, which asks its members to be stores.
impl Store for Event {
    type Look<'a> = EventLook<'a>;
    type Parts = Self;
    fn look(&self) -> EventLook<'_> {
        EventLook { level: &self.level, message: &self.message }
    }
    fn make(parts: Self) -> Self {
        parts
    }
    fn from_look(l: EventLook<'_>) -> Self {
        Self { level: Cow::Owned(l.level.into()), message: Cow::Owned(l.message.into()) }
    }
}

/// `Window: [UInt16; <= 8]`, exported as `PoolVec<u16, 8>`.
pub type Window = PoolVec<u16, WINDOW_LEN>;
/// `Events: [Event; <= 2]`, exported as `PoolVec<Event, 2>`.
pub type Events = PoolVec<Event, EVENTS_LEN>;
/// The most counts a `Window` holds.
pub const WINDOW_LEN: usize = 8;
/// The most events an `Events` holds.
pub const EVENTS_LEN: usize = 2;

pub use monitor::{Calibration, Channel, Dims, Monitor, MonitorInputs, MonitorOutputs, MonitorSettled, Pressure, Unit, Volts};

mod monitor {
    use super::{Event, Events, PoolVec, WINDOW_LEN, Window};
    use core::convert::Infallible;
    use graph_std::Ratio;
    use std::borrow::Cow;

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

    /// The library's `Unit`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Unit {
        pub dims: Dims,
        pub scale: Ratio<i32>,
        pub offset: Ratio<i32>,
        pub short_name: &'static str,
    }

    /// The program's `Calibration`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Calibration {
        pub offset: i32,
        pub gain: Ratio<i32>,
    }

    // The mean sums the counts as `u32`s: proven exact for a full window.
    const _: () = assert!(WINDOW_LEN as u64 * u16::MAX as u64 <= u32::MAX as u64);

    /// The two event lists that are known, built when compiling (`from_array` refuses, also
    /// when compiling, a list longer than `EVENTS_LEN`).
    const NO_EVENTS: Events = PoolVec::new();
    const BACK_BELOW: Events = PoolVec::from_array([Event {
        level: Cow::Borrowed("info"),
        message: Cow::Borrowed("pressure is back below the limit"),
    }]);

    // The known operands, each named by the program's path to it (README rule 6): `cal` is
    // given `calibration[0]`, and the units' `a.amount - b.amount` is given `sensor_zero`.
    /// `calibration[0].offset`, in counts.
    const CALIBRATION_0_OFFSET: f64 = 12.0;
    /// `calibration[0].gain * volts_per_count`: the product of the two rationals, worked out
    /// exactly and rounded once.
    const CALIBRATION_0_GAIN_VOLTS_PER_COUNT: f64 = 0.000_807_355_957_031_25;
    /// `sensor_zero.amount`, in volts.
    const SENSOR_ZERO_AMOUNT: f64 = 0.2;
    /// `sensitivity.amount`, in volts per kPa.
    const SENSITIVITY_AMOUNT: f64 = 0.03;
    /// `limit`
    const LIMIT: f64 = 80.0;

    #[derive(Clone, Debug, Default, PartialEq, ::graph_ui::Interface)]
    pub struct MonitorInputs {
        pub alarm: bool,
        pub avg: f64,
        pub last: f64,
        pub samples: Window,
    }

    /// The fields of a `Volts` worked out as the program runs: its `unit` and `dims` are
    /// known, constants of `Monitor`.
    #[derive(Clone, Copy, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct Volts {
        pub amount: f64,
    }

    /// The fields of a `Pressure` worked out as the program runs.
    #[derive(Clone, Copy, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct Pressure {
        pub amount: f64,
    }

    /// The fields of a `channel` worked out as the program runs: its `cal` is known.
    #[derive(Clone, Copy, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct Channel {
        pub count: f64,
        pub volts: Volts,
        pub pressure: Pressure,
    }

    #[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct MonitorOutputs {
        pub sensor: Channel,
        pub alarm: bool,
        pub avg: f64,
        pub last: f64,
        pub events: Events,
        pub high: bool,
        pub p: f64,
        pub rate: f64,
        pub smooth: f64,
    }

    /// What the kept fields are at a settle.
    #[derive(Clone, Copy, Debug)]
    struct Kept {
        avg: f64,
        last: f64,
        alarm: bool,
    }

    /// The outputs that are worked out (the others are these under other names: `p` is
    /// `sensor.pressure.amount` and `next.last`, `smooth` is `next.avg`, `high` is `next.alarm`).
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Floats {
        sensor: Channel,
        smooth: f64,
        rate: f64,
        high: bool,
    }

    #[derive(Clone, Copy, Debug, Default)]
    struct Changed {
        count: bool,
        volts: bool,
        p: bool,
        smooth: bool,
        rate: bool,
        high: bool,
        events: bool,
    }

    #[derive(Clone, Debug)]
    pub struct Monitor {
        /// The samples as given, for `to_inputs`.
        samples: Window,
        /// `samples.sum.float / samples.len.float`: all the program reads of the samples.
        count: f64,
        kept: Kept,
        /// Whether the next settle takes `next` as its kept fields: false until the first
        /// settle, which reports what `new` worked out from the kept values Rust gave.
        carry: bool,
        out: Floats,
        events: Events,
        stale: bool,
        changed: Changed,
    }

    #[derive(Clone, Copy)]
    pub struct MonitorSettled<'a> {
        g: &'a Monitor,
    }

    /// `samples.sum.float / samples.len.float`. Not a `const fn`: it could be one (with a
    /// `while` loop; `PoolVec::as_slice` is `const`), but what calls it, `new` and
    /// `set_samples`, drop a `PoolVec`, whose `Drop` is not `const`, so no `const` would run it.
    fn mean(samples: &Window) -> f64 {
        let xs = samples.as_slice();
        f64::from(xs.iter().copied().map(u32::from).sum::<u32>()) / xs.len() as f64
    }

    const fn floats(count: f64, k: Kept) -> Floats {
        let volts = (count - CALIBRATION_0_OFFSET) * CALIBRATION_0_GAIN_VOLTS_PER_COUNT;
        let p = (volts - SENSOR_ZERO_AMOUNT) / SENSITIVITY_AMOUNT;
        let smooth = k.avg + (p - k.avg) * 0.25;
        let sensor = Channel { count, volts: Volts { amount: volts }, pressure: Pressure { amount: p } };
        Floats { sensor, smooth, rate: p - k.last, high: smooth > LIMIT }
    }

    /// `events`: once per crossing, when `high` differs from the kept `alarm`. Only the warning
    /// is built as the program runs, since its message holds `smooth`.
    fn events(f: &Floats, alarm: bool) -> Events {
        match (f.high, alarm) {
            (true, false) => PoolVec::from_array([Event {
                level: Cow::Borrowed("warn"),
                message: Cow::Owned(format!("pressure {:.1} kPa is above 80 kPa", f.smooth)),
            }]),
            (false, true) => BACK_BELOW,
            _ => NO_EVENTS,
        }
    }

    const fn same(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits()
    }

    impl Monitor {
        /// `sensor.cal`: `calibration[0]`.
        pub const SENSOR_CAL: Calibration = Calibration {
            offset: 12,
            gain: Ratio::new_raw(10021, 10000),
        };
        /// `sensor.pressure.dims`, known.
        pub const SENSOR_PRESSURE_DIMS: Dims = Dims {
            m: -1,
            kg: 1,
            s: -2,
            a: 0,
            k: 0,
            mol: 0,
            cd: 0,
        };
        /// `sensor.pressure.unit`, known: made by the library's `div`.
        pub const SENSOR_PRESSURE_UNIT: Unit = Unit {
            dims: Self::SENSOR_PRESSURE_DIMS,
            scale: Ratio::new_raw(1000, 1),
            offset: Ratio::new_raw(0, 1),
            short_name: "V/V/kPa",
        };
        /// `sensor.volts.dims`, known.
        pub const SENSOR_VOLTS_DIMS: Dims = Dims {
            m: 2,
            kg: 1,
            s: -3,
            a: -1,
            k: 0,
            mol: 0,
            cd: 0,
        };
        /// `sensor.volts.unit`, known.
        pub const SENSOR_VOLTS_UNIT: Unit = Unit {
            dims: Self::SENSOR_VOLTS_DIMS,
            scale: Ratio::new_raw(1, 1),
            offset: Ratio::new_raw(0, 1),
            short_name: "V",
        };

        #[must_use]
        pub fn new(inputs: MonitorInputs) -> Self {
            let MonitorInputs { alarm, avg, last, samples } = inputs;
            let kept = Kept { avg, last, alarm };
            let out = floats(mean(&samples), kept);
            Self {
                samples,
                count: out.sensor.count,
                kept,
                carry: false,
                events: events(&out, alarm),
                out,
                stale: false,
                changed: Changed::default(),
            }
        }

        /// The kept fields' values at the next settle.
        const fn next(&self) -> Kept {
            if self.carry {
                Kept { avg: self.out.smooth, last: self.out.sensor.pressure.amount, alarm: self.out.high }
            } else {
                self.kept
            }
        }
        pub const fn alarm(&self) -> bool {
            self.next().alarm
        }
        pub const fn avg(&self) -> f64 {
            self.next().avg
        }
        pub const fn last(&self) -> f64 {
            self.next().last
        }

        /// The inputs the next `settle` works from: the kept fields are the values it reads.
        pub fn to_inputs(&self) -> MonitorInputs {
            let Kept { avg, last, alarm } = self.next();
            MonitorInputs { alarm, avg, last, samples: self.samples.clone() }
        }

        /// Changes several inputs at once, each as its setter would; a kept field changed
        /// here is the value the next settle reads, as if given anew.
        pub fn update(&mut self, f: impl FnOnce(&mut MonitorInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            let n = self.next();
            if next.alarm != n.alarm || !same(next.avg, n.avg) || !same(next.last, n.last) {
                self.kept = Kept { avg: next.avg, last: next.last, alarm: next.alarm };
                self.carry = false;
                self.stale = true;
            }
            self.set_samples(next.samples);
        }

        /// Sets `samples`; the next `settle` reports what it reaches.
        pub fn set_samples(&mut self, v: impl Into<Window>) {
            self.samples = v.into();
            let count = mean(&self.samples);
            if !same(count, self.count) {
                self.count = count;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            let (n, k) = (self.next(), self.kept);
            self.stale || n.alarm != k.alarm || !same(n.avg, k.avg) || !same(n.last, k.last)
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub fn settle(&mut self) -> MonitorSettled<'_> {
            self.changed = Changed::default();
            if self.is_stale() {
                self.kept = self.next();
                let (a, b) = (self.out, floats(self.count, self.kept));
                let events = events(&b, self.kept.alarm);
                let (sa, sb) = (a.sensor, b.sensor);
                self.changed = Changed {
                    count: !same(sa.count, sb.count),
                    volts: !same(sa.volts.amount, sb.volts.amount),
                    p: !same(sa.pressure.amount, sb.pressure.amount),
                    smooth: !same(a.smooth, b.smooth),
                    rate: !same(a.rate, b.rate),
                    high: a.high != b.high,
                    events: events != self.events,
                };
                self.out = b;
                self.events = events;
                self.stale = false;
            }
            self.carry = true;
            MonitorSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> MonitorSettled<'_> {
            MonitorSettled { g: self }
        }
    }

    impl<'a> MonitorSettled<'a> {
        pub const fn alarm(self) -> bool {
            self.g.out.high
        }
        /// Whether `alarm` changed in the last settle.
        pub const fn alarm_changed(self) -> bool {
            self.g.changed.high
        }
        pub const fn avg(self) -> f64 {
            self.g.out.smooth
        }
        /// Whether `avg` changed in the last settle.
        pub const fn avg_changed(self) -> bool {
            self.g.changed.smooth
        }
        pub const fn last(self) -> f64 {
            self.g.out.sensor.pressure.amount
        }
        /// Whether `last` changed in the last settle.
        pub const fn last_changed(self) -> bool {
            self.g.changed.p
        }
        pub const fn events(self) -> &'a Events {
            &self.g.events
        }
        /// Whether `events` changed in the last settle.
        pub const fn events_changed(self) -> bool {
            self.g.changed.events
        }
        pub const fn high(self) -> bool {
            self.g.out.high
        }
        /// Whether `high` changed in the last settle.
        pub const fn high_changed(self) -> bool {
            self.g.changed.high
        }
        pub const fn p(self) -> f64 {
            self.g.out.sensor.pressure.amount
        }
        /// Whether `p` changed in the last settle.
        pub const fn p_changed(self) -> bool {
            self.g.changed.p
        }
        pub const fn rate(self) -> f64 {
            self.g.out.rate
        }
        /// Whether `rate` changed in the last settle.
        pub const fn rate_changed(self) -> bool {
            self.g.changed.rate
        }
        pub const fn sensor_cal(self) -> Calibration {
            Monitor::SENSOR_CAL
        }
        pub const fn sensor(self) -> &'a Channel {
            &self.g.out.sensor
        }
        /// Whether `sensor` changed in the last settle.
        pub const fn sensor_changed(self) -> bool {
            self.g.changed.count || self.g.changed.volts || self.g.changed.p
        }
        pub const fn sensor_pressure_dims(self) -> Dims {
            Monitor::SENSOR_PRESSURE_DIMS
        }
        pub const fn sensor_pressure_unit(self) -> Unit {
            Monitor::SENSOR_PRESSURE_UNIT
        }
        pub const fn sensor_volts_dims(self) -> Dims {
            Monitor::SENSOR_VOLTS_DIMS
        }
        pub const fn sensor_volts_unit(self) -> Unit {
            Monitor::SENSOR_VOLTS_UNIT
        }
        pub const fn smooth(self) -> f64 {
            self.g.out.smooth
        }
        /// Whether `smooth` changed in the last settle.
        pub const fn smooth_changed(self) -> bool {
            self.g.changed.smooth
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> MonitorOutputs {
            let o = &self.g.out;
            let p = o.sensor.pressure.amount;
            MonitorOutputs {
                sensor: o.sensor,
                alarm: o.high,
                avg: o.smooth,
                last: p,
                events: self.g.events.clone(),
                high: o.high,
                p,
                rate: o.rate,
                smooth: o.smooth,
            }
        }
    }

    graph_runtime::impl_graph!(Monitor, MonitorInputs, MonitorOutputs, MonitorSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/sensor.rs`

use graph_std::{ListStore, ListView};

fn window(xs: &[u16]) -> Window {
    PoolVec::from_members(xs.iter().copied())
}

fn by_hand(mean: f64) -> f64 {
    let volts = (mean - 12.0) * (1.0021 * 3.3 / 4096.0);
    (volts - 0.2) / 0.03
}

#[test]
fn the_pressure_follows_the_counts() {
    let mut g = Monitor::new(MonitorInputs {
        samples: window(&[2730, 2734, 2729]),
        avg: 50.0,
        last: 50.0,
        alarm: false,
    });
    let s = g.settle();
    let mean = (2730.0 + 2734.0 + 2729.0) / 3.0;
    assert!((s.p() - by_hand(mean)).abs() < 1e-9, "{} {}", s.p(), by_hand(mean));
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
    for r in [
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
    ] {
        g.set_samples(window(r));
        let s = g.settle();
        for e in s.events().view().iter() {
            log.push((e.level.to_string(), e.message.to_string()));
        }
    }
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0].0, "warn");
    assert!(
        log[0].1.starts_with("pressure ") && log[0].1.ends_with("kPa is above 80 kPa"),
        "{log:?}"
    );
    assert_eq!(log[1], ("info".to_string(), "pressure is back below the limit".to_string()));
}

#[test]
fn the_kept_fields_carry_over() {
    let mut g = Monitor::new(MonitorInputs {
        samples: window(&[3000]),
        avg: 0.0,
        last: 0.0,
        alarm: false,
    });
    let p0 = g.settle().p();
    g.set_samples(window(&[3000]));
    let s = g.settle();
    assert!(s.rate().abs() < 1e-9);
    assert!(s.p() == p0);
}

#[test]
fn before_the_first_settle_the_kept_fields_are_what_rust_gave() {
    let mut g = Monitor::new(MonitorInputs {
        samples: window(&[3000]),
        avg: 7.0,
        last: 8.0,
        alarm: true,
    });
    assert_eq!((g.avg(), g.last(), g.alarm()), (7.0, 8.0, true));
    let (smooth, p, high) = {
        let s = g.settle();
        (s.smooth(), s.p(), s.high())
    };
    assert_eq!((g.avg(), g.last(), g.alarm()), (smooth, p, high));
}

/// The same numbers as today's generated code for the example's readings
/// (`examples/sensor.rs`), bit for bit.
#[test]
fn the_example_run_is_bit_for_bit_the_programs() {
    let readings: [&[u16]; 4] = [&[2110, 2114, 2109], &[2112, 2108], &[3900, 3910, 3895, 3905], &[1500]];
    let mut g = Monitor::new(MonitorInputs { samples: window(readings[0]), avg: 50.0, last: 50.0, alarm: false });
    let (mut avg, mut last, mut alarm) = (50.0f64, 50.0f64, false);
    for (i, r) in readings.iter().enumerate() {
        g.set_samples(window(r));
        let s = g.settle();
        // the program's steps, as `graph!` writes them today
        let count = r.iter().map(|&x| x as i128).sum::<i128>() as f64 / r.len() as i32 as f64;
        let volts = (count - 12f64) * 0.00080735595703125f64;
        let p = (volts - 0.2f64) / 0.03f64;
        let smooth = avg + (p - avg) * 0.25f64;
        assert_eq!(s.p().to_bits(), p.to_bits(), "settle {i}");
        assert_eq!(s.smooth().to_bits(), smooth.to_bits(), "settle {i}");
        assert_eq!(s.rate().to_bits(), (p - last).to_bits(), "settle {i}");
        assert_eq!(s.high(), 80f64 < smooth);
        let crossing = (80f64 < smooth) != alarm;
        assert_eq!(s.events().len(), crossing as usize, "settle {i}");
        (avg, last, alarm) = (smooth, p, 80f64 < smooth);
    }
}

#[test]
fn monitor_known_parts_are_constants() {
    use graph_std::Ratio;
    const CAL: Calibration = Monitor::SENSOR_CAL;
    assert_eq!((CAL.offset, CAL.gain), (12, Ratio::new(10021, 10000)));
    assert_eq!(Monitor::SENSOR_PRESSURE_UNIT.short_name, "V/V/kPa");
    assert_eq!(Monitor::SENSOR_PRESSURE_UNIT.dims, Monitor::SENSOR_PRESSURE_DIMS);
    assert_eq!(Monitor::SENSOR_VOLTS_UNIT.dims.a, -1);
    let mut m = Monitor::new(MonitorInputs::default());
    let s = m.settle();
    assert_eq!(s.sensor_cal(), CAL);
    assert_eq!(s.sensor_volts_unit().short_name, "V");
    assert_eq!(s.sensor_pressure_dims().kg, 1);
    assert_eq!(s.sensor_volts_dims(), Monitor::SENSOR_VOLTS_DIMS);
    assert_eq!(s.sensor_pressure_unit().scale, Ratio::from_integer(1000));
}

#[test]
fn an_update_gives_the_samples_and_the_kept_fields_anew() {
    let mut g = Monitor::new(MonitorInputs { samples: window(&[3000]), avg: 0.0, last: 0.0, alarm: false });
    let p = g.settle().p();
    let i = g.to_inputs();
    assert_eq!((i.avg, i.last, i.alarm), (g.avg(), p, false));
    assert_eq!(i.samples.as_slice(), [3000]);
    // a window of the same mean: kept as given, and the same mean is read
    g.update(|i| i.samples = window(&[2999, 3001]));
    assert_eq!(g.to_inputs().samples.as_slice(), [2999, 3001]);
    assert!(!g.settle().sensor_changed());
    // a kept field given anew, with new samples: the next settle starts from it
    g.update(|i| {
        i.last = 0.0;
        i.samples = window(&[3000]);
    });
    assert_eq!(g.last(), 0.0);
    let s = g.settle();
    assert_eq!(s.rate().to_bits(), s.p().to_bits(), "`rate` is `p - last` with `last` 0");
    assert_eq!(s.sensor().pressure.amount, s.p());
}
