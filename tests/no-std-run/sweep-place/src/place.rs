//! Where a case draws: its viewport and the adapter around the draw target.

use crate::{
    cases,
    frame::{HEIGHT, WIDTH},
    rng::Rng,
    SEED,
};
use embedded_charts::prelude::ChartResult;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// The places a viewport can have relative to the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Inside the frame.
    Inside,
    /// Over one edge or corner.
    Edge,
    /// Beside the frame, at most 20 pixels away.
    Outside,
    /// Up to 100,000 pixels away.
    Far,
    /// Larger than the frame, on every side.
    Cover,
    /// 1 to 20 pixels wide.
    Narrow,
    /// 1 to 20 pixels high.
    Low,
    /// 1 to 20 pixels wide and high.
    Tiny,
}

const PLACES: [Place; 8] = [
    Place::Inside,
    Place::Edge,
    Place::Outside,
    Place::Far,
    Place::Cover,
    Place::Narrow,
    Place::Low,
    Place::Tiny,
];

/// The embedded-graphics adapter between the chart and the frame.
#[derive(Clone, Copy, Debug)]
pub enum Adapter {
    /// None.
    Direct,
    /// `translated(offset)`
    Translated(Point),
    /// `clipped(area)`
    Clipped(Rectangle),
    /// `cropped(area)`
    Cropped(Rectangle),
    /// `clipped(area)`, then `translated(offset)` around it
    Both(Rectangle, Point),
}

impl Adapter {
    /// For the output.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Translated(_) => "translated",
            Self::Clipped(_) => "clipped",
            Self::Cropped(_) => "cropped",
            Self::Both(..) => "clipped+translated",
        }
    }
}

/// One generated placement.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    /// Its kind.
    pub place: Place,
    /// The viewport that the chart gets.
    pub viewport: Rectangle,
    /// What the chart draws through.
    pub adapter: Adapter,
}

impl Placement {
    /// The placement of a case. The place has a period of 8 and the adapter one
    /// of 5, so 40 cases have every pair once.
    #[must_use]
    pub fn new(family: u32, case: u32) -> Self {
        // Not the generator of the chart, which starts from the family itself.
        let rng = &mut Rng::new(SEED, family + 1000, case);
        let place = PLACES[(case % 8) as usize];
        // Where the viewport is in the frame.
        let at = viewport(place, rng);
        // A far viewport can only be seen if the adapter moves it back.
        let mut offset = Point::new(rng.int(-300, 300), rng.int(-300, 300));
        let mut seen = at;
        if place == Place::Far {
            seen = viewport(rng.pick(&[Place::Inside, Place::Edge]), rng);
            seen.size = at.size;
            offset = seen.top_left - at.top_left;
        }
        let (viewport, adapter) = match case % 5 {
            0 => (at, Adapter::Direct),
            1 => (seen.translate(-offset), Adapter::Translated(offset)),
            2 => (at, Adapter::Clipped(part(at, rng))),
            3 => {
                let area = part(at, rng);
                // `cropped` moves the origin to the part of `area` in the frame.
                let origin = area.intersection(&FRAME).top_left;
                (at.translate(-origin), Adapter::Cropped(area))
            }
            _ => (
                seen.translate(-offset),
                Adapter::Both(part(seen, rng), offset),
            ),
        };
        Self {
            place,
            viewport,
            adapter,
        }
    }

    /// Draws the chart of a case at this placement.
    ///
    /// # Errors
    ///
    /// The library's.
    pub fn draw<D>(&self, family: u32, case: u32, frame: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        let at = self.viewport;
        match self.adapter {
            Adapter::Direct => cases::draw(family, case, at, frame),
            Adapter::Translated(offset) => {
                cases::draw(family, case, at, &mut frame.translated(offset))
            }
            Adapter::Clipped(area) => cases::draw(family, case, at, &mut frame.clipped(&area)),
            Adapter::Cropped(area) => cases::draw(family, case, at, &mut frame.cropped(&area)),
            Adapter::Both(area, offset) => {
                let mut clipped = frame.clipped(&area);
                cases::draw(family, case, at, &mut clipped.translated(offset))
            }
        }
    }
}

const FRAME: Rectangle = Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT));

