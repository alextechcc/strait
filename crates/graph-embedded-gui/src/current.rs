//! Native renderer for the current-sensor scene.

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    pixelcolor::Rgb565,
    primitives::Rectangle,
};
use graph_embedded_gui::{paint, Command, Region};
use graph_macros::graph;

// Make Cargo rebuild this module when a Graphlang include changes.
const _: [&str; 4] = [
    include_str!("../current-native.graph"),
    include_str!("../current-model.graph"),
    include_str!("../current-layout.graph"),
    include_str!("../display.graph"),
];

mod model {
    use super::graph;

    graph! {
        include "current-native.graph";

        initial_current.build.visible: true;
    }
}

mod layout {
    use super::graph;

    graph! {
        include "display.graph";
        include "current-layout.graph";

        PixelBounds.build.visible: true;
        TextLayout.build.visible: true;
        viewport.build.visible: true;
        background.build.visible: true;
        card_bounds.build.visible: true;
        card_radius.build.visible: true;
        card_color.build.visible: true;
        caption.build.visible: true;
        readout.build.visible: true;
        glyph_width.build.visible: true;
        glyph_height.build.visible: true;

        // The longest Int32 readout is the one for i32::MIN.
        max_readout: MonoText: {
            ..readout,
            text: (current_label: { milliamps: -2147483648 }).text,
        };
        caption_item: MonoText: { ..caption, text: caption_text };
        painted_caption: (paint_list: { view: [caption_item] }).items[0].text;
        painted_caption.build.visible: true;
        card_item: FillRoundedRect: {
            bounds: card_bounds, radius: card_radius, color: card_color,
        };
        readout_is_on_card:
            (opaque_cover: { clip: max_readout.bounds, shape: card_item }).covers and
            ((intersection: { a: max_readout.bounds, b: caption_item.bounds }).value is None);
        readout_is_on_card.build.visible: true;
    }
}

#[cfg(test)]
pub(crate) use model::Out;
pub(crate) use model::{initial_current, App, CurrentSample, Draw, In, Outputs, Repaint};

const fn rectangle(bounds: layout::PixelBounds) -> Rectangle {
    Rectangle::new(
        Point::new(bounds.left, bounds.top),
        Size::new(
            (bounds.right - bounds.left) as u32,
            (bounds.bottom - bounds.top) as u32,
        ),
    )
}

const fn rgb565(raw: u16) -> Rgb565 {
    Rgb565::new(
        (raw >> 11) as u8,
        ((raw >> 5) & 0x3f) as u8,
        (raw & 0x1f) as u8,
    )
}

pub(crate) const VIEWPORT: Rectangle = rectangle(layout::viewport);
const READOUT: Point = Point::new(layout::readout.x, layout::readout.y);
const CARD_COLOR: Rgb565 = rgb565(layout::card_color as u16);
const BACKGROUND: Command<'static> = Command::FillSolid {
    bounds: VIEWPORT,
    color: rgb565(layout::background as u16),
};
const CARD: Command<'static> = Command::FillRoundedRect {
    bounds: rectangle(layout::card_bounds),
    radius: layout::card_radius as u32,
    color: CARD_COLOR,
};
const CAPTION: Command<'static> = Command::DrawMonoText {
    at: Point::new(layout::caption.x, layout::caption.y),
    text: layout::painted_caption,
    color: rgb565(layout::caption.color),
};

fn readout(at: Point, text: &str) -> Command<'_> {
    Command::DrawMonoText {
        at,
        text,
        color: rgb565(layout::readout.color),
    }
}

fn paint_frame<D: DrawTarget<Color = Rgb565>>(
    display: &mut D,
    clip: Rectangle,
    text: &str,
) -> Result<u64, D::Error> {
    paint(
        display,
        &[Region {
            clip,
            commands: &[BACKGROUND, CARD, CAPTION, readout(READOUT, text)],
        }],
    )
}

fn paint_run<D: DrawTarget<Color = Rgb565>>(
    display: &mut D,
    text: &str,
    start: usize,
    end: usize,
) -> Result<u64, D::Error> {
    let at = READOUT + Point::new(start as i32 * layout::glyph_width, 0);
    let clip = VIEWPORT.intersection(&Rectangle::new(
        at,
        Size::new(
            (end - start) as u32 * layout::glyph_width as u32,
            layout::glyph_height as u32,
        ),
    ));
    if !layout::readout_is_on_card {
        return paint_frame(display, clip, text);
    }
    let fill = Command::FillSolid {
        bounds: clip,
        color: CARD_COLOR,
    };
    let end = end.min(text.len());
    let commands = [fill, readout(at, text.get(start..end).unwrap_or(""))];
    let commands = if start < end {
        &commands[..]
    } else {
        &commands[..1]
    };
    paint(display, &[Region { clip, commands }])
}

/// Paint one `Draw` the app sent and return the number of regions and pixels painted.
pub(crate) fn paint_draw<D: DrawTarget<Color = Rgb565>>(
    display: &mut D,
    draw: &Draw,
) -> Result<(usize, u64), D::Error> {
    let Draw { previous, text } = draw;
    let Some(previous) = previous else {
        let area = paint_frame(display, VIEWPORT, text)?;
        return Ok((usize::from(area != 0), area));
    };

    // The app formats an ASCII integer and a fixed suffix. Treat cells vacated by a
    // shorter readout as spaces. The final extra cell closes any trailing run.
    let (mut regions, mut pixels) = (0, 0);
    let cells = previous.len().max(text.len());
    let mut start = None;
    for cell in 0..=cells {
        let old = previous.as_bytes().get(cell).copied().unwrap_or(b' ');
        let new = text.as_bytes().get(cell).copied().unwrap_or(b' ');
        if old != new {
            start.get_or_insert(cell);
        } else if let Some(start) = start.take() {
            let area = paint_run(display, text, start, cell)?;
            regions += usize::from(area != 0);
            pixels += area;
        }
    }
    Ok((regions, pixels))
}

/// The display, as the program's outside thing `display`: each `Draw` the app sends is
/// painted as it is sent. It counts what it painted, and keeps the first error the display
/// gave (after which it paints nothing more).
pub(crate) struct Panel<'d, D: DrawTarget<Color = Rgb565>> {
    display: &'d mut D,
    regions: usize,
    pixels: u64,
    error: Option<D::Error>,
}

impl<'d, D: DrawTarget<Color = Rgb565>> Panel<'d, D> {
    pub(crate) fn new(display: &'d mut D) -> Self {
        Self {
            display,
            regions: 0,
            pixels: 0,
            error: None,
        }
    }

    /// The regions and pixels painted, or the display's first error.
    pub(crate) fn finish(self) -> Result<(usize, u64), D::Error> {
        match self.error {
            Some(error) => Err(error),
            None => Ok((self.regions, self.pixels)),
        }
    }
}

impl<D: DrawTarget<Color = Rgb565>> Outputs for Panel<'_, D> {
    fn draw(&mut self, e: Draw) {
        if self.error.is_some() {
            return;
        }
        match paint_draw(self.display, &e) {
            Ok((regions, pixels)) => {
                self.regions += regions;
                self.pixels += pixels;
            }
            Err(error) => self.error = Some(error),
        }
    }
}
