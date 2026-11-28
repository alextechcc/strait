//! Target: a device app (the events design of 2026-11-28, "Libraries"): nothing about the
//! host is special to HTML. A device library (`knob.graph`, its crate `knob`) declares its
//! host as data, `device: Host: { rust: "knob::DeviceApp", things: Knob, events: KnobEvent,
//! commands: SetLed }`, and the generator writes the same three things it writes for a page:
//!
//! - **`In` by path, with the library's kinds**: `volume` is a `Knob`, so `In::Volume` carries
//!   `knob::KnobEvent`, the crate's type for the library's set.
//! - **`impl knob::DeviceApp for App`**: `LISTEN` (the knob's kinds the program reads, and the
//!   fields read: `position`), and the routing from the knob's path to its `In`.
//! - **Commands to the host's things go to the host**: `mute_led` sends `SetLed: { to: volume
//!   }`, a command (the host's `commands`) to one of its things, so it goes to the host's sink
//!   with the knob's path; `TooLoud: { to: pager }` goes to `Outputs`.
//! - **`Changed: { of: volume.muted }`**: `muted` is a flipped `bool`, which changes with every
//!   press, so the press's arm sends without comparing. The first look (before any event,
//!   `old` `None`) sends `SetLed: { on: false }`: `start`, which the host trait has too, and
//!   the host calls once.
//!
//! `knob` below stands for the device library's crate, as it would be written by hand: its
//! kinds and its host trait, of the shape every host trait has (`graph_runtime::host`).

/// The device library, `knob.graph`.
pub const LIBRARY: &str = r#"Turned:    { id, position: Int32 };
Pressed:   { id };
KnobEvent: Turned | Pressed;
SetLed:    { id, on: Bool };
Knob:      EventHandler: { receive: None | KnobEvent };
device:    Host: { rust: "knob::DeviceApp", things: Knob, events: KnobEvent, commands: SetLed };
"#;

/// The program this is the target of.
pub const PROGRAM: &str = r#"include "knob.graph";

volume: Knob: {
    id,
    level: match receive { t: Turned => t.position, None => 0, _ => history[1].level },
    muted: [p for p: Pressed in received].len % 2 == 1,
};
mute_led: EventHandler: { id, receive: None | (Changed: { of: volume.muted }),
    send: match receive { c: Changed => SetLed: { to: volume, on: c.new }, None => None } };

TooLoud: { id, level: Int32 };
pager:   Entity: { id };
loud: EventHandler: { id, receive: None | (Changed: { of: volume.level > 80 }),
    send: match receive { Changed: { new: true } => TooLoud: { to: pager, level: volume.level }, _ => None } };
"#;

/// The device library's crate, written by hand once for every program that includes it.
pub mod knob {
    pub use graph_runtime::host::{Listen, Step};

    /// `Turned`.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Turned {
        pub position: i32,
    }

    /// `KnobEvent`: what a knob reports.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum KnobEvent {
        Turned(Turned),
        Pressed,
    }

    /// `SetLed`: a command to a knob.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SetLed {
        pub on: bool,
    }

    /// A program that runs on the device: what the generator writes for a program that
    /// includes `knob.graph`.
    pub trait DeviceApp<O: ?Sized = ()> {
        /// The knobs the program reads, and what crosses.
        const LISTEN: &'static [Listen];
        /// What the program sends before any event; the host calls it once.
        fn start(&mut self, commands: &mut impl FnMut(&[Step], SetLed), out: &mut O) {
            let _ = (commands, out);
        }
        /// An event the knob at `at` reported; the commands go to `commands`, with the path
        /// of the knob each is for.
        fn device(&mut self, at: &[Step], event: KnobEvent, commands: &mut impl FnMut(&[Step], SetLed), out: &mut O);
    }
}

use knob::{DeviceApp, KnobEvent, Listen, SetLed, Step};

/// `volume`, along a path.
const VOLUME: Step = Step::Name("volume");

/// `volume.level > 80`'s number.
const LOUD: i32 = 80;

/// `TooLoud`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TooLoud {
    pub level: i32,
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `volume`.
    Volume(KnobEvent),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `TooLoud: { to: pager, level }`, from `loud`.
    fn too_loud(&mut self, e: TooLoud);
}

/// Every event sent outside, as one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    TooLoud(TooLoud),
}

impl<F: FnMut(Out)> Outputs for F {
    fn too_loud(&mut self, e: TooLoud) {
        self(Out::TooLoud(e));
    }
}

