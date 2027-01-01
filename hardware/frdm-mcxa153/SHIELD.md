# Waveshare 2.8" TFT Touch Shield on the FRDM-MCXA153

The firmware can drive the Waveshare **2.8inch TFT Touch Shield, Rev2.1**
(ST7789V, 320x240, SPI) on the FRDM-MCXA153's Arduino header. The driver is
in [`src/shield/`](src/shield) and is built only with the cargo feature
`shield`. It is off by default, so the measurement image stays the same size
(flashing over USB/IP runs at about 21 KiB in 208 s).

> **Status:** this has not run on a board. Nothing here could be flashed:
> both boards are away, and USB/IP is not forwarded. The pins, registers and
> the init sequence come from the sources listed below. Until a person has
> looked at the panel, treat the colour order, inversion and rotation
> settings as best guesses. [What to check](#what-the-test-frame-should-look-like)
> says how to judge them.

## What it does

With `--features shield`, the firmware boots as usual and prints the clock
line. Then, before `READY board=...` and `READY frdm-mcxa153` (no scenario
runs before them), it:

1. turns on the FRO_12M clock to the peripherals and enables the clock gates
   and resets of PORT2/3, GPIO2/3 and LPSPI1. LPSPI1's functional clock is
   FRO_12M divided by 1.
2. muxes the pins (table below). The chip selects go high and the backlight
   stays off.
3. sets up LPSPI1 as an SPI master in mode 0 (CPOL = CPHA = 0, MSB first,
   8-bit frames). SCK runs at 12 MHz / 2 = **6 MHz**, and receive is masked.
4. sends the ST7789 sequence: SWRESET (150 ms), SLPOUT (120 ms), COLMOD 0x55
   (RGB565), MADCTL, then Waveshare's panel tuning (porch, VCOM, power,
   gamma), INVOFF or INVON, and NORON. It then clears the RAM to black and
   sends DISPON.
