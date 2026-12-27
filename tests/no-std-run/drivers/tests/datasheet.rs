//! The decoders against command sequences written by hand from the datasheets:
//!
//! - Solomon Systech, SSD1306 Advance Information, Rev 1.1, Apr 2008, with the
//!   charge pump application note Rev 0.4, Jan 2009;
//! - Sitronix, ST7789V Datasheet, Version 1.3, 2014/03.

use no_std_run_drivers::{oled::Oled, tft::Tft};

/// One I2C write: a control byte and what follows it.
fn i2c(panel: &mut Oled, bytes: &[u8]) {
    panel.start();
    bytes.iter().for_each(|&byte| panel.byte(byte));
}

fn commands(panel: &mut Oled, bytes: &[u8]) {
    i2c(panel, &[&[0x00], bytes].concat());
}

fn data(panel: &mut Oled, bytes: &[u8]) {
    i2c(panel, &[&[0x40], bytes].concat());
}

/// Clears the memory in horizontal mode, whatever the state was.
fn cleared_oled() -> Oled {
    let mut panel = Oled::new();
    commands(&mut panel, &[0x20, 0x00]);
    data(&mut panel, &[0; 1024]);
    panel
}

fn lit(panel: &Oled) -> Vec<(usize, usize)> {
    (0..64)
        .flat_map(|y| (0..128).map(move |x| (x, y)))
        .filter(|&(x, y)| panel.lit(x, y))
        .collect()
}

/// The glass position of a SEG and COM pin (see `Oled::lit`).
fn at(segment: usize, com: usize) -> (usize, usize) {
    (127 - segment, 63 - com)
}

/// SSD1306 10.1.3 and figure 10-2: "if the page address is set to B2h, lower
/// column address is 03h and upper column address is 10h, then that means the
/// starting column is SEG3 of PAGE2". D0 is COM16, D7 is COM23.
#[test]
fn ssd1306_page_mode_example() {
    let mut panel = cleared_oled();
    commands(&mut panel, &[0x20, 0x02, 0xb2, 0x03, 0x10]);
    data(&mut panel, &[0x01, 0x80]);
    assert_eq!(lit(&panel), [at(4, 23), at(3, 16)]);

    // Figure 10-1: after COL127 the pointer returns to COL0 of the same page.
    let mut panel = cleared_oled();
    commands(&mut panel, &[0x20, 0x02, 0xb2, 0x0f, 0x17]);
    data(&mut panel, &[0x01, 0x01]);
    assert_eq!(lit(&panel), [at(127, 16), at(0, 16)]);
    assert_eq!(panel.report.problems(), 0);
}

/// SSD1306 10.1.5 and figure 10-5: columns 2 to 125, pages 1 to 6, horizontal
/// mode. After column 125 comes column 2 of the next page, after page 6 page 1.
#[test]
fn ssd1306_horizontal_window_example() {
    let window = [0x20, 0x00, 0x21, 2, 125, 0x22, 1, 6];
    let mut panel = cleared_oled();
    commands(&mut panel, &window);
    let mut bytes = [0; 124 * 6 + 1];
    bytes[123] = 0x01;
    bytes[124] = 0x01;
    bytes[124 * 6] = 0x02;
    data(&mut panel, &bytes);
    // Later rows are higher on the glass.
    assert_eq!(lit(&panel), [at(2, 16), at(2, 9), at(125, 8)]);
    assert_eq!(panel.report.problems(), 0);
}

/// SSD1306 10.1.3 and figure 10-4: vertical mode counts pages first.
#[test]
fn ssd1306_vertical_mode() {
    let mut panel = cleared_oled();
    commands(&mut panel, &[0x20, 0x01, 0x21, 5, 6, 0x22, 2, 3]);
    data(&mut panel, &[0x01, 0x01, 0x01]);
    assert_eq!(lit(&panel), [at(5, 24), at(6, 16), at(5, 16)]);
}

/// SSD1306 tables 10-1 and 10-2, columns "0 0", "8 0" and "0 8" of offset and
/// start line: the memory row that COM0 shows.
#[test]
fn ssd1306_offset_and_start_line() {
    for (scan, offset, start, row) in [
        (0xc0, 0, 0, 0),
        (0xc0, 8, 0, 8),
        (0xc0, 0, 8, 8),
        (0xc8, 0, 0, 63),
        (0xc8, 8, 0, 7),
        (0xc8, 0, 8, 7),
    ] {
        let mut panel = cleared_oled();
        commands(&mut panel, &[scan, 0xd3, offset, 0x40 | start]);
        commands(&mut panel, &[0x21, 0, 127, 0x22, row / 8, 7]);
        data(&mut panel, &[1 << (row % 8)]);
        assert_eq!(lit(&panel), [at(0, 0)], "{scan:x} {offset} {start}");
    }
}

