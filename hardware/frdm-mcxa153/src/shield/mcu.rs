//! MCXA153 side of the shield: clocks, pin mux, GPIO lines and LPSPI1.
//!
//! Raw register addresses and bits from the MCUXpresso SDK device files
//! (github.com/nxp-mcuxpresso/mcux-devices-mcx, `MCXA/MCXA153/MCXA153_COMMON.h`
//! for the base addresses, `MCXA/periph/PERI_{MRCC,SYSCON,SCG,PORT,GPIO,LPSPI}.h`
//! for the layouts, `MCXA/MCXA153/drivers/fsl_clock.h` and `fsl_reset.h` for
//! the gate, reset and clock-select bits). Pins from the Zephyr board file
//! `boards/nxp/frdm_mcxa153/frdm_mcxa153.dts` (`arduino_header`, and
//! `arduino_spi: &lpspi1`) and the SDK's frdmmcxa153 LPSPI example pin mux;
//! see SHIELD.md for the table.
//!
//! Arduino pin -> MCXA153 pin -> use:
//!
//! | Arduino | Pin   | Shield signal | Here |
//! |---|---|---|---|
//! | D13 | P2_12 | SCLK   | LPSPI1_SCK (ALT2) |
//! | D12 | P2_16 | MISO   | LPSPI1_SDI (ALT2), not read |
//! | D11 | P2_13 | MOSI   | LPSPI1_SDO (ALT2) |
//! | D10 | P2_6  | LCD_CS | GPIO2 bit 6, output |
//! | D9  | P3_14 | LCD_BL | GPIO3 bit 14, output, high = on |
//! | D7  | P3_1  | LCD_DC | GPIO3 bit 1, output, low = command |
//! | D5  | P3_12 | SD_CS  | GPIO3 bit 12, held high (deselected; also the board's red LED, off) |
//! | D4  | P2_5  | TP_CS  | GPIO2 bit 5, held high (deselected) |
//!
//! LCD_CS is a GPIO rather than LPSPI1_PCS1: D/CX has to change between the
//! command byte and its parameters while CS stays low, which is simplest with
//! both lines under software control. The panel's reset pin is wired to the
//! Arduino RESET line on the shield (no GPIO), so the driver uses SWRESET.

use core::ptr::{read_volatile, write_volatile};

fn wr(addr: u32, v: u32) {
    // SAFETY: `addr` is one of the MCXA153 peripheral registers below, all
    // 32-bit, word-aligned and owned by this module (nothing else in the
    // firmware touches MRCC, SCG, PORT2/3, GPIO2/3 or LPSPI1).
    unsafe { write_volatile(addr as *mut u32, v) }
}

fn rd(addr: u32) -> u32 {
    // SAFETY: as in `wr`.
    unsafe { read_volatile(addr as *const u32) }
}

// --- MRCC0 (clock gates, resets, functional clock select) and SYSCON ------
const MRCC: u32 = 0x4009_1000;
const MRCC_GLB_RST0: u32 = MRCC;
const MRCC_GLB_RST0_SET: u32 = MRCC + 0x04;
const MRCC_GLB_RST1: u32 = MRCC + 0x10;
const MRCC_GLB_RST1_SET: u32 = MRCC + 0x14;
const MRCC_GLB_CC0_SET: u32 = MRCC + 0x44;
const MRCC_GLB_CC1_SET: u32 = MRCC + 0x54;
const MRCC_LPSPI1_CLKSEL: u32 = MRCC + 0xD8;
const MRCC_LPSPI1_CLKDIV: u32 = MRCC + 0xDC;
/// SYSCON shares MRCC0's base address; bit 0 set freezes the clock
/// configuration registers.
const SYSCON_CLKUNLOCK: u32 = 0x4009_1000 + 0x3FC;

/// Bits in GLB_CC0 / GLB_RST0.
const BIT0_LPSPI1: u32 = 1 << 18;
const BIT0_PORT2: u32 = 1 << 31;
/// Bits in GLB_CC1 / GLB_RST1.
const BIT1_PORT3: u32 = 1 << 0;
const BIT1_GPIO2: u32 = 1 << 7;
const BIT1_GPIO3: u32 = 1 << 8;

// --- SCG0: FRO_12M (SIRC) to the peripherals ------------------------------
const SCG0_SIRCCSR: u32 = 0x4008_F000 + 0x200;
const SIRC_CLK_PERIPH_EN: u32 = 1 << 5;
const SIRC_LK: u32 = 1 << 23;
const SIRC_VLD: u32 = 1 << 24;

