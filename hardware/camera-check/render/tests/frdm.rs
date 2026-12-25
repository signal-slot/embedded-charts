//! FRDM-MCXA153 shield references: size, pinned checksums, and the frame
//! buffer inside each picture is chart-bench's own for that scenario.
use std::path::PathBuf;

use camera_ref::frdm;
use chart_bench::{draw_scenario, FrameBuffer, FRDM_MCXA153};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

fn out_dir() -> PathBuf {
    let base = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    base.join(format!("camera-ref-frdm-test-{}", std::process::id()))
}

fn load(p: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let dec = png::Decoder::new(std::fs::File::open(p).unwrap());
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgb);
    (info.width, info.height, buf)
}

/// Pinned: `(name, shield fnv, chart-bench fb fnv, lit)`. The fb values are
/// the board's `RUN` line `fnv=`/`lit=` (equal to hardware/host-reference's).
type Pin = (&'static str, u32, Option<(u32, u32)>);

const PINNED: [Pin; 4] = [
    ("boot", 0xecc8_a122, None),
    ("line", 0x874a_2b61, Some((0x0072_c9ca, 371))),
    ("bar", 0x9668_ce09, Some((0xe7dd_3be0, 2244))),
    ("pie", 0x5aa5_e979, Some((0x0a97_4213, 1522))),
];

#[test]
fn writes_four_320x240_references_with_pinned_fnvs() {
    let dir = out_dir();
    let frames = camera_ref::render_frdm_all(&dir).unwrap();
    assert_eq!(frames.len(), 4);
    for ((name, fnv, fb, path), (pn, pf, pfb)) in frames.iter().zip(PINNED) {
        assert_eq!(name, pn);
        assert_eq!(*fnv, pf, "{name} shield fnv {fnv:08x}");
        assert_eq!(*fb, pfb, "{name} fb {fb:x?}");
        assert_eq!(path.file_name().unwrap(), format!("{name}.png").as_str());
        let (w, h, buf) = load(path);
        assert_eq!((w, h), (320, 240), "{name}");
        assert_eq!(buf.len(), 320 * 240 * 3);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inner_frame_buffer_is_chart_benchs() {
    for (i, scn) in frdm::SCENARIOS.iter().enumerate() {
        // chart-bench's own frame for the scenario, drawn independently.
        let mut fb = FrameBuffer::new();
        assert!(draw_scenario(
            &FRDM_MCXA153,
            &FRDM_MCXA153.standard[i],
            &mut fb
        ));
        assert_eq!(FRDM_MCXA153.standard[i].kind.as_str(), *scn);
        let f = frdm::render_scenario(scn).unwrap();
        assert_eq!(f.fb, Some((fb.fnv(), fb.lit())), "{scn}");
        assert_eq!(frdm::frame_buffer(scn).unwrap().bytes(), fb.bytes());

        // Read the buffer back out of the panel picture: pixel (x, y) is the
        // 2x2 block at (32 + 2x, 64 + 2y), ON or OFF.
        let mut back = [0u8; 128 * 64 / 8];
        for y in 0..64u32 {
            for x in 0..128u32 {
                let block: Vec<Rgb565> = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|(dx, dy)| f.frame.get(32 + 2 * x + dx, 64 + 2 * y + dy))
                    .collect();
                assert!(block.iter().all(|c| *c == block[0]), "{scn} {x},{y}");
                if block[0] == frdm_shield::ON {
                    let j = (y * 128 + x) as usize;
                    back[j / 8] |= 1 << (j % 8);
                } else {
                    assert_eq!(block[0], frdm_shield::OFF, "{scn} {x},{y}");
                }
            }
        }
        assert_eq!(&back, fb.bytes(), "{scn}");
    }
}

#[test]
fn boot_has_the_corner_squares_and_no_buffer() {
    let b = frdm::render_boot();
    assert_eq!(b.fb, None);
    let f = &b.frame;
    assert_eq!(f.get(5, 5), Rgb565::RED);
    assert_eq!(f.get(314, 5), Rgb565::GREEN);
    assert_eq!(f.get(314, 234), Rgb565::BLUE);
    assert_eq!(f.get(5, 234), Rgb565::YELLOW);
    assert_eq!(f.get(160, 120), Rgb565::BLACK);
}

#[test]
fn unknown_scenarios_are_none() {
    for s in ["boot", "k_sqrt", "k_line", "x", ""] {
        assert!(frdm::render_scenario(s).is_none(), "{s}");
        assert!(frdm::frame_buffer(s).is_none(), "{s}");
    }
}