/// The program running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `volume.level`.
    volume_level: i32,
    /// `volume.muted`: an odd number of presses.
    volume_muted: bool,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { volume_level: 0, volume_muted: false }
    }

    /// Sends what the program sends before any event: the first look at `volume.muted`.
    pub fn start(&mut self, device: &mut impl FnMut(&[Step], SetLed), _out: &mut impl Outputs) {
        device(&[VOLUME], SetLed { on: false });
    }

    /// Hands in one event and handles what it causes: commands to the knobs go to `device`,
    /// what goes to the program's own outside things to `out`.
    pub fn handle(&mut self, e: In, device: &mut impl FnMut(&[Step], SetLed), out: &mut impl Outputs) {
        match e {
            In::Volume(KnobEvent::Turned(t)) => {
                let was = self.volume_level;
                self.volume_level = t.position;
                // `loud` hears `volume.level > 80`'s change
                let (loud_was, loud) = (was > LOUD, self.volume_level > LOUD);
                if loud && !loud_was {
                    out.too_loud(TooLoud { level: self.volume_level });
                }
            }
            In::Volume(KnobEvent::Pressed) => {
                self.volume_muted = !self.volume_muted;
                // `mute_led` hears `volume.muted` change, as it does with every press
                device(&[VOLUME], SetLed { on: self.volume_muted });
            }
        }
    }
}

impl<O: Outputs> DeviceApp<O> for App {
    const LISTEN: &'static [Listen] = &[
        Listen { at: &[Some(VOLUME)], kind: "Turned", only: &[], fields: &["position"] },
        Listen { at: &[Some(VOLUME)], kind: "Pressed", only: &[], fields: &[] },
    ];

    fn start(&mut self, commands: &mut impl FnMut(&[Step], SetLed), out: &mut O) {
        App::start(self, commands, out);
    }

    fn device(&mut self, at: &[Step], event: KnobEvent, commands: &mut impl FnMut(&[Step], SetLed), out: &mut O) {
        let e = match at {
            [VOLUME] => In::Volume(event),
            // a knob the program has no thing for
            _ => return,
        };
        self.handle(e, commands, out);
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use knob::Turned;

    fn sent(app: &mut App, at: &[Step], e: KnobEvent) -> (Vec<(Vec<Step>, SetLed)>, Vec<Out>) {
        let (mut commands, mut out) = (Vec::new(), Vec::new());
        app.device(at, e, &mut |to: &[Step], c| commands.push((to.to_vec(), c)), &mut |o| out.push(o));
        (commands, out)
    }

    /// A press lights the knob's LED and the next puts it out; turning past 80 pages, once.
    #[test]
    fn the_knob_drives_its_led_and_the_pager() {
        let mut app = App::new();
        let mut first = Vec::new();
        let mut nothing: fn(Out) = |_| {};
        DeviceApp::start(&mut app, &mut |to: &[Step], c| first.push((to.to_vec(), c)), &mut nothing);
        assert_eq!(first, [(vec![VOLUME], SetLed { on: false })]);
        let turn = |position| KnobEvent::Turned(Turned { position });
        assert_eq!(sent(&mut app, &[VOLUME], KnobEvent::Pressed), (vec![(vec![VOLUME], SetLed { on: true })], vec![]));
        assert_eq!(sent(&mut app, &[VOLUME], KnobEvent::Pressed).0, [(vec![VOLUME], SetLed { on: false })]);
        assert_eq!(sent(&mut app, &[VOLUME], turn(50)), (vec![], vec![]));
        assert_eq!(sent(&mut app, &[VOLUME], turn(90)).1, [Out::TooLoud(TooLoud { level: 90 })]);
        assert_eq!(sent(&mut app, &[VOLUME], turn(95)).1, []);
        assert_eq!(sent(&mut app, &[VOLUME], turn(10)).1, []);
        assert_eq!(sent(&mut app, &[VOLUME], turn(81)).1, [Out::TooLoud(TooLoud { level: 81 })]);
        // a knob the program does not have
        assert_eq!(sent(&mut app, &[Step::Name("bass")], turn(99)), (vec![], vec![]));
        assert_eq!(app.volume_level, 81);
    }

    /// What the device reports is read against `LISTEN` as a page's is.
    #[test]
    fn the_path_is_read_against_listen() {
        let listen = <App as DeviceApp<fn(Out)>>::LISTEN;
        assert_eq!(knob::Step::Name("volume"), VOLUME);
        assert_eq!(graph_runtime::host::read_path(listen, "Turned", &["volume"]), Some(vec![VOLUME]));
        assert_eq!(graph_runtime::host::read_path(listen, "Turned", &["bass"]), None);
    }
}
