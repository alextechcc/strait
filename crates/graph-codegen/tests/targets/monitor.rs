//! Target: the sensor's `monitor` (book section 14). Everything it works out is a handful of
//! float operations, so one flag says whether anything changed, and `settle` works it all out.

use graph_std::{ListStore, PoolVec, Store};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub level: Cow<'static, str>,
    pub message: Cow<'static, str>,
}

/// Kept in a `PoolVec`, which asks its members to be stores: the value is its own look.
impl Store for Event {
    type Look<'a> = &'a Event;
    type Parts = Event;
    fn look(&self) -> &Event {
        self
    }
    fn make(p: Event) -> Event {
        p
    }
    fn from_look(l: &Event) -> Event {
        l.clone()
    }
}

/// What a settle works out.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorOutputs {
    pub alarm: bool,
    pub avg: f64,
    pub last: f64,
    pub events: PoolVec<Event, 2>,
    pub high: bool,
    pub p: f64,
    pub rate: f64,
    pub sensor_count: f64,
    pub sensor_pressure_amount: f64,
    pub sensor_volts_amount: f64,
    pub smooth: f64,
}

pub struct Monitor {
    samples: PoolVec<u16, 8>,
    // the kept fields, and what `next` said at the settle before
    alarm: bool,
    avg: f64,
    last: f64,
    next_alarm: bool,
    next_avg: f64,
    next_last: f64,
    out: MonitorOutputs,
    changed: [bool; 11],
    dirty: bool,
}

pub struct MonitorInputs {
    pub alarm: bool,
    pub avg: f64,
    pub last: f64,
    pub samples: PoolVec<u16, 8>,
}

pub struct MonitorSettled<'a> {
    g: &'a Monitor,
}

fn work(samples: &PoolVec<u16, 8>, avg: f64, last: f64, alarm: bool) -> MonitorOutputs {
    let xs = samples.as_slice();
    let count = xs.iter().map(|&x| x as i128).sum::<i128>() as f64 / xs.len() as f64;
    let volts = (count - 12.0) * 0.00080735595703125;
    let p = (volts - 0.2) / 0.03;
    let smooth = avg + (p - avg) * 0.25;
    let high = 80.0 < smooth;
    let events = match (high, alarm) {
        (true, false) => PoolVec::from_members([Event {
            level: "warn".into(),
            message: format!("pressure {smooth:.1} kPa is above 80 kPa").into(),
        }]),
        (false, true) => PoolVec::from_members([Event {
            level: "info".into(),
            message: "pressure is back below the limit".into(),
        }]),
        _ => PoolVec::from_members([]),
    };
    MonitorOutputs {
        alarm: high,
        avg: smooth,
        last: p,
        events,
        high,
        p,
        rate: p - last,
        sensor_count: count,
        sensor_pressure_amount: p,
        sensor_volts_amount: volts,
        smooth,
    }
}

impl Monitor {
    pub fn new(inputs: MonitorInputs) -> Monitor {
        let MonitorInputs { alarm, avg, last, samples } = inputs;
        Monitor {
            out: work(&samples, avg, last, alarm),
            samples,
            alarm,
            avg,
            last,
            next_alarm: alarm,
            next_avg: avg,
            next_last: last,
            changed: [false; 11],
            dirty: false,
        }
    }
    /// The kept fields' values at the next settle.
    pub fn alarm(&self) -> &bool {
        &self.next_alarm
    }
    pub fn avg(&self) -> &f64 {
        &self.next_avg
    }
    pub fn last(&self) -> &f64 {
        &self.next_last
    }
    pub fn set_samples(&mut self, v: PoolVec<u16, 8>) {
        if self.samples != v {
            self.samples = v;
            self.dirty = true;
        }
    }
    pub fn is_stale(&self) -> bool {
        self.dirty
            || self.next_alarm != self.alarm
            || self.next_avg.to_bits() != self.avg.to_bits()
            || self.next_last.to_bits() != self.last.to_bits()
    }
    pub fn settle(&mut self) -> MonitorSettled<'_> {
        self.changed = [false; 11];
        if self.is_stale() {
            (self.alarm, self.avg, self.last) = (self.next_alarm, self.next_avg, self.next_last);
            let new = work(&self.samples, self.avg, self.last, self.alarm);
            let (a, b) = (&self.out, &new);
            self.changed = [
                a.alarm != b.alarm,
                a.avg.to_bits() != b.avg.to_bits(),
                a.last.to_bits() != b.last.to_bits(),
                a.events != b.events,
                a.high != b.high,
                a.p.to_bits() != b.p.to_bits(),
                a.rate.to_bits() != b.rate.to_bits(),
                a.sensor_count.to_bits() != b.sensor_count.to_bits(),
                a.sensor_pressure_amount.to_bits() != b.sensor_pressure_amount.to_bits(),
                a.sensor_volts_amount.to_bits() != b.sensor_volts_amount.to_bits(),
                a.smooth.to_bits() != b.smooth.to_bits(),
            ];
            self.out = new;
            self.dirty = false;
        }
        (self.next_alarm, self.next_avg, self.next_last) =
            (self.out.alarm, self.out.avg, self.out.last);
        MonitorSettled { g: self }
    }
}

impl MonitorSettled<'_> {
    pub fn alarm(&self) -> &bool {
        &self.g.out.alarm
    }
    pub fn alarm_changed(&self) -> bool {
        self.g.changed[0]
    }
    pub fn avg(&self) -> &f64 {
        &self.g.out.avg
    }
    pub fn avg_changed(&self) -> bool {
        self.g.changed[1]
    }
    pub fn last(&self) -> &f64 {
        &self.g.out.last
    }
    pub fn last_changed(&self) -> bool {
        self.g.changed[2]
    }
    pub fn events(&self) -> &PoolVec<Event, 2> {
        &self.g.out.events
    }
    pub fn events_changed(&self) -> bool {
        self.g.changed[3]
    }
    pub fn high(&self) -> &bool {
        &self.g.out.high
    }
    pub fn p(&self) -> &f64 {
        &self.g.out.p
    }
    pub fn rate(&self) -> &f64 {
        &self.g.out.rate
    }
    pub fn smooth(&self) -> &f64 {
        &self.g.out.smooth
    }
    pub fn sensor_count(&self) -> &f64 {
        &self.g.out.sensor_count
    }
    pub fn sensor_pressure_amount(&self) -> &f64 {
        &self.g.out.sensor_pressure_amount
    }
    pub fn sensor_volts_amount(&self) -> &f64 {
        &self.g.out.sensor_volts_amount
    }
    pub fn to_outputs(&self) -> MonitorOutputs {
        self.g.out.clone()
    }
}
