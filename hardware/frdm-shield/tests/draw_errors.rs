//! A failing display must be reported, and nothing may be drawn after the
//! failure. Every public drawing function is run once per `DrawTarget` call it
//! makes, with that call failing.

use chart_bench::FrameBuffer;
use embedded_graphics::{
    geometry::Size, pixelcolor::BinaryColor, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
    Pixel,
};
use frdm_shield::{draw_boot, draw_frame};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    DrawIter,
    FillContiguous,
    FillSolid,
    Clear,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Call {
    method: Method,
    /// The area the call may write: the argument of a fill, or the bounding
    /// box of the pixels given to `draw_iter`.
    area: Rectangle,
}

/// The error of the failed call, so that another call's error is told apart.
#[derive(Debug, PartialEq, Eq)]
struct Fault(usize);

/// Records every call and fails call number `fail_at` (counted from 1 over all
/// methods). Every `DrawTarget` method is implemented here, so that no default
/// method turns one call into another.
struct Faulty {
    fail_at: Option<usize>,
    calls: Vec<Call>,
}

impl Faulty {
    fn new(fail_at: Option<usize>) -> Self {
        Faulty {
            fail_at,
            calls: Vec::new(),
        }
    }

    fn call(&mut self, method: Method, area: Rectangle) -> Result<(), Fault> {
        self.calls.push(Call { method, area });
        let n = self.calls.len();
        if self.fail_at == Some(n) {
            Err(Fault(n))
        } else {
            Ok(())
        }
    }
}

impl OriginDimensions for Faulty {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Faulty {
    type Color = Rgb565;
    type Error = Fault;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, it: I) -> Result<(), Fault> {
        let mut corners: Option<(Point, Point)> = None;
        for Pixel(p, _) in it {
            let (lo, hi) = corners.unwrap_or((p, p));
            corners = Some((lo.component_min(p), hi.component_max(p)));
        }
        let area = corners.map_or(Rectangle::zero(), |(lo, hi)| {
            Rectangle::with_corners(lo, hi)
        });
        self.call(Method::DrawIter, area)
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        _: I,
    ) -> Result<(), Fault> {
        self.call(Method::FillContiguous, *area)
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Fault> {
        self.call(Method::FillSolid, *area)
    }

    fn clear(&mut self, _: Rgb565) -> Result<(), Fault> {
        let area = self.bounding_box();
        self.call(Method::Clear, area)
    }
}

/// Runs `draw` against a working target, then once for each of its calls with
/// that call failing. Returns the calls of the working run.
fn fail_every_call(what: &str, draw: impl Fn(&mut Faulty) -> Result<(), Fault>) -> Vec<Call> {
    let mut good = Faulty::new(None);
    assert_eq!(draw(&mut good), Ok(()), "{what}");
    assert!(!good.calls.is_empty(), "{what}: nothing drawn");

    for n in 1..=good.calls.len() {
        let mut bad = Faulty::new(Some(n));
        let got = draw(&mut bad);
        let method = good.calls[n - 1].method;
        assert_eq!(
            got,
            Err(Fault(n)),
            "{what}: error of call {n} ({method:?}) lost"
        );
        // The calls up to the failed one, and none after it.
        assert_eq!(
            bad.calls,
            good.calls[..n],
            "{what}: calls after failed call {n} ({method:?})"
        );
    }
    good.calls
}

fn lit_buffer() -> FrameBuffer {
    let mut fb = FrameBuffer::new();
    fb.draw_iter(
        [(0, 0), (127, 63), (5, 7), (64, 32)]
            .map(|(x, y)| Pixel(Point::new(x, y), BinaryColor::On)),
    )
    .unwrap();
    fb
}

/// Runs `check` on the calls of `draw_frame` for an empty and a lit buffer,
/// each with an empty, a short and a truncated name.
fn every_frame(check: impl Fn(&str, usize, Vec<Call>)) {
    let long = [b'W'; 200];
    let names: [&[u8]; 3] = [b"", b"line", &long];
    for (buffer, fb) in [("empty", FrameBuffer::new()), ("lit", lit_buffer())] {
        for name in names {
            let what = format!("draw_frame, {buffer} buffer, {} byte name", name.len());
            let calls = fail_every_call(&what, |d| draw_frame(d, &fb, name));
            check(&what, name.len(), calls);
        }
    }
}

fn count(calls: &[Call], method: Method) -> usize {
    calls.iter().filter(|c| c.method == method).count()
}

/// The counts show that the runs above reach every call: a new call or method
/// in the crate has to be entered here. The text makes one `draw_iter` call per
/// glyph: the name, then the 19 bytes of ` fnv=<8 hex> lit=<one digit>`, cut
/// to the strip's 53.
#[test]
fn draw_frame_reports_every_failing_call() {
    every_frame(|what, name_len, calls| {
        let glyphs = (name_len + 19).min(53);
        assert_eq!(count(&calls, Method::FillSolid), 5, "{what}");
        assert_eq!(count(&calls, Method::DrawIter), glyphs, "{what}");
        assert_eq!(count(&calls, Method::FillContiguous), 1, "{what}");
        assert_eq!(calls.len(), 6 + glyphs, "{what}");
    });
}

#[test]
fn draw_boot_reports_every_failing_call() {
    let calls = fail_every_call("draw_boot", draw_boot);
    // One per glyph of `frdm-mcxa153 shield ready`.
    assert_eq!(count(&calls, Method::DrawIter), 25);
    assert_eq!(count(&calls, Method::FillSolid), 9);
    assert_eq!(calls.len(), 34);
}

/// The final picture does not show a margin fill that reaches into the frame,
/// because the blit comes later, so the areas of the calls are checked. The
/// frame area is the README's, not the crate's constant.
#[test]
fn only_the_blit_touches_the_frame_area() {
    let frame = Rectangle::new(Point::new(32, 64), Size::new(256, 128));
    every_frame(|what, _, calls| {
        let touching: Vec<_> = calls
            .into_iter()
            .filter(|c| !c.area.intersection(&frame).is_zero_sized())
            .collect();
        let blit = Call {
            method: Method::FillContiguous,
            area: frame,
        };
        assert_eq!(touching, [blit], "{what}");
    });
}