/// SSD1306 10.1.8: A1h "only affects subsequent data input"; 10.1.14: C8h flips
/// the picture immediately; 10.1.10: A7h shows 0 as lit.
#[test]
fn ssd1306_remap_and_inverse() {
    let mut panel = cleared_oled();
    data(&mut panel, &[0x01]);
    commands(&mut panel, &[0xa1, 0xc8]);
    assert_eq!(lit(&panel), [at(0, 63)]);
    commands(&mut panel, &[0x21, 0, 127, 0x22, 0, 7]);
    data(&mut panel, &[0x02]);
    assert_eq!(lit(&panel), [at(0, 63), at(127, 62)]);
    commands(&mut panel, &[0xa7]);
    assert_eq!(lit(&panel).len(), 128 * 64 - 2);
}

/// SSD1306 8.1.5.2: with Co = 1 a control byte precedes every byte.
#[test]
fn ssd1306_control_bytes() {
    let mut panel = cleared_oled();
    i2c(
        &mut panel,
        &[0x80, 0x21, 0x80, 9, 0x80, 127, 0xc0, 0x01, 0x40, 0x01, 0x01],
    );
    assert_eq!(lit(&panel), [at(11, 0), at(10, 0), at(9, 0)]);
    assert_eq!(panel.report.problems(), 0);
}

/// The initialisation flow in the application note's last chart, with the reset
/// value 12h for the COM pins (table 9-1), then display on.
#[test]
fn ssd1306_initialisation_flow() {
    let mut panel = cleared_oled();
    commands(
        &mut panel,
        &[
            0xa8, 0x3f, 0xd3, 0x00, 0x40, 0xa1, 0xc8, 0xda, 0x12, 0x81, 0x7f, 0xa4, 0xa6, 0xd5,
            0x80, 0x8d, 0x14, 0xaf,
        ],
    );
    panel.check_visible();
    assert_eq!(panel.report.to_string(), "none");
}

#[test]
fn ssd1306_reports_what_it_does_not_know() {
    for (sequence, report) in [
        (&[0xad_u8, 0x30][..], "unknown command ad"),
        (&[0xc1], "unknown command c1"),
        (&[0x2f], "scrolling is not modelled: 2f"),
        (&[0x21, 5, 4], "window of command 21"),
        (&[0x22, 0, 8], "window of command 22"),
        (&[0xb0], "command for page mode only b0"),
        (&[0x20, 3], "addressing mode 03"),
    ] {
        let mut panel = cleared_oled();
        commands(&mut panel, sequence);
        assert!(panel.report.to_string().ends_with(report), "{report}");
    }
    // Reset leaves the display and the charge pump off.
    for sequence in [&[0xaf][..], &[0x8d, 0x14], &[0x8d, 0x14, 0xaf, 0xa5]] {
        let mut panel = cleared_oled();
        commands(&mut panel, sequence);
        panel.check_visible();
        assert_eq!(panel.report.problems(), 1, "{sequence:x?}");
    }
    let mut panel = cleared_oled();
    commands(&mut panel, &[0xdb, 0x20, 0xdb, 0x40]);
    assert_eq!(panel.report.undocumented_values().to_string(), "db:40");
}

/// One command with its parameters, D/CX low and then high.
fn tft_command(panel: &mut Tft, command: u8, parameters: &[u8]) {
    panel.set_data(false);
    panel.byte(command);
    panel.set_data(true);
    parameters.iter().for_each(|&byte| panel.byte(byte));
}

/// Hardware reset, SLPOUT, COLMOD 55h (note 2 of 9.1.32), INVON, DISPON.
fn tft() -> Tft {
    let mut panel = Tft::new();
    panel.set_reset(true);
    panel.set_reset(false);
    panel.set_reset(true);
    tft_command(&mut panel, 0x11, &[]);
    tft_command(&mut panel, 0x3a, &[0x55]);
    tft_command(&mut panel, 0x21, &[]);
    tft_command(&mut panel, 0x29, &[]);
    panel
}

fn find(panel: &Tft, colour: u16) -> Vec<(usize, usize)> {
    (0..240)
        .flat_map(|y| (0..240).map(move |x| (x, y)))
        .filter(|&(x, y)| panel.colour(x, y) == colour)
        .collect()
}

