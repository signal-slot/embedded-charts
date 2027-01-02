//! `LogTickGenerator::with_minor_ticks` adds minor ticks between the powers.

use embedded_charts::axes::{LogTickGenerator, Tick, TickGenerator};

fn ticks(generator: LogTickGenerator, min: f32, max: f32, count: usize) -> Vec<Tick<f32>> {
    let ticks = generator.generate_ticks(min, max, count);
    assert!(ticks.windows(2).all(|t| t[0].value < t[1].value));
    assert!(ticks.iter().all(|t| t.is_major == t.label.is_some()));
    ticks.to_vec()
}

/// The minor ticks are within 0.1 % of `expected`.
fn assert_minor(ticks: &[Tick<f32>], expected: &[f32]) {
    let minor = ticks.iter().filter(|t| !t.is_major).map(|t| t.value);
    let minor: Vec<f32> = minor.collect();
    assert_eq!(minor.len(), expected.len(), "{minor:?}");
    for (got, want) in minor.iter().zip(expected) {
        assert!((got - want).abs() <= want * 0.001, "{minor:?}");
    }
}

#[test]
fn minor_ticks_are_the_multiples_of_each_power() {
    let generator = LogTickGenerator::new().with_minor_ticks();
    let expected = [
        3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 20.0, 30.0, 40.0, 50.0, 60.0,
    ];
    assert_minor(&ticks(generator.clone(), 2.5, 65.0, 32), &expected);
    // Also where the range holds no power
    assert_minor(&ticks(generator, 2.5, 5.5, 32), &[3.0, 4.0, 5.0]);

    let base_4 = LogTickGenerator::with_base(4.0).with_minor_ticks();
    assert_minor(&ticks(base_4, 1.0, 16.0, 32), &[2.0, 3.0, 8.0, 12.0]);
    for base in [2.0, 1.0e30, f32::INFINITY] {
        let none = LogTickGenerator::with_base(base).with_minor_ticks();
        assert_minor(&ticks(none, 1.0, 8.0, 32), &[]);
    }
}

#[test]
fn major_ticks_stay_the_same_and_go_first() {
    for (min, max) in [(1.0, 1000.0), (2.5, 65.0), (1.0, 10_000.0)] {
        for count in [0, 1, 3, 4, 10, 32, 50] {
            let plain = ticks(LogTickGenerator::new(), min, max, count);
            assert!(plain.iter().all(|t| t.is_major));
            let all = ticks(LogTickGenerator::new().with_minor_ticks(), min, max, count);
            assert!(all.len() <= count.min(32));
            let majors: Vec<_> = all.into_iter().filter(|t| t.is_major).collect();
            assert_eq!(majors, plain, "{min}..{max}, {count}");
        }
    }
}

#[test]
fn no_major_tick_is_lost_when_the_list_is_full() {
    // Ten powers and 72 multiples for a list of 32
    let generator = LogTickGenerator::new().with_minor_ticks();
    for count in [10, 11, 20, 32, 50] {
        let all = ticks(generator.clone(), 1.0, 1.0e9, count);
        let majors: Vec<f32> = all.iter().filter(|t| t.is_major).map(|t| t.value).collect();
        assert_eq!(
            majors,
            [1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9],
            "{count}"
        );
        assert_eq!(all.len(), count.min(32), "{count}");
    }
    // The minor ticks run out at the upper end
    let all = ticks(generator.clone(), 1.0, 1.0e9, 32);
    let last_minor = all.iter().rfind(|t| !t.is_major).unwrap();
    assert_eq!(last_minor.value, 700.0);
    assert_eq!(all.iter().filter(|t| !t.is_major).count(), 22);

    // Where not every power is a tick, there are no minor ticks
    let thinned = ticks(generator.clone(), 1.0e-30, 1.0e30, 32);
    assert_eq!(thinned.len(), 31);
    assert!(thinned.iter().all(|t| t.is_major));
    let plain = ticks(LogTickGenerator::new(), 1.0e-30, 1.0e30, 32);
    assert_eq!(thinned, plain);
    // Fewer ticks than powers
    let few = ticks(generator, 1.0, 1.0e9, 5);
    assert!(few.len() <= 5 && few.iter().all(|t| t.is_major));
}

