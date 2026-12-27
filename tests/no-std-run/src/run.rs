//! The scenario type and the runner.

use crate::frame::{FrameBuffer, FB_HEIGHT, STORED_ROWS};
use crate::hash::{DataSum, Fnv1a};
use crate::out::{write_dec, write_hex8, Sink};
use core::hint::black_box;

/// What a scenario does. The function returns true if every library call it
/// made succeeded.
///
/// Pass the fixed inputs through [`core::hint::black_box`]: otherwise the
/// compiler may compute a result while building, on the host, and the target
/// would print it without having run the code.
#[derive(Clone, Copy)]
pub enum Body {
    /// Draws into a black frame. `sum` is the checksum of the frame and `lit`
    /// the number of pixels that are not black.
    ///
    /// With the `band` feature the function is called once per band of rows,
    /// so it must draw the same picture every time.
    Draw(fn(&mut FrameBuffer) -> bool),
    /// Computes values and adds them to the checksum. `lit` is `-`.
    Data(fn(&mut DataSum) -> bool),
}

/// One named scenario.
#[derive(Clone, Copy)]
pub struct Scenario {
    /// Unique over all families; `a-z`, `0-9` and `_` only.
    pub name: &'static str,
    /// What it does.
    pub body: Body,
}

impl Scenario {
    /// A scenario that draws.
    #[must_use]
    pub const fn draw(name: &'static str, f: fn(&mut FrameBuffer) -> bool) -> Self {
        Self {
            name,
            body: Body::Draw(f),
        }
    }

    /// A scenario that computes values.
    #[must_use]
    pub const fn data(name: &'static str, f: fn(&mut DataSum) -> bool) -> Self {
        Self {
            name,
            body: Body::Data(f),
        }
    }
}

/// Runs every scenario of this build and prints the `BEGIN`, `RUN` and `END`
/// lines.
pub fn run_all<S: Sink + ?Sized>(fb: &mut FrameBuffer, sink: &mut S) {
    run_scenarios(crate::all_scenarios(), fb, sink);
}

/// Like [`run_all`], for the given scenarios.
pub fn run_scenarios<'a, S: Sink + ?Sized>(
    scenarios: impl IntoIterator<Item = &'a Scenario>,
    fb: &mut FrameBuffer,
    sink: &mut S,
) {
    sink.write(b"BEGIN backend=");
    sink.write(crate::BACKEND.as_bytes());
    sink.write(b"\n");
    let mut count = 0u32;
    for s in scenarios {
        let (ok, sum, lit) = match s.body {
            Body::Draw(f) => {
                let mut ok = true;
                let mut sum = Fnv1a::new();
                let mut lit = 0u32;
                // One pass, unless the `band` feature splits the frame.
                for start in (0..FB_HEIGHT).step_by(STORED_ROWS) {
                    fb.move_to(start);
                    ok &= black_box(f)(fb);
                    fb.add_to(&mut sum);
                    lit = lit.wrapping_add(fb.lit());
                }
                (ok, sum.value(), Some(lit))
            }
            Body::Data(f) => {
                let mut sum = DataSum::new();
                let ok = black_box(f)(&mut sum);
                (ok, sum.value(), None)
            }
        };
        sink.write(b"RUN name=");
        sink.write(s.name.as_bytes());
        sink.write(if ok { b" ok=1 sum=" } else { b" ok=0 sum=" });
        write_hex8(sink, sum);
        sink.write(b" lit=");
        match lit {
            Some(n) => write_dec(sink, n),
            None => sink.write(b"-"),
        }
        sink.write(b"\n");
        count = count.wrapping_add(1);
    }
    sink.write(b"END count=");
    write_dec(sink, count);
    sink.write(b"\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{
        draw_target::DrawTarget,
        geometry::Point,
        pixelcolor::{Rgb565, RgbColor},
        Pixel,
    };

    fn dot(fb: &mut FrameBuffer) -> bool {
        fb.draw_iter([Pixel(Point::new(3, 2), Rgb565::GREEN)])
            .is_ok()
    }

    fn failing_value(sum: &mut DataSum) -> bool {
        sum.bytes(b"foobar");
        false
    }

    #[test]
    fn lines_have_the_documented_format() {
        let list = [
            Scenario::draw("dot", dot),
            Scenario::data("value", failing_value),
            Scenario::draw("dot_again", dot),
        ];
        let mut fb = FrameBuffer::new();
        dot(&mut fb);
        let sum = fb.sum();
        // Left over from before the run: the runner must clear it.
        fb.draw_iter([Pixel(Point::new(9, 9), Rgb565::WHITE)])
            .unwrap();
        let mut out = Vec::new();
        run_scenarios(&list, &mut fb, &mut out);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!(
                "BEGIN backend={}\n\
                 RUN name=dot ok=1 sum={sum:08x} lit=1\n\
                 RUN name=value ok=0 sum=bf9cf968 lit=-\n\
                 RUN name=dot_again ok=1 sum={sum:08x} lit=1\n\
                 END count=3\n",
                crate::BACKEND
            )
        );
    }
}
