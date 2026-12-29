//! Tests of the harness itself: checksums, frame buffer, number output and
//! runner.
//!
//! The host and the emulated images share this code, so a fault in it changes
//! both outputs in the same way and `compare.sh` cannot see it. Expected values
//! therefore come from the FNV-1a written here, not from the package, and no
//! chart checksum is stored.

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::Point,
    pixelcolor::{raw::RawU16, Rgb565},
    Pixel,
};
#[cfg(not(feature = "band"))]
use embedded_graphics::{
    geometry::{Dimensions, Size},
    primitives::Rectangle,
};
use no_std_run::{
    all_scenarios, run_all, run_scenarios, write_dec, write_hex8, DataSum, Fnv1a, FrameBuffer,
    Scenario, Sink, BACKEND, FB_HEIGHT, FB_WIDTH,
};
#[cfg(not(feature = "band"))]
use std::collections::HashSet;

const PIXELS: usize = FB_WIDTH * FB_HEIGHT;

/// FNV-1a, 32 bits, from its definition: independent of the package's code.
fn fnv(bytes: &[u8]) -> u32 {
    bytes.iter().fold(2_166_136_261_u32, |h, &b| {
        ((u64::from(h ^ u32::from(b)) * 16_777_619) % (1 << 32)) as u32
    })
}

/// The expected checksum of a frame that holds these raw values.
fn frame_fnv(pixels: &[u16]) -> u32 {
    let bytes: Vec<u8> = pixels
        .iter()
        .flat_map(|&p| [(p % 256) as u8, (p / 256) as u8])
        .collect();
    fnv(&bytes)
}

fn raw(v: u16) -> Rgb565 {
    Rgb565::from(RawU16::new(v))
}

fn put(fb: &mut FrameBuffer, x: i32, y: i32, v: u16) {
    fb.draw_iter([Pixel(Point::new(x, y), raw(v))]).unwrap();
}

#[derive(Default)]
struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

impl Out {
    fn text(self) -> String {
        String::from_utf8(self.0).unwrap()
    }
}

// ------------------------------------------------------------------ Fnv1a

#[test]
fn fnv1a_matches_the_definition_for_every_byte_and_across_calls() {
    // The reference itself, against a published vector.
    assert_eq!(fnv(b"foobar"), 0xbf9c_f968);
    let all: Vec<u8> = (0..=255).collect();
    for hash in [Fnv1a::new(), Fnv1a::default()] {
        assert_eq!(hash.value(), fnv(b""));
        let mut hash = hash;
        for (i, chunk) in all.chunks(7).enumerate() {
            hash.bytes(chunk);
            assert_eq!(hash.value(), fnv(&all[..(i * 7 + chunk.len())]));
        }
    }
}

// ------------------------------------------------------------ FrameBuffer

#[test]
#[cfg(not(feature = "band"))] // needs the whole frame
fn the_frame_is_128_by_64_and_starts_black() {
    assert_eq!((FB_WIDTH, FB_HEIGHT), (128, 64));
    for fb in [FrameBuffer::new(), FrameBuffer::default()] {
        assert_eq!(
            fb.bounding_box(),
            Rectangle::new(Point::zero(), Size::new(128, 64))
        );
        assert_eq!(fb.pixels(), [0; PIXELS]);
        assert_eq!(fb.lit(), 0);
        assert_eq!(fb.sum(), frame_fnv(&[0; PIXELS]));
    }
}

#[test]
#[cfg(not(feature = "band"))] // needs the whole frame
fn every_position_has_its_own_place_and_checksum() {
    let mut fb = FrameBuffer::new();
    let mut sums = HashSet::from([fb.sum()]);
    let mut want = vec![0u16; PIXELS];
    for y in 0..FB_HEIGHT {
        for x in 0..FB_WIDTH {
            fb.reset();
            put(&mut fb, x as i32, y as i32, 1);
            let i = y * FB_WIDTH + x;
            want[i] = 1;
            assert_eq!(fb.pixels(), &want[..], "({x}, {y})");
            want[i] = 0;
            assert_eq!(fb.lit(), 1, "({x}, {y})");
            assert!(sums.insert(fb.sum()), "({x}, {y}) repeats a checksum");
        }
    }
}