5. turns on the backlight (D9 high).
6. draws the [boot pattern](#what-the-test-frame-should-look-like) with `frdm_shield::draw_boot`.

This makes the boot at least 0.7 s longer (two full-screen fills and the
reset waits, calculated for 6 MHz). The RTT protocol, the command loop and
every output line stay
the same. In `src/main.rs`, the only shield code is `mod shield;`, the init
and `draw_boot` at boot, and one `shield::after_command` call after each
`dispatch`, all under `#[cfg(feature = "shield")]`.

After each command line, the firmware may call
`frdm_shield::draw_frame(panel, fb, name)` (layout in
[`../frdm-shield`](../frdm-shield/README.md)). `run_name` in
[`src/shield/mod.rs`](src/shield/mod.rs) decides from the text of the line
alone, not from whether the command succeeded. Words are separated by spaces:

- `run <n>` (n = 1..1000, at most four digits, no further word) redraws, and
  `name` is the current `scn` entry.
- `run kind=<line|bar|pie>`, with anything after it, redraws, and `name` is the
  kind.
- Every other line leaves the panel as it was. That includes `std` and
  `run reps=2 kind=line`, which do run scenarios.

So some lines that answer `ERR` redraw too, for example `run kind=line n=0`,
`run kind=bar bogus`, `run  5` (two spaces) and `run 5 ` (trailing space). The
panel then shows what the frame buffer already held under the new name.

The drawing comes after the timed draw and after the `RUN`/`END` lines, so
cycles, stack, fnv and every output line are the same as in the default image.
The redraw takes about 0.2 s, of which the blit window is about 0.09 s (both
calculated for 6 MHz, not measured). It happens while the next command waits
in the RTT down buffer.

| Command | The panel shows |
|---|---|
| `scn line` / `scn bar` / `scn pie`, `run 1` | strip `line fnv=<h> lit=<n>` (or `bar`, `pie`) and the chart, 2x, deep sky blue on black. `<h>` and `<n>` equal the `fnv=` and `lit=` of the `RUN` line. |
| `scn k_sqrt`, `k_sin`, `k_cos`, `run 1` | strip with the kernel name; the frame is black and `lit=0`, because these kernels draw nothing. The strip's fnv is the empty buffer's. The `RUN` line prints the kernel result hash instead, so the two fnv values differ here. |
| `scn k_line` / `k_rect`, `run 1` | strip with the kernel name and its pixels; `fnv=` and `lit=` equal the `RUN` line's. |
| `run kind=line` / `bar` / `pie` (chart-bench) | strip `<kind> fnv=<h> lit=<n>` with the buffer of that run; its `fnv=` and `lit=` match the chart-bench `RUN` line's. |


The drawing interface is `shield::St7789`. It implements
embedded-graphics 0.8 `DrawTarget<Color = Rgb565, Error = Infallible>` and
`OriginDimensions`, with a size of 320x240.

- `fill_solid` and `fill_contiguous` set one CASET/RASET window and stream
  RAMWR data. If the area is partly off the panel, they clip it.
- `draw_iter` sets a one-pixel window for each pixel.

The firmware has no allocator and does not use `core::fmt`.

## Pins

| Arduino | FRDM header pin | MCXA153 pin | Function here | Shield signal |
|---|---|---|---|---|
| D13 | J2-12 | P2_12 | LPSPI1_SCK (ALT2) | SCLK (through SB2) |
| D12 | J2-10 | P2_16 | LPSPI1_SDI (ALT2); not read | MISO (through SB1) |
| D11 | J2-8 | P2_13 | LPSPI1_SDO (ALT2) | MOSI (through SB3) |
| D10 | J2-6 | P2_6 | GPIO2[6] output, active low | LCD_CS |
| D9 | J2-4 | P3_14 | GPIO3[14] output, high = on | LCD_BL (NPN Q2 to the LED cathodes) |
| D8 | J2-2 | P3_15 | not used | (passes through, unused on the shield) |
| D7 | J1-16 | P3_1 | GPIO3[1] output, low = command | LCD_DC |
| D5 | J1-12 | P3_12 | GPIO3[12], held high | SD_CS (deselected). This pin is also the FRDM's red LED, which is active low, so the LED stays off. |
| D4 | J1-10 | P2_5 | GPIO2[5], held high | TP_CS (XPT2046 deselected) |
| D3 | J1-8 | P3_0 | not used. This pin also drives the FRDM's blue LED. | TP_IRQ |
| RESET | | RESET_B | | LCD RESET (with a 10 k pull-up on the shield) |

The connector numbers are those of NXP's UM12012 Rev. 2.0, figure 11. The
FRDM's Arduino sockets have **two rows** of pins. The shield goes into the
**outer, even-numbered** pins of J1 to J4; the odd-numbered inner pins carry
other signals. J2 pins 2 to 12 are D8 to D13, pin 14 is GND, pin 16 is
VDDA_MCU, and pins 18 and 20 are D18 and D19. 5 V is J3-10 and RESET is J3-6.

D9, D7, D5, D4 and D8 also go to the mikroBUS socket (J5, J6), and D7 also to
the Pmod footprint (J7). Remove any add-on board there.

The firmware drives LCD_CS as a GPIO rather than as LPSPI1_PCS1, which the
Zephyr pin mux uses for D10. The D/CX line has to change between a command
byte and its parameters while CS stays low, and that is simplest when the
firmware controls both lines. The shield ties the panel's RESET to the
Arduino RESET line, not to a GPIO. A probe-rs reset does not always pulse
that line, so the driver sends SWRESET.

### Sources

- **Arduino pin to MCXA153 pin:** Zephyr
  `boards/nxp/frdm_mcxa153/frdm_mcxa153.dts`, node `arduino_header`
  (`gpio-map`) and `arduino_spi: &lpspi1`. Also
  `frdm_mcxa153-pinctrl.dtsi`, `pinmux_lpspi1`:
  `LPSPI1_SDO_P2_13`, `LPSPI1_SCK_P2_12`, `LPSPI1_SDI_P2_16`,
  `LPSPI1_PCS1_P2_6`. Read at zephyr commit `96ee0bafac0c` (2026-10-30),
  <https://github.com/zephyrproject-rtos/zephyr/tree/main/boards/nxp/frdm_mcxa153>.
- **LPSPI1 on J2 and the ALT2 mux:** MCUXpresso SDK examples,
  <https://github.com/nxp-mcuxpresso/mcuxsdk-examples>, commit `cc8974f843f4`.
  See `_boards/frdmmcxa153/driver_examples/lpspi/polling_b2b_transfer/master/pin_mux.c`
  (P2_12/P2_13/P2_16/P2_6 as LPSPI1 ALT2, fast slew, low drive) and the
  slave's `example_board_readme.md` (LPSPI1 SCK J2-12, SOUT J2-8, SIN J2-10,
  PCS1 J2-6). `hardware_init.c` shows `kFRO12M_to_LPSPI0`, divider 1.
