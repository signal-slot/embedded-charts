//! For every chart, data axis and centre, shrinks the data range and prints the
//! last range that is drawn right and the first one that is not.
//!
//! `small-range` prints the table; `small-range <chart> <axis> <centre> <range>`
//! prints the expected and the drawn numbers of one drawing.

mod charts;
mod target;

use charts::{probes, Axis, Compare, Input, Probe};

/// 100 down to 1e-6 in steps of 1, 2 and 5.
fn ladder() -> Vec<String> {
    let mut steps = vec!["100".to_string()];
    for exponent in (-6..=1).rev() {
        for mantissa in [5, 2, 1] {
            steps.push(format!("{mantissa}e{exponent}"));
        }
    }
    steps
}

/// Largest difference between two lists, infinite if something is missing.
fn difference(expected: &[f64], drawn: Option<&[f64]>) -> f64 {
    match drawn {
        Some(drawn) if drawn.len() == expected.len() => expected
            .iter()
            .zip(drawn)
            // `max` would drop a NaN, so a NaN counts as infinitely far
            .map(|(e, d)| {
                let d = (e - d).abs();
                if d.is_nan() {
                    f64::INFINITY
                } else {
                    d
                }
            })
            .fold(0.0, f64::max),
        _ => f64::INFINITY,
    }
}

/// The allowed difference: 1 pixel. The surplus of 0.01 covers places that
/// fall on a whole pixel, where the last bit of `f32` decides whether the
/// library's truncation lands on it or on the pixel before.
fn limit(compare: Compare) -> f64 {
    match compare {
        Compare::Pixels => 1.01,
        Compare::Step => 0.0,
    }
}

fn drawn_right(probe: &Probe, input: &Input) -> bool {
    let stored = input.stored();
    difference(&(probe.expect)(&stored), (probe.draw)(&stored).as_deref()) <= limit(probe.compare)
}

/// Whether the values as `f32` still stand for the places of the values meant.
fn f32_right(probe: &Probe, input: &Input) -> bool {
    let stored = (probe.expect)(&input.stored());
    difference(&(probe.expect)(input), Some(&stored)) <= limit(probe.compare)
}

/// `last right` and `first wrong` of the ladder, or `-` where there is none.
fn edge(steps: &[String], right: &[bool]) -> (String, String) {
    match right.iter().position(|r| !r) {
        None => (steps[steps.len() - 1].clone(), "-".into()),
        Some(0) => ("-".into(), steps[0].clone()),
        Some(i) => (steps[i - 1].clone(), steps[i].clone()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [chart, axis, centre, range] = &args[..] {
        let probe = probes()
            .into_iter()
            .find(|p| p.name == chart)
            .expect("unknown chart");
        let axis = if axis == "x" { Axis::X } else { Axis::Y };
        let input = (probe.input)(axis, centre.parse().unwrap(), range.parse().unwrap());
        let stored = input.stored();
        println!("x {:?}\ny {:?}", stored.x, stored.y);
        println!("meant    {:?}", (probe.expect)(&input));
        println!("expected {:?}", (probe.expect)(&stored));
        println!("drawn    {:?}", (probe.draw)(&stored));
        return;
    }
    assert!(args.is_empty(), "usage: [chart axis centre range]");

    println!(
        "backend={}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    );
    println!("chart\taxis\tcentre\tlast_right\tfirst_wrong\tf32_first_wrong\tright_again");
    let steps = ladder();
    for probe in probes() {
        for axis in [Axis::Y, Axis::X] {
            if axis == Axis::X && !probe.has_x {
                continue;
            }
            for centre in [0.0, 20.0] {
                let inputs: Vec<Input> = steps
                    .iter()
                    .map(|s| (probe.input)(axis, centre, s.parse().unwrap()))
                    .collect();
                let right: Vec<bool> = inputs.iter().map(|i| drawn_right(&probe, i)).collect();
                let data: Vec<bool> = inputs.iter().map(|i| f32_right(&probe, i)).collect();
                let (last, first) = edge(&steps, &right);
                // Smaller ranges that are right again after the first wrong one.
                let again = right.iter().skip_while(|r| **r).filter(|r| **r).count();
                println!(
                    "{}\t{}\t{}\t{last}\t{first}\t{}\t{again}",
                    probe.name,
                    if axis == Axis::X { "x" } else { "y" },
                    centre,
                    edge(&steps, &data).1,
                );
            }
        }
    }
}