#[test]
#[cfg(not(feature = "band"))] // needs the whole frame
fn every_colour_bit_is_stored_lit_and_summed() {
    // The first and last pixel, and one inside.
    for (x, y) in [(0, 0), (77, 31), (127, 63)] {
        let i = y as usize * FB_WIDTH + x as usize;
        let mut sums = HashSet::new();
        for v in (0..16).map(|bit| 1u16 << bit).chain([0xFFFF]) {
            let mut fb = FrameBuffer::new();
            put(&mut fb, x, y, v);
            let mut want = [0u16; PIXELS];
            want[i] = v;
            assert_eq!(fb.pixels(), want, "{v:#06x}");
            assert_eq!(fb.lit(), 1, "{v:#06x}");
            assert_eq!(fb.sum(), frame_fnv(&want), "{v:#06x}");
            assert!(sums.insert(fb.sum()));
        }
    }
}

#[test]
#[cfg(not(feature = "band"))] // needs the whole frame
fn pixels_outside_the_frame_change_nothing() {
    let mut fb = FrameBuffer::new();
    put(&mut fb, 5, 5, 0x1234);
    let before = (fb.pixels().to_vec(), fb.sum(), fb.lit());
    let edges = [i32::MIN, -129, -128, -65, -64, -1];
    let past_x = [128, 129, 255, 256, 65_536, i32::MAX];
    let past_y = [64, 65, 127, 128, 65_536, i32::MAX];
    let inside = [0, 1, 5, 63];
    let mut outside = Vec::new();
    for x in edges.into_iter().chain(past_x) {
        for y in inside.into_iter().chain(edges).chain(past_y) {
            outside.push(Point::new(x, y));
        }
    }
    for y in edges.into_iter().chain(past_y) {
        outside.extend(inside.map(|x| Point::new(x, y)));
    }
    for p in outside {
        put(&mut fb, p.x, p.y, 0xFFFF);
        assert_eq!(fb.pixels(), &before.0[..], "{p:?}");
    }
    assert_eq!((fb.sum(), fb.lit()), (before.1, before.2));
}

#[test]
#[cfg(not(feature = "band"))] // needs the whole frame
fn an_outside_pixel_does_not_stop_the_ones_after_it() {
    let mut fb = FrameBuffer::new();
    fb.draw_iter([
        Pixel(Point::new(-1, 0), raw(9)),
        Pixel(Point::new(128, 0), raw(9)),
        Pixel(Point::new(2, 0), raw(7)),
    ])
    .unwrap();
    assert_eq!((fb.pixels()[2], fb.lit()), (7, 1));
}

#[test]
#[cfg(not(feature = "band"))] // needs the whole frame
fn lit_counts_each_non_black_pixel_once_up_to_the_whole_frame() {
    let mut fb = FrameBuffer::new();
    fb.clear(raw(0x8000)).unwrap();
    assert_eq!(fb.lit(), 8192);
    assert_eq!(fb.sum(), frame_fnv(&[0x8000; PIXELS]));
    // Drawing over a pixel replaces it, also with black.
    put(&mut fb, 0, 0, 1);
    assert_eq!((fb.pixels()[0], fb.lit()), (1, 8192));
    put(&mut fb, 0, 0, 0);
    assert_eq!((fb.pixels()[0], fb.lit()), (0, 8191));
    fb.reset();
    assert_eq!(fb.pixels(), [0; PIXELS]);
}

#[test]
fn swapping_two_pixel_values_changes_the_checksum() {
    let sum = |a, b| {
        let mut fb = FrameBuffer::new();
        put(&mut fb, 0, 0, a);
        put(&mut fb, 1, 0, b);
        fb.sum()
    };
    assert_ne!(sum(1, 2), sum(2, 1));
    assert_ne!(sum(0x0100, 0), sum(0x0001, 0));
}

// ---------------------------------------------------------------- DataSum

/// The checksum after `add`, which must count as one value.
fn one(add: impl FnOnce(&mut DataSum)) -> u32 {
    let mut sum = DataSum::new();
    add(&mut sum);
    assert_eq!(sum.count(), 1);
    sum.value()
}

#[test]
fn a_new_data_sum_is_empty() {
    for sum in [DataSum::new(), DataSum::default()] {
        assert_eq!((sum.value(), sum.count()), (fnv(b""), 0));
    }
}

