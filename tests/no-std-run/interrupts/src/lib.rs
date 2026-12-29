//! What the emulated image and the host replay share: the samples, the two
//! buffers that take them, the charts and the checksums.
//!
//! On the target [`Samples::take`] runs in the SysTick handler and the rest in
//! the main loop. The host calls the same functions in one thread.
#![no_std]

use core::fmt;

use embedded_charts::{
    chart::{BarChart, Chart, ChartBuilder, ChartConfig, LineChart, Margins},
    data::{
        point::Point2D, ring_buffer::RingBuffer, series::StaticDataSeries,
        streaming::UnifiedStreamingBuffer,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Frames drawn in one run.
pub const FRAMES: u32 = 100;
/// Points kept by each buffer.
pub const WINDOW: usize = 32;
/// The first frame waits for this many samples; every later one for a new one.
pub const FIRST_SAMPLES: u32 = 4;

/// The maths backend of this build; check.sh enables exactly one.
pub const BACKEND: &str = if cfg!(feature = "floating-point") {
    "floating-point"
} else if cfg!(feature = "libm-math") {
    "libm-math"
} else if cfg!(feature = "fixed-point") {
    "fixed-point"
} else if cfg!(feature = "cordic-math") {
    "cordic-math"
} else if cfg!(feature = "integer-math") {
    "integer-math"
} else {
    panic!("enable one maths backend")
};

const WIDTH: usize = 128;
const HEIGHT: usize = 96;
const TOP: Rectangle = Rectangle::new(Point::zero(), Size::new(128, 48));
const BOTTOM: Rectangle = Rectangle::new(Point::new(0, 48), Size::new(128, 48));

type Ring = RingBuffer<Point2D, WINDOW>;
type Stream = UnifiedStreamingBuffer<WINDOW>;
/// The series type that both charts draw.
type Series = StaticDataSeries<Point2D, 256>;

// A program shares these with an interrupt handler or keeps them in statics,
// which needs `Send`. A type that loses it stops the build here, by name.
const _: () = {
    const fn send<T: Send>() {}
    send::<Ring>();
    send::<Stream>();
    send::<Series>();
    send::<Point2D>();
    send::<LineChart<Rgb565>>();
    send::<BarChart<Rgb565>>();
    send::<ChartConfig<Rgb565>>();
};

/// What the interrupt handler writes.
pub struct Samples {
    ring: Ring,
    stream: Stream,
    /// State of the formula: a wrong value here changes all later samples.
    level: f32,
    taken: u32,
}

impl Samples {
    /// No samples taken yet.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            ring: Ring::new(),
            stream: Stream::new(),
            level: 40.0,
            taken: 0,
        }
    }

    /// Compute the next sample and push it into both buffers.
    pub fn take(&mut self) {
        let i = self.taken;
        // A triangle wave plus integer noise, smoothed in f32.
        let wave = (i % 46).abs_diff(23) as f32;
        let noise = (i.wrapping_mul(0x9E37_79B1) >> 26) as f32;
        self.level += (wave * 3.1 + noise / 1.7 - self.level) * 0.37;
        let point = Point2D::new(i as f32 * 0.5, self.level);
        let pushed = self.ring.push_point(point).is_ok();
        assert!(pushed && self.stream.push(point).is_ok(), "push refused");
        self.taken += 1;
    }

    /// Samples taken so far.
    pub fn taken(&self) -> u32 {
        self.taken
    }
}

/// An in-memory display. Pixels outside it are dropped.
struct Frame([u16; WIDTH * HEIGHT]);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if let (Ok(x), Ok(y)) = (usize::try_from(p.x), usize::try_from(p.y)) {
                if x < WIDTH && y < HEIGHT {
                    self.0[y * WIDTH + x] = color.into_storage();
                }
            }
        }
        Ok(())
    }
}

