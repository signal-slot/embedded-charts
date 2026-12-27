# Patches for the FRDM shield guide: bridges, pins and order of steps

`hardware/frdm-mcxa153/SHIELD.md` names the wrong solder bridges for MOSI and
MISO. A person who bridges only the two it names for SCLK and MOSI (SB2 and
SB1) gets a blank panel. Other plans hold the crate, so the fixes are kept here
as patches.

**Nothing here was verified on hardware.** No board and no shield were used.
"Checked" below means compared with a document or with the code.

Made for `main` at `b0995fb` and for `30e420c` (branch
`connected/01a2ae24-f37f-7041-85d9-99921e1e0a59`, in review), 2026-12-26.
`shield-guide.patch` was remade at `252c986`, after `37d059d7` rewrote the text
about redrawing in `SHIELD.md`; it adds and removes the same text as before.
`shield-guide-after-30e420c.patch` was not remade and does not apply to
`252c986`. Its check needs `30e420c`, and is skipped in a clone without it.

## Apply and check

Use **one** of the two, from the repository root:

```sh
git apply hardware/shield-patches/shield-guide.patch                 # main (252c986)
git apply hardware/shield-patches/shield-guide-after-30e420c.patch   # with it
hardware/shield-patches/check-patches.sh [commit]                    # default: HEAD
```

`30e420c` already swaps SB1/SB3 and MX/MY in the guide, so the second patch
leaves those out. It still changes the comment in `st7789.rs`, which that branch
leaves saying the opposite of its own table. Both patches touch `SHIELD.md` and
`src/shield/st7789.rs` (comment only, same number of lines).

`check-patches.sh` changes nothing in the working tree. It applies the patches
to copies under `$TMPDIR` and builds the shield image before and after (same
`text`, `data`, `bss` and loadable bytes). Neither patch touches the image size
section, so `shield-guide.patch` applies before and after
`session-patches/07-SHIELD.patch`; the script tests both orders, with patch 07
as committed. Patch 07 does
not apply on top of `30e420c`'s branch, with or without this directory
(`session-patches/README.md` lists that conflict). Delete this directory when
the change has landed.

Draft commit subject: `docs: correct the shield bridges, FRDM pins and set-up order`

## Sources

