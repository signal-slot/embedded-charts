//! Rebuilds the M5Stack Core Basic panel picture from a QEMU register-write
//! trace and compares it with a host render of the same charts. See README.md.

use chart_bench::{draw_scenario, Kind, Scenario, M5STACK_CORE_BASIC as PROFILE};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};
use std::convert::Infallible;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: m5stack-pixels compare <trace>
       m5stack-pixels decode <trace> <out-dir>
       m5stack-pixels synth <trace> [--change X,Y] [--omit line|bar|pie] [--outside] [--dark]";

const W: usize = 320;
const H: usize = 240;
/// Rows of the label strip at the top. Its text holds a time, so it differs
/// from run to run and is not compared.
const STRIP_H: usize = 16;

// ESP32 registers the trace is read for.
const UART0_FIFO: u32 = 0x3ff4_0000;
const GPIO: u32 = 0x3ff4_4000;
const GPIO_OUT: u32 = GPIO + 0x04;
const GPIO_OUT_SET: u32 = GPIO + 0x08;
const GPIO_OUT_CLEAR: u32 = GPIO + 0x0c;
const SPI2: u32 = 0x3ff6_4000;
const SPI_CMD: u32 = 0x00;
const SPI_CTRL: u32 = 0x08;
const SPI_USER: u32 = 0x1c;
const SPI_MOSI_DLEN: u32 = 0x28;
const SPI_W0: u32 = 0x80;
const SPI_DMA_OUT_LINK: u32 = 0x104;
const GPIO_OUT1: u32 = GPIO + 0x10;
const GPIO_OUT1_SET: u32 = GPIO + 0x14;
const GPIO_OUT1_CLEAR: u32 = GPIO + 0x18;
/// GPIO32, the first pin of the second output register.
const BACKLIGHT_PIN: u32 = 1;
const DC_PIN: u32 = 1 << 27;
const CS_PIN: u32 = 1 << 14;

/// Longest serial line that is kept.
const MAX_SERIAL_LINE: usize = 512;

const CHARTS: [(&str, Kind); 3] = [("line", Kind::Line), ("bar", Kind::Bar), ("pie", Kind::Pie)];

fn standard(kind: Kind) -> Scenario {
    PROFILE.standard_for(kind)
}

fn viewports_contain(x: usize, y: usize) -> bool {
    let p = Point::new(x as i32, y as i32);
    CHARTS.iter().any(|c| PROFILE.viewport(c.1).contains(p))
}

// ------------------------------------------------------------- host picture

struct Frame(Vec<u16>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let bounds = Rectangle::new(Point::zero(), self.size());
        for Pixel(p, c) in pixels {
            if bounds.contains(p) {
                self.0[p.y as usize * W + p.x as usize] = RawU16::from(c).into_inner();
            }
        }
        Ok(())
    }
}

/// The three standard charts on a black screen, without the label.
fn host_picture() -> Result<Vec<u16>, String> {
    let mut frame = Frame(vec![0; W * H]);
    for (name, kind) in CHARTS {
        if !draw_scenario(&PROFILE, &standard(kind), &mut frame) {
            return Err(format!("the host cannot draw the {name} chart"));
        }
    }
    Ok(frame.0)
}

// -------------------------------------------------------------------- panel

/// The controller state that decides what the panel shows. It starts in the
/// state after a reset.
struct Panel {
    memory: Vec<u16>,
    written: Vec<bool>,
    command: Option<u8>,
    args: Vec<u8>,
    columns: (u16, u16),
    rows: (u16, u16),
    madctl: u8,
    pixel_format: u8,
    inverted: bool,
    awake: bool,
    on: bool,
    /// Pixels written since the last memory write command.
    position: u64,
    high_byte: Option<u8>,
    outside: u64,
    beyond_window: u64,
    half_pixels: u64,
    /// A pixel below the label strip was written since the last answer.
    drawing: bool,
}

