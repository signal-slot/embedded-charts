//! Board profiles: viewports, colours and standard sets.

use crate::scenario::{Kind, Scenario};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{BinaryColor, Rgb565, WebColors},
    primitives::Rectangle,
};

/// Where and in which colours a board draws each chart kind, and its
/// standard set.
#[derive(Clone, Copy, Debug)]
pub struct Profile<C: 'static> {
    /// `frdm-mcxa153` or `m5stack-core-basic`.
    pub board: &'static str,
    /// Size of the board's target.
    pub size: Size,
    /// Line chart viewport.
    pub line_viewport: Rectangle,
    /// Line colour.
    pub line_color: C,
    /// Bar chart viewport.
    pub bar_viewport: Rectangle,
    /// Bar width (`BarWidth::Fixed`).
    pub bar_width: u32,
    /// Bar colours.
    pub bar_colors: &'static [C],
    /// Pie chart viewport.
    pub pie_viewport: Rectangle,
    /// Pie slice colours.
    pub pie_colors: &'static [C],
    /// The standard set: line, bar, pie.
    pub standard: [Scenario; 3],
}

impl<C> Profile<C> {
    /// Viewport of a chart kind.
    pub const fn viewport(&self, kind: Kind) -> Rectangle {
        match kind {
            Kind::Line => self.line_viewport,
            Kind::Bar => self.bar_viewport,
            Kind::Pie => self.pie_viewport,
        }
    }

    /// The standard scenario of a kind: the defaults of `run kind=<kind>`.
    pub fn standard_for(&self, kind: Kind) -> Scenario {
        let mut i = 0;
        while i < self.standard.len() {
            if self.standard[i].kind == kind {
                return self.standard[i];
            }
            i += 1;
        }
        // Every profile's standard set has one scenario per kind.
        Scenario {
            kind,
            n: 1,
            radius: if kind == Kind::Pie { 1 } else { 0 },
        }
    }

    /// Largest pie radius: half the smaller side of the pie viewport.
    pub fn max_radius(&self) -> u32 {
        let s = self.pie_viewport.size;
        if s.width < s.height {
            s.width / 2
        } else {
            s.height / 2
        }
    }
}

const fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

const MCXA_FULL: Rectangle = rect(0, 0, 128, 64);

/// NXP FRDM-MCXA153: 128x64 one-bit frame buffer, every chart full frame.
pub const FRDM_MCXA153: Profile<BinaryColor> = Profile {
    board: "frdm-mcxa153",
    size: Size::new(128, 64),
    line_viewport: MCXA_FULL,
    line_color: BinaryColor::On,
    bar_viewport: MCXA_FULL,
    bar_width: 12,
    bar_colors: &[BinaryColor::On],
    pie_viewport: MCXA_FULL,
    pie_colors: &[BinaryColor::On, BinaryColor::Off],
    standard: [
        Scenario {
            kind: Kind::Line,
            n: 32,
            radius: 0,
        },
        Scenario {
            kind: Kind::Bar,
            n: 6,
            radius: 0,
        },
        Scenario {
            kind: Kind::Pie,
            n: 5,
            radius: 28,
        },
    ],
};

/// M5Stack Core Basic: ILI9342C 320x240 Rgb565, line on top, bars bottom
/// left, pie bottom right.
pub const M5STACK_CORE_BASIC: Profile<Rgb565> = Profile {
    board: "m5stack-core-basic",
    size: Size::new(320, 240),
    line_viewport: rect(8, 16, 304, 96),
    line_color: Rgb565::CSS_ORANGE,
    bar_viewport: rect(8, 124, 148, 108),
    bar_width: 16,
    bar_colors: &[Rgb565::CSS_DEEP_SKY_BLUE],
    pie_viewport: rect(164, 124, 148, 108),
    pie_colors: &[
        Rgb565::CSS_TOMATO,
        Rgb565::CSS_GOLD,
        Rgb565::CSS_LIME_GREEN,
        Rgb565::CSS_DEEP_SKY_BLUE,
        Rgb565::CSS_ORCHID,
    ],
    standard: [
        Scenario {
            kind: Kind::Line,
            n: 48,
            radius: 0,
        },
        Scenario {
            kind: Kind::Bar,
            n: 6,
            radius: 0,
        },
        Scenario {
            kind: Kind::Pie,
            n: 5,
            radius: 50,
        },
    ],
};