#[test]
fn each_value_type_is_hashed_as_its_little_endian_bytes() {
    for v in [0.0, -0.0, 1.5, f32::MIN, f32::MAX, f32::from_bits(1)] {
        assert_eq!(one(|s| s.f32(v)), fnv(&v.to_bits().to_le_bytes()), "{v}");
    }
    for v in [f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(one(|s| s.f32(v)), fnv(&v.to_bits().to_le_bytes()), "{v}");
    }
    for v in [0, 1, -1, 0x0102_0304, i32::MIN, i32::MAX] {
        assert_eq!(one(|s| s.i32(v)), fnv(&v.to_le_bytes()), "{v}");
    }
    for v in [0, 1, 0x0102_0304, u32::MAX] {
        assert_eq!(one(|s| s.u32(v)), fnv(&v.to_le_bytes()), "{v}");
    }
    for v in [0, 1, 0x0102_0304, usize::MAX] {
        assert_eq!(one(|s| s.usize(v)), fnv(&(v as u64).to_le_bytes()), "{v}");
    }
    assert_eq!(one(|s| s.bool(false)), fnv(&[0]));
    assert_eq!(one(|s| s.bool(true)), fnv(&[1]));
    for v in [&b""[..], b"x", b"a longer text, 0123456789"] {
        assert_eq!(one(|s| s.bytes(v)), fnv(v));
    }
}

