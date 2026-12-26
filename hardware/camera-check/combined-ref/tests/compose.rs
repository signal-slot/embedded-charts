//! The composed picture: chart areas, strip, background and run order.

use std::path::{Path, PathBuf};

use chart_bench::{draw_scenario, Kind, M5STACK_CORE_BASIC};
use combined_ref::{area, compose, read_png, BYTES, DEFAULT_ORDER, HEIGHT, STRIP, WIDTH};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

const ORDERS: [[Kind; 3]; 6] = {
    use Kind::{Bar, Line, Pie};
    [
        [Line, Bar, Pie],
        [Line, Pie, Bar],
        [Bar, Line, Pie],
        [Bar, Pie, Line],
        [Pie, Line, Bar],
        [Pie, Bar, Line],
    ]
};

fn dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Every pixel of `out`: in a chart area as in that chart's picture, in the
/// strip as in the last chart's picture, elsewhere black.
fn check(out: &[u8], order: [Kind; 3], picture: &dyn Fn(Kind) -> Vec<u8>) {
    let pictures: Vec<_> = order.iter().map(|&k| (k, picture(k))).collect();
    assert_eq!(out.len(), BYTES);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let p = Point::new(x as i32, y as i32);
            let i = ((y * WIDTH + x) * 3) as usize;
            let from = if STRIP.contains(p) {
                Some(&pictures[2])
            } else {
                pictures.iter().find(|c| area(c.0).contains(p))
            };
            let want = from.map_or(&[0u8; 3][..], |c| &c.1[i..i + 3]);
            assert_eq!(&out[i..i + 3], want, "{order:?} at {x},{y}");
        }
    }
}

/// Pictures with a colour of their own everywhere, so that a pixel taken from
/// the wrong picture or left out shows.
#[test]
fn each_area_comes_from_its_own_picture_in_every_order() {
    let solid = |k: Kind| vec![50 + 50 * k as u8; BYTES];
    let all: Vec<_> = DEFAULT_ORDER.iter().map(|&k| solid(k)).collect();
    for order in ORDERS {
        let out = compose(order, |k| &all[k as usize]);
        check(&out, order, &solid);
    }
}

#[test]
fn the_strip_and_areas_do_not_overlap() {
    let mut all = vec![STRIP];
    all.extend(DEFAULT_ORDER.map(area));
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert!(a.intersection(b).is_zero_sized(), "{a:?} and {b:?}");
        }
    }
    assert_eq!(STRIP.size.height, camera_ref::STRIP_H);
}

/// Fails on a pixel outside `area`.
struct Inside {
    area: embedded_graphics::primitives::Rectangle,
    drawn: usize,
}

impl OriginDimensions for Inside {
    fn size(&self) -> Size {
        M5STACK_CORE_BASIC.size
    }
}

impl DrawTarget for Inside {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            assert!(self.area.contains(p), "{p:?} outside {:?}", self.area);
            self.drawn += 1;
        }
        Ok(())
    }
}

/// Composing by area is right only if a chart draws nothing outside it: the
/// next run would not clear such a pixel, and it would be missing here.
#[test]
fn the_firmware_charts_draw_only_inside_their_areas() {
    for scenario in &M5STACK_CORE_BASIC.standard {
        let mut target = Inside {
            area: area(scenario.kind),
            drawn: 0,
        };
        assert!(draw_scenario(&M5STACK_CORE_BASIC, scenario, &mut target));
        assert!(target.drawn > 0);
    }
}

#[test]
fn composes_the_render_pictures_from_the_command_line() {
    let dir = dir("cli");
    camera_ref::render_all(&dir).unwrap();
    let picture = |k: Kind| read_png(&dir.join(format!("{}.png", k.as_str()))).unwrap();
    let out = dir.join("combined.png");
    for (args, order) in [
        (&[][..], DEFAULT_ORDER),
        (
            &["--order", "pie,bar,line"][..],
            [Kind::Pie, Kind::Bar, Kind::Line],
        ),
    ] {
        let status = std::process::Command::new(env!("CARGO_BIN_EXE_combined-ref"))
            .arg("--in")
            .arg(&dir)
            .arg("--out")
            .arg(&out)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "{status}");
        check(&read_png(&out).unwrap(), order, &picture);
    }
}