// --- PORT pin control ----------------------------------------------------
const PORT2: u32 = 0x400B_E000;
const PORT3: u32 = 0x400B_F000;
const fn pcr(port: u32, pin: u32) -> u32 {
    port + 0x80 + 4 * pin
}
/// PCR: MUX in bits 11:8 (0 = GPIO, 2 = LPSPI1), IBE (input buffer) bit 12.
/// Pull disabled, fast slew, low drive: the SDK example's settings.
const PCR_GPIO: u32 = 0;
const PCR_ALT2: u32 = 2 << 8;
const PCR_IBE: u32 = 1 << 12;

// --- GPIO ------------------------------------------------------------------
const GPIO2: u32 = 0x4010_4000;
const GPIO3: u32 = 0x4010_5000;
const PSOR: u32 = 0x44;
const PCOR: u32 = 0x48;
const PDDR: u32 = 0x54;

const CS: (u32, u32) = (GPIO2, 1 << 6);
const TP_CS: (u32, u32) = (GPIO2, 1 << 5);
const DC: (u32, u32) = (GPIO3, 1 << 1);
const SD_CS: (u32, u32) = (GPIO3, 1 << 12);
const BL: (u32, u32) = (GPIO3, 1 << 14);

fn set(line: (u32, u32), high: bool) {
    wr(line.0 + if high { PSOR } else { PCOR }, line.1);
}

/// Drives `line` to `high` first, then makes it an output (no glitch).
fn output(line: (u32, u32), high: bool) {
    set(line, high);
    wr(line.0 + PDDR, rd(line.0 + PDDR) | line.1);
}

// --- LPSPI1 ----------------------------------------------------------------
const LPSPI1: u32 = 0x4009_D000;
const PARAM: u32 = LPSPI1 + 0x04;
const CR: u32 = LPSPI1 + 0x10;
const SR: u32 = LPSPI1 + 0x14;
const CFGR1: u32 = LPSPI1 + 0x24;
const CCR: u32 = LPSPI1 + 0x40;
const FSR: u32 = LPSPI1 + 0x5C;
const TCR: u32 = LPSPI1 + 0x60;
const TDR: u32 = LPSPI1 + 0x64;

const CR_MEN: u32 = 1 << 0;
const CR_RST: u32 = 1 << 1;
const CR_RTF: u32 = 1 << 8;
const CR_RRF: u32 = 1 << 9;
const CFGR1_MASTER: u32 = 1 << 0;
const SR_MBF: u32 = 1 << 24;
const FSR_TXCOUNT: u32 = 0x7;
/// TCR: CPOL = CPHA = 0 (SPI mode 0), PRESCALE = 0, PCS = 1 (the pin is a
/// GPIO here, so unused), MSB first, receive data masked (nothing to read,
/// and the receive FIFO can never fill and stall), FRAMESZ = 7 (8 bits).
const TCR_MODE0_8BIT: u32 = (1 << 24) | (1 << 19) | 7;

/// SCK = functional clock / (SCKDIV + 2) = FRO_12M / 2 = 6 MHz. The panel
/// takes up to 30 MHz (Waveshare wiki, Rev2.1); 6 MHz is a conservative
/// start through the shield's 3.3 kOhm series resistors and 74HC245. A
/// full 320x240 frame (153 600 bytes) takes about 0.2 s. To go faster, feed
/// LPSPI1 from FRO_HF_DIV (MRCC_LPSPI1_CLKSEL = 2) instead.
const SCKDIV: u32 = 0;

/// LPSPI1 as a write-only byte stream, with the panel's D/CX and CS lines.
pub struct Bus {
    /// Transmit FIFO depth in words.
    fifo: u32,
}

impl Bus {
    /// Writes one byte; waits only for room in the transmit FIFO.
    #[inline(always)]
    pub fn byte(&mut self, b: u8) {
        while rd(FSR) & FSR_TXCOUNT >= self.fifo {}
        wr(TDR, u32::from(b));
    }

    /// Waits until every written byte has left the shifter.
    pub fn flush(&mut self) {
        while rd(FSR) & FSR_TXCOUNT != 0 {}
        // The last word moves from the FIFO into the shifter before MBF
        // rises; give the (12 MHz) LPSPI clock domain a few cycles.
        cortex_m::asm::delay(64);
        while rd(SR) & SR_MBF != 0 {}
    }

