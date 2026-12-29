//! An SSD1306 behind its I2C interface, on a 128x64 glass.
//!
//! Source of the command set: Solomon Systech, *SSD1306 Advance Information*,
//! Rev 1.1, Apr 2008 ("the datasheet" below), and the application note on the
//! charge pump, Rev 0.4, Jan 2009, which is bound to the same PDF.

use crate::report::Report;

/// Width of the glass in pixels.
pub const WIDTH: usize = 128;
/// Height of the glass in pixels.
pub const HEIGHT: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Horizontal,
    Vertical,
    Page,
}

/// What the next byte of an I2C write is (datasheet 8.1.5.2).
#[derive(Clone, Copy)]
enum Next {
    Control,
    /// One byte, then a control byte again (Co = 1).
    One {
        data: bool,
    },
    /// Everything up to the stop condition (Co = 0).
    Rest {
        data: bool,
    },
}

/// The controller's registers and memory, and the glass they drive.
pub struct Oled {
    /// GDDRAM by page and segment: A1h swaps the columns when data is written,
    /// not when it is shown (datasheet 10.1.8).
    ram: [[u8; WIDTH]; HEIGHT / 8],
    next: Next,
    /// The command being received and its arguments so far.
    command: [u8; 7],
    received: usize,
    mode: Mode,
    columns: (u8, u8),
    pages: (u8, u8),
    column: u8,
    page: u8,
    segment_remap: bool,
    com_remap: bool,
    start_line: u8,
    offset: u8,
    multiplex: u8,
    com_pins: u8,
    charge_pump: bool,
    all_on: bool,
    inverse: bool,
    on: bool,
    /// What the datasheet does not allow.
    pub report: Report,
}

impl Default for Oled {
    fn default() -> Self {
        Self::new()
    }
}

impl Oled {
    /// The state after power-on: the RESET values of the datasheet's command
    /// table, and memory that holds noise.
    pub fn new() -> Self {
        Self {
            ram: noise(),
            next: Next::Control,
            command: [0; 7],
            received: 0,
            mode: Mode::Page,
            columns: (0, 127),
            pages: (0, 7),
            column: 0,
            page: 0,
            segment_remap: false,
            com_remap: false,
            start_line: 0,
            offset: 0,
            multiplex: 63,
            com_pins: 0x12,
            charge_pump: false,
            all_on: false,
            inverse: false,
            on: false,
            report: Report::default(),
        }
    }

    /// A start condition with this controller's address, for writing.
    pub fn start(&mut self) {
        self.next = Next::Control;
    }

    /// One byte after the address.
    pub fn byte(&mut self, byte: u8) {
        let data = match self.next {
            Next::Control => {
                if byte & 0x3f != 0 {
                    self.report.problem("control byte", byte);
                }
                let data = byte & 0x40 != 0;
                self.next = if byte & 0x80 != 0 {
                    Next::One { data }
                } else {
                    Next::Rest { data }
                };
                return;
            }
            Next::One { data } => {
                self.next = Next::Control;
                data
            }
            Next::Rest { data } => data,
        };
        if data {
            self.data(byte);
        } else {
            self.command_byte(byte);
        }
    }

    fn command_byte(&mut self, byte: u8) {
        self.command[self.received] = byte;
        self.received += 1;
        let arguments = match self.command[0] {
            0x20 | 0x81 | 0x8d | 0xa8 | 0xd3 | 0xd5 | 0xd9 | 0xda | 0xdb => 1,
            0x21 | 0x22 | 0xa3 => 2,
            0x29 | 0x2a => 5,
            0x26 | 0x27 => 6,
            _ => 0,
        };
        if self.received > arguments {
            self.received = 0;
            self.execute();
        }
    }