/// ST7789V 9.1.20 to 9.1.22 and 8.12: CASET XS=2 XE=4, RASET YS=1 YE=2, RAMWR.
/// The column counts first; RAMWR starts at (XS, YS) again. A pixel is sent
/// high byte first (8.8.38: R4 is the first bit).
#[test]
fn st7789_window_and_write() {
    let mut panel = tft();
    tft_command(&mut panel, 0x2a, &[0, 2, 0, 4]);
    tft_command(&mut panel, 0x2b, &[0, 1, 0, 2]);
    tft_command(
        &mut panel,
        0x2c,
        &[0xf8, 0x00, 0x07, 0xe0, 0x00, 0x1f, 0x12, 0x34],
    );
    assert_eq!(find(&panel, 0xf800), [(2, 1)]);
    assert_eq!(find(&panel, 0x07e0), [(3, 1)]);
    assert_eq!(find(&panel, 0x001f), [(4, 1)]);
    assert_eq!(find(&panel, 0x1234), [(2, 2)]);
    tft_command(&mut panel, 0x2c, &[0x43, 0x21]);
    assert_eq!(find(&panel, 0x4321), [(2, 1)]);
    panel.check_visible();
    assert_eq!(panel.report.to_string(), "none");

    // Inversion off shows the negative on this glass, BGR swaps red and blue.
    tft_command(&mut panel, 0x20, &[]);
    assert_eq!(panel.colour(4, 1), !0x001f);
    tft_command(&mut panel, 0x21, &[]);
    tft_command(&mut panel, 0x36, &[0x08]);
    assert_eq!(panel.colour(4, 1), 0xf800);
}

/// ST7789V 9.1.28 and figure 33: MY, MX and MV mirror and exchange. The first
/// pixel of the memory and the next in writing direction.
#[test]
fn st7789_memory_access_control() {
    // Row addresses are chosen so that both pixels are on the 240 row glass.
    for (madctl, column, row, first, second) in [
        (0x00, 10, 20, (10, 20), (11, 20)),
        (0x40, 10, 20, (229, 20), (228, 20)),
        (0x80, 10, 300, (10, 19), (11, 19)),
        (0xc0, 10, 300, (229, 19), (228, 19)),
        (0x20, 10, 20, (20, 10), (20, 11)),
        (0x60, 10, 20, (219, 10), (219, 11)),
        (0xa0, 300, 20, (20, 19), (20, 18)),
        (0xe0, 300, 20, (219, 19), (219, 18)),
    ] {
        let mut panel = tft();
        let [high, low] = u16::to_be_bytes(column);
        tft_command(&mut panel, 0x36, &[madctl]);
        let last = if madctl & 0x20 != 0 { 319 } else { 239u16 };
        let [last_high, last_low] = last.to_be_bytes();
        tft_command(&mut panel, 0x2a, &[high, low, last_high, last_low]);
        let [high, low] = u16::to_be_bytes(row);
        tft_command(&mut panel, 0x2b, &[high, low, high, low]);
        tft_command(&mut panel, 0x2c, &[0x11, 0x11, 0x22, 0x22]);
        assert_eq!(find(&panel, 0x1111), [first], "MADCTL {madctl:02x}");
        assert_eq!(find(&panel, 0x2222), [second], "MADCTL {madctl:02x}");
        assert_eq!(panel.report.problems(), 0);
    }
}

#[test]
fn st7789_reports_what_it_does_not_know() {
    for (command, parameters, report) in [
        (0xff, &[][..], "unknown command ff"),
        (0x12, &[], "unknown command 12"),
        (0x37, &[], "unknown command 37"),
        (0x36, &[], "incomplete command 36"),
        (0x36, &[0, 0], "surplus parameter of 36"),
        (0x2c, &[0; 3], "half a pixel after 2c"),
        (0x28, &[], "display off: 28"),
        (0x10, &[], "asleep: 10"),
    ] {
        let mut panel = tft();
        tft_command(&mut panel, command, parameters);
        panel.check_visible();
        assert!(panel.report.to_string().ends_with(report), "{report}");
    }
    // Windows outside the memory, and more pixels than the window holds.
    for (column, row, bytes, report) in [
        ([0, 0, 0, 240], [0, 0, 0, 0], 2, "column window of 2a"),
        ([0, 9, 0, 8], [0, 0, 0, 0], 2, "column window of 2a"),
        ([0, 0, 0, 0], [0, 0, 1, 64], 2, "row window of 2b"),
        (
            [0, 0, 0, 1],
            [0, 0, 0, 0],
            6,
            "more pixels than the window: 2c",
        ),
    ] {
        let mut panel = tft();
        tft_command(&mut panel, 0x2a, &column);
        tft_command(&mut panel, 0x2b, &row);
        tft_command(&mut panel, 0x2c, &vec![0; bytes]);
        assert!(panel.report.to_string().contains(report), "{report}");
    }
    // 18 bit/pixel after reset, and no reset at all.
    let mut panel = Tft::new();
    panel.set_reset(false);
    panel.set_reset(true);
    tft_command(&mut panel, 0x2c, &[]);
    assert_eq!(
        panel.report.to_string(),
        "1, first: not 16 bit/pixel, COLMOD 66"
    );
    let mut panel = Tft::new();
    tft_command(&mut panel, 0x11, &[]);
    assert_eq!(
        panel.report.to_string(),
        "1, first: not reset before byte 11"
    );
}
