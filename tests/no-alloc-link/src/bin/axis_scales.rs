//! No-alloc link guard (issue #50): linear, logarithmic and custom axis scales,
//! used directly and through `AxisScale`.
//!
//! `AxisScale::Custom` needs `alloc`, so it is not used here.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use core::hint::black_box;
use embedded_charts::axes::scale::{
    AxisScale, AxisScaleType, CustomScale, LinearScale, LogarithmicScale, ScaleConfig,
    ScaleTransform,
};
use embedded_charts::error::ChartResult;

/// Order-dependent fold of every result, so no call can be dropped.
struct Sum(u32);

impl Sum {
    fn add(&mut self, word: u32) {
        self.0 = self.0.rotate_left(5).wrapping_add(word);
    }

    fn value(&mut self, result: ChartResult<f32>) {
        match result {
            Ok(v) => self.add(v.to_bits()),
            Err(_) => self.add(1),
        }
    }

    /// Generic because `heapless` is not a dependency of this crate.
    fn ticks(&mut self, result: ChartResult<impl core::ops::Deref<Target = [f32]>>) {
        match result {
            Ok(ticks) => ticks.iter().for_each(|t| self.add(t.to_bits())),
            Err(_) => self.add(2),
        }
    }

    fn text(&mut self, text: &str) {
        text.bytes().for_each(|b| self.add(u32::from(b)));
    }
}

/// Every `ScaleTransform` method of one concrete scale.
fn exercise<S: ScaleTransform>(sum: &mut Sum, scale: &S) {
    sum.value(scale.transform(black_box(42.0)));
    sum.value(scale.inverse(black_box(0.25)));
    sum.ticks(scale.get_ticks(black_box(5)));
    sum.text(&scale.format_value(black_box(100.0)));
    sum.text(&scale.format_value(black_box(2500.0)));
    sum.text(&scale.format_value(black_box(0.005)));
}

fn to_unit(value: f32) -> ChartResult<f32> {
    Ok(value / 100.0)
}

fn from_unit(normalized: f32) -> ChartResult<f32> {
    Ok(normalized * 100.0)
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut sum = Sum(0);
    let valid = ScaleConfig::new(black_box(1.0), black_box(1000.0));
    // Empty domain: rejected by linear and logarithmic scales.
    let invalid = ScaleConfig::new(black_box(5.0), black_box(5.0));

    for config in [valid, invalid] {
        if let Ok(scale) = LinearScale::new(config) {
            exercise(&mut sum, &scale);
        } else {
            sum.add(3);
        }

        for scale in [
            LogarithmicScale::new(config, black_box(2.0)),
            LogarithmicScale::base10(config),
            LogarithmicScale::natural(config),
            // Base 1 has no logarithm.
            LogarithmicScale::new(config, black_box(1.0)),
        ] {
            match scale {
                Ok(scale) => exercise(&mut sum, &scale),
                Err(_) => sum.add(4),
            }
        }

        // `new` does not validate; `get_ticks` rejects the empty domain.
        exercise(&mut sum, &CustomScale::new(config, to_unit, from_unit));

        for scale_type in [
            AxisScaleType::Linear,
            AxisScaleType::Log10,
            AxisScaleType::LogE,
            AxisScaleType::LogBase(black_box(2.0)),
            // Always an error here: custom functions cannot be passed in.
            AxisScaleType::Custom,
        ] {
            match AxisScale::new(black_box(scale_type), config) {
                Ok(scale) => {
                    sum.value(scale.transform(black_box(42.0)));
                    sum.value(scale.inverse(black_box(0.75)));
                    sum.ticks(scale.get_ticks(black_box(7)));
                    sum.text(&scale.format_value(black_box(10.0)));
                }
                Err(_) => sum.add(5),
            }
        }
    }

    black_box(sum.0);
    loop {
        core::hint::spin_loop();
    }
}
