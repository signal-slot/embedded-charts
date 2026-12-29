//! Axis labels are drawn in the colour of their `LabelStyle`.

use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisStyle, LabelStyle, LinearAxis,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: i32 = 160;
const H: i32 = 120;
const BACK: Rgb565 = Rgb565::new(3, 9, 5);

/// In-memory display; pixels outside it are dropped.
#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Self(vec![BACK; (W * H) as usize])
    }
    fn count(&self, color: Rgb565) -> usize {
        self.0.iter().filter(|c| **c == color).count()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
                self.0[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

fn draw(style: AxisStyle<Rgb565>, orientation: AxisOrientation, position: AxisPosition) -> Fb {
    let mut fb = Fb::new();
    LinearAxis::<f32, Rgb565>::new(0.0, 50.0, orientation, position)
        .with_style(style)
        .draw(
            Rectangle::new(Point::new(40, 30), Size::new(80, 60)),
            &mut fb,
        )
        .unwrap();
    fb
}

const SIDES: [(AxisOrientation, AxisPosition); 4] = [
    (AxisOrientation::Horizontal, AxisPosition::Bottom),
    (AxisOrientation::Horizontal, AxisPosition::Top),
    (AxisOrientation::Vertical, AxisPosition::Left),
    (AxisOrientation::Vertical, AxisPosition::Right),
];

#[test]
fn labels_have_the_color_of_their_style() {
    for (orientation, position) in SIDES {
        let black = draw(AxisStyle::new(), orientation, position);
        let white = draw(
            AxisStyle::new().with_labels(LabelStyle::new(Rgb565::WHITE)),
            orientation,
            position,
        );
        assert!(black.count(Rgb565::BLACK) > 0, "{position:?}");
        assert_eq!(white.count(Rgb565::BLACK), 0, "{position:?}");
        // The same picture, with white in place of black.
        let recolored: Vec<Rgb565> = black
            .0
            .iter()
            .map(|c| {
                if *c == Rgb565::BLACK {
                    Rgb565::WHITE
                } else {
                    *c
                }
            })
            .collect();
        assert!(white.0 == recolored, "{position:?}");
    }
}

#[test]
fn every_preset_still_draws_black_labels() {
    for style in [
        AxisStyle::new(),
        AxisStyle::minimal(),
        AxisStyle::professional(),
    ] {
        for (orientation, position) in SIDES {
            assert_eq!(style.labels.color, Rgb565::BLACK);
            let explicit = style.clone().with_labels(LabelStyle::new(Rgb565::BLACK));
            assert!(
                draw(style.clone(), orientation, position) == draw(explicit, orientation, position)
            );
        }
    }
}
