//! Draws vertical axes through the public API with labels of 1 to 6 characters
//! and measures where the labels are. See README.md; check.sh reads SUMMARY.

use embedded_charts::{
    axes::{
        presets, Axis, AxisOrientation, AxisPosition, AxisStyle, AxisValue, LinearAxis, TickStyle,
    },
    math::Math,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeMap;

const LINE: Rgb565 = Rgb565::RED;
const TICK: Rgb565 = Rgb565::GREEN;
/// The library draws labels in black.
const LABEL: Rgb565 = Rgb565::BLACK;

/// An axis value whose label always has `N` characters. The bottom row of a
/// "2", which lies in the row of the tick mark, has no gaps.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Wide<const N: usize>(f32);

impl<const N: usize> core::fmt::Display for Wide<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl<const N: usize> AxisValue for Wide<N> {
    fn to_f32(self) -> f32 {
        self.0
    }
    fn from_f32(value: f32) -> Self {
        Self(value)
    }
    fn nice_step(range: Self) -> Self {
        Self(f32::nice_step(range.0))
    }
    fn format(&self) -> heapless::String<16> {
        heapless::String::try_from(&"222222"[..N]).unwrap()
    }
}

/// A display that remembers every colour drawn at a pixel.
struct Layers {
    size: Size,
    at: BTreeMap<(i32, i32), Vec<Rgb565>>,
}

impl OriginDimensions for Layers {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Layers {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let area = self.bounding_box();
        for Pixel(p, colour) in pixels {
            if area.contains(p) {
                self.at.entry((p.x, p.y)).or_default().push(colour);
            }
        }
        Ok(())
    }
}

/// Label pixels on tick marks, on the axis line and in the plot area, and the
/// nearest and farthest label column, counted outwards from the axis.
#[derive(Clone, Copy)]
struct Found {
    tick: usize,
    line: usize,
    plot: usize,
    near: i32,
    far: i32,
}

impl Found {
    fn overlaps_axis(&self) -> bool {
        self.line + self.plot > 0
    }
}

/// Draws `axis` with `margin` pixels between it and the edge of the display.
fn draw<T: AxisValue>(axis: LinearAxis<T, Rgb565>, margin: u32) -> Found {
    let mut style = axis.style().clone();
    style.axis_line.color = LINE;
    style.major_ticks.line.color = TICK;
    style.minor_ticks.line.color = TICK;
    let right = axis.position() == AxisPosition::Right;
    let x = if right { 0 } else { margin as i32 };
    let viewport = Rectangle::new(Point::new(x, 20), Size::new(100, 80));
    let mut layers = Layers {
        size: Size::new(margin + 100, 120),
        at: BTreeMap::new(),
    };
    axis.with_style(style).draw(viewport, &mut layers).unwrap();
    let mut found = Found {
        tick: 0,
        line: 0,
        plot: 0,
        near: i32::MAX,
        far: i32::MIN,
    };
    for (&(px, _), colours) in &layers.at {
        if colours.contains(&LABEL) {
            let out = if right { px - 99 } else { x - px };
            found.tick += usize::from(colours.contains(&TICK));
            found.line += usize::from(colours.contains(&LINE));
            found.plot += usize::from(out <= 0);
            found.near = found.near.min(out);
            found.far = found.far.max(out);
        }
    }
    assert!(found.near <= found.far, "no label was drawn");
    found
}

fn of_width(width: u32, side: AxisPosition, style: &AxisStyle<Rgb565>, margin: u32) -> Found {
    macro_rules! widths {
        ($($n:literal)*) => { match width {
            $($n => draw(LinearAxis::new(Wide::<$n>(0.0), Wide(4.0), AxisOrientation::Vertical, side)
                .with_style(style.clone()), margin),)*
            _ => unreachable!(),
        } };
    }
    widths!(1 2 3 4 5 6)
}

/// Pixels that the axis line covers beside its centre on the label's side.
fn half_line(side: AxisPosition, style: &AxisStyle<Rgb565>) -> i32 {
    let width = style.axis_line.width as i32;
    if side == AxisPosition::Right {
        width / 2
    } else {
        (width - 1).max(0) / 2
    }
}

/// `label_offset` that keeps labels of up to `chars` characters clear of the
/// tick marks and the line, and the margin that they need: README.md, Settings.
fn setting(chars: u32, side: AxisPosition, style: &AxisStyle<Rgb565>) -> (u32, u32) {
    let mut reach = half_line(side, style) as u32;
    if side != AxisPosition::Right && style.major_ticks.visible {
        reach = reach.max(style.major_ticks.length);
    }
    (reach + 3 * chars + 1, reach + 6 * chars)
}

fn main() {
    println!("backend={}", core::any::type_name_of_val(&Math::backend()));

    let default = AxisStyle::<Rgb565>::new;
    let mut styles = vec![
        ("default".to_string(), default()),
        ("minimal".to_string(), AxisStyle::minimal()),
        ("professional".to_string(), AxisStyle::professional()),
    ];
    for offset in [0, 4, 6, 10, 12, 15, 20, 30] {
        styles.push((
            format!("default, offset {offset}"),
            default().with_label_offset(offset),
        ));
    }
    let mut ticks_2 = default().with_label_offset(10);
    ticks_2.major_ticks.length = 2;
    ticks_2.axis_line.width = 1;
    styles.push((
        "line 1, ticks 2, offset 10 (docs/DISPLAYS.md)".into(),
        ticks_2,
    ));
    let mut line_2 = default();
    line_2.axis_line.width = 2;
    styles.push(("default, line 2".into(), line_2));
    let mut no_line = AxisStyle::minimal();
    no_line.axis_line.width = 0;
    styles.push(("minimal, line 0".into(), no_line));
    let no_ticks = default().with_major_ticks(TickStyle::new(TICK, 10).hidden());
    styles.push(("default, no ticks".into(), no_ticks));

    // Labels on the line or in the plot area; labels that were clear of both
    // and are not where `label_offset` puts them; settings that do not work.
    let (mut overlaps, mut moved, mut settings) = (0, 0, 0);
    println!("\nLabel pixels on tick/line/plot area, and label columns outwards from the axis");
    // Bottom is not a place for a vertical axis; it is drawn as Left
    for side in [
        AxisPosition::Left,
        AxisPosition::Right,
        AxisPosition::Bottom,
    ] {
        for (name, style) in &styles {
            println!("{side:?}, {name}");
            for chars in 1..=6 {
                let found = of_width(chars, side, style, 100);
                let half = 3 * chars as i32 - 1;
                assert_eq!(found.far - found.near, 2 * half, "a label is cut");
                let centred = style.label_offset as i32 - half;
                overlaps += usize::from(found.overlaps_axis());
                let was_clear = centred > half_line(side, style).max(0);
                moved += usize::from(was_clear && found.near != centred);
                println!(
                    "  {chars}: {:3}/{:3}/{:3}  {:4}..{:<3}{}",
                    found.tick,
                    found.line,
                    found.plot,
                    found.near,
                    found.far,
                    if found.overlaps_axis() { " AXIS" } else { "" },
                );
            }
        }
    }

    println!("\nSettings: label_offset and margin for labels of up to n characters");
    for side in [AxisPosition::Left, AxisPosition::Right] {
        for (name, style) in &styles[..3] {
            for most in 2..=6 {
                let (offset, margin) = setting(most, side, style);
                let set = style.clone().with_label_offset(offset);
                let bad = (1..=most).any(|chars| {
                    let found = of_width(chars, side, &set, margin);
                    let ink = 6 * chars as i32 - 2;
                    found.tick > 0 || found.overlaps_axis() || found.far - found.near != ink
                });
                settings += usize::from(bad);
                let state = if bad { "WRONG" } else { "ok" };
                println!("  {side:?}, {name}, {most}: offset {offset}, margin {margin} {state}");
            }
        }
    }

    println!("\nReal axes");
    let mut real = |name: &str, axis: LinearAxis<f32, Rgb565>| {
        let found = draw(axis, 100);
        overlaps += usize::from(found.overlaps_axis());
        println!(
            "  {name}: {}/{}/{}  {}..{}{}",
            found.tick,
            found.line,
            found.plot,
            found.near,
            found.far,
            if found.overlaps_axis() { " AXIS" } else { "" },
        );
    };
    real(
        "presets::percentage_axis",
        presets::percentage_axis().build().unwrap(),
    );
    for (min, max) in [
        (0.0, 1.0),
        (0.0, 10.0),
        (0.0, 50.0),
        (-50.0, 50.0),
        (0.0, 1000.0),
    ] {
        for (name, builder) in [
            ("y_axis_left", presets::y_axis_left(min, max)),
            ("minimal_y_axis", presets::minimal_y_axis(min, max)),
            (
                "professional_y_axis",
                presets::professional_y_axis(min, max),
            ),
        ] {
            real(&format!("{name}({min}, {max})"), builder.build().unwrap());
        }
    }

    println!("\nSUMMARY overlaps={overlaps} moved={moved} settings={settings}");
}