#[test]
fn values_accumulate_in_order_and_every_type_changes_the_sum() {
    type Step = (fn(&mut DataSum), &'static [u8]);
    let steps: [Step; 6] = [
        (|s| s.f32(1.0), &[0, 0, 0x80, 0x3F]),
        (|s| s.i32(-2), &[0xFE, 0xFF, 0xFF, 0xFF]),
        (|s| s.u32(3), &[3, 0, 0, 0]),
        (|s| s.usize(4), &[4, 0, 0, 0, 0, 0, 0, 0]),
        (|s| s.bool(false), &[0]),
        (|s| s.bytes(b"end"), b"end"),
    ];
    let mut sum = DataSum::new();
    let mut hashed = Vec::new();
    for (i, (add, bytes)) in steps.into_iter().enumerate() {
        let before = sum.value();
        add(&mut sum);
        hashed.extend_from_slice(bytes);
        assert_ne!(sum.value(), before, "step {i}");
        assert_eq!(sum.value(), fnv(&hashed), "step {i}");
        assert_eq!(sum.count() as usize, i + 1);
    }
}

#[test]
fn zero_signs_differ_and_all_nans_are_one_value() {
    assert_ne!(one(|s| s.f32(0.0)), one(|s| s.f32(-0.0)));
    let nan = fnv(&f32::NAN.to_bits().to_le_bytes());
    // Quiet and signalling, both signs, lowest and highest payloads.
    for bits in [
        0x7F80_0001,
        0x7FBF_FFFF,
        0x7FC0_0000,
        0x7FC0_0001,
        0x7FFF_FFFF,
        0xFF80_0001,
        0xFFC0_0000,
        0xFFFF_FFFF,
    ] {
        assert_eq!(one(|s| s.f32(f32::from_bits(bits))), nan, "{bits:#010x}");
    }
    assert_ne!(one(|s| s.f32(f32::INFINITY)), nan);
    assert_ne!(one(|s| s.f32(f32::NEG_INFINITY)), nan);
}

// ----------------------------------------------------------- number output

#[test]
fn decimal_numbers_are_right_at_their_limits() {
    let mut values = vec![0u32, u32::MAX - 1, u32::MAX, 1 << 31];
    for power in (0..10).map(|e| 10u32.pow(e)) {
        values.extend([power - 1, power, power + 1]);
    }
    for v in values {
        let mut out = Out::default();
        write_dec(&mut out, v);
        assert_eq!(out.text(), v.to_string());
    }
}

#[test]
fn hex_numbers_have_8_lowercase_digits() {
    let mut values = vec![0, u32::MAX, 0x0123_4567, 0x89ab_cdef];
    values.extend((0..32).map(|bit| 1u32 << bit));
    for v in values {
        let mut out = Out::default();
        write_hex8(&mut out, v);
        assert_eq!(out.text(), format!("{v:08x}"));
    }
}

#[test]
fn numbers_can_be_written_to_a_dyn_sink() {
    let mut out = Out::default();
    let sink: &mut dyn Sink = &mut out;
    write_dec(sink, 42);
    write_hex8(sink, 42);
    assert_eq!(out.text(), "420000002a");
}

// ----------------------------------------------------------------- runner

fn begin() -> String {
    format!("BEGIN backend={BACKEND}\n")
}

fn run(scenarios: &[Scenario]) -> String {
    let mut out = Out::default();
    run_scenarios(scenarios, &mut FrameBuffer::new(), &mut out);
    out.text()
}

#[test]
fn the_backend_name_follows_the_enabled_feature() {
    let want = if cfg!(feature = "floating-point") {
        "floating-point"
    } else if cfg!(feature = "libm-math") {
        "libm-math"
    } else if cfg!(feature = "fixed-point") {
        "fixed-point"
    } else if cfg!(feature = "cordic-math") {
        "cordic-math"
    } else {
        "integer-math"
    };
    assert_eq!(BACKEND, want);
}

fn full(fb: &mut FrameBuffer) -> bool {
    fb.clear(raw(0xFFFF)).is_ok()
}

fn failing_draw(fb: &mut FrameBuffer) -> bool {
    put(fb, 1, 1, 5);
    false
}

fn nothing(_: &mut FrameBuffer) -> bool {
    true
}

fn number(sum: &mut DataSum) -> bool {
    sum.u32(7);
    true
}

fn failing_number(sum: &mut DataSum) -> bool {
    sum.u32(8);
    false
}

#[test]
fn each_scenario_reports_its_own_name_result_sum_and_lit() {
    let mut failed = [0u16; PIXELS];
    failed[FB_WIDTH + 1] = 5;
    let full_sum = frame_fnv(&[0xFFFF; PIXELS]);
    let failed_sum = frame_fnv(&failed);
    let black_sum = frame_fnv(&[0; PIXELS]);
    let seven = fnv(&7u32.to_le_bytes());
    let eight = fnv(&8u32.to_le_bytes());
    // Failures first and in the middle: the run goes on, and neither a frame
    // nor a data checksum carries over to the next scenario.
    let got = run(&[
        Scenario::draw("failing_draw_0", failing_draw),
        Scenario::draw("full", full),
        Scenario::draw("nothing", nothing),
        Scenario::data("failing_number", failing_number),
        Scenario::data("number", number),
        Scenario::data("number_again", number),
    ]);
    assert_eq!(
        got,
        format!(
            "{}\
             RUN name=failing_draw_0 ok=0 sum={failed_sum:08x} lit=1\n\
             RUN name=full ok=1 sum={full_sum:08x} lit=8192\n\
             RUN name=nothing ok=1 sum={black_sum:08x} lit=0\n\
             RUN name=failing_number ok=0 sum={eight:08x} lit=-\n\
             RUN name=number ok=1 sum={seven:08x} lit=-\n\
             RUN name=number_again ok=1 sum={seven:08x} lit=-\n\
             END count=6\n",
            begin()
        )
    );
}

#[test]
fn end_counts_the_run_lines() {
    for n in [0usize, 1, 9, 10, 101, 1000] {
        let list = vec![Scenario::data("n", number); n];
        let got = run(&list);
        assert_eq!(got.lines().filter(|l| l.starts_with("RUN ")).count(), n);
        assert!(got.starts_with(&begin()));
        assert!(got.ends_with(&format!("\nEND count={n}\n")), "{n}");
        assert_eq!(got.lines().count(), n + 2);
    }
}

/// Without stored chart checksums: `run_all` must print what `run_scenarios`
/// prints for every registered scenario, one line each, in registry order.
#[test]
fn run_all_runs_every_registered_scenario() {
    let list: Vec<Scenario> = all_scenarios().copied().collect();
    assert!(!list.is_empty());
    let mut out = Out::default();
    run_all(&mut FrameBuffer::new(), &mut out);
    let got = out.text();
    assert_eq!(got, run(&list));

    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), list.len() + 2);
    for (line, s) in lines[1..].iter().zip(&list) {
        assert!(
            line.starts_with(&format!("RUN name={} ok=", s.name)),
            "{line}"
        );
    }
    assert_eq!(
        *lines.last().unwrap(),
        format!("END count={}", list.len()).as_str()
    );
}