/// 32-bit FNV-1a over 32-bit words.
fn checksum(words: impl Iterator<Item = u32>) -> u32 {
    words.flat_map(u32::to_le_bytes).fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// What the main loop owns: copies of the data, the charts and the picture.
pub struct Scene {
    from_ring: Series,
    from_stream: Series,
    line: LineChart<Rgb565>,
    bar: BarChart<Rgb565>,
    config: ChartConfig<Rgb565>,
    frame: Frame,
    taken: u32,
}

impl Scene {
    /// The charts, without data.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let line = LineChart::builder().line_color(Rgb565::YELLOW).build();
        let bar = BarChart::builder().colors(&[Rgb565::CYAN, Rgb565::RED]);
        let (Ok(line), Ok(bar)) = (line, bar.build()) else {
            panic!("chart builder")
        };
        Self {
            from_ring: Series::new(),
            from_stream: Series::new(),
            line,
            bar,
            config: ChartConfig {
                background_color: Some(Rgb565::BLACK),
                margins: Margins::all(2),
                ..Default::default()
            },
            frame: Frame([0; WIDTH * HEIGHT]),
            taken: 0,
        }
    }

    /// Copy both buffers. The target does this inside a critical section.
    pub fn copy(&mut self, samples: &Samples) {
        self.from_ring.clear();
        self.from_stream.clear();
        let copied = self
            .from_ring
            .extend(samples.ring.iter_chronological().copied())
            .and(self.from_stream.extend(samples.stream.data()));
        assert!(copied.is_ok(), "copy of the buffers");
        // The buffers count the pushes too.
        let taken = u64::from(samples.taken);
        assert!(samples.ring.stats().total_writes == taken, "ring count");
        assert!(
            samples.stream.metrics().total_points == taken,
            "stream count"
        );
        self.taken = samples.taken;
    }

    /// Draw the copied data: the line chart of the ring buffer above the bar
    /// chart of the streaming buffer.
    pub fn draw(&mut self) {
        let Self { config, frame, .. } = self;
        let line = self.line.draw(&self.from_ring, config, TOP, frame);
        let bar = self.bar.draw(&self.from_stream, config, BOTTOM, frame);
        if let Err(e) = line.and(bar) {
            panic!("draw: {e:?}");
        }
    }

    /// Flip one bit of one pixel, for the self-test.
    pub fn spoil(&mut self) {
        self.frame.0[WIDTH * HEIGHT / 2] ^= 1;
    }

    /// The `FRAME` line of frame `n`. Panics if one of the charts is empty.
    pub fn write_line(&self, n: u32, out: &mut impl fmt::Write) -> fmt::Result {
        // The checksum covers both charts, so one that draws nothing on the host
        // and on the target would go unnoticed. Not in `draw`, whose interrupts
        // the target counts.
        let (top, bottom) = self.frame.0.split_at(WIDTH * HEIGHT / 2);
        for (chart, pixels) in [("line", top), ("bar", bottom)] {
            assert!(pixels.iter().any(|p| *p != 0), "empty {chart} chart");
        }
        let points = [&self.from_ring, &self.from_stream]
            .into_iter()
            .flat_map(|s| s.as_slice());
        let data = checksum(points.flat_map(|p| [p.x.to_bits(), p.y.to_bits()]));
        let sum = checksum(self.frame.0.iter().map(|p| u32::from(*p)));
        let lit = self.frame.0.iter().filter(|p| **p != 0).count();
        let taken = self.taken;
        writeln!(
            out,
            "FRAME n={n} samples={taken} data={data:08x} sum={sum:08x} lit={lit}"
        )
    }
}

/// The first line.
pub fn write_start(out: &mut impl fmt::Write) -> fmt::Result {
    writeln!(
        out,
        "START backend={BACKEND} frames={FRAMES} window={WINDOW}"
    )
}

/// The last line.
pub fn write_end(out: &mut impl fmt::Write) -> fmt::Result {
    writeln!(out, "END frames={FRAMES}")
}