#[test]
fn a_base_just_above_a_whole_number_has_no_minor_tick_beside_a_power() {
    // 10 was a minor tick next to the major tick 10.000001
    let base = f32::from_bits(10.0f32.to_bits() + 1);
    let all = ticks(
        LogTickGenerator::with_base(base).with_minor_ticks(),
        1.0,
        200.0,
        32,
    );
    let expected = [
        2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0,
        200.0,
    ];
    assert_minor(&all, &expected);
}

#[test]
fn a_range_without_a_power_has_a_minor_tick_even_if_only_one_fits() {
    let generator = LogTickGenerator::new().with_minor_ticks();
    assert_minor(&ticks(generator, 2.5, 5.5, 1), &[3.0]);
}

#[test]
fn bases_up_to_32_have_all_their_multiples() {
    // 32 ticks: the list is just full
    let base_32 = LogTickGenerator::with_base(32.0).with_minor_ticks();
    let expected: Vec<f32> = (2..32).map(|factor| factor as f32).collect();
    assert_minor(&ticks(base_32, 1.0, 32.0, 32), &expected);

    let base_20 = LogTickGenerator::with_base(20.0).with_minor_ticks();
    let expected: Vec<f32> = (3..20).map(|factor| factor as f32 * 20.0).collect();
    assert_minor(&ticks(base_20, 50.0, 390.0, 32), &expected);
}

#[test]
fn the_multiples_end_below_32_for_any_base() {
    let minors = |base: f32, max: f32| -> Vec<f32> {
        let generator = LogTickGenerator::with_base(base).with_minor_ticks();
        let ticks = ticks(generator, 1.0, max, 32);
        let minor = ticks.iter().filter(|t| !t.is_major).map(|t| t.value);
        minor.collect()
    };
    let whole = |last: i32| -> Vec<f32> { (2..=last).map(|value| value as f32).collect() };
    assert_eq!(minors(32.0, 31.5), whole(31));
    assert_eq!(minors(31.5, 31.25), whole(31));
    assert_eq!(minors(16.0, 15.5), whole(15));
    // The last multiple can be less than 1 below the next power
    assert_eq!(minors(2.5, 2.25), whole(2));
    assert!(minors(32.5, 32.25).is_empty());
}

/// Three ticks for ten powers: two of the powers fit, and the free place is
/// not given to a minor tick.
#[test]
fn a_free_place_beside_thinned_powers_stays_free() {
    let generator = LogTickGenerator::new().with_minor_ticks();
    let ticks = ticks(generator, 6.4e28, f32::MAX, 3);
    let values: Vec<f32> = ticks.iter().map(|t| t.value).collect();
    assert_eq!(values, [1.0e32, 1.0e36]);
    assert!(ticks.iter().all(|t| t.is_major));
}

#[test]
fn a_list_of_32_holds_32_powers() {
    let powers: Vec<f32> = (-20..=11)
        .map(|exponent| format!("1e{exponent}").parse().unwrap())
        .collect();
    for generator in [
        LogTickGenerator::new(),
        LogTickGenerator::new().with_minor_ticks(),
    ] {
        let ticks = ticks(generator, 1.0e-20, 1.0e11, 32);
        let values: Vec<f32> = ticks.iter().map(|t| t.value).collect();
        assert_eq!(values, powers);
    }
}

/// Ten times 1 and the first power are both cut to the upper limit here:
/// `ticks` checks that the values rise, so the tick is there only once.
#[test]
fn a_multiple_at_the_next_power_is_not_repeated() {
    let base = f32::from_bits(10.0f32.to_bits() + 1);
    let generator = LogTickGenerator::with_base(base).with_minor_ticks();
    let ticks = ticks(generator, 2.0, 10.0, 32);
    assert_minor(&ticks, &[2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    let last = ticks.last().unwrap();
    assert!(last.is_major && last.value == 10.0, "{ticks:?}");
}
