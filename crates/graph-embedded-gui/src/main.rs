//! Desktop host for the Graphlang current-sensor display.

mod current;

use current::{initial_current, paint_events, App, In, Out, To, VIEWPORT};
use embedded_graphics::{geometry::Point, pixelcolor::Rgb565};
use embedded_graphics_simulator::{
    sdl2::Keycode, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};
use std::{error::Error, thread, time::Duration};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn start() -> Result<(App, SimulatorDisplay<Rgb565>)> {
    let (app, startup) = App::new();
    if VIEWPORT.top_left != Point::zero() || VIEWPORT.is_zero_sized() {
        return Err("expected a nonempty viewport starting at (0, 0)".into());
    }
    let mut display = SimulatorDisplay::new(VIEWPORT.size);
    paint_events(&mut display, &startup)?;
    Ok((app, display))
}

fn sample(app: &mut App, milliamps: i32) -> Vec<Out> {
    app.handle(In::CurrentSample {
        to: To::Sensor,
        milliamps,
    })
}

fn main() -> Result<()> {
    let (mut app, mut display) = start()?;
    let settings = OutputSettingsBuilder::new().scale(4).build();
    let mut window = Window::new("Graphlang current sensor", &settings);
    window.update(&display);
    println!("1: 125 mA   2: 129 mA   3: 9 mA   Up/Down: +/-1 mA   Esc: quit");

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
                SimulatorEvent::KeyDown { keycode, .. } => {
                    current = match keycode {
                        Keycode::Num1 => 125,
                        Keycode::Num2 => 129,
                        Keycode::Num3 => 9,
                        Keycode::Up => current.saturating_add(1),
                        Keycode::Down => current.saturating_sub(1),
                        _ => continue,
                    };
                    let events = sample(&mut app, current);
                    let (regions, pixels) = paint_events(&mut display, &events)?;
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
    use embedded_graphics::geometry::OriginDimensions;

    #[test]
    fn direct_scene_change_matches_the_watch_output() {
        let (mut watched, _) = App::new();
        let (mut direct, _) = App::new();
        let old = initial_current;
        let new = 125;
        assert_eq!(
            sample(&mut watched, new),
            direct.handle(In::CurrentChanged {
                to: To::Screen,
                old: Some(old),
                new,
            })
        );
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
            let events = sample(&mut app, reading);
            assert_eq!(events.is_empty(), expected_pixels == 0);
            assert_eq!(
                paint_events(&mut display, &events)?,
                (expected_regions, expected_pixels),
                "wrong damage for {reading} mA"
            );

            let events = app.handle(In::Repaint { to: To::Screen });
            let mut full = SimulatorDisplay::new(display.size());
            assert_eq!(
                paint_events(&mut full, &events)?,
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
