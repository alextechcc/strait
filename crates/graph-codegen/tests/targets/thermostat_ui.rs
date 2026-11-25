//! Target: `Interface` (crate graph-ui) for what exported structs take and give.
//!
//! The program (`PROGRAM` below) exports `thermostat` and `acc`. This is its expansion with
//! one thing added by hand, as a programmer who wanted an editor for each input would add
//! it: `::graph_ui::Interface` in the derives of the types a caller writes values of (the
//! tags, the enum `Mode`, each `…Inputs` and `…Outputs`). The structs that run and the
//! borrowed views of their outputs are as they were. `graph_codegen::interface::with_interface`
//! is changed to match (`derives_match_the_generator`).
//!
//! `Mode` is exactly its set, so `thermostat` has nothing to test at the door: `new`
//! returns the struct and no setter can fail. Each struct has `to_inputs` and `update`
//! (several inputs at once); `acc`'s `total` is kept, so `update` changing it sets the
//! value the next settle reads, as if given anew.

/// The program this is the target of.
pub const PROGRAM: &str = r#"tag Heat; tag Cool; tag Off;
Mode: Heat | Cool | Off;
thermostat: {
    celsius: Float64,
    target:  Float64,
    mode:    Mode,
    fahrenheit: celsius * 1.8 + 32.0,
    error:      target - celsius,
    on: match mode { Heat => error > 0.5, Cool => error < -0.5, Off => false },
};
export thermostat;
acc: { clicks: [Int32; _], step: Int32, total: Int64, grown: total + clicks.len * step,
       next: { total: Int64: match grown { t: Int64 => t, _ => 0 } }, big: next.total > 5 };
export acc;
"#;

