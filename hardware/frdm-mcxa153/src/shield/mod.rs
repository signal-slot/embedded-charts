//! Optional output on the Waveshare 2.8" TFT Touch Shield (Rev2.1, ST7789V,
//! 320x240) on the FRDM-MCXA153's Arduino header; built only with the
//! `shield` cargo feature. See SHIELD.md for pins, jumpers and sources.
//!
//! The interface for drawing is [`St7789`], an embedded-graphics
//! `DrawTarget<Color = Rgb565>` + `OriginDimensions` of 320x240 (landscape).
//! The firmware draws `frdm_shield::draw_boot` at boot and `draw_frame` after
//! each run (see [`after_command`]).

mod mcu;
mod st7789;

pub use st7789::St7789;

use chart_bench::FrameBuffer;

/// Clocks, pin mux, LPSPI1, the panel's init sequence (which clears it to
/// black), then the backlight on.
pub fn init() -> St7789 {
    let d = St7789::new(mcu::init());
    mcu::backlight_on();
    d
}

/// What a command line drew, as the strip label: the scenario name (`scns[scn]`)
/// after `run <1..=1000>`, the kind after `run kind=<line|bar|pie> ...`, else
/// `None`. Success is not checked: some `run` lines answered `ERR` get one too.
pub fn run_name<'a>(line: &'a [u8], scns: &[&'a str], scn: usize) -> Option<&'a [u8]> {
    let mut t = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
    if t.next()? != b"run" {
        return None;
    }
    let second = t.next()?;
    if let Some(kind) = second.strip_prefix(b"kind=") {
        return [&b"line"[..], b"bar", b"pie"]
            .contains(&kind)
            .then_some(kind);
    }
    let n_ok = second.len() <= 4
        && second.iter().all(u8::is_ascii_digit)
        && second
            .iter()
            .fold(0u32, |a, &d| a * 10 + u32::from(d - b'0'))
            .wrapping_sub(1)
            < 1000;
    (n_ok && t.next().is_none()).then(|| scns[scn].as_bytes())
}

/// After a command line: draws the frame buffer if the line was a run.
pub fn after_command(d: &mut St7789, fb: &FrameBuffer, line: &[u8], scns: &[&str], scn: usize) {
    if let Some(name) = run_name(line, scns, scn) {
        let _ = frdm_shield::draw_frame(d, fb, name);
    }
}