| Key | Document |
|---|---|
| SCH | Waveshare [shield schematic](https://files.waveshare.com/upload/3/3e/2.8inch_TFT_Touch_Shield_Schematic_update.pdf): page 1 circuit, page 2 assembly drawing "Rev 2.1" |
| UM | NXP UM12012 Rev. 2.0, *FRDM-MCXA153 Board User Manual*, from a [distributor's copy](https://akizukidenshi.com/goodsaffix/FRDM-MCXA153_User%20Manual.pdf), not from nxp.com |
| LCD | Sitronix [ST7789VW datasheet](https://files.waveshare.com/upload/a/ad/ST7789VW.pdf) V1.0 |
| WIKI | Waveshare [wiki](https://www.waveshare.com/wiki/2.8inch_TFT_Touch_Shield), oldid 104256 |
| ZEP | Zephyr `boards/nxp/frdm_mcxa153/frdm_mcxa153.dts` at `96ee0bafac0c` |
| SDK | mcuxsdk-examples `cc8974f843f4`, `_boards/frdmmcxa153/board.h` |

SHA-256 of the PDFs read: SCH `a08ace1a…`, UM `8e945bb8…`, LCD `1f9e9560…`.
Code line numbers are those of `b0995fb`; `mcu.rs` and `st7789.rs` are in
`hardware/frdm-mcxa153/src/shield/`, `lib.rs` in `hardware/frdm-shield/src/`.

## The corrections

| # | Correction | Source | State |
|---|---|---|---|
| 1 | MOSI goes through SB3 (R36), MISO through SB1 (R35), SCLK through SB2 (R34) | SCH p.1 (CN7 pins 4, 5, 6), p.2 (SB labels beside R35, R34, R36) | checked |
| 2 | Only SB2 and SB3 are needed; SB1 is optional | SCH p.1 (R35 is in MISO only); `mcu.rs:128` (receive masked), `mcu.rs:137` | checked |
| 3 | Connector numbers; J2 pins 2-12 = D8-D13, 14 GND, 16 VDDA_MCU, 18/20 D18/D19; 5 V J3-10, RESET J3-6 | UM p.19, figure 11 | checked |
| 3 | The sockets have two rows; the shield goes into the outer, even-numbered pins | UM p.19, figure 11 (drawing: the `ARD_*` signals are on the even pins, drawn outside) | checked in the drawing; **unverified** on a board |
| 4 | D3 is J1-8 and also drives the blue LED | UM p.19; ZEP lines 59-62; SDK `board.h` lines 54-59 | checked |
| 5 | D9, D7, D5, D4, D8 also go to the mikroBUS socket, D7 to the Pmod footprint | UM p.20, figure 12 and table 14 | checked |
| 6 | The 5 V rail comes from either USB connector and supplies J3 | UM pp.12-13, table 7 | checked; the voltage is **unverified** (not measured) |
| 7 | Numbered order: power off and shield off, bridge, meter, plug in, USB, flash | nets: SCH p.1; the order itself is a precaution, no document prescribes it | **unverified** on a board |
| 8 | Boot takes at least 0.7 s longer | arithmetic: 2 × 153 600 bytes at 6 MHz = 0.41 s, plus 150 + 120 + 20 ms (`st7789.rs:119-132`) | calculated, **unverified** |
| 8 | The redraw takes about 0.2 s, the blit window about 0.09 s | arithmetic: the whole panel is 153 600 bytes = 0.20 s, the 256x128 blit 65 536 bytes = 0.09 s (`lib.rs:121-145`); command overhead not counted | calculated, **unverified** |
| 9 | With MV set, MY corrects left-right and MX top-bottom (table and `st7789.rs:29-30`) | LCD p.125, figure 33; p.215 | checked in the figure; **unverified** on a panel |
| 10 | Probe D13 for the clock and D11 for data | UM p.19; `mcu.rs:211-212` | checked |

The patches also remove the guide's sentence that the NXP manual could not be
fetched. The NXP board schematic (SPF-90829_A1) was not obtained: it needs a
login. So the board facts rest on UM, ZEP and SDK.

## Only a person at the board can confirm

- Whether SB1-SB3 are open as delivered. SCH draws R34-R36 as "10R", the wiki
  says to fit 0 Ω. The meter check shows it; a fitted part may read about 10 Ω.
- That the CN7 and CN6 pins on the real shield are where step 3 expects them,
  and which corner of CN6 is pin 1 (the assembly drawing does not mark it;
  pin 6 is the one that conducts to GND).
- That the shield sits in the outer rows, and leaves J2-18, J2-20, J3-2 and
  J3-4 free.
- 5 V on J3-10 while powered from USB.
- That the panel lights up and shows the boot pattern with only SB2 and SB3.
- Which long edge is up, the colour order, inversion, and which MADCTL bit
  removes a mirrored picture.
- The boot and redraw times.
- That a probe-rs reset pulses RESET (the guide says "not always"; no source).

## Matching change for the camera guide (not patched)

`hardware/camera-check/README.md`, near line 449 at `252c986`, reads:

> Pins, jumpers (SB1-SB3 must be bridged), the 5 V check, image sizes and what
> the boot pattern should look like are in
> [`../frdm-mcxa153/SHIELD.md`](../frdm-mcxa153/SHIELD.md); they are not
> repeated here.

Replace it with:

> Pins, jumpers (SB2 and SB3 must be bridged; SB1 is optional), the order of
> the set-up (start with both USB cables unplugged and the shield detached),
> the 5 V supply, image sizes and what the boot pattern should look like are in
> [`../frdm-mcxa153/SHIELD.md`](../frdm-mcxa153/SHIELD.md); they are not
> repeated here.

The sentence after it ("The panel layout is in ...") stays.