impl Panel {
    fn new() -> Self {
        Self {
            memory: vec![0; W * H],
            written: vec![false; W * H],
            command: None,
            args: Vec::new(),
            columns: (0, W as u16 - 1),
            rows: (0, H as u16 - 1),
            madctl: 0,
            pixel_format: 0x66,
            inverted: false,
            awake: false,
            on: false,
            position: 0,
            high_byte: None,
            outside: 0,
            beyond_window: 0,
            half_pixels: 0,
            drawing: false,
        }
    }

    /// Columns and rows of the address window. A trace may set any 16-bit
    /// window, so the sizes and their product need more than 16 or 32 bits.
    fn width(&self) -> u64 {
        u64::from(self.columns.1 - self.columns.0) + 1
    }

    fn area(&self) -> u64 {
        self.width() * (u64::from(self.rows.1 - self.rows.0) + 1)
    }

    fn writing(&self) -> bool {
        matches!(self.command, Some(0x2c | 0x3c))
    }

    /// A memory write that has not filled its window yet.
    fn unfinished_write(&self) -> bool {
        self.writing() && (self.high_byte.is_some() || self.position < self.area())
    }

    fn command(&mut self, c: u8) -> Result<(), String> {
        if self.high_byte.take().is_some() {
            self.half_pixels += 1;
        }
        self.command = Some(c);
        self.args.clear();
        match c {
            0x01 => {
                // Software reset; the pixel memory stays.
                let fresh = Self::new();
                (self.columns, self.rows) = (fresh.columns, fresh.rows);
                (self.madctl, self.pixel_format) = (fresh.madctl, fresh.pixel_format);
                (self.inverted, self.awake, self.on) = (false, false, false);
            }
            0x10 => self.awake = false,
            0x11 => self.awake = true,
            0x20 => self.inverted = false,
            0x21 => self.inverted = true,
            0x28 => self.on = false,
            0x29 => self.on = true,
            0x2c => {
                if self.pixel_format & 0x07 != 0x05 {
                    return Err(format!(
                        "memory write with pixel format 0x{:02x}; only 16-bit is decoded",
                        self.pixel_format
                    ));
                }
                self.position = 0;
            }
            // No operation, normal mode, address windows, MADCTL, COLMOD,
            // "write memory continue" and inversion control (0xb4: how the
            // glass is refreshed, not what it shows; mipidsi sends it).
            0x00 | 0x13 | 0x2a | 0x2b | 0x36 | 0x3a | 0x3c | 0xb4 => {}
            _ => return Err(format!("unknown panel command 0x{c:02x}")),
        }
        Ok(())
    }

    fn data(&mut self, byte: u8) -> Result<(), String> {
        let Some(c) = self.command else {
            return Err("panel data before any command".into());
        };
        if self.writing() {
            match self.high_byte.take() {
                None => self.high_byte = Some(byte),
                Some(high) => self.pixel(u16::from_be_bytes([high, byte])),
            }
            return Ok(());
        }
        // Only the first four parameter bytes matter here.
        if self.args.len() > 4 {
            return Ok(());
        }
        self.args.push(byte);
        match (c, self.args.as_slice()) {
            (0x2a | 0x2b, &[a, b, c2, d]) => {
                let window = (u16::from_be_bytes([a, b]), u16::from_be_bytes([c2, d]));
                if window.0 > window.1 {
                    return Err(format!("address window from {} to {}", window.0, window.1));
                }
                if c == 0x2a {
                    self.columns = window;
                } else {
                    self.rows = window;
                }
            }
            (0x36, &[v]) => self.madctl = v,
            (0x3a, &[v]) => self.pixel_format = v,
            _ => {}
        }
        Ok(())
    }

