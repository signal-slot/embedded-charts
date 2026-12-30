//! Assertions for the pie.rs mutants the first survey did not reach.
#![cfg(feature = "pie")]
use embedded_charts::chart::LabelStyle;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::Rgb565;

#[test]
fn accessors_set_center() {
    let mut chart: PieChart<Rgb565> = PieChart::new(Point::zero(), 10);
    chart.set_center(Point::new(7, -3));
    assert_eq!(chart.center(), Point::new(7, -3));
}

#[test]
#[allow(clippy::field_reassign_with_default)]
fn accessors_set_config() {
    let mut chart: PieChart<Rgb565> = PieChart::new(Point::zero(), 10);
    let mut config: ChartConfig<Rgb565> = ChartConfig::default();
    config.background_color = Some(Rgb565::CYAN);
    chart.set_config(config);
    assert_eq!(chart.config().background_color, Some(Rgb565::CYAN));
}

#[test]
fn builder_keeps_labels_and_border() {
    let labels = LabelStyle {
        visible: true,
        show_percentage: false,
        show_values: true,
        offset: 23,
    };
    let mut border: embedded_charts::style::BorderStyle<Rgb565> = Default::default();
    border.line.color = Rgb565::MAGENTA;
    border.line.width = 3;
    let chart: PieChart<Rgb565> = PieChart::builder()
        .labels(labels)
        .with_border(border)
        .build()
        .unwrap();
    assert_eq!(chart.style().labels, labels);
    let got = chart.style().border.expect("border kept");
    assert_eq!((got.line.color, got.line.width), (Rgb565::MAGENTA, 3));
}

#[cfg(feature = "anti-aliasing")]
mod anti_aliased {
    use super::*;
    use embedded_graphics::{prelude::*, primitives::Rectangle, Pixel};
    use std::collections::BTreeMap;

    /// Records the pixels inside `bb` and every area that was filled.
    struct Rec {
        bb: Rectangle,
        px: BTreeMap<(i32, i32), Rgb565>,
        areas: Vec<Rectangle>,
    }
    impl Dimensions for Rec {
        fn bounding_box(&self) -> Rectangle {
            self.bb
        }
    }
    impl DrawTarget for Rec {
        type Color = Rgb565;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            p: I,
        ) -> Result<(), Self::Error> {
            for Pixel(p, c) in p {
                if self.bb.contains(p) {
                    self.px.insert((p.x, p.y), c);
                }
            }
            Ok(())
        }
        fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
            &mut self,
            area: &Rectangle,
            colors: I,
        ) -> Result<(), Self::Error> {
            self.areas.push(*area);
            self.draw_iter(area.points().zip(colors).map(|(p, c)| Pixel(p, c)))
        }
    }

    fn draw(values: &[f32], radius: u32, start: f32, vp: Rectangle, bb: Rectangle) -> Rec {
        let chart: PieChart<Rgb565> = PieChart::builder()
            .radius(radius)
            .start_angle(start)
            .colors(&[
                Rgb565::BLUE,
                Rgb565::RED,
                Rgb565::GREEN,
                Rgb565::YELLOW,
                Rgb565::CYAN,
            ])
            .anti_alias(Rgb565::BLACK)
            .build()
            .unwrap();
        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for (i, &v) in values.iter().enumerate() {
            data.push(Point2D::new(i as f32, v)).unwrap();
        }
        let mut t = Rec {
            bb,
            px: BTreeMap::new(),
            areas: Vec::new(),
        };
        chart.draw(&data, chart.config(), vp, &mut t).unwrap();
        t
    }

    /// The pixel at (`dx`, `dy`) from the pie centre, y down.
    fn pixel(values: &[f32], radius: u32, start: f32, dx: i32, dy: i32) -> Option<Rgb565> {
        let side = 2 * radius + 5;
        let vp = Rectangle::new(Point::zero(), Size::new(side, side));
        let c = (side / 2) as i32;
        draw(values, radius, start, vp, vp)
            .px
            .get(&(c + dx, c + dy))
            .copied()
    }

    fn raw(v: u16) -> Rgb565 {
        Rgb565::from(embedded_graphics::pixelcolor::raw::RawU16::new(v))
    }

    #[test]
    fn spans_stay_inside_a_small_target() {
        let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
        let bb = Rectangle::new(Point::zero(), Size::new(60, 60));
        let t = draw(&[1.0, 1.0], 40, 0.0, vp, bb);
        assert!(!t.areas.is_empty());
        for a in &t.areas {
            assert_eq!(a.intersection(&bb), *a, "span outside the target: {a:?}");
        }
    }

    #[test]
    fn a_target_one_column_wide_gets_the_pie() {
        let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
        let bb = Rectangle::new(Point::new(50, 0), Size::new(1, 100));
        let t = draw(&[1.0, 1.0], 40, 0.0, vp, bb);
        assert!(t.px.contains_key(&(50, 20)));
        assert!(t.px.contains_key(&(50, 80)));
    }

    // The seam shortcut may only save work: near the centre several seams
    // cover one pixel and the last one wins, with or without the shortcut.
    #[test]
    fn last_seam_wins_right_of_the_centre() {
        let v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        assert_eq!(pixel(&v, 2, 0.0, 1, 0), Some(raw(32783)));
    }

    #[test]
    fn last_seam_wins_below_the_centre() {
        let v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        assert_eq!(pixel(&v, 2, -90.0, 0, 1), Some(raw(32783)));
    }

    // Rounding ends the last slice just short of the first one here. The
    // first one takes the gap between them, in which the centre looks for its
    // slice (just clockwise of 0 degrees), half covered at radius 0. When the
    // gap was open the centre took the slice left of it (red, 32768).
    #[test]
    fn centre_takes_the_first_slice_if_the_last_ends_short() {
        assert_eq!(pixel(&[1.0; 3], 0, 359.9999, 0, 0), Some(raw(16)));
    }
}
