//! Target: a current readout on a small display (`crates/graph-embedded-gui`'s
//! `current-native.graph`, with its library inlined): a sensor that keeps the newest reading,
//! and a screen that sends the display its readout as the reading changes. Hand-written
//! first; the generator is to be changed to match.
//!
//! - **A field that may be `None` is an `Option`** of the Rust type its other set has:
//!   `previous: Str | None` is `Option<String>`, as a kind's field (`Draw`).
//! - **`Changed`'s `old` after the first look is the value before**, not an `Option`: the
//!   first look (`old` `None`) is `start`, known when compiling (`previous: None`, `"0 mA"`);
//!   in `handle` the value before is the local `sensor_current`, so `match c.old { None =>
//!   None, old: Int32 => … }` is the second arm alone, `Some(format!(…))`, with no `match`
//!   on a `Some` the code has just made.
//! - **The display is an outside thing** (`display: Entity: { id }`), so a `Draw` goes to
//!   `Outputs::draw`: the host paints it as it is sent (`graph-embedded-gui`'s `Panel`).
//! - **`Repaint` is the screen's own input** (`In::Screen(Repaint)`, a unit struct); its arm
//!   reads `sensor.current` where it is kept.

/// The program this is the target of.
pub const PROGRAM: &str = r#"CurrentSample: { id, milliamps: Int32 };
CurrentSensor: EventHandler: {
    receive: None | CurrentSample,
    current: match receive { None => 0, s: CurrentSample => s.milliamps },
};
sensor:  CurrentSensor: { id };
display: Entity: { id };

label:   { milliamps: Int32, text: f"{milliamps} mA" };
Repaint: { id };
Draw:    { id, previous: Str | None, text: Str };
screen: EventHandler: {
    id,
    receive: None | Repaint | (Changed: { of: sensor.current }),
    send: match receive {
        c: Changed => Draw: {
            to: display,
            previous: match c.old {
                None       => None,
                old: Int32 => (label: { milliamps: old }).text,
            },
            text: (label: { milliamps: c.new }).text,
        },
        _: Repaint => Draw: {
            to:       display,
            previous: None,
            text:     (label: { milliamps: sensor.current }).text,
        },
        _ => None,
    },
};
"#;

/// `CurrentSample`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CurrentSample {
    pub milliamps: i32,
}

/// `Repaint`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Repaint;

/// `Draw`: the readout's text, and the text it replaces (`None`: paint the frame whole).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Draw {
    pub previous: Option<String>,
    pub text: String,
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `sensor`.
    Sensor(CurrentSample),
    /// Into `screen`.
    Screen(Repaint),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `Draw: { to: display, … }`, from `screen`.
    fn draw(&mut self, e: Draw);
}

/// Every event sent outside, as one value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Draw(Draw),
}

impl<F: FnMut(Out)> Outputs for F {
    fn draw(&mut self, e: Draw) {
        self(Out::Draw(e));
    }
}

/// The program running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `sensor.current`.
    sensor_current: i32,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { sensor_current: 0 }
    }

    /// Sends what the program sends before any event: the first look at `sensor.current`,
    /// with nothing before it.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.draw(Draw { previous: None, text: "0 mA".to_string() });
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        let sensor_current = self.sensor_current;
        match e {
            In::Sensor(s) => {
                self.sensor_current = s.milliamps;
                // `screen` hears `sensor.current`'s change
                if self.sensor_current != sensor_current {
                    out.draw(Draw {
                        previous: Some(format!("{} mA", sensor_current)),
                        text: format!("{} mA", self.sensor_current),
                    });
                }
            }
            In::Screen(Repaint) => out.draw(Draw { previous: None, text: format!("{} mA", self.sensor_current) }),
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn draw(previous: Option<&str>, text: &str) -> Out {
        Out::Draw(Draw { previous: previous.map(str::to_string), text: text.to_string() })
    }

    /// The first look draws the frame; a change draws the old text and the new; a reading
    /// that changes nothing draws nothing; a repaint draws the frame.
    #[test]
    fn the_readout_follows_the_sensor() {
        let mut app = App::new();
        let mut first = Vec::new();
        app.start(&mut |o| first.push(o));
        assert_eq!(first, [draw(None, "0 mA")]);
        let script = [
            (In::Sensor(CurrentSample { milliamps: 125 }), vec![draw(Some("0 mA"), "125 mA")]),
            (In::Sensor(CurrentSample { milliamps: 125 }), vec![]),
            (In::Screen(Repaint), vec![draw(None, "125 mA")]),
            (In::Sensor(CurrentSample { milliamps: -9 }), vec![draw(Some("125 mA"), "-9 mA")]),
        ];
        for (e, sent) in script {
            let mut out = Vec::new();
            app.handle(e, &mut |o| out.push(o));
            assert_eq!(out, sent, "{e:?}");
        }
    }
}
