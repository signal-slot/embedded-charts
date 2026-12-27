//! The `band` feature changes how much of the frame is in RAM, not what is
//! printed.
//!
//! One cargo invocation holds only one of the two builds, so the comparison
//! builds and runs the host program itself, with and without the feature, for
//! every maths backend. It needs no feature on the `cargo test` command line.

use std::process::Command;

const BACKENDS: [&str; 5] = [
    "floating-point",
    "libm-math",
    "fixed-point",
    "cordic-math",
    "integer-math",
];

/// What the host program prints when built with these features only.
fn host_output(features: &str) -> String {
    let out = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--release", "--locked", "--bin", "host"])
        .args(["--no-default-features", "--features", features])
        // Its own build directory, inside the one of this test.
        .args([
            "--target-dir",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/band"),
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cannot run cargo");
    assert!(
        out.status.success(),
        "host program with {features}: {}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn band_and_full_frame_builds_print_the_same_lines() {
    for backend in BACKENDS {
        let full = host_output(backend);
        let band = host_output(&format!("{backend},band"));

        // Two equal but empty or cut outputs would prove nothing.
        let lines: Vec<&str> = full.lines().collect();
        assert_eq!(lines[0], format!("BEGIN backend={backend}"));
        let count = lines.len() - 2;
        assert!(count > 0, "{backend}: no scenarios");
        assert_eq!(lines[count + 1], format!("END count={count}"));

        let differing: Vec<String> = lines
            .iter()
            .zip(band.lines())
            .filter(|(f, b)| *f != b)
            .map(|(f, b)| format!("full: {f}\nband: {b}"))
            .collect();
        assert!(differing.is_empty(), "{backend}:\n{}", differing.join("\n"));
        assert_eq!(band, full, "{backend}");
    }
}

/// The frame of the `band` build itself.
#[cfg(feature = "band")]
mod banded {
    use embedded_graphics::{
        draw_target::DrawTarget,
        geometry::{Dimensions, Point, Size},
        pixelcolor::{Rgb565, RgbColor},
        primitives::Rectangle,
        Pixel,
    };
    use no_std_run::{FrameBuffer, FB_WIDTH};

    #[test]
    fn stores_a_band_but_reports_the_whole_frame() {
        let mut fb = FrameBuffer::new();
        assert!(core::mem::size_of::<FrameBuffer>() < 1024);
        assert_eq!(
            fb.bounding_box(),
            Rectangle::new(Point::zero(), Size::new(128, 64))
        );
        let rows = fb.pixels().len() / FB_WIDTH;
        assert!((1..64).contains(&rows));

        fb.clear(Rgb565::WHITE).unwrap();
        assert_eq!(fb.lit() as usize, rows * FB_WIDTH);

        fb.reset();
        fb.draw_iter([
            Pixel(Point::new(0, -1), Rgb565::WHITE),
            Pixel(Point::new(0, rows as i32), Rgb565::WHITE),
            Pixel(Point::new(FB_WIDTH as i32, 0), Rgb565::WHITE),
        ])
        .unwrap();
        assert_eq!(fb.lit(), 0);
    }
}
