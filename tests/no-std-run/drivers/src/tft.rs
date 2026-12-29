//! An ST7789 behind its 4-line serial interface, on a 240x240 glass.
//!
//! Source of the command set: Sitronix, *ST7789V Datasheet*, Version 1.3,
//! 2014/03 ("the datasheet" below).

use crate::report::Report;

/// Width of the glass and of the controller's memory in pixels.
pub const WIDTH: usize = 240;
/// Height of the glass in pixels.
pub const HEIGHT: usize = 240;
/// Rows of the controller's memory. The glass shows the first [`HEIGHT`].
pub const ROWS: usize = 320;

/// MADCTL bits (datasheet 9.1.28).
const MY: u8 = 0x80;
const MX: u8 = 0x40;
const MV: u8 = 0x20;
const BGR: u8 = 0x08;

/// The controller's registers and memory, and the glass they drive.
pub struct Tft {
    ram: [u16; WIDTH * ROWS],
    /// Level of the D/CX pin: high for parameters and pixels.
    data: bool,
    /// Level of the RESX pin; `None` until the pin was first driven.
    reset: Option<bool>,
    was_reset: bool,
    command: u8,
    arguments: [u8; 4],
    received: usize,
    /// First byte of a pixel whose second byte has not come yet.
    half_pixel: Option<u8>,
    columns: (u16, u16),
    rows: (u16, u16),
    column: u16,
    row: u16,
    /// Pixels that still fit into the window.
    room: u32,
    madctl: u8,
    colmod: u8,
    inverted: bool,
    awake: bool,
    on: bool,
    /// Pixels written to memory rows that this glass does not show.
    pub off_glass: u32,
    /// What the datasheet does not allow.
    pub report: Report,
}

impl Default for Tft {
    fn default() -> Self {
        Self::new()
    }
}

impl Tft {
    /// The state after power-on: memory "is set randomly" (datasheet 9.1.22).
    pub fn new() -> Self {
        Self {
            // A colour that no chart draws.
            ram: [0xa5a6; WIDTH * ROWS],
            data: false,
            reset: None,
            was_reset: false,
            command: 0,
            arguments: [0; 4],
            received: 0,
            half_pixel: None,
            columns: (0, 239),
            rows: (0, 319),
            column: 0,
            row: 0,
            room: 0,
            madctl: 0,
            colmod: 0x66,
            inverted: false,
            awake: false,
            on: false,
            off_glass: 0,
            report: Report::default(),
        }
    }

    /// Drives the D/CX pin.
    pub fn set_data(&mut self, high: bool) {
        self.data = high;
    }

    /// Drives the RESX pin; low resets the registers but not the memory.
    pub fn set_reset(&mut self, high: bool) {
        self.reset = Some(high);
        if !high {
            self.was_reset = true;
            self.colmod = 0x66;
            self.madctl = 0;
            self.reset_registers();
        }
    }

    /// The registers that a software reset sets too. MADCTL and COLMOD keep
    /// their values then ("No change").
    fn reset_registers(&mut self) {
        self.command = 0;
        self.received = 0;
        self.half_pixel = None;
        let swapped = self.madctl & MV != 0;
        self.columns = (0, if swapped { 319 } else { 239 });
        self.rows = (0, if swapped { 239 } else { 319 });
        self.room = 0;
        self.inverted = false;
        self.awake = false;
        self.on = false;
    }

    /// One byte while the controller is selected.
    pub fn byte(&mut self, byte: u8) {
        if self.reset != Some(true) || !self.was_reset {
            self.report.problem("not reset before byte", byte);
        }
        if self.data {
            self.parameter(byte);
        } else {
            self.finish_command();
            self.start_command(byte);
        }
    }

    /// Reports a command that lacks parameters or half a pixel.
    fn finish_command(&mut self) {
        let expected = parameters(self.command);
        if self.received < expected {
            self.report.problem("incomplete command", self.command);
        }
        if self.half_pixel.take().is_some() {
            self.report.problem("half a pixel after", self.command);
        }
    }