    fn pixel(&mut self, value: u16) {
        let area = self.area();
        if self.position >= area {
            self.beyond_window += 1; // the controller wraps to the start
        }
        let n = self.position % area;
        self.position += 1;
        // Both offsets are below the window size, at most 0x10000.
        let width = self.width();
        let column = usize::from(self.columns.0) + (n % width) as usize;
        let row = usize::from(self.rows.0) + (n / width) as usize;
        // Memory access control: row/column exchange, then the mirror bits.
        let (x, y) = if self.madctl & 0x20 != 0 {
            (row, column)
        } else {
            (column, row)
        };
        if x >= W || y >= H {
            self.outside += 1;
            self.drawing = true;
            return;
        }
        let x = if self.madctl & 0x40 != 0 {
            W - 1 - x
        } else {
            x
        };
        let y = if self.madctl & 0x80 != 0 {
            H - 1 - y
        } else {
            y
        };
        self.memory[y * W + x] = value;
        self.written[y * W + x] = true;
        self.drawing |= y >= STRIP_H;
    }

    /// What the panel shows at a position, as the RGB565 value the host would
    /// have to draw; `None` where nothing was ever written. The M5Stack panel
    /// shows the values unchanged with colour inversion on and BGR order,
    /// which is what the firmware sets; other settings show up as differences.
    fn shown(&self, i: usize) -> Option<u16> {
        if !(self.awake && self.on) {
            return Some(0);
        }
        if !self.written[i] {
            return None;
        }
        let mut v = self.memory[i];
        if self.madctl & 0x08 == 0 {
            v = (v >> 11) | (v & 0x07e0) | (v << 11);
        }
        if !self.inverted {
            v = !v;
        }
        Some(v)
    }
}

// ------------------------------------------------------------------- result

#[derive(Clone, Copy, Default)]
struct Diff {
    count: u64,
    /// x, y, panel value (`None`: never written), host value.
    first: Option<(usize, usize, Option<u16>, u16)>,
}

impl Diff {
    /// Differences in the pixels `select` picks.
    fn of(panel: &Panel, host: &[u16], select: impl Fn(usize, usize) -> bool) -> Self {
        let mut diff = Diff::default();
        for y in STRIP_H..H {
            for x in 0..W {
                let i = y * W + x;
                if !select(x, y) || panel.shown(i) == Some(host[i]) {
                    continue;
                }
                diff.count += 1;
                diff.first.get_or_insert((x, y, panel.shown(i), host[i]));
            }
        }
        diff
    }

    /// Keeps the picture with the most differences.
    fn worst(self, other: Self) -> Self {
        if other.count > self.count {
            other
        } else {
            self
        }
    }

    fn report(&self, name: &str) {
        print!("{name}: {} differing pixels", self.count);
        if let Some((x, y, panel, host)) = self.first {
            let panel = panel.map_or("never written".into(), |v| format!("0x{v:04x}"));
            print!(", first at x={x} y={y} (panel {panel}, host 0x{host:04x})");
        }
        println!();
    }
}

/// The standard chart a serial line reports as drawn.
fn drawn_chart(line: &str) -> Option<usize> {
    let mut words = line.split(' ');
    if words.next() != Some("RUN") {
        return None;
    }
    let second = words.next()?;
    if let Some(scn) = second.strip_prefix("scn=") {
        return CHARTS.iter().position(|c| c.0 == scn);
    }
    let name = words.next()?.strip_prefix("name=")?;
    CHARTS.iter().position(|c| {
        let mut standard_name = Vec::new();
        standard(c.1).write_name(&mut Bytes(&mut standard_name));
        standard_name == name.as_bytes()
    })
}

struct Bytes<'a>(&'a mut Vec<u8>);

impl chart_bench::Sink for Bytes<'_> {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

// ------------------------------------------------------------------ decoder

struct Decoder {
    panel: Panel,
    gpio: u32,
    /// GPIO32..39.
    gpio1: u32,
    /// SPI2 registers 0x00..0x100, by word.
    spi: [u32; 64],
    transfers: u64,
    cs_high: u64,
    serial: Vec<u8>,
    last_serial_line: String,
    host: Vec<u16>,
    charts: [Option<Diff>; 3],
    background: Diff,
    /// Where `decode` writes pictures.
    out_dir: Option<std::path::PathBuf>,
    pictures: u32,
}

