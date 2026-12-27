//! Prints tick values next to their labels and counts the labels that say
//! another value. Host program; only the public API of the library is used.
//!
//! The last line is `SUMMARY backend=<provider> format=N log-below-1=N
//! log-thousands=N scale=N`, the number of wrong labels of each fault.

use embedded_charts::axes::{
    AxisValue, CustomScale, LinearScale, LinearTickGenerator, LogTickGenerator, LogarithmicScale,
    ScaleConfig, ScaleTransform, TickGenerator,
};
use embedded_charts::math::Math;

/// The number a label stands for: "0.5", "5k", "10^-3" or "1e15".
fn parse(label: &str) -> Option<f64> {
    if let Some(thousands) = label.strip_suffix('k') {
        return Some(thousands.parse::<f64>().ok()? * 1000.0);
    }
    if let Some(power) = label.strip_prefix("10^") {
        return Some(10f64.powi(power.parse().ok()?));
    }
    label.parse().ok()
}

/// Prints one label and returns 1 if it is wrong: more than `tolerance` of the
/// value away from it. A value below 5e-11 may be "0", but not "-0".
fn row(value: f32, label: &str, tolerance: f64) -> usize {
    let exact = f64::from(value);
    let right = match parse(label) {
        Some(_) if label == "0" && exact.abs() < 5.0e-11 => true,
        Some(shown) => (shown - exact).abs() <= exact.abs() * tolerance,
        None => false,
    };
    let mark = if right { "" } else { "  WRONG" };
    println!("  {exact:<24e} {label:?}{mark}");
    usize::from(!right)
}

fn log_axis(base: f32, min: f32, max: f32) -> usize {
    println!("LogTickGenerator base {base}, {min:e}..{max:e}");
    let ticks = LogTickGenerator::with_base(base).generate_ticks(min, max, 32);
    let mut wrong = 0;
    for tick in &ticks {
        // Loose: an exponent label keeps four digits.
        wrong += row(tick.value, tick.label.as_deref().unwrap_or(""), 1.0e-3);
    }
    wrong
}

fn linear_axis(min: f32, max: f32) -> usize {
    println!("LinearTickGenerator(5), {min:e}..{max:e}");
    let ticks = LinearTickGenerator::new(5).generate_ticks(min, max, 32);
    let mut wrong = 0;
    for tick in &ticks {
        wrong += row(tick.value, tick.label.as_deref().unwrap_or(""), 1.0e-5);
    }
    wrong
}

fn scale(name: &str, scale: &impl ScaleTransform, values: &[f32]) -> usize {
    println!("{name}::format_value");
    let mut wrong = 0;
    for &value in values {
        wrong += row(value, &scale.format_value(value), 1.0e-3);
    }
    wrong
}

fn main() {
    let mut format = 0;
    // Where `generate_ticks` has no tick between whole numbers yet (see the
    // tick-steps finding), `format` shows what such a tick would read.
    println!("f32::format: fractions, negative values, zero, large values");
    for value in [
        0.0,
        0.5,
        1.0,
        1.5,
        0.05,
        0.25,
        0.001,
        -0.5,
        -2.5,
        -42.7,
        0.3,
        100_000.5,
        -1_234_567.5,
        0.999_999_94,
        -1.0e-12,
        -0.0,
        1.0e9,
        -2.0e9,
    ] {
        format += row(value, &value.format(), 1.0e-5);
    }
    for (min, max) in [
        (0.0, 1.0),
        (0.0, 0.1),
        (-1.0, 0.0),
        (-20.0, 20.0),
        (0.0, 1.0e9),
    ] {
        format += linear_axis(min, max);
    }

    let mut below = 0;
    below += log_axis(10.0, 0.01, 100.0);
    below += log_axis(10.0, 1.0e-6, 1.0e-3);
    below += log_axis(2.0, 0.1, 1.0);
    below += log_axis(10.0, 1.0e-9, 1.0e-7);

    let mut thousands = 0;
    thousands += log_axis(10.0, 1.0, 1.0e6);
    thousands += log_axis(2.0, 1000.0, 5000.0);
    thousands += log_axis(core::f32::consts::E, 1000.0, 3000.0);
    thousands += log_axis(10.0, 1.0e6, 1.0e13);
    thousands += log_axis(10.0, 1.0e15, 1.0e18);

    let mut scales = 0;
    let linear = LinearScale::new(ScaleConfig::new(0.0, 10.0)).unwrap();
    scales += scale("LinearScale", &linear, &linear.get_ticks(5).unwrap());
    let ten = LogarithmicScale::new(ScaleConfig::new(0.001, 1.0), 10.0).unwrap();
    scales += scale("LogarithmicScale base 10", &ten, &[0.001, 0.002, 0.05]);
    let two = LogarithmicScale::new(ScaleConfig::new(0.001, 1.0), 2.0).unwrap();
    scales += scale("LogarithmicScale base 2", &two, &[0.001, 0.25]);
    let custom = CustomScale::new(ScaleConfig::new(0.0, 0.01), Ok, Ok);
    scales += scale("CustomScale", &custom, &[0.001, -0.004, 0.5]);

    // Not counted: see "Left open" in README.md.
    println!("OPEN, not counted");
    for value in [3.0e9f32, -1.0e12] {
        row(value, &value.format(), 1.0e-5);
    }
    row(0.125, &linear.format_value(0.125), 1.0e-3);
    row(1050.0, &linear.format_value(1050.0), 1.0e-3);

    println!(
        "SUMMARY backend={} format={format} log-below-1={below} log-thousands={thousands} \
         scale={scales}",
        core::any::type_name_of_val(&Math::backend()),
    );
}
