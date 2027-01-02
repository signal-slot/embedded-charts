//! With an infinite base, `LogTickGenerator` has no power but 1.

use embedded_charts::axes::{LogTickGenerator, TickGenerator};

/// The value of every tick and whether it is a major one.
fn ticks(generator: &LogTickGenerator, min: f32, max: f32, count: usize) -> Vec<(f32, bool)> {
    let ticks = generator.generate_ticks(min, max, count);
    ticks.iter().map(|t| (t.value, t.is_major)).collect()
}

/// Without and with minor ticks: an infinite base has none.
fn infinite_base() -> [LogTickGenerator; 2] {
    let plain = LogTickGenerator::with_base(f32::INFINITY);
    [plain.clone(), plain.with_minor_ticks()]
}

#[test]
fn a_low_range_with_1_has_only_the_tick_at_1() {
    for generator in infinite_base() {
        for count in [1, 10, 32] {
            assert_eq!(ticks(&generator, 1e-39, 10.0, count), [(1.0, true)]);
        }
        let all = ticks(&generator, f32::from_bits(1), f32::INFINITY, 10);
        assert_eq!(all, [(1.0, true)]);
    }
}

#[test]
fn a_range_without_1_has_no_tick() {
    for generator in infinite_base() {
        for count in [1, 10, 32] {
            assert_eq!(ticks(&generator, 1e-39, 0.5, count), []);
            assert_eq!(ticks(&generator, 2.0, f32::MAX, count), []);
        }
    }
}

#[test]
fn base_10_keeps_all_its_powers() {
    let expected = [(1.0, true), (10.0, true), (100.0, true), (1000.0, true)];
    assert_eq!(ticks(&LogTickGenerator::new(), 1.0, 1000.0, 10), expected);
}