- **Registers:** MCUXpresso SDK device files,
  <https://github.com/nxp-mcuxpresso/mcux-devices-mcx>, commit
  `82f9b7f2602c`. The base addresses come from `MCXA/MCXA153/MCXA153_COMMON.h`
  (MRCC0/SYSCON 0x40091000, SCG0 0x4008F000, PORT2 0x400BE000,
  PORT3 0x400BF000, GPIO2 0x40104000, GPIO3 0x40105000, LPSPI1 0x4009D000).
  The register layouts come from `MCXA/periph/PERI_{MRCC,SYSCON,SCG,PORT,GPIO,LPSPI}.h`.
  The gate, reset and clock-select encodings and their sequences come from
  `MCXA/MCXA153/drivers/fsl_clock.{h,c}` and `fsl_reset.{h,c}`.
- **Shield:** the Waveshare wiki,
  <https://www.waveshare.com/wiki/2.8inch_TFT_Touch_Shield> (page revision
  oldid=104256). It covers the interface table and the SB1/SB2/SB3 note. Its
  FAQ says Rev2.1 uses an ST7789V IPS panel and earlier revisions an HX8347,
  and gives "30 MHz writing" for Rev2.1.
  - Schematic: `2.8inch_TFT_Touch_Shield_Schematic_update.pdf`, Rev 2.1.
    CN7 pins 2 to 6 are LCD_BL, LCD_CS, MOSI, MISO and SCLK (D9 to D13).
    MOSI, MISO and SCLK pass through R36/R35/R34, which are the SB3/SB1/SB2
    pads. CN8 pins 4 to 6 and 8 are TP_IRQ, TP_CS, SD_CS and LCD_DC (D3, D4,
    D5, D7). The 6-pin ICSP header CN6 carries MISO, SCLK, MOSI and RESET.
    The panel's RESET goes to the RESET net. A 74HC245 at 3.3 V buffers the
    inputs, and an RT9193 regulator makes 3.3 V from the 5 V pin.
  - Demo code: `2inch8_TFT_Touch_Shield_code.zip`. In `Arduino/lib/LCD/LCD.h`,
    `LCD_DC_PIN 7`, `LCD_BKL_PIN 9` and `LCD_CS_PIN 10`. `LCD.cpp` has
    `lcd_init`, with the ST7789 tuning table copied into `src/shield/st7789.rs`,
    and `setRotation`, with MADCTL 0x00/0xA0/0xC0/0x60. The STM32 demo's
    `spi.c` uses CPOL low and CPHA first edge (mode 0).
- **Board:** NXP UM12012, *FRDM-MCXA153 Board User Manual*, Rev. 2.0: the
  power supplies (pages 12-13), the Arduino connector pinout (figure 11, page
  19), and the mikroBUS and Pmod pinouts (page 20). Read from a distributor's
  copy,
  <https://akizukidenshi.com/goodsaffix/FRDM-MCXA153_User%20Manual.pdf>.
  The blue LED on P3_0 is from the Zephyr `.dts` above (node `blue_led`) and
  the SDK's `_boards/frdmmcxa153/board.h`.
- Not used: the NXP board schematic (SPF-90829_A1), which needs an NXP login.

## Jumpers and wiring

Set the shield up in this order:

