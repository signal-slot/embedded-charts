//! The calls. Every argument goes through `black_box`: otherwise the compiler
//! could work a result out on the host, and the target would only print it.

use crate::inputs::{from_raw, word, Group, F32_GROUPS, GROUPS, I32_GROUPS, PARTNERS};
use crate::report::{Report, Word};
use core::hint::black_box;
use embedded_charts::data::Point2D;
use embedded_charts::error::ChartResult;
use embedded_charts::math::interpolation::{
    CurveInterpolator, InterpolationConfig, InterpolationIter, InterpolationType,
};
use embedded_charts::math::{Math, Number, NumericConversion};

/// `to_number` and `from_number` of `f32` and `i32`.
pub fn conversions(report: &mut Report) {
    for group in &F32_GROUPS {
        report.line("f32::to_number", group.name, |r| {
            for raw in group.raws() {
                r.call(format_args!("{raw:08x}"), |out| {
                    out(word(f32::from_bits(black_box(raw)).to_number()))
                });
            }
        });
    }
    for group in &I32_GROUPS {
        report.line("i32::to_number", group.name, |r| {
            for raw in group.raws() {
                r.call(format_args!("{raw:08x}"), |out| {
                    out(word((black_box(raw) as i32).to_number()))
                });
            }
        });
    }
    for group in &GROUPS {
        report.line("f32::from_number", group.name, |r| {
            for raw in group.raws() {
                r.call(format_args!("{raw:08x}"), |out| {
                    out(Word::float(f32::from_number(from_raw(black_box(raw)))))
                });
            }
        });
        report.line("i32::from_number", group.name, |r| {
            for raw in group.raws() {
                r.call(format_args!("{raw:08x}"), |out| {
                    out(Word::integer(i32::from_number(from_raw(black_box(raw)))))
                });
            }
        });
    }
}

type Unary = fn(Number) -> Number;
type Binary = fn(Number, Number) -> Number;

const UNARY: [(&str, Unary); 11] = [
    ("Math::sqrt", Math::sqrt),
    ("Math::abs", Math::abs),
    ("Math::floor", Math::floor),
    ("Math::ceil", Math::ceil),
    ("Math::ln", Math::ln),
    ("Math::log10", Math::log10),
    ("Math::sin", Math::sin),
    ("Math::cos", Math::cos),
    ("Math::tan", Math::tan),
    ("Math::to_radians", Math::to_radians),
    ("Math::to_degrees", Math::to_degrees),
];

const BINARY: [(&str, Binary); 4] = [
    ("Math::min", Math::min),
    ("Math::max", Math::max),
    ("Math::pow", Math::pow),
    ("Math::atan2", Math::atan2),
];

/// Every function of [`Math`].
pub fn math(report: &mut Report) {
    for (name, function) in UNARY {
        for group in &GROUPS {
            report.line(name, group.name, |r| {
                for raw in group.raws() {
                    r.call(format_args!("{raw:08x}"), |out| {
                        out(word(function(from_raw(black_box(raw)))))
                    });
                }
            });
        }
    }
    for (name, function) in BINARY {
        for group in &GROUPS {
            report.line(name, group.name, |r| {
                let mut pair = |a: u32, b: u32| {
                    r.call(format_args!("{a:08x} {b:08x}"), |out| {
                        out(word(function(
                            from_raw(black_box(a)),
                            from_raw(black_box(b)),
                        )))
                    });
                };
                for i in 0..group.len() {
                    let raw = group.raw(i);
                    for &partner in PARTNERS {
                        pair(raw, partner);
                        pair(partner, raw);
                    }
                    // Within the group: itself, the next and a distant value.
                    pair(raw, raw);
                    pair(raw, group.raw(i + 1));
                    pair(raw, group.raw(i * 7 + 3));
                }
            });
        }
    }
}

const TYPES: [(&str, InterpolationType); 4] = [
    ("linear", InterpolationType::Linear),
    ("cubic", InterpolationType::CubicSpline),
    ("catmull-rom", InterpolationType::CatmullRom),
    ("bezier", InterpolationType::Bezier),
];

/// Tensions as `f32` bits: 0, 0.5, 0.7, 1, out of range, NaN.
const TENSIONS: [u32; 6] = [
    0,
    0x3f00_0000,
    0x3f33_3333,
    0x3f80_0000,
    0xc040_0000,
    0x7fc0_0000,
];

/// Smoothing factors as `f32` bits: 0, 0.3, 0.5, 1, 2, -1.
const FACTORS: [u32; 6] = [
    0,
    0x3e99_999a,
    0x3f00_0000,
    0x3f80_0000,
    0x4000_0000,
    0xbf80_0000,
];