impl Decoder {
    fn new(host: Vec<u16>, out_dir: Option<std::path::PathBuf>) -> Self {
        Self {
            panel: Panel::new(),
            gpio: 0,
            gpio1: 0,
            spi: [0; 64],
            transfers: 0,
            cs_high: 0,
            serial: Vec::new(),
            last_serial_line: String::new(),
            host,
            charts: [None; 3],
            background: Diff::default(),
            out_dir,
            pictures: 0,
        }
    }

    fn write(&mut self, address: u32, value: u32, size: u32) -> Result<(), String> {
        match address {
            UART0_FIFO => self.serial_byte(value as u8)?,
            GPIO_OUT => self.gpio = value,
            GPIO_OUT_SET => self.gpio |= value,
            GPIO_OUT_CLEAR => self.gpio &= !value,
            GPIO_OUT1 => self.gpio1 = value,
            GPIO_OUT1_SET => self.gpio1 |= value,
            GPIO_OUT1_CLEAR => self.gpio1 &= !value,
            _ if (SPI2..SPI2 + 0x400).contains(&address) => {
                let offset = address - SPI2;
                if size != 4 || !offset.is_multiple_of(4) {
                    return Err(format!("{size}-byte write to SPI2 offset 0x{offset:x}"));
                }
                if offset == SPI_DMA_OUT_LINK && value & (1 << 29) != 0 {
                    return Err("SPI2 uses DMA, which is not decoded".into());
                }
                if let Some(register) = self.spi.get_mut(offset as usize / 4) {
                    *register = value;
                }
                // The USR bit starts a transfer.
                if offset == SPI_CMD && value & (1 << 18) != 0 {
                    self.transfer()?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn transfer(&mut self) -> Result<(), String> {
        let register = |offset: u32| self.spi[offset as usize / 4];
        let (user, ctrl) = (register(SPI_USER), register(SPI_CTRL));
        // Decoded: a MOSI phase only (no command, address or dummy phase),
        // from W0 upwards, least significant byte and most significant bit
        // first.
        let other_phase = user & (7 << 29 | 1 << 25 | 1 << 11) != 0;
        if other_phase || user & (1 << 27) == 0 || ctrl & (1 << 26) != 0 {
            return Err(format!(
                "SPI mode that is not decoded: USER=0x{user:x} CTRL=0x{ctrl:x}"
            ));
        }
        let bits = (register(SPI_MOSI_DLEN) & 0x00ff_ffff) + 1;
        if bits % 8 != 0 || bits > 512 {
            return Err(format!("SPI transfer of {bits} bits"));
        }
        let words: [u32; 16] = std::array::from_fn(|i| register(SPI_W0 + 4 * i as u32));
        self.transfers += 1;
        if self.gpio & CS_PIN != 0 {
            self.cs_high += 1; // the panel is not selected and ignores it
            return Ok(());
        }
        let bytes = words.into_iter().flat_map(u32::to_le_bytes);
        for b in bytes.take(bits as usize / 8) {
            if self.gpio & DC_PIN != 0 {
                self.panel.data(b)?;
            } else {
                self.panel.command(b)?;
            }
        }
        Ok(())
    }

    fn serial_byte(&mut self, byte: u8) -> Result<(), String> {
        if byte != b'\n' {
            if byte != b'\r' && self.serial.len() < MAX_SERIAL_LINE {
                self.serial.push(byte);
            }
            return Ok(());
        }
        self.last_serial_line = String::from_utf8_lossy(&self.serial).into_owned();
        self.serial.clear();
        if self.last_serial_line.starts_with("END") || self.last_serial_line.starts_with("READY ") {
            self.panel.drawing = false;
        }
        if let Some(chart) = drawn_chart(&self.last_serial_line) {
            self.snapshot(chart)?;
        }
        Ok(())
    }

    /// The firmware reports a chart after it has drawn it.
    fn snapshot(&mut self, chart: usize) -> Result<(), String> {
        let viewport = PROFILE.viewport(CHARTS[chart].1);
        let diff = Diff::of(&self.panel, &self.host, |x, y| {
            viewport.contains(Point::new(x as i32, y as i32))
        });
        self.charts[chart] = Some(self.charts[chart].unwrap_or_default().worst(diff));
        self.compare_background();
        self.pictures += 1;
        if let Some(dir) = &self.out_dir {
            let name = format!("{:02}-{}.ppm", self.pictures, CHARTS[chart].0);
            write_ppm(&dir.join(name), |i| self.panel.shown(i))?;
        }
        Ok(())
    }

    fn compare_background(&mut self) {
        let diff = Diff::of(&self.panel, &self.host, |x, y| !viewports_contain(x, y));
        self.background = self.background.worst(diff);
    }

    fn line(&mut self, line: &str) -> Result<(), String> {
        // QEMU also logs other messages into the same file.
        if !line.starts_with("memory_region_ops_write ") {
            return Ok(());
        }
        let mut words = line.split_ascii_whitespace().skip(1);
        let mut field = |name: &str| {
            let (key, value) = (words.next()?, words.next()?);
            let number = match value.strip_prefix("0x") {
                Some(hex) => u64::from_str_radix(hex, 16),
                None => value.parse(),
            };
            (key == name).then_some(number.ok()?)
        };
        let parsed = (|| {
            field("cpu")?;
            field("mr")?;
            Some((field("addr")?, field("value")?, field("size")?))
        })();
        let Some((address, value, size)) = parsed else {
            return Err("unexpected format of a register write".into());
        };
        // `value` is 64 bits wide in the trace; the registers read here are 32.
        self.write(address as u32, value as u32, size as u32)
    }

    fn read(&mut self, path: &Path) -> Result<(), String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mut reader = BufReader::with_capacity(1 << 16, file);
        let mut line = Vec::new();
        let mut number = 0u64;
        loop {
            line.clear();
            // A file that is not a trace may have no line breaks at all.
            let read = std::io::Read::take(&mut reader, 4096)
                .read_until(b'\n', &mut line)
                .map_err(|e| e.to_string())?;
            if read == 0 {
                break;
            }
            number += 1;
            if line.pop() != Some(b'\n') {
                return Err(format!(
                    "cut or unknown trace: line {number} has no end or is too long"
                ));
            }
            let text = String::from_utf8_lossy(&line);
            self.line(&text)
                .map_err(|e| format!("line {number}: {e}"))?;
        }
        self.finish()
    }

    /// Rejects a trace that stops in the middle of something.
    fn finish(&mut self) -> Result<(), String> {
        if self.transfers == 0 {
            return Err("unknown trace: no SPI2 transfer (was QEMU run with \
                        -trace memory_region_ops_write?)"
                .into());
        }
        let last = &self.last_serial_line;
        if !self.serial.is_empty() || !(last.starts_with("END") || last.starts_with("READY ")) {
            return Err("cut trace: the serial output does not stop after END or READY".into());
        }
        if self.panel.unfinished_write() {
            return Err("cut trace: it stops inside a memory write".into());
        }
        if self.panel.drawing {
            return Err("cut trace: chart area drawn after the last END".into());
        }
        // The final picture: nothing may have damaged a chart after its report.
        self.compare_background();
        for (chart, diff) in self.charts.iter_mut().enumerate() {
            if let Some(diff) = diff {
                let viewport = PROFILE.viewport(CHARTS[chart].1);
                *diff = diff.worst(Diff::of(&self.panel, &self.host, |x, y| {
                    viewport.contains(Point::new(x as i32, y as i32))
                }));
            }
        }
        Ok(())
    }

    /// Prints the result; true if every chart is there and nothing differs.
    fn report(&self) -> bool {
        let mut equal = true;
        for (chart, diff) in CHARTS.iter().zip(&self.charts) {
            match diff {
                Some(diff) => {
                    diff.report(chart.0);
                    equal &= diff.count == 0;
                }
                None => {
                    println!(
                        "{}: missing (no RUN line of the standard scenario)",
                        chart.0
                    );
                    equal = false;
                }
            }
        }
        self.background.report("background");
        for (what, count) in [
            ("pixels outside the panel", self.panel.outside),
            (
                "pixels beyond the end of a window",
                self.panel.beyond_window,
            ),
            ("half pixels", self.panel.half_pixels),
            ("SPI transfers with CS high", self.cs_high),
            (
                "backlight off at the end (GPIO32 low)",
                u64::from(self.gpio1 & BACKLIGHT_PIN == 0),
            ),
        ] {
            println!("{what}: {count}");
            equal &= count == 0;
        }
        equal && self.background.count == 0
    }
}

/// Binary PPM; a never written pixel is mid grey.
fn write_ppm(path: &Path, pixel: impl Fn(usize) -> Option<u16>) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        let mut file = BufWriter::new(File::create(path)?);
        write!(file, "P6\n{W} {H}\n255\n")?;
        for i in 0..W * H {
            let rgb = match pixel(i) {
                None => [128; 3],
                Some(v) => {
                    let (r, g, b) = (v >> 11, (v >> 5) & 0x3f, v & 0x1f);
                    [
                        (r << 3 | r >> 2) as u8,
                        (g << 2 | g >> 4) as u8,
                        (b << 3 | b >> 2) as u8,
                    ]
                }
            };
            file.write_all(&rgb)?;
        }
        file.flush()
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------- synthetic trace

/// Writes a trace in QEMU's format that puts the host picture on the panel.
struct Synth {
    out: BufWriter<File>,
}

impl Synth {
    fn register(&mut self, address: u32, value: u32) -> std::io::Result<()> {
        writeln!(
            self.out,
            "memory_region_ops_write cpu 0 mr 0x0 addr 0x{address:x} value 0x{value:x} size 4 name 'synthetic'"
        )
    }

    fn serial(&mut self, text: &str) -> std::io::Result<()> {
        text.bytes()
            .try_for_each(|b| self.register(UART0_FIFO, u32::from(b)))
    }

    fn send(&mut self, data: bool, bytes: &[u8]) -> std::io::Result<()> {
        let dc = if data { GPIO_OUT_SET } else { GPIO_OUT_CLEAR };
        self.register(dc, DC_PIN)?;
        for chunk in bytes.chunks(64) {
            for (i, word) in chunk.chunks(4).enumerate() {
                let mut le = [0; 4];
                le[..word.len()].copy_from_slice(word);
                self.register(SPI2 + SPI_W0 + 4 * i as u32, u32::from_le_bytes(le))?;
            }
            self.register(SPI2 + SPI_MOSI_DLEN, chunk.len() as u32 * 8 - 1)?;
            self.register(SPI2 + SPI_CMD, 1 << 18)?;
        }
        Ok(())
    }

    fn command(&mut self, command: u8, args: &[u8]) -> std::io::Result<()> {
        self.send(false, &[command])?;
        self.send(true, args)
    }

    fn window(&mut self, x: u16, y: u16, w: u16, h: u16, pixels: &[u16]) -> std::io::Result<()> {
        let range = |first: u16, len: u16| {
            let ([a, b], [c, d]) = (first.to_be_bytes(), (first + len - 1).to_be_bytes());
            [a, b, c, d]
        };
        self.command(0x2a, &range(x, w))?;
        self.command(0x2b, &range(y, h))?;
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| p.to_be_bytes()).collect();
        self.command(0x2c, &bytes)
    }

    /// `dark`: the backlight is switched off again at the end.
    fn trace(
        &mut self,
        host: &[u16],
        omit: Option<Kind>,
        outside: bool,
        dark: bool,
    ) -> std::io::Result<()> {
        self.register(SPI2 + SPI_USER, 1 << 27)?;
        self.register(GPIO_OUT_CLEAR, CS_PIN)?;
        self.register(GPIO_OUT1_SET, BACKLIGHT_PIN)?;
        self.command(0x11, &[])?;
        self.command(0x36, &[0x08])?;
        self.command(0x3a, &[0x55])?;
        self.command(0x21, &[])?;
        self.command(0x29, &[])?;
        self.window(0, 0, W as u16, H as u16, &vec![0; W * H])?;
        self.serial("READY board=synthetic\n")?;
        for (name, kind) in CHARTS {
            if omit == Some(kind) {
                continue;
            }
            let v = PROFILE.viewport(kind);
            let pixels: Vec<u16> = v
                .points()
                .map(|p| host[p.y as usize * W + p.x as usize])
                .collect();
            let (x, y) = (v.top_left.x as u16, v.top_left.y as u16);
            let (w, h) = (v.size.width as u16, v.size.height as u16);
            self.window(x, y, w, h, &pixels)?;
            // Something in the label strip, which is not compared.
            self.window(4, 4, 2, 2, &[0xffff; 4])?;
            self.serial(&format!("RUN scn={name} synthetic\nEND n=1\n"))?;
        }
        if outside {
            self.window(W as u16, 100, 1, 1, &[0xffff])?;
            self.serial("END\n")?;
        }
        if dark {
            self.register(GPIO_OUT1_CLEAR, BACKLIGHT_PIN)?;
        }
        self.out.flush()
    }
}

fn synth(path: &str, options: &[String]) -> Result<(), String> {
    let mut host = host_picture()?;
    let (mut omit, mut outside, mut dark) = (None, false, false);
    let mut options = options.iter();
    while let Some(option) = options.next() {
        match option.as_str() {
            "--outside" => outside = true,
            "--dark" => dark = true,
            "--omit" => {
                let chart = options.next().ok_or(USAGE)?;
                omit = Some(CHARTS.iter().find(|c| c.0 == chart).ok_or(USAGE)?.1);
            }
            "--change" => {
                let (x, y) = options
                    .next()
                    .and_then(|v| v.split_once(','))
                    .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
                    .ok_or(USAGE)?;
                if !viewports_contain(x, y) || x >= W || y >= H {
                    return Err("--change wants a position inside a chart viewport".into());
                }
                host[y * W + x] ^= 1;
            }
            _ => return Err(USAGE.into()),
        }
    }
    let out = BufWriter::new(File::create(path).map_err(|e| format!("{path}: {e}"))?);
    Synth { out }
        .trace(&host, omit, outside, dark)
        .map_err(|e| format!("{path}: {e}"))
}

// --------------------------------------------------------------------- main

/// `Ok(false)`: a difference or a missing chart.
fn run(args: &[String]) -> Result<bool, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["compare", trace] => {
            let mut decoder = Decoder::new(host_picture()?, None);
            decoder
                .read(Path::new(trace))
                .map_err(|e| format!("{trace}: {e}"))?;
            Ok(decoder.report())
        }
        ["decode", trace, dir] => {
            std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
            let host = host_picture()?;
            write_ppm(&Path::new(dir).join("host.ppm"), |i| Some(host[i]))?;
            let mut decoder = Decoder::new(host, Some(dir.into()));
            decoder
                .read(Path::new(trace))
                .map_err(|e| format!("{trace}: {e}"))?;
            write_ppm(&Path::new(dir).join("final.ppm"), |i| {
                decoder.panel.shown(i)
            })?;
            println!("{} chart pictures in {dir}", decoder.pictures);
            Ok(true)
        }
        ["synth", trace, ..] => synth(trace, &args[2..]).map(|()| true),
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
