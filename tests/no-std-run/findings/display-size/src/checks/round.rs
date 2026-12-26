//! Gauge, pie and donut: every pixel is compared with the ideal sectors.

use embedded_charts::chart::{GaugeChart, GaugeType, NeedleShape};
use embedded_charts::prelude::*;
use embedded_graphics::primitives::Rectangle;

use super::{color, config, key};
use crate::canvas::{Record, EMPTY};
use crate::oracle::{abs, radians, series, to_ray, Polar, Rng, Sector, HIGH, LOW, MARGIN};
use crate::{Canvas, Report, Scratch, EDGE_TOLERANCE, POINT_TOLERANCE};

use core::f64::consts::TAU;

/// The largest radius that fits, a multiple of 5 so that a needle of 0.8
/// times the radius has a whole length.
fn radius(c: &Canvas) -> i32 {
    (c.w.min(c.h) / 2 - MARGIN) / 5 * 5
}

fn view(c: &Canvas) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(c.w as u32, c.h as u32))
}

fn polar(dx: i32, dy: i32) -> Polar {
    let (x, y) = (f64::from(dx), f64::from(dy));
    Polar {
        r: libm::sqrt(x * x + y * y),
        a: libm::atan2(y, x),
    }
}

/// What a picture of annular sectors has to be like.
struct Ideal<'a> {
    /// Later sectors lie over earlier ones.
    sectors: &'a [Sector],
    /// The sector that all drawn pixels lie in.
    drawn: Sector,
}

impl Ideal<'_> {
    fn color_at(&self, p: Polar) -> u16 {
        self.sectors
            .iter()
            .rev()
            .find(|s| s.contains(p))
            .map_or(EMPTY, |s| s.color)
    }

    /// Distance from `p` to the nearest ideal edge.
    fn to_edge(&self, p: Polar) -> f64 {
        let mut edge = f64::INFINITY;
        for s in self.sectors.iter().chain(core::iter::once(&self.drawn)) {
            if s.covers_angle(p.a) {
                edge = edge.min(abs(p.r - s.r1));
                if s.r0 > 0.0 {
                    edge = edge.min(abs(p.r - s.r0));
                }
            }
            if s.sweep < TAU - 1e-9 {
                edge = edge.min(to_ray(p, s.from, s.r0, s.r1)).min(to_ray(
                    p,
                    s.from + s.sweep,
                    s.r0,
                    s.r1,
                ));
            }
        }
        edge
    }

    /// Compare every pixel of the canvas around `(cx, cy)`. Pixels of the
    /// colours in `skip` are not looked at; `empty` also counts as nothing.
    fn compare(&self, report: &mut Report, c: &Canvas, cx: i32, cy: i32, skip: &[u16], empty: u16) {
        for y in -c.pad..c.h + c.pad {
            for x in -c.pad..c.w + c.pad {
                let mut color = c.get(x, y);
                if skip.contains(&color) {
                    continue;
                }
                if color == empty {
                    color = EMPTY;
                }
                let (dx, dy) = (x - cx, y - cy);
                let reach = self.drawn.r1 as i32 + 2;
                if color == EMPTY && (dx.abs() > reach || dy.abs() > reach) {
                    continue;
                }
                let p = polar(dx, dy);
                if color != self.color_at(p) {
                    // Next to an ideal edge either side of it may show, so
                    // a wrong pixel is as wrong as it is far from any edge.
                    report.add(self.to_edge(p));
                }
            }
        }
    }
}

const BACKGROUND: u8 = 0;
const ZONE1: u8 = 1;
const ZONE2: u8 = 2;
const NEEDLE: u8 = 3;
const HUB: u8 = 4;

fn gauge_chart(kind: GaugeType, r: i32) -> Option<GaugeChart<Rgb565>> {
    let chart = GaugeChart::builder()
        .gauge_type(kind)
        .value_range(LOW, HIGH)
        .radius(r as u32)
        .needle_style(NeedleShape::Line, color(NEEDLE), 0.8, 1)
        .clear_threshold_zones()
        .add_threshold_zone(-100.0, 200.0, color(ZONE1))
        .add_threshold_zone(600.0, 800.0, color(ZONE2))
        .build()
        .ok()?;
    Some(chart)
}

/// The arcs: every edge within 1.5 pixels of the ideal radius and angle.
pub fn gauge(c: &mut Canvas, _: &mut Scratch) -> Report {
    gauge_of(c).0
}

/// The needle's tip, which shows the value: within 1 pixel on each axis.
pub fn gauge_needle(c: &mut Canvas, _: &mut Scratch) -> Report {
    gauge_of(c).1
}

