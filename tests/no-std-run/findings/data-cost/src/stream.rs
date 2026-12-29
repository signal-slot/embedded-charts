//! Random operations on the streaming buffer.

use embedded_charts::data::streaming::{StreamingConfig, UnifiedStreamingBuffer};
use embedded_charts::data::Point2D;

use crate::{Rng, Sum, Walk};

const SEEDS: u32 = 6;
const STEPS: u32 = 500;

pub fn run(factor: u32, see: &mut dyn FnMut(&str, u32, Sum)) {
    for seed in 0..SEEDS * factor {
        sequence::<0>("stream of 0", seed, see);
        sequence::<1>("stream of 1", seed, see);
        sequence::<2>("stream of 2", seed, see);
        sequence::<3>("stream of 3", seed, see);
        sequence::<8>("stream of 8", seed, see);
        sequence::<32>("stream of 32", seed, see);
        sequence::<100>("stream of 100", seed, see);
    }
}

fn sequence<const N: usize>(name: &str, seed: u32, see: &mut dyn FnMut(&str, u32, Sum)) {
    let mut rng = Rng::new(seed * 128 + N as u32);
    let mut buffer = UnifiedStreamingBuffer::<N>::new();
    let mut walks = (Walk::time(&mut rng), Walk::new(&mut rng));
    for step in 0..STEPS {
        if step % 125 == 0 {
            walks = (Walk::new(&mut rng), Walk::new(&mut rng));
            if rng.below(3) != 0 {
                walks.0 = Walk::time(&mut rng);
            }
        }
        let point = Point2D::new(walks.0.next(&mut rng), walks.1.next(&mut rng));
        let mut accepted = true;
        match rng.below(300) {
            0 => buffer.clear(),
            // A config that comes from a buffer, with the state it holds.
            1 | 2 => {
                let config = *buffer.config();
                buffer.update_config(config.with_auto_scale(!config.auto_scale));
            }
            3 => buffer.update_config(StreamingConfig::new()),
            4 => {
                let config = *buffer.config();
                buffer.reset_with_config(config.with_auto_scale(true));
            }
            5 => {
                let threshold = [50.0, 100.0, 100.0][rng.below(3) as usize];
                buffer.update_config(StreamingConfig::new().with_memory_threshold(threshold));
            }
            _ => accepted = buffer.push_with_timestamp(point, step).is_ok(),
        }

        let mut sum = Sum::default();
        sum.int(accepted as u32);
        sum.int(buffer.len() as u32);
        for point in buffer.data() {
            sum.point(&point);
        }
        sum.int(buffer.bounds().is_some() as u32);
        if let Some(b) = buffer.bounds() {
            for limit in [b.min_x, b.max_x, b.min_y, b.max_y] {
                sum.float(limit);
            }
        }
        let metrics = buffer.metrics();
        for count in [
            metrics.total_points as u32,
            metrics.dropped_points as u32,
            metrics.peak_memory_usage as u32,
            buffer.memory_stats().used as u32,
            buffer.memory_stats().peak_usage as u32,
        ] {
            sum.int(count);
        }
        see(name, seed * STEPS + step, sum);
    }
}