    /// D/CX: `false` = command byte, `true` = parameter or pixel data.
    /// Call only after `flush`.
    pub fn dc(&mut self, data: bool) {
        set(DC, data);
    }

    /// Chip select (active low). Call `deselect` only after `flush`.
    pub fn select(&mut self) {
        set(CS, false);
    }

    pub fn deselect(&mut self) {
        set(CS, true);
    }
}

/// Clocks, pins, GPIO lines (backlight off, every chip select high) and
/// LPSPI1 as an SPI mode 0 master at 6 MHz.
pub fn init() -> Bus {
    // FRO_12M to the peripherals (fsl_clock.c CLOCK_SetupFRO12MClocking).
    wr(SCG0_SIRCCSR, rd(SCG0_SIRCCSR) & !SIRC_LK);
    wr(SCG0_SIRCCSR, rd(SCG0_SIRCCSR) | SIRC_CLK_PERIPH_EN);
    wr(SCG0_SIRCCSR, rd(SCG0_SIRCCSR) | SIRC_LK);
    while rd(SCG0_SIRCCSR) & SIRC_VLD == 0 {}

    // Clock gates, functional clock and resets (fsl_clock.h CLOCK_EnableClock,
    // CLOCK_AttachClk(kFRO12M_to_LPSPI1), CLOCK_SetClockDiv(kCLOCK_DivLPSPI1, 1),
    // fsl_reset.c RESET_SetPeripheralReset: write SET, wait until it reads 1).
    wr(SYSCON_CLKUNLOCK, rd(SYSCON_CLKUNLOCK) & !1);
    wr(MRCC_GLB_CC0_SET, BIT0_LPSPI1 | BIT0_PORT2);
    wr(MRCC_GLB_CC1_SET, BIT1_PORT3 | BIT1_GPIO2 | BIT1_GPIO3);
    wr(MRCC_LPSPI1_CLKSEL, 0); // FRO_12M
    wr(MRCC_LPSPI1_CLKDIV, 0b11 << 29); // halt and reset the divider
    wr(MRCC_LPSPI1_CLKDIV, 1 << 30); // divide by 1, still halted
    wr(MRCC_LPSPI1_CLKDIV, 0); // run
    wr(MRCC_GLB_RST0_SET, BIT0_LPSPI1 | BIT0_PORT2);
    wr(MRCC_GLB_RST1_SET, BIT1_PORT3 | BIT1_GPIO2 | BIT1_GPIO3);
    while rd(MRCC_GLB_RST0) & (BIT0_LPSPI1 | BIT0_PORT2) != BIT0_LPSPI1 | BIT0_PORT2 {}
    let rst1 = BIT1_PORT3 | BIT1_GPIO2 | BIT1_GPIO3;
    while rd(MRCC_GLB_RST1) & rst1 != rst1 {}
    wr(SYSCON_CLKUNLOCK, rd(SYSCON_CLKUNLOCK) | 1);

    // GPIO lines: chip selects high before anything clocks, backlight off.
    output(CS, true);
    output(TP_CS, true);
    output(SD_CS, true);
    output(DC, true);
    output(BL, false);
    for (port, pin) in [(PORT2, 6), (PORT2, 5), (PORT3, 12), (PORT3, 1), (PORT3, 14)] {
        wr(pcr(port, pin), PCR_GPIO);
    }
    wr(pcr(PORT2, 12), PCR_ALT2); // SCK
    wr(pcr(PORT2, 13), PCR_ALT2); // SDO
    wr(pcr(PORT2, 16), PCR_ALT2 | PCR_IBE); // SDI

    // LPSPI1: reset, master, mode 0, 8-bit frames, then enable.
    wr(CR, CR_RST);
    wr(CR, 0);
    wr(CFGR1, CFGR1_MASTER);
    wr(CCR, SCKDIV);
    wr(CR, CR_RTF | CR_RRF);
    wr(CR, CR_MEN);
    wr(TCR, TCR_MODE0_8BIT);
    // PARAM.TXFIFO: the transmit FIFO holds 2^TXFIFO words (4 on the
    // MCXA153; FSR.TXCOUNT counts up to 4, so cap it there).
    let fifo = 1 << (rd(PARAM) & 0xFF).min(2);
    let mut bus = Bus { fifo };
    bus.flush();
    bus
}

/// Backlight (Arduino D9) on.
pub fn backlight_on() {
    set(BL, true);
}