    fn start_command(&mut self, command: u8) {
        self.command = command;
        self.received = 0;
        match command {
            // NOP, and normal instead of partial mode, which is not modelled.
            0x00 | 0x13 => {}
            0x01 => self.reset_registers(),
            0x10 | 0x11 => self.awake = command == 0x11,
            0x20 | 0x21 => self.inverted = command == 0x21,
            0x28 | 0x29 => self.on = command == 0x29,
            0x2a | 0x2b | 0x36 | 0x3a => {}
            0x2c => self.start_write(),
            _ => self.report.problem("unknown command", command),
        }
    }

    fn start_write(&mut self) {
        let (last_column, last_row) = if self.madctl & MV != 0 {
            (319, 239)
        } else {
            (239, 319)
        };
        let (columns, rows) = (self.columns, self.rows);
        // "Addresses outside these ranges are not allowed" (datasheet 8.12).
        if columns.0 > columns.1 || columns.1 > last_column {
            self.report.problem("column window of", 0x2a);
            self.room = 0;
        } else if rows.0 > rows.1 || rows.1 > last_row {
            self.report.problem("row window of", 0x2b);
            self.room = 0;
        } else {
            self.room = u32::from(columns.1 - columns.0 + 1) * u32::from(rows.1 - rows.0 + 1);
        }
        self.column = columns.0;
        self.row = rows.0;
        if self.colmod & 7 != 5 {
            self.report.problem("not 16 bit/pixel, COLMOD", self.colmod);
        }
    }

    fn parameter(&mut self, byte: u8) {
        if self.command == 0x2c {
            match self.half_pixel.take() {
                None => self.half_pixel = Some(byte),
                Some(high) => self.pixel(u16::from_be_bytes([high, byte])),
            }
            return;
        }
        let expected = parameters(self.command);
        if self.received >= expected {
            self.report.problem("surplus parameter of", self.command);
            return;
        }
        self.arguments[self.received] = byte;
        self.received += 1;
        if self.received < expected {
            return;
        }
        let [a, b, c, d] = self.arguments;
        let window = (u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d]));
        match self.command {
            0x2a => self.columns = window,
            0x2b => self.rows = window,
            0x36 => self.madctl = a,
            _ => self.colmod = a,
        }
    }

    /// Stores one pixel and moves the pointer (datasheet 8.12).
    fn pixel(&mut self, colour: u16) {
        if self.room == 0 {
            // It would wrap around and overwrite the window's first pixels.
            self.report.problem("more pixels than the window:", 0x2c);
            return;
        }
        self.room -= 1;
        // Figure 33: exchange first, then mirror.
        let (mut x, mut y) = (usize::from(self.column), usize::from(self.row));
        if self.madctl & MV != 0 {
            (x, y) = (y, x);
        }
        if self.madctl & MX != 0 {
            x = WIDTH - 1 - x;
        }
        if self.madctl & MY != 0 {
            y = ROWS - 1 - y;
        }
        self.ram[y * WIDTH + x] = colour;
        if y >= HEIGHT {
            self.off_glass += 1;
        }
        if self.column == self.columns.1 {
            self.column = self.columns.0;
            self.row += 1;
        } else {
            self.column += 1;
        }
    }

    /// The colour a pixel of the glass shows, as RGB565.
    ///
    /// How a module's glass is built is not in the datasheet. This is the usual
    /// 240x240 IPS module: memory row 0 at the top, colour filters in RGB
    /// order, and a glass that shows the negative of the memory unless
    /// inversion is on.
    pub fn colour(&self, x: usize, y: usize) -> u16 {
        let raw = self.ram[y * WIDTH + x];
        let raw = if self.madctl & BGR != 0 {
            raw << 11 | raw & 0x07e0 | raw >> 11
        } else {
            raw
        };
        if self.inverted {
            raw
        } else {
            !raw
        }
    }

    /// Changes one pixel behind the driver's back.
    pub fn flip(&mut self, x: usize) {
        self.ram[x] ^= 1;
    }

    /// Reports a state in which the glass does not show the memory.
    pub fn check_visible(&mut self) {
        if !self.awake {
            self.report.problem("asleep:", 0x10);
        }
        if !self.on {
            self.report.problem("display off:", 0x28);
        }
        self.finish_command();
    }
}

/// Number of parameter bytes of a command, pixels aside.
fn parameters(command: u8) -> usize {
    match command {
        0x2a | 0x2b => 4,
        0x36 | 0x3a => 1,
        _ => 0,
    }
}
