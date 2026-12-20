//! Reference frames of the FRDM-MCXA153's Waveshare 2.8" ST7789 shield
//! (320x240, landscape, as `hardware/frdm-shield` defines it).
//!
//! Each chart scenario is drawn exactly as `hardware/frdm-mcxa153` draws it
//! for a `RUN` line: a cleared chart-bench [`FrameBuffer`], then
//! `draw_scenario(&FRDM_MCXA153, &FRDM_MCXA153.standard[s], fb)`. The panel
//! picture is `frdm_shield::draw_frame(panel, fb, name)`; the boot picture is
//! `frdm_shield::draw_boot`.
//!
//! Two checksums per frame:
//!
//! - `fb`: chart-bench's `FrameBuffer::fnv`, the `fnv=` of the board's RTT
//!   `RUN` line for the same scenario (and the hex in the shield's label
//!   strip);
//! - `fnv`: the shield frame checksum, chart-bench's `HashTarget` draw-stream
//!   FNV-1a over every `frdm_shield` call into the panel target (tags, areas,
//!   RGB565 colours, in call order). frdm-shield itself defines no panel
//!   checksum; the firmware could get the same value by wrapping its display
//!   target in `chart_bench::HashTarget` around the same `frdm_shield` call,
//!   without a panel frame in RAM, but does not print it today: this names
//!   render's own shield reference image, and the board's `RUN` line and
//!   label strip carry `fb` instead. Do not compare this `fnv` with the
//!   board's checksums; check a board run with chart-bench's reference
//!   example and `hardware/run.sh check` (see "Checksums" in
//!   `hardware/README.md`).
use chart_bench::{draw_scenario, FrameBuffer, HashTarget, FRDM_MCXA153};

use crate::Frame;

/// Screen name of the shield, as `--screen` takes it.
pub const SCREEN: &str = "frdm-mcxa153";

/// The chart scenarios the shield shows, in the firmware's order
/// (`SCNS[0..3]` of `hardware/frdm-mcxa153`).
pub const SCENARIOS: [&str; 3] = ["line", "bar", "pie"];

/// One rendered shield picture.
pub struct ShieldFrame {
    /// The 320x240 panel picture.
    pub frame: Frame,
    /// Shield frame checksum (see the module docs).
    pub fnv: u32,
    /// chart-bench frame buffer fnv and lit count, as the board's `RUN` line
    /// reports them; `None` for the boot picture.
    pub fb: Option<(u32, u32)>,
}

/// The chart-bench frame buffer of scenario `scn` as the FRDM firmware leaves
/// it after one run. `None` for anything but `line`, `bar`, `pie` or when the
/// chart fails to draw.
pub fn frame_buffer(scn: &str) -> Option<FrameBuffer> {
    let i = SCENARIOS.iter().position(|s| *s == scn)?;
    let mut fb = FrameBuffer::new();
    fb.clear_all();
    draw_scenario(&FRDM_MCXA153, &FRDM_MCXA153.standard[i], &mut fb).then_some(fb)
}

/// The boot calibration picture.
pub fn render_boot() -> ShieldFrame {
    let mut f = Frame::new();
    let mut t = HashTarget::new(&mut f);
    let _ = frdm_shield::draw_boot(&mut t);
    let fnv = t.hash();
    ShieldFrame {
        frame: f,
        fnv,
        fb: None,
    }
}

/// The panel after one run of scenario `scn`, labelled with `scn`.
pub fn render_scenario(scn: &str) -> Option<ShieldFrame> {
    let fb = frame_buffer(scn)?;
    let mut f = Frame::new();
    let mut t = HashTarget::new(&mut f);
    let _ = frdm_shield::draw_frame(&mut t, &fb, scn.as_bytes());
    let fnv = t.hash();
    Some(ShieldFrame {
        frame: f,
        fnv,
        fb: Some((fb.fnv(), fb.lit())),
    })
}