fn viewport(place: Place, rng: &mut Rng) -> Rectangle {
    let (narrow, low) = match place {
        Place::Narrow => (true, false),
        Place::Low => (false, true),
        Place::Tiny => (true, true),
        _ => (false, false),
    };
    let width = if narrow {
        rng.uint(1, 20)
    } else {
        rng.uint(24, 120)
    };
    let height = if low {
        rng.uint(1, 20)
    } else {
        rng.uint(16, 60)
    };
    let (w, h) = (width as i32, height as i32);
    let size = Size::new(width, height);
    // Column 0, 1 and 2 of these are before, in and behind the frame.
    let over = |rng: &mut Rng, side: u32, length: i32, frame: i32| match side {
        0 => rng.int(-length + 1, -1),
        1 => rng.int(0, frame - length),
        _ => rng.int(frame - length + 1, frame - 1),
    };
    let beside = |rng: &mut Rng, side: u32, length: i32, frame: i32| match side {
        0 => rng.int(-length - 20, -length),
        1 => rng.int(0, frame - length),
        _ => rng.int(frame, frame + 20),
    };
    let (frame_w, frame_h) = (WIDTH as i32, HEIGHT as i32);
    // Every side but the middle.
    let side = rng.pick(&[0, 1, 2, 3, 5, 6, 7, 8]);
    match place {
        Place::Edge => Rectangle::new(
            Point::new(
                over(rng, side % 3, w, frame_w),
                over(rng, side / 3, h, frame_h),
            ),
            size,
        ),
        Place::Outside => Rectangle::new(
            Point::new(
                beside(rng, side % 3, w, frame_w),
                beside(rng, side / 3, h, frame_h),
            ),
            size,
        ),
        Place::Far => {
            let limit = rng.pick(&[1_000, 10_000, 100_000]);
            let far = |rng: &mut Rng| rng.int(200, limit) * rng.pick(&[-1, 1]);
            Rectangle::new(Point::new(far(rng), far(rng)), size)
        }
        Place::Cover => {
            let (left, top) = (rng.uint(1, 60), rng.uint(1, 60));
            Rectangle::new(
                Point::new(-(left as i32), -(top as i32)),
                Size::new(
                    WIDTH + left + rng.uint(1, 60),
                    HEIGHT + top + rng.uint(1, 60),
                ),
            )
        }
        Place::Inside | Place::Narrow | Place::Low | Place::Tiny => Rectangle::new(
            Point::new(rng.int(0, frame_w - w), rng.int(0, frame_h - h)),
            size,
        ),
    }
}

/// A rectangle that has at least one pixel in common with `area`.
pub fn part(area: Rectangle, rng: &mut Rng) -> Rectangle {
    // Mostly large enough to show more than background, sometimes a few pixels.
    let least = if rng.one_in(4) { 1 } else { 30 };
    let size = Size::new(rng.uint(least, 120), rng.uint(least, 60));
    let common = area.top_left
        + Point::new(
            rng.int(0, area.size.width as i32 - 1),
            rng.int(0, area.size.height as i32 - 1),
        );
    let before = Point::new(
        rng.int(0, size.width as i32 - 1),
        rng.int(0, size.height as i32 - 1),
    );
    Rectangle::new(common - before, size)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::FAMILIES;
    use std::collections::BTreeSet;

    #[test]
    fn forty_cases_have_every_place_with_every_adapter() {
        let pairs: BTreeSet<_> = (0..40)
            .map(|case| Placement::new(0, case))
            .map(|p| (p.place as u32, p.adapter.name()))
            .collect();
        assert_eq!(pairs.len(), 40);
    }

    #[test]
    fn places_are_what_their_names_say() {
        for family in 0..FAMILIES.len() as u32 {
            for case in 0..400 {
                let p = Placement::new(family, case);
                // Direct and clipped: the viewport is in frame coordinates.
                if !matches!(p.adapter, Adapter::Direct | Adapter::Clipped(_)) {
                    continue;
                }
                let (size, common) = (p.viewport.size, p.viewport.intersection(&FRAME));
                let small = |length| (1..=20).contains(&length);
                assert!(
                    match p.place {
                        Place::Inside => common == p.viewport,
                        Place::Edge => !common.is_zero_sized() && common != p.viewport,
                        Place::Outside | Place::Far => common.is_zero_sized(),
                        Place::Cover => common == FRAME && p.viewport != FRAME,
                        Place::Narrow => common == p.viewport && small(size.width),
                        Place::Low => common == p.viewport && small(size.height),
                        Place::Tiny =>
                            common == p.viewport && small(size.width) && small(size.height),
                    },
                    "{p:?}"
                );
            }
        }
    }
}