/// Points per curve. The values of a group are used as y over the x values
/// below, and as both x and y.
const POINTS: usize = 6;

/// Uneven x values with one repeated x.
const X: [f32; POINTS] = [0.0, 1.5, 2.0, 2.0, 5.25, 9.0];

type Curve = [Point2D; POINTS];

/// Calls `f` with a label and the points of every curve of a group.
fn curves(group: &Group, mut f: impl FnMut(u32, &Curve)) {
    // Long groups are sampled at 32 places.
    let count = group.len().min(32);
    let step = group.len() / count;
    for start in 0..count {
        let y = |i: usize| f32::from_bits(group.raw(start * step + i as u32));
        let by_x = core::array::from_fn(|i| Point2D::new(X[i], y(i)));
        f(start * 2, &black_box(by_x));
        let both = core::array::from_fn(|i| Point2D::new(y(i), y(i + 1)));
        f(start * 2 + 1, &black_box(both));
    }
}

fn point(out: &mut dyn FnMut(Word), p: Point2D) {
    out(Word::float(p.x));
    out(Word::float(p.y));
}

/// The points, or a word that stands for the error.
fn points<I: IntoIterator<Item = Point2D>>(out: &mut dyn FnMut(Word), result: ChartResult<I>) {
    match result {
        Ok(points) => points.into_iter().for_each(|p| point(out, p)),
        Err(_) => out(Word::integer(-1)),
    }
}

/// Every function of `math::interpolation` that computes points.
///
/// The detail output calls a curve `c<number>`; the `interpolation::curves`
/// lines give the x and y bits of its points.
pub fn interpolation(report: &mut Report) {
    for group in &F32_GROUPS {
        report.line("interpolation::curves", group.name, |r| {
            curves(group, |c, curve| {
                r.call(format_args!("c{c}"), |out| {
                    curve.iter().for_each(|&p| point(out, p))
                });
            });
        });
        report.line("interpolation::interpolate", group.name, |r| {
            interpolate(r, group, |curve, config, out| {
                points(out, CurveInterpolator::interpolate(curve, config))
            });
        });
        report.line("interpolation::new", group.name, |r| {
            interpolate(r, group, |curve, config, out| {
                points(out, InterpolationIter::new(curve, config))
            });
        });
        report.line("interpolation::catmull_rom", group.name, |r| {
            curves(group, |c, curve| {
                r.call(format_args!("c{c}"), |out| {
                    points(out, InterpolationIter::catmull_rom(curve, black_box(5)))
                });
            });
        });
        report.line("interpolation::linear", group.name, |r| {
            curves(group, |c, curve| {
                r.call(format_args!("c{c}"), |out| {
                    points(out, InterpolationIter::linear(curve, black_box(5)))
                });
            });
        });
        report.line("interpolation::smooth_point", group.name, |r| {
            curves(group, |c, curve| {
                for factor in FACTORS {
                    // One index past the end: an error.
                    for index in 0..=POINTS {
                        r.call(format_args!("c{c} {factor:08x} {index}"), |out| {
                            let factor = f32::from_bits(black_box(factor));
                            points(
                                out,
                                CurveInterpolator::smooth_point(curve, index, factor).map(Some),
                            )
                        });
                    }
                }
            });
        });
        report.line("interpolation::smooth_series", group.name, |r| {
            curves(group, |c, curve| {
                for factor in FACTORS {
                    r.call(format_args!("c{c} {factor:08x}"), |out| {
                        let factor = f32::from_bits(black_box(factor));
                        points(out, CurveInterpolator::smooth_series(curve, factor, 3))
                    });
                }
            });
        });
    }
}

/// `function` with every type and tension, open and closed.
fn interpolate(
    r: &mut Report,
    group: &Group,
    function: impl Fn(&Curve, &InterpolationConfig, &mut dyn FnMut(Word)),
) {
    curves(group, |c, curve| {
        for (kind, interpolation_type) in TYPES {
            for tension in TENSIONS {
                for closed in [false, true] {
                    let config = InterpolationConfig::new(interpolation_type)
                        .with_subdivisions(black_box(5))
                        .with_tension(f32::from_bits(black_box(tension)))
                        .with_closed(closed);
                    let ends = if closed { "closed" } else { "open" };
                    r.call(format_args!("c{c} {kind} {tension:08x} {ends}"), |out| {
                        function(curve, &config, out)
                    });
                }
            }
        }
    });
}
