//! `render::AnimationFrameRenderer`, fed from a `ManualTimeProvider`.

use super::{area, chart_data, color};
use crate::{Frame, Rng, Sum};
use embedded_charts::animation::{ChartAnimator, EasingFunction, Progress};
use embedded_charts::chart::traits::{AnimatedChart, AnimationRenderer, Chart, ChartConfig};
use embedded_charts::chart::{AnimatedBarChart, AnimatedLineChart};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::error::ChartResult;
use embedded_charts::render::AnimationFrameRenderer;
use embedded_charts::time::{ManualTimeProvider, TimeProvider};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565, primitives::Rectangle};

type Data = StaticDataSeries<Point2D, 256>;

/// A frame rate, also outside the limits of 1 to 120.
fn rate(rng: &mut Rng) -> u32 {
    let any = rng.uint(0, 200);
    rng.pick(&[0, 1, 24, 30, 59, 60, 119, 120, 121, i32::MAX as u32, any])
}

/// Steps stay below 100 s, so that the renderer's unchecked `u32` sum of them
/// cannot overflow (handed over by another item).
pub fn timer(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    let mut renderer = if rng.one_in(4) {
        AnimationFrameRenderer::default()
    } else {
        AnimationFrameRenderer::new(rate(rng))
    };
    let mut clock = ManualTimeProvider::with_start_time(u64::from(rng.uint(0, 1_000_000_000)));
    for _ in 0..60 {
        match rng.uint(0, 11) {
            0 => renderer.set_frame_rate(rate(rng)),
            1 => renderer.reset(),
            // A clock that goes backwards adds nothing.
            2 => clock.set_time_us(clock.current_time_us() / 2),
            3 => clock.advance_ms(rng.uint(0, 100_000)),
            _ => clock.advance_ms(rng.uint(0, 70)),
        }
        sum.u32(renderer.frame_rate());
        sum.bool(renderer.update(clock.current_time_ms()));
    }
    true
}

/// The library has no `AnimationRenderer` of its own, so this gives an animated
/// chart one whose answer the case chooses.
struct Gate<T> {
    chart: T,
    open: bool,
    rate: u32,
}

impl<T> AnimationRenderer<Rgb565> for Gate<T> {
    fn needs_frame_update(&self) -> bool {
        self.open
    }

    fn frame_rate(&self) -> u32 {
        self.rate
    }

    fn set_frame_rate(&mut self, fps: u32) {
        self.rate = fps;
    }
}

impl<T: Chart<Rgb565>> Chart<Rgb565> for Gate<T> {
    type Data = T::Data;
    type Config = T::Config;

    fn draw<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        self.chart.draw(data, config, viewport, target)
    }
}

impl<T: AnimatedChart<Rgb565>> AnimatedChart<Rgb565> for Gate<T> {
    type AnimatedData = T::AnimatedData;

    fn draw_animated<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
        progress: Progress,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        self.chart
            .draw_animated(data, config, viewport, target, progress)
    }

    fn create_transition_animator(
        &self,
        from: Self::AnimatedData,
        to: Self::AnimatedData,
        easing: EasingFunction,
    ) -> ChartAnimator<Self::AnimatedData> {
        self.chart.create_transition_animator(from, to, easing)
    }

    fn extract_animated_data(&self, data: &Self::Data) -> ChartResult<Self::AnimatedData> {
        self.chart.extract_animated_data(data)
    }
}

fn render<T>(chart: T, rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool
where
    T: AnimatedChart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
{
    // Mostly open, so that most cases draw.
    let gate = Gate {
        chart,
        open: !rng.one_in(5),
        rate: rate(rng),
    };
    let closed = Gate {
        chart: (),
        open: false,
        rate: 1,
    };
    let renderer = AnimationFrameRenderer::new(rate(rng));
    sum.bool(renderer.charts_need_update::<Rgb565>(&[]));
    sum.bool(renderer.charts_need_update::<Rgb565>(&[&closed]));
    sum.bool(renderer.charts_need_update::<Rgb565>(&[&closed, &gate]));
    let data = chart_data(rng);
    let viewport = area(rng, 30, 20);
    let config = ChartConfig {
        background_color: rng.flag().then(|| color(rng)),
        ..ChartConfig::default()
    };
    renderer
        .render_animated_chart(&gate, &data, &config, viewport, frame)
        .is_ok()
}

pub fn animated(number: u32, rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    if number.is_multiple_of(2) {
        let Ok(chart) = AnimatedLineChart::<Rgb565>::builder().build() else {
            return false;
        };
        render(chart, rng, frame, sum)
    } else {
        let Ok(chart) = AnimatedBarChart::<Rgb565>::builder().build() else {
            return false;
        };
        render(chart, rng, frame, sum)
    }
}
