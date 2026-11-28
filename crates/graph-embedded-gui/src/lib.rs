//! Replays typed display commands through embedded-graphics.
//!
//! Use [paint] to replay clipped regions on a retained RGB565 target. Run the compiled
//! Graphlang demo with `cargo run -p graph-embedded-gui --features desktop`. Nothing here
//! needs `std` or an allocator.

#![no_std]

use embedded_graphics::{
    draw_target::{DrawTarget, DrawTargetExt},
    geometry::{Point, Size},
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    primitives::{Primitive, PrimitiveStyle, Rectangle, RoundedRectangle},
    text::{Baseline, Text},
    Drawable,
};

/// One display command. Text uses the ASCII 6×10 font and a top baseline.
#[derive(Clone, Copy, Debug)]
pub enum Command<'a> {
    FillSolid {
        bounds: Rectangle,
        color: Rgb565,
    },
    FillRoundedRect {
        bounds: Rectangle,
        radius: u32,
        color: Rgb565,
    },
    DrawMonoText {
        at: Point,
        text: &'a str,
        color: Rgb565,
    },
}

/// The ordered commands for one clipped rectangle of the display.
pub struct Region<'a> {
    pub clip: Rectangle,
    pub commands: &'a [Command<'a>],
}

/// Replay the batch on a retained RGB565 target and return the area repainted in pixels.
pub fn paint<D>(display: &mut D, regions: &[Region<'_>]) -> Result<u64, D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let mut pixels = 0;
    for region in regions {
        let clip = region.clip.intersection(&display.bounding_box());
        if clip.is_zero_sized() {
            continue;
        }
        let mut target = display.clipped(&clip);
        for &command in region.commands {
            match command {
                Command::FillSolid { bounds, color } => target.fill_solid(&bounds, color)?,
                Command::FillRoundedRect {
                    bounds,
                    radius,
                    color,
                } => {
                    RoundedRectangle::with_equal_corners(bounds, Size::new_equal(radius))
                        .into_styled(PrimitiveStyle::with_fill(color))
                        .draw(&mut target)?;
                }
                Command::DrawMonoText { at, text, color } => {
                    Text::with_baseline(
                        text,
                        at,
                        MonoTextStyle::new(&FONT_6X10, color),
                        Baseline::Top,
                    )
                    .draw(&mut target)?;
                }
            }
        }
        pixels += u64::from(clip.size.width) * u64::from(clip.size.height);
    }
    Ok(pixels)
}