1. **Unplug both USB cables** of the FRDM and **detach the shield** from it.
   Remove any mikroBUS or Pmod add-on board.
2. **Bridge SB2 (SCLK) and SB3 (MOSI)** on the shield (0 Ω or a solder blob).
   SB1 (MISO) is optional, because the firmware never reads.
3. **Check with a meter**, with the shield still detached. CN7 pin 6 must
   conduct to CN6 pin 3 (SCLK), and CN7 pin 4 to CN6 pin 4 (MOSI). Neither
   CN7 pin 6 nor pin 4 may conduct to a neighbouring pin (7 and 5, or 5 and
   3). CN7 pins 4, 5 and 6 are the shield's MOSI, MISO and SCLK pins; on CN6,
   pin 6 is GND and pin 2 is 5 V.
4. **Plug the shield into the outer socket rows** (the even-numbered pins of J1
   to J4).
5. **Connect USB.**
6. **Flash** the shield image ([below](#building-and-flashing-for-a-person-at-the-board)).

The Waveshare wiki says: "When using the Arduino board without an ICSP
interface, the jumpers SB1, SB2, and SB3 on the module should be connected
with a 0R resistor". The FRDM-MCXA153 has no 6-pin ICSP header. With SB2 or
SB3 open, SPI reaches the panel only through CN6, so the panel stays blank
even though the backlight is on. If you cannot solder, then at step 2 run two
wires on the shield instead: CN6 pin 4 (MOSI) to D11 and CN6 pin 3 (SCLK) to
D13. A third, CN6 pin 1 (MISO) to D12, is optional. Keep them off CN6 pin 2
(5 V). The checks of step 3 then apply to the wires: D13 to CN6 pin 3 and D11
to CN6 pin 4.

- **Power:** the shield's regulator runs from the Arduino **5V** pin, J3-10.
  UM12012 (pages 12-13) says that the board's 5 V rail comes from either USB
  connector and supplies J3. This has not been measured on a board.
- **Old revisions:** shields before Rev2.1 carry an HX8347 controller. This
  driver does not support them. Waveshare's demo tells the two apart by
  reading register 0xDC.
- **Touch and SD:** the firmware only holds TP_CS (D4) and SD_CS (D5) high so
  that neither chip drives MISO. It does not support the touch controller or
  the SD card. D5 is also the FRDM's red LED, so the LED stays off.

## Image sizes

From the repository root,

```sh
hardware/frdm-mcxa153/shield-image-check.sh
```

builds both images of the checked-out commit and prints an `IMAGE default` line,
an `IMAGE shield` line (`flash=` is text + data in bytes) and their `DIFF`. No
sizes are listed here: they change with the library and the compiler, and by a
few bytes with the build directory. They are link-time figures, **not**
measurements taken on a board.

At commit 12df362c with rustc 1.101.0 the shield image (driver, `draw_boot`,
`draw_frame`, font) was 6120 bytes (6.0 KiB) larger than the default one, with
no extra static RAM. The default image (24268 bytes) was under the 28 KiB
(28672-byte) flash budget cited in `.cargo/config.toml`, and the shield image
(30388 bytes) was over it; the chip has 128 KiB of flash. The script fails if
the default image has a `shield`, `frdm_shield` or `St7789` symbol.

## Building and flashing (for a person at the board)

The image is built for `thumbv8m.main-none-eabi`, which
`.cargo/config.toml` sets.

```sh
cd hardware/frdm-mcxa153
cargo build --release --locked --features shield
```

**By hand with probe-rs**, the flow in [MEASURING.md](../MEASURING.md). Attach
the board's USB/IP adapter, flash and open the RTT terminal:

```sh
sudo usbip attach -r frdm-mcxa153-console -b 1-1
cd hardware/frdm-mcxa153
cargo run --release --locked --features shield
# equivalent: probe-rs run --chip MCXA153 target/thumbv8m.main-none-eabi/release/frdm-mcxa153-measure
```

Wait for `READY frdm-mcxa153`. By then the boot pattern is on the panel.
Then type, one line at a time, in the RTT terminal (or pass them to `run.sh` as above):

```
scn line
run 1
scn bar
run 1
scn pie
run 1
scn k_line
run 1
scn k_sqrt
run 1
```

After each `run 1` the panel changes to the chart with its strip. Compare the
strip's `fnv=` and `lit=` with the `RUN` line; they are equal except for
`k_sqrt`, `k_sin` and `k_cos`.

**With `hardware/run.sh`** (see `hardware/run.sh --help`), from the
repository root. Either hand it the shield image you built:

```sh
(cd hardware/frdm-mcxa153 && cargo build --release --locked --features shield)
RUN_ELF=$PWD/hardware/frdm-mcxa153/target/thumbv8m.main-none-eabi/release/frdm-mcxa153-measure \
    hardware/run.sh frdm-mcxa153 list
```

or let it build the firmware with the shield feature (firmware only):

```sh
RUN_FW_FEATURES=shield hardware/run.sh frdm-mcxa153 'scn line; run 1'
```

Do not use `RUN_FEATURES=shield`: it also goes to chart-bench's reference
build, which has no `shield` feature.

The shield image is larger than the measurement image ([sizes](#image-sizes)). probe-rs
`--preverify` (run.sh) rewrites only the flash sectors that changed. To go
back to the measurement image, build and flash without `--features shield`.

## What the test frame should look like

Hold the board so that the panel's long side is horizontal. The firmware's
coordinate system is 320 wide by 240 high, with (0, 0) at its top-left. Which
long edge is "up" with MADCTL `0xA0` is not known yet. The sources give the
value, but not how it relates to the shield's silkscreen. So a frame turned by
180° only means the other landscape would be the upright one, and you can
choose it. A mirrored frame is always wrong. The test frame shows:

- a black background
- a 2-px white border around the whole panel
- 12x12 filled squares in the outermost corner pixels, drawn over the border:
  - top-left **red**
  - top-right **green**
  - bottom-right **blue**
  - bottom-left **yellow**

This is `frdm_shield::draw_boot`, which also writes `frdm-mcxa153 shield ready` in white from x = 16, near the top.

If something looks wrong, compare it with the list below and change the
named constant at the top of [`src/shield/st7789.rs`](src/shield/st7789.rs):

| You see | Cause | Fix |
|---|---|---|
| Blue top-left and red bottom-right, with green top-right as expected and the yellow square cyan | panel wired BGR | `BGR = true` |
| White background, black border, and corners in cyan, magenta, yellow and blue: every colour inverted | inversion off | `INVERT = true` |
| Red bottom-right, green bottom-left, blue top-left, yellow top-right (turned 180°) | the other landscape | `MADCTL = 0x60`, if you want that edge up |
| Red top-right and green top-left (mirrored left to right) | column order | toggle MY: `MADCTL ^ 0x80` (with MV set, MY is the left-right bit) |
| Red bottom-left and yellow top-left (mirrored top to bottom) | row order | toggle MX: `MADCTL ^ 0x40` (with MV set, MX is the top-bottom bit) |
| Border cut off or doubled on one side, or the corner squares only partly visible | not a 320x240 window (portrait MADCTL) | keep MV (0x20) set |
| Backlight on, but the panel is white or blank | no SPI reaches the panel | bridge SB2 (SCLK) and SB3 (MOSI); SB1 (MISO) is not needed (see [above](#jumpers-and-wiring)); check the SB pads; probe D13 for the clock and D11 for data |
| Backlight on, and the screen stays blank with the pads bridged | the panel was not reset at power-up, or an older shield (derived from the data sheet and schematic, not seen on a panel) | press the shield's reset button K2, and restart the firmware if it does not restart by itself. An older shield revision with an HX8347 controller is not supported |
| Backlight off | D9 not driven, or no 5 V | check `READY` came, and check the 5V pin |
| Garbage, or colours shifted by a byte | wrong SPI mode or byte order | the driver sends MSB first, mode 0, and RGB565 big-endian |

The camera check (hardware/CAMERA.md) will later find the panel's exact
corners from these coloured squares.