    /// Executes `self.command` (datasheet table 9-1).
    fn execute(&mut self) {
        let [command, a, b, ..] = self.command;
        match command {
            0x00..=0x1f | 0xb0..=0xb7 => {
                if self.mode != Mode::Page {
                    self.report.problem("command for page mode only", command);
                }
                match command {
                    0x00..=0x0f => self.column = self.column & 0x70 | command,
                    0x10..=0x1f => self.column = self.column & 0x0f | (command & 7) << 4,
                    _ => self.page = command & 7,
                }
            }
            0x20 => match a & 3 {
                0 => self.mode = Mode::Horizontal,
                1 => self.mode = Mode::Vertical,
                2 => self.mode = Mode::Page,
                _ => self.report.problem("addressing mode", a),
            },
            0x21 | 0x22 => {
                if self.mode == Mode::Page {
                    self.report.problem("command not for page mode", command);
                }
                let last = if command == 0x21 { 127 } else { 7 };
                if a > b || b > last {
                    self.report.problem("window of command", command);
                } else if command == 0x21 {
                    self.columns = (a, b);
                    self.column = a;
                } else {
                    self.pages = (a, b);
                    self.page = a;
                }
            }
            // "After sending 2Eh command to deactivate the scrolling action, the
            // ram data needs to be rewritten."
            0x2e => self.ram = noise(),
            0x40..=0x7f => self.start_line = command & 0x3f,
            // Contrast, clock and pre-charge do not change which pixels are lit.
            0x81 | 0xd5 | 0xe3 => {}
            0xd9 => {
                if a & 0x0f == 0 || a & 0xf0 == 0 {
                    self.report.problem("pre-charge period", a);
                }
            }
            0x8d => self.charge_pump = a & 4 != 0,
            0xa0 | 0xa1 => self.segment_remap = command == 0xa1,
            0xa4 | 0xa5 => self.all_on = command == 0xa5,
            0xa6 | 0xa7 => self.inverse = command == 0xa7,
            0xa8 => self.multiplex = a & 0x3f,
            0xae | 0xaf => self.on = command == 0xaf,
            0xc0 | 0xc8 => self.com_remap = command == 0xc8,
            0xd3 => self.offset = a & 0x3f,
            0xda => self.com_pins = a,
            0xdb => {
                if !matches!(a, 0x00 | 0x20 | 0x30) {
                    self.report.undocumented(command, a);
                }
            }
            0x26 | 0x27 | 0x29 | 0x2a | 0x2f | 0xa3 => {
                self.report.problem("scrolling is not modelled:", command);
            }
            _ => self.report.problem("unknown command", command),
        }
    }

    /// Stores one byte and moves the pointer (datasheet 10.1.3).
    fn data(&mut self, byte: u8) {
        if self.received != 0 {
            self.report.problem("data inside command", self.command[0]);
            self.received = 0;
        }
        let segment = if self.segment_remap {
            127 - self.column
        } else {
            self.column
        };
        self.ram[usize::from(self.page)][usize::from(segment)] = byte;
        match self.mode {
            Mode::Horizontal => {
                if step(&mut self.column, self.columns) {
                    step(&mut self.page, self.pages);
                }
            }
            Mode::Vertical => {
                if step(&mut self.page, self.pages) {
                    step(&mut self.column, self.columns);
                }
            }
            // Figure 10-1: from COL127 back to COL0 of the same page.
            Mode::Page => {
                step(&mut self.column, (0, 127));
            }
        }
    }

    /// Whether a pixel of the glass is lit, seen with the module upright.
    ///
    /// How a module's glass is wired is not in the datasheet. This is the usual
    /// 128x64 module: SEG0 at the right and COM0 at the bottom, so that A1h and
    /// C8h give an upright picture.
    pub fn lit(&self, x: usize, y: usize) -> bool {
        let (segment, com) = (WIDTH - 1 - x, HEIGHT - 1 - y);
        // Tables 10-1 and 10-2, for 64 MUX.
        let line = if self.com_remap { 63 - com } else { com };
        let row = (line + usize::from(self.offset) + usize::from(self.start_line)) % HEIGHT;
        let bit = self.ram[row / 8][segment] >> (row % 8) & 1 != 0;
        bit != self.inverse
    }

    /// Changes one pixel behind the driver's back.
    pub fn flip(&mut self, x: usize) {
        self.ram[0][x] ^= 1;
    }

    /// Reports a state in which the glass does not show the memory.
    pub fn check_visible(&mut self) {
        if !self.on {
            self.report.problem("display off:", 0xae);
        }
        if !self.charge_pump {
            self.report.problem("charge pump off:", 0x8d);
        }
        if self.all_on {
            self.report.problem("entire display on:", 0xa5);
        }
        // The usual module has 64 rows and interleaved COM pins.
        if self.multiplex != 63 {
            self.report.problem("multiplex ratio", self.multiplex);
        }
        if self.com_pins != 0x12 {
            self.report.problem("COM pins", self.com_pins);
        }
        if self.received != 0 {
            self.report.problem("incomplete command", self.command[0]);
        }
    }
}

/// Advances an address inside its window; true if it wrapped around.
fn step(address: &mut u8, (first, last): (u8, u8)) -> bool {
    let wrapped = *address == last;
    *address = if wrapped { first } else { *address + 1 };
    wrapped
}

/// Memory nobody has written: a pattern that no chart draws.
fn noise() -> [[u8; WIDTH]; HEIGHT / 8] {
    [[0xa5; WIDTH]; HEIGHT / 8]
}
