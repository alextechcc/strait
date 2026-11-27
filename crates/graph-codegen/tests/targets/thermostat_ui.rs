//! Target: `Interface` (crate graph-ui) for what exported structs take and give.
//!
//! The program (`PROGRAM` below) exports `thermostat` and `acc`. This is its expansion with
//! one thing added by hand, as a programmer who wanted an editor for each input would add
//! it: `::graph_ui::Interface` in the derives of the types a caller writes values of (the
//! tags, the enum `Mode`, each `…Inputs` and `…Outputs`). The structs that run are as they
//! were. `graph_codegen::interface::with_interface` is changed to match
//! (`derives_match_the_generator`).
//!
//! `Mode` is exactly its set, so `thermostat` has nothing to test at the door: `new`
//! returns the struct and no setter can fail. Each struct keeps its inputs, `inputs()` lends
//! them and `update` changes several at once. Every output of both is a few machine
//! operations on the inputs (`clicks.len` is a stored length), cheaper than the test of a
//! cell, so neither struct has a cell: each getter works its output out when read, and
//! `update` has nothing to forget. `acc`'s `total` is kept: `step()` moves to the next
//! instant, where `total` is what `next.total` is now (the output `total`); `update`
//! changing it sets it, as if given anew.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Heat: tag; Cool: tag; Off: tag;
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
        inputs: ThermostatInputs,
    }
    #[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct ThermostatInputs {
        pub target: f64,
        pub celsius: f64,
        pub mode: Mode,
    }
    #[derive(Clone, Copy, Debug, PartialEq, ::graph_ui::Interface)]
    pub struct ThermostatOutputs {
        pub error: f64,
        pub fahrenheit: f64,
        pub on: bool,
    }
    impl Thermostat {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub const fn new(inputs: ThermostatInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ThermostatInputs {
            &self.inputs
        }
        /// Changes the inputs at once (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut ThermostatInputs)) {
            f(&mut self.inputs);
        }
        /// `update(|i| i.target = v)`.
        pub fn set_target(&mut self, v: f64) {
            self.update(|i| i.target = v);
        }
        /// `update(|i| i.celsius = v)`.
        pub fn set_celsius(&mut self, v: f64) {
            self.update(|i| i.celsius = v);
        }
        /// `update(|i| i.mode = v)`.
        pub fn set_mode(&mut self, v: Mode) {
            self.update(|i| i.mode = v);
        }
        /// `target - celsius`: not worth a cell.
        pub const fn error(&self) -> f64 {
            self.inputs.target - self.inputs.celsius
        }
        /// `celsius * 1.8 + 32.0`: not worth a cell.
        pub const fn fahrenheit(&self) -> f64 {
            self.inputs.celsius * 1.8 + 32.0
        }
        /// The `match` on `mode`, over `error`: not worth a cell.
        pub const fn on(&self) -> bool {
            match self.inputs.mode {
                Mode::Heat => self.error() > 0.5,
                Mode::Cool => self.error() < -0.5,
                Mode::Off => false,
            }
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> ThermostatOutputs {
            ThermostatOutputs { error: self.error(), fahrenheit: self.fahrenheit(), on: self.on() }
        }
    }
    ::graph_runtime::impl_graph!(Thermostat, ThermostatInputs, ThermostatOutputs, Infallible, ok);
}
pub use acc::*;
mod acc {
    use ::core::convert::Infallible;
    #[derive(Clone, Debug)]
    pub struct Acc {
        inputs: AccInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default, ::graph_ui::Interface)]
    pub struct AccInputs {
        pub total: i64,
        pub clicks: graph_std::VecList<i32>,
        pub step: i32,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub struct AccOutputs {
        pub total: i64,
        pub big: bool,
        pub grown: i128,
    }
    impl Acc {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub const fn new(inputs: AccInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from: `total` is the kept value of this
        /// instant.
        pub const fn inputs(&self) -> &AccInputs {
            &self.inputs
        }
        /// Changes the inputs at once; a `total` changed here is the kept value, as if given
        /// anew (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut AccInputs)) {
            f(&mut self.inputs);
        }
        /// `update(|i| i.clicks = v)`.
        pub fn set_clicks(&mut self, v: impl Into<graph_std::VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.clicks = v);
        }
        /// `update(|i| i.step = v)`.
        pub fn set_step(&mut self, v: i32) {
            self.update(|i| i.step = v);
        }
        /// The next instant: the kept `total` becomes what `next.total` is now.
        pub fn step(&mut self) {
            self.inputs.total = self.total();
        }
        /// `total + clicks.len * step`, exact in an `i128`: not worth a cell.
        pub fn grown(&self) -> i128 {
            let AccInputs { total, clicks, step } = &self.inputs;
            i128::from(*total) + clicks.len() as i128 * i128::from(*step)
        }
        /// `next.total`: `grown` when it is an `Int64`, else 0 (what the next instant's
        /// `total` is).
        pub fn total(&self) -> i64 {
            i64::try_from(self.grown()).unwrap_or(0)
        }
        /// `next.total > 5`.
        pub fn big(&self) -> bool {
            self.total() > 5
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> AccOutputs {
            AccOutputs { total: self.total(), big: self.big(), grown: self.grown() }
        }
    }
    ::graph_runtime::impl_graph!(Acc, AccInputs, AccOutputs, Infallible, ok);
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
        let g = Thermostat::new(ThermostatInputs::from_json(&given).unwrap());
        let out = g.to_outputs().to_json().to_string();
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
        assert!(g.on());
        g.update(|i| {
            i.target = 18.0;
            i.mode = Mode::Cool;
        });
        assert_eq!(*g.inputs(), ThermostatInputs { target: 18.0, celsius: 18.0, mode: Mode::Cool });
        assert!(!g.on());
        // the kept `total`: what `next.total` says, at the next instant; given anew, read now
        let mut a = Acc::new(AccInputs { total: 0, clicks: vec![1, 2].into(), step: 1 });
        assert_eq!(a.total(), 2);
        a.step();
        assert_eq!(a.inputs().total, 2);
        assert_eq!(a.total(), 4);
        a.update(|i| {
            i.total = 10;
            i.step = 3;
        });
        assert_eq!(a.total(), 16);
        // out of `Int64`: 0
        a.update(|i| i.total = i64::MAX);
        assert_eq!((a.grown(), a.total(), a.big()), (i64::MAX as i128 + 6, 0, false));
    }
}
