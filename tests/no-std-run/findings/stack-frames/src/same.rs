//! Results that must not change: sorted series, from fixed seeds. One line per
//! kind of x, so that a difference can be found.

use core::cmp::Ordering;
use core::fmt;

use embedded_charts::prelude::*;

use crate::util::{Rng, Sum};

/// An x coordinate in the total order of IEEE 754: NaN has a place in it, and
/// -0 comes before 0.
#[derive(Clone, Copy)]
struct Total(f32);

impl Ord for Total {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// An x coordinate whose NaN equals everything. That is no valid `Ord`, so there
/// is no right result; it is only compared before and after the patch.
#[derive(Clone, Copy)]
struct Loose(f32);

impl Ord for Loose {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.partial_cmp(&other.0).unwrap_or(Ordering::Equal)
    }
}

macro_rules! from_ord {
    ($($t:ty)*) => {$(
        impl PartialOrd for $t {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }
        impl PartialEq for $t {
            fn eq(&self, other: &Self) -> bool {
                self.cmp(other) == Ordering::Equal
            }
        }
        impl Eq for $t {}
    )*};
}
from_ord!(Total Loose);

/// `y` holds the place before sorting, so that a swap of equal x shows.
#[derive(Clone, Copy, PartialEq)]
struct Sample<X>(X, u32);

impl<X: PartialOrd + Copy> DataPoint for Sample<X> {
    type X = X;
    type Y = u32;
    fn x(&self) -> X {
        self.0
    }
    fn y(&self) -> u32 {
        self.1
    }
    fn new(x: X, y: u32) -> Self {
        Self(x, y)
    }
}

/// Sorts `count` series of 0 to 256 points and prints their checksum. On the
/// host every result is also compared with the stable sort of the standard
/// library, unless `reference` is false.
fn sort_series<X: Ord + Copy>(
    out: &mut impl fmt::Write,
    name: &str,
    count: u32,
    reference: bool,
    make: fn(&mut Rng, u32) -> X,
    bits: fn(X) -> u32,
) -> fmt::Result {
    let mut sum = Sum::new();
    let mut wrong = 0;
    for case in 0..count {
        let mut rng = Rng::new(case);
        // Half of the series have few different x, so many equal ones.
        let range = [2, 5, 40, 1000, 1 << 20, 1 << 24][rng.below(6) as usize];
        let mut data = StaticDataSeries::<Sample<X>, 256>::new();
        for i in 0..rng.below(257) {
            let _ = data.push(Sample(make(&mut rng, range), i));
        }
        #[cfg(not(target_os = "none"))]
        let expected = {
            let mut points = data.as_slice().to_vec();
            if reference {
                points.sort_by_key(|p| p.0);
            }
            points
        };
        data.sort_by_x();
        #[cfg(not(target_os = "none"))]
        {
            let same = expected.iter().map(|p| p.1).eq(data.iter().map(|p| p.1));
            wrong += u32::from(reference && !same);
        }
        #[cfg(target_os = "none")]
        {
            wrong += u32::from(reference && !data.as_slice().is_sorted_by_key(|p| (p.0, p.1)));
        }
        for p in data.iter() {
            sum.add(bits(p.0));
            sum.add(p.1);
        }
    }
    writeln!(
        out,
        "SAME {name} count={count} wrong={wrong} sum={:08x}",
        sum.0
    )
}

/// Runs everything: 12,000 series in total, 10,000 of them with a defined order.
///
/// # Errors
///
/// Only those of `out`.
pub fn run(out: &mut impl fmt::Write) -> fmt::Result {
    fn float(rng: &mut Rng, range: u32) -> f32 {
        match rng.below(16) {
            0 => f32::NAN,
            1 => -f32::NAN,
            2 => -0.0,
            3 => 0.0,
            4 => f32::NEG_INFINITY,
            _ => rng.below(range) as f32 - range as f32 / 2.0,
        }
    }
    sort_series(
        out,
        "sort_i32",
        6000,
        true,
        |rng, range| rng.below(range) as i32 - 1,
        |x| x as u32,
    )?;
    sort_series(
        out,
        "sort_total_nan",
        4000,
        true,
        |rng, range| Total(float(rng, range)),
        |x| x.0.to_bits(),
    )?;
    sort_series(
        out,
        "sort_loose_nan",
        2000,
        false,
        |rng, range| Loose(float(rng, range)),
        |x| x.0.to_bits(),
    )
}
