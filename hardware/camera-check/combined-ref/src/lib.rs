//! One picture of the M5Stack Core Basic's panel with all three charts, for
//! `camera-calibrate`.
//!
//! A chart run on the board (`hardware/m5stack-core-basic`) clears only its
//! own chart area (`prepare` in `src/panel.rs`) and the label strip (`label`
//! in `src/main.rs`), so after a reset the runs `line`, `bar` and `pie` leave
//! all three charts on the panel. [`compose`] builds that picture from the
//! one-chart pictures of `../render`: it starts black, as the panel does after
//! boot, and applies the runs in order, each replacing its chart area and the
//! strip with those of its own picture.

use std::fs::File;
use std::io::{BufReader, BufWriter, Write as _};
use std::path::Path;

use chart_bench::{Kind, M5STACK_CORE_BASIC};
use embedded_graphics::{
    geometry::{Point, Size},
    primitives::Rectangle,
};

/// Panel width in pixels.
pub const WIDTH: u32 = M5STACK_CORE_BASIC.size.width;
/// Panel height in pixels.
pub const HEIGHT: u32 = M5STACK_CORE_BASIC.size.height;
/// The label strip: `STRIP` in the firmware's `src/main.rs`.
pub const STRIP: Rectangle = Rectangle::new(Point::new(0, 0), Size::new(WIDTH, 16));
/// The run order of the firmware's `std` command.
pub const DEFAULT_ORDER: [Kind; 3] = [Kind::Line, Kind::Bar, Kind::Pie];

/// Bytes of one picture: 8-bit RGB, row by row.
pub const BYTES: usize = (WIDTH * HEIGHT * 3) as usize;

/// The area a run of `kind` clears and draws its chart in.
pub fn area(kind: Kind) -> Rectangle {
    M5STACK_CORE_BASIC.viewport(kind)
}

/// Parses `--order`: each of `line`, `bar` and `pie` once, comma-separated.
pub fn parse_order(s: &str) -> Result<[Kind; 3], String> {
    let bad = || format!("--order takes line, bar and pie once each, comma-separated; got '{s}'");
    let kinds = s
        .split(',')
        .map(|n| Kind::from_bytes(n.as_bytes()).ok_or_else(bad))
        .collect::<Result<Vec<_>, _>>()?;
    let order: [Kind; 3] = kinds.try_into().map_err(|_| bad())?;
    if DEFAULT_ORDER.iter().any(|k| !order.contains(k)) {
        return Err(bad());
    }
    Ok(order)
}

fn copy(from: &[u8], to: &mut [u8], area: Rectangle) {
    for p in area.rows() {
        let start = ((p as u32 * WIDTH + area.top_left.x as u32) * 3) as usize;
        let end = start + area.size.width as usize * 3;
        to[start..end].copy_from_slice(&from[start..end]);
    }
}

/// The panel after a reset and one run of each chart in `order`. `picture`
/// gives the [`BYTES`] of the panel after a single run of a chart.
///
/// # Panics
///
/// If a picture is shorter than [`BYTES`].
pub fn compose<'a>(order: [Kind; 3], picture: impl Fn(Kind) -> &'a [u8]) -> Vec<u8> {
    let mut out = vec![0; BYTES];
    for kind in order {
        let from = picture(kind);
        copy(from, &mut out, area(kind));
        copy(from, &mut out, STRIP);
    }
    out
}

/// Reads one 320x240 8-bit RGB PNG, as `../render` writes them.
pub fn read_png(path: &Path) -> Result<Vec<u8>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = File::open(path).map_err(|e| fail(&e))?;
    let mut reader = png::Decoder::new(BufReader::new(file))
        .read_info()
        .map_err(|e| fail(&e))?;
    let info = reader.info();
    if (info.width, info.height) != (WIDTH, HEIGHT) {
        return Err(fail(&format!(
            "is {}x{}, expected {WIDTH}x{HEIGHT}",
            info.width, info.height
        )));
    }
    if (info.color_type, info.bit_depth) != (png::ColorType::Rgb, png::BitDepth::Eight) {
        return Err(fail(&format!(
            "is {:?} with bit depth {:?}, expected 8-bit RGB",
            info.color_type, info.bit_depth
        )));
    }
    let mut data = vec![0; BYTES];
    reader.next_frame(&mut data).map_err(|e| fail(&e))?;
    Ok(data)
}

/// Writes [`BYTES`] of picture as a PNG.
pub fn write_png(path: &Path, data: &[u8]) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut file = BufWriter::new(File::create(path).map_err(|e| fail(&e))?);
    let mut enc = png::Encoder::new(&mut file, WIDTH, HEIGHT);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| {
            w.write_image_data(data)?;
            w.finish()
        })
        .map_err(|e| fail(&e))?;
    file.flush().map_err(|e| fail(&e))
}
