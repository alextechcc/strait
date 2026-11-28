//! Desktop host for the Graphlang current-sensor display.

mod current;

use current::{initial_current, App, CurrentSample, In, Panel, Repaint, VIEWPORT};
use embedded_graphics::{draw_target::DrawTarget, geometry::Point, pixelcolor::Rgb565};
use embedded_graphics_simulator::{
    sdl2::Keycode, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};
use std::{error::Error, thread, time::Duration};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn start() -> Result<(App, SimulatorDisplay<Rgb565>)> {
    if VIEWPORT.top_left != Point::zero() || VIEWPORT.is_zero_sized() {
        return Err("expected a nonempty viewport starting at (0, 0)".into());
    }
    let mut app = App::new();
    let mut display = SimulatorDisplay::new(VIEWPORT.size);
    let mut panel = Panel::new(&mut display);
    app.start(&mut panel);
    panel.finish()?;
    Ok((app, display))
}

/// Hand `e` in, painting what the app sends on `display`: the regions and pixels painted.
fn handle<D: DrawTarget<Color = Rgb565>>(
    app: &mut App,
    display: &mut D,
    e: In,
) -> std::result::Result<(usize, u64), D::Error> {
    let mut panel = Panel::new(display);
    app.handle(e, &mut panel);
    panel.finish()
}

fn sample(milliamps: i32) -> In {
    In::Sensor(CurrentSample { milliamps })
}

fn main() -> Result<()> {
    let (mut app, mut display) = start()?;
    let settings = OutputSettingsBuilder::new().scale(4).build();
    let mut window = Window::new("Graphlang current sensor", &settings);
    window.update(&display);
    println!("1: 125 mA   2: 129 mA   3: 9 mA   Up/Down: +/-1 mA   R: repaint   Esc: quit");

    let mut current = initial_current;
    loop {
        let mut changed = false;
        for event in window.events() {
            match event {
                SimulatorEvent::Quit
                | SimulatorEvent::KeyDown {
                    keycode: Keycode::Escape,
                    ..
                } => {
                    return Ok(());
                }
                SimulatorEvent::KeyDown {
                    keycode: Keycode::R,
                    ..
                } => {
                    let (regions, pixels) = handle(&mut app, &mut display, In::Screen(Repaint))?;
                    println!("repaint | {regions} region(s), {pixels} px");
                    changed |= pixels != 0;
                }
                SimulatorEvent::KeyDown { keycode, .. } => {
                    current = match keycode {
                        Keycode::Num1 => 125,
                        Keycode::Num2 => 129,
                        Keycode::Num3 => 9,
                        Keycode::Up => current.saturating_add(1),
                        Keycode::Down => current.saturating_sub(1),
                        _ => continue,
                    };
                    let (regions, pixels) = handle(&mut app, &mut display, sample(current))?;
                    println!("{current} mA | {regions} dirty region(s), {pixels} px");
                    changed |= pixels != 0;
                }
                _ => {}
            }
        }
        if changed {
            window.update(&display);
        }
        thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::current::{Draw, Out};
    use embedded_graphics::geometry::OriginDimensions;

    /// What the app sends for `e`, as values.
    fn sent(app: &mut App, e: In) -> Vec<Out> {
        let mut out = Vec::new();
        app.handle(e, &mut |o| out.push(o));
        out
    }

    fn draw(previous: Option<&str>, text: &str) -> Out {
        Out::Draw(Draw {
            previous: previous.map(str::to_string),
            text: text.to_string(),
        })
    }

    /// The first look draws the whole readout; each change of the current draws the old and
    /// new text, a reading that changes nothing draws nothing, and `Repaint` the whole frame.
    #[test]
    fn samples_send_the_readouts_drawing_commands() {
        let mut app = App::new();
        let mut first = Vec::new();
        app.start(&mut |o| first.push(o));
        assert_eq!(first, [draw(None, &format!("{initial_current} mA"))]);
        assert_eq!(sent(&mut app, sample(125)), [draw(Some("0 mA"), "125 mA")]);
        assert_eq!(sent(&mut app, sample(125)), []);
        assert_eq!(sent(&mut app, sample(-9)), [draw(Some("125 mA"), "-9 mA")]);
        assert_eq!(sent(&mut app, In::Screen(Repaint)), [draw(None, "-9 mA")]);
    }

    #[test]
    fn partial_updates_match_a_full_embedded_graphics_frame() -> Result<()> {
        let (mut app, mut display) = start()?;
        for (reading, expected_regions, expected_pixels) in [
            (125, 1, 360),
            (129, 1, 60),
            (9, 1, 360),
            (9, 0, 0),
            (12345, 2, 420),
            (92349, 2, 120),
            (i32::MIN, 4, 660),
        ] {
            assert_eq!(
                handle(&mut app, &mut display, sample(reading))?,
                (expected_regions, expected_pixels),
                "wrong damage for {reading} mA"
            );

            let mut full = SimulatorDisplay::new(display.size());
            assert_eq!(
                handle(&mut app, &mut full, In::Screen(Repaint))?,
                (
                    1,
                    u64::from(VIEWPORT.size.width) * u64::from(VIEWPORT.size.height)
                )
            );
            assert!(
                display.diff(&full).is_none(),
                "pixels differ at {reading} mA"
            );
        }
        Ok(())
    }
}