fn gauge_of(c: &mut Canvas) -> (Report, Report) {
    let mut report = Report::new(EDGE_TOLERANCE);
    let mut needle = Report::new(POINT_TOLERANCE);
    let r = radius(c);
    let (cx, cy) = (c.w / 2, c.h / 2);
    let kinds = [
        (GaugeType::Semicircle, -90.0, 180.0),
        (GaugeType::ThreeQuarter, -135.0, 270.0),
        (GaugeType::FullCircle, 0.0, 360.0),
    ];
    let mut rng = Rng::new(11);
    for (kind, start, sweep) in kinds {
        let Some(chart) = gauge_chart(kind, r) else {
            report.require(false, "build_failed");
            needle.require(false, "build_failed");
            return (report, needle);
        };
        // Arc and zones are 8 pixels wide.
        let sector = |index: u8, from: f32, to: f32| {
            let angle = |v: f32| start + f64::from(v - LOW) / f64::from(HIGH - LOW) * sweep;
            Sector {
                color: key(index),
                r0: f64::from(r - 4),
                r1: f64::from(r + 4),
                from: radians(angle(from)),
                sweep: radians(angle(to) - angle(from)),
            }
        };
        let zones = [sector(ZONE1, -100.0, 200.0), sector(ZONE2, 600.0, 800.0)];
        // The background shows where no zone lies.
        let sectors = [
            sector(BACKGROUND, 200.0, 600.0),
            sector(BACKGROUND, 800.0, 1000.0),
            zones[0],
            zones[1],
        ];
        let sectors = sectors.map(|mut s| {
            // The default background colour.
            if s.color == key(BACKGROUND) {
                s.color = crate::canvas::raw(Rgb565::CSS_GRAY);
            }
            s
        });
        let ideal = Ideal {
            sectors: &sectors,
            drawn: sector(BACKGROUND, LOW, HIGH),
        };
        let values = [
            LOW,
            HIGH,
            0.0,
            450.0,
            rng.value(),
            rng.value(),
            rng.value(),
            rng.value(),
        ];
        for (i, &value) in values.iter().enumerate() {
            let mut data: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
            let _ = data.push(core::hint::black_box(Point2D::new(0.0, value)));
            let mut colors = [EMPTY; 8];
            colors[0] = key(NEEDLE);
            c.reset(Record::Fills(colors));
            let ok = chart.draw(&data, &config(), view(c), c).is_ok();
            report.require(ok, "draw_failed");
            needle.require(ok, "draw_failed");
            needle.require(!c.overflow, "record_too_small");

            // The needle's tip is its pixel farthest from the centre.
            let angle = radians(start + f64::from(value - LOW) / f64::from(HIGH - LOW) * sweep);
            let length = f64::from(r * 4 / 5);
            let (mut far, mut tip) = (-1i64, (0, 0));
            for call in c.calls() {
                for x in [call.x0 - cx, call.x1 - cx] {
                    for y in [call.y0 - cy, call.y1 - cy] {
                        let d = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);
                        if d > far {
                            (far, tip) = (d, (x, y));
                        }
                    }
                }
            }
            needle.require(far >= 0, "no_needle");
            needle.add(
                abs(f64::from(tip.0) - length * libm::cos(angle))
                    .max(abs(f64::from(tip.1) - length * libm::sin(angle))),
            );
            if i == 0 {
                // The black hub at the centre is not an arc.
                ideal.compare(&mut report, c, cx, cy, &[key(NEEDLE), key(HUB), 0], EMPTY);
            }
        }
    }
    (report, needle)
}

fn pie_of(c: &mut Canvas, donut: bool) -> Report {
    let mut report = Report::new(EDGE_TOLERANCE);
    let r = radius(c);
    let inner = if donut { r / 2 } else { 0 };
    let (cx, cy) = (c.w / 2, c.h / 2);
    let colors: [Rgb565; 16] = core::array::from_fn(|i| color(i as u8));
    for (n, seed, start) in [(3, 1, 0.0f32), (16, 2, 0.0), (16, 3, -90.0), (7, 4, 37.0)] {
        let mut builder = PieChart::builder()
            .center(Point::new(cx, cy))
            .radius(r as u32)
            .colors(&colors)
            .start_angle(start);
        if donut {
            builder = builder.donut(inner as u32);
        }
        let Ok(chart) = builder.build() else {
            report.require(false, "build_failed");
            return report;
        };
        let data = series(n, seed);
        c.reset(Record::Nothing);
        let ok = chart.draw(&data, &config(), view(c), c).is_ok();
        report.require(ok, "draw_failed");

        // Negative values have no slice. Angles go counter-clockwise on the
        // screen from `start`, so clockwise in the screen's downward y.
        let usable = || data.as_slice().iter().map(|p| p.y).filter(|v| *v >= 0.0);
        let total: f64 = usable().map(f64::from).sum();
        let empty = Sector {
            color: EMPTY,
            r0: f64::from(inner),
            r1: f64::from(r),
            from: 0.0,
            sweep: TAU,
        };
        let mut sectors = [empty; 16];
        let mut at = radians(f64::from(start));
        let mut count = 0;
        for value in usable() {
            let sweep = f64::from(value) / total * TAU;
            sectors[count] = Sector {
                color: key(count as u8),
                from: -(at + sweep),
                sweep,
                ..empty
            };
            at += sweep;
            count += 1;
        }
        let ideal = Ideal {
            sectors: &sectors[..count],
            drawn: empty,
        };
        // The donut's hole is painted black.
        let hole = if donut {
            crate::canvas::raw(Rgb565::WHITE)
        } else {
            EMPTY
        };
        ideal.compare(&mut report, c, cx, cy, &[], hole);
    }
    report
}

pub fn pie(c: &mut Canvas, _: &mut Scratch) -> Report {
    pie_of(c, false)
}

pub fn donut(c: &mut Canvas, _: &mut Scratch) -> Report {
    pie_of(c, true)
}