pub use thermostat::*;
mod thermostat {
    use ::core::convert::Infallible;
    #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, ::graph_ui::Interface)]
    pub struct Heat;
    #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, ::graph_ui::Interface)]
    pub struct Cool;
    #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, ::graph_ui::Interface)]
    pub struct Off;
    #[doc = " A value or one of some tags (book section 12)."]
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub enum Mode {
        Heat,
        Cool,
        Off,
    }
    #[derive(Clone, Debug)]
    pub struct Thermostat {
        target: f64,
        celsius: f64,
        mode: Mode,
        error: f64,
        fahrenheit: f64,
        on: bool,
        stale: bool,
        error_changed: bool,
        fahrenheit_changed: bool,
        on_changed: bool,
    }
    #[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct ThermostatInputs {
        pub target: f64,
        pub celsius: f64,
        pub mode: Mode,
    }
    #[derive(Clone, Copy)]
    pub struct ThermostatSettled<'a> {
        g: &'a Thermostat,
    }
    #[derive(Clone, Copy, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct ThermostatOutputs {
        pub error: f64,
        pub fahrenheit: f64,
        pub on: bool,
    }
    const fn fahrenheit(celsius: f64) -> f64 {
        celsius * 1.8 + 32.0
    }
    fn on(mode: &Mode, error: f64) -> bool {
        match mode {
            Mode::Heat => error > 0.5,
            Mode::Cool => error < -0.5,
            Mode::Off => false,
        }
    }
    impl Thermostat {
        #[doc = " Nothing to test: each input is of its set's type."]
        #[must_use]
        pub fn new(inputs: ThermostatInputs) -> Self {
            let ThermostatInputs {
                target,
                celsius,
                mode,
            } = inputs;
            let error = target - celsius;
            let on = on(&mode, error);
            Self {
                target,
                celsius,
                mode,
                error,
                fahrenheit: fahrenheit(celsius),
                on,
                stale: false,
                error_changed: false,
                fahrenheit_changed: false,
                on_changed: false,
            }
        }
        #[doc = r" The inputs the next `settle` works from."]
        pub const fn to_inputs(&self) -> ThermostatInputs {
            ThermostatInputs {
                target: self.target,
                celsius: self.celsius,
                mode: self.mode,
            }
        }
        #[doc = r" Changes several inputs at once, each as its setter would."]
        pub fn update(&mut self, f: impl FnOnce(&mut ThermostatInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_target(next.target);
            self.set_celsius(next.celsius);
            self.set_mode(next.mode);
        }
        #[doc = r" Set this input; what reads it is worked out again by `settle`."]
        pub fn set_target(&mut self, v: f64) {
            if self.target.to_bits() != v.to_bits() {
                self.target = v;
                self.stale = true;
            }
        }
        #[doc = r" Set this input; what reads it is worked out again by `settle`."]
        pub fn set_celsius(&mut self, v: f64) {
            if self.celsius.to_bits() != v.to_bits() {
                self.celsius = v;
                self.stale = true;
            }
        }
        #[doc = r" Set this input; what reads it is worked out again by `settle`."]
        pub fn set_mode(&mut self, v: impl Into<Mode>) {
            let v = v.into();
            if self.mode != v {
                self.mode = v;
                self.stale = true;
            }
        }
        #[doc = r" Would `settle` do any work?"]
        pub const fn is_stale(&self) -> bool {
            self.stale
        }
        #[doc = r" Bring every output up to date with the current inputs."]
        pub fn settle(&mut self) -> ThermostatSettled<'_> {
            self.error_changed = false;
            self.fahrenheit_changed = false;
            self.on_changed = false;
            if self.stale {
                let mode = &self.mode;
                let error = self.target - self.celsius;
                let fahrenheit = fahrenheit(self.celsius);
                let on = on(&mode, error);
                self.error_changed = self.error.to_bits() != error.to_bits();
                self.error = error;
                self.fahrenheit_changed = self.fahrenheit.to_bits() != fahrenheit.to_bits();
                self.fahrenheit = fahrenheit;
                self.on_changed = self.on != on;
                self.on = on;
                self.stale = false;
            }
            ThermostatSettled { g: self }
        }
        #[doc = " The outputs of the last settle."]
        pub const fn settled(&self) -> ThermostatSettled<'_> {
            ThermostatSettled { g: self }
        }
    }
    impl ThermostatSettled<'_> {
        pub const fn error(self) -> f64 {
            self.g.error
        }
        #[doc = r" Whether this output changed in the last settle."]
        pub const fn error_changed(self) -> bool {
            self.g.error_changed
        }
        pub const fn fahrenheit(self) -> f64 {
            self.g.fahrenheit
        }
        #[doc = r" Whether this output changed in the last settle."]
        pub const fn fahrenheit_changed(self) -> bool {
            self.g.fahrenheit_changed
        }
        pub const fn on(self) -> bool {
            self.g.on
        }
        #[doc = r" Whether this output changed in the last settle."]
        pub const fn on_changed(self) -> bool {
            self.g.on_changed
        }
        #[doc = r" The outputs by value."]
        #[must_use]
        pub fn to_outputs(self) -> ThermostatOutputs {
            ThermostatOutputs {
                error: self.g.error,
                fahrenheit: self.g.fahrenheit,
                on: self.g.on,
            }
        }
    }
    ::graph_runtime::impl_graph!(
        Thermostat,
        ThermostatInputs,
        ThermostatOutputs,
        ThermostatSettled,
        Infallible,
        ok,
        Infallible,
        ok,
        view
    );
}
pub use acc::*;
mod acc {
    use ::core::convert::Infallible;
    #[derive(Clone, Debug)]
    pub struct Acc {
        kept_total: i64,
        carry: bool,
        clicks: graph_std::VecList<i32>,
        step: i32,
        grown: i128,
        total: i64,
        big: bool,
        stale: bool,
        grown_changed: bool,
        total_changed: bool,
        big_changed: bool,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default, ::graph_ui::Interface)]
    pub struct AccInputs {
        pub total: i64,
        pub clicks: graph_std::VecList<i32>,
        pub step: i32,
    }
    #[derive(Clone, Copy)]
    pub struct AccSettled<'a> {
        g: &'a Acc,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub struct AccOutputs {
        pub total: i64,
        pub big: bool,
        pub grown: i128,
    }
    fn grown(kept_total: i64, clicks: &graph_std::VecList<i32>, step: i32) -> i128 {
        kept_total as i128 + clicks.len() as i128 * step as i128
    }
    const fn total(grown: i128) -> i64 {
        if matches!(grown, -9223372036854775808..=9223372036854775807) {
            grown as i64
        } else {
            0
        }
    }
    impl Acc {
        #[must_use]
        pub fn new(inputs: AccInputs) -> Self {
            let AccInputs {
                total: kept_total,
                clicks,
                step,
            } = inputs;
            let grown = grown(kept_total, &clicks, step);
            let total = total(grown);
            Self {
                kept_total,
                carry: false,
                clicks,
                step,
                grown,
                total,
                big: total > 5,
                stale: false,
                grown_changed: false,
                total_changed: false,
                big_changed: false,
            }
        }
        #[doc = r" This kept field's value at the next settle."]
        pub const fn total(&self) -> i64 {
            if self.carry {
                self.total
            } else {
                self.kept_total
            }
        }
        #[doc = r" The inputs the next `settle` works from: `total` is the kept value it reads."]
        pub fn to_inputs(&self) -> AccInputs {
            AccInputs {
                total: self.total(),
                clicks: self.clicks.clone(),
                step: self.step,
            }
        }
        #[doc = r" Changes several inputs at once, each as its setter would; a `total` changed"]
        #[doc = r" here is the kept value the next settle reads, as if given anew."]
        pub fn update(&mut self, f: impl FnOnce(&mut AccInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            if next.total != self.total() {
                self.kept_total = next.total;
                self.carry = false;
                self.stale = true;
            }
            self.set_clicks(next.clicks);
            self.set_step(next.step);
        }
        #[doc = r" Set this input; what reads it is worked out again by `settle`."]
        pub fn set_clicks(&mut self, v: impl Into<graph_std::VecList<i32>>) {
            let v = v.into();
            if self.clicks != v {
                self.clicks = v;
                self.stale = true;
            }
        }
        #[doc = r" Set this input; what reads it is worked out again by `settle`."]
        pub fn set_step(&mut self, v: i32) {
            if self.step != v {
                self.step = v;
                self.stale = true;
            }
        }
        #[doc = r" Would `settle` do any work?"]
        pub fn is_stale(&self) -> bool {
            self.stale || (self.carry && self.total != self.kept_total)
        }
        #[doc = r" Bring every output up to date with the current inputs."]
        pub fn settle(&mut self) -> AccSettled<'_> {
            self.grown_changed = false;
            self.total_changed = false;
            self.big_changed = false;
            if self.carry && self.total != self.kept_total {
                self.kept_total = self.total;
                self.stale = true;
            }
            if self.stale {
                let clicks = &self.clicks;
                let grown = grown(self.kept_total, &clicks, self.step);
                let total = total(grown);
                let big = total > 5;
                self.grown_changed = self.grown != grown;
                self.grown = grown;
                self.total_changed = self.total != total;
                self.total = total;
                self.big_changed = self.big != big;
                self.big = big;
                self.stale = false;
            }
            self.carry = true;
            AccSettled { g: self }
        }
        #[doc = " The outputs of the last settle."]
        pub const fn settled(&self) -> AccSettled<'_> {
            AccSettled { g: self }
        }
    }
    impl AccSettled<'_> {
        pub const fn total(self) -> i64 {
            self.g.total
        }
        #[doc = r" Whether this output changed in the last settle."]
        pub const fn total_changed(self) -> bool {
            self.g.total_changed
        }
        pub const fn big(self) -> bool {
            self.g.big
        }
        #[doc = r" Whether this output changed in the last settle."]
        pub const fn big_changed(self) -> bool {
            self.g.big_changed
        }
        pub const fn grown(self) -> i128 {
            self.g.grown
        }
        #[doc = r" Whether this output changed in the last settle."]
        pub const fn grown_changed(self) -> bool {
            self.g.grown_changed
        }
        #[doc = r" The outputs by value."]
        #[must_use]
        pub fn to_outputs(self) -> AccOutputs {
            AccOutputs {
                total: self.g.total,
                big: self.g.big,
                grown: self.g.grown,
            }
        }
    }
    ::graph_runtime::impl_graph!(
        Acc, AccInputs, AccOutputs, AccSettled, Infallible, ok, Infallible, ok, view
    );
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_ui::{Interface, Json, Ui};

    #[test]
    fn the_inputs_have_an_editor_and_the_outputs_are_shown() {
        let Ui::Struct { name, fields } = ThermostatInputs::interface() else { panic!() };
        assert_eq!(name, "ThermostatInputs");
        let mode = &fields.iter().find(|(f, _)| f == "mode").unwrap().1;
        // tags are an enum's variants
        assert_eq!(
            *mode,
            Ui::Enum {
                name: "Mode".into(),
                variants: vec![("Heat".into(), Ui::Unit), ("Cool".into(), Ui::Unit), ("Off".into(), Ui::Unit)],
            }
        );
        let given = Json::parse(r#"{"target":21,"celsius":18,"mode":"Heat"}"#).unwrap();
        let mut g = Thermostat::new(ThermostatInputs::from_json(&given).unwrap());
        let out = g.settle().to_outputs().to_json().to_string();
        assert_eq!(out, r#"{"error":3,"fahrenheit":64.4,"on":true}"#);
        // a list store is a list
        let acc = AccInputs::from_json(&Json::parse(r#"{"total":0,"clicks":[1,2,3],"step":2}"#).unwrap()).unwrap();
        assert_eq!(acc.clicks.len(), 3);
        assert_eq!(
            AccInputs::from_json(&Json::parse(r#"{"total":0,"clicks":[1,"x"],"step":2}"#).unwrap()).unwrap_err().to_string(),
            "clicks[1]: x is not a whole number"
        );
    }

    #[test]
    fn an_update_gives_several_inputs_at_once() {
        let mut g = Thermostat::new(ThermostatInputs { target: 21.0, celsius: 18.0, mode: Mode::Heat });
        assert!(g.settle().on());
        g.update(|i| {
            i.target = 18.0;
            i.mode = Mode::Cool;
        });
        assert_eq!(g.to_inputs(), ThermostatInputs { target: 18.0, celsius: 18.0, mode: Mode::Cool });
        let s = g.settle();
        assert!(s.on_changed() && !s.on());
        // the kept `total` given anew: the next settle reads it
        let mut a = Acc::new(AccInputs { total: 0, clicks: vec![1, 2].into(), step: 1 });
        assert_eq!(a.settle().total(), 2);
        assert_eq!(a.to_inputs().total, 2);
        a.update(|i| {
            i.total = 10;
            i.step = 3;
        });
        assert_eq!(a.settle().total(), 16);
    }
}
