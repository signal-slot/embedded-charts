# qemu-an505-shield

Compares what the FRDM-MCXA153 shield shows on its 320x240 panel between an
emulated Cortex-M33 (QEMU mps2-an505, `thumbv8m.main-none-eabi`, soft-float)
and the host. `hardware/qemu-an505` compares only chart-bench's 128x64 frame
buffer; this crate compares the pictures `hardware/frdm-shield` makes from it.

```
hardware/qemu-an505-shield/check.sh              # compare
hardware/qemu-an505-shield/check.sh --selftest   # also prove that it can fail
```

Needs `qemu-system-arm` and the Rust target `thumbv8m.main-none-eabi`. Works
from any directory. `QEMU_TIMEOUT` (seconds, default 60) limits each emulator
run.

**The panel, its SPI bus and the ST7789 driver are not tested.** The target in
`src/lib.rs` takes the driver's place; nothing here ran on a board. A pass says
that the code above the driver gives the same pixels on both sides, not that
they appear on the glass.

## Pictures

`boot` (`draw_boot`), then `draw_frame` after one draw of each chart in the
command list of `hardware/qemu-an505` (`std`, `run kind=pie n=7 radius=20`):
`line32`, `bar6`, `pie5r28`, `pie7r20`. The label strip carries the chart kind,
as the firmware writes it after `run <n>` or `run kind=...`. (The firmware
draws nothing on the panel after `std`; these are the pictures the matching
`run` lines leave.) The command list is a copy of the one in
`hardware/qemu-an505/src/main.rs`: change both together. `check.sh` builds and
runs that image too and compares the `CMD` lines it prints with the ones of
this program; it names each command that only one of them has. Order is not
compared.

Maths backend: `floating-point` without `std`, as in the FRDM firmware, with
its release settings (`opt-level = "z"`, LTO). `check.sh` fails if the
library's `std` feature is on for either side.

## Output

One line per picture, the same from both sides:

```
PIC name= ok= fb= lit= writes= covered= wsum= frame= contiguous= outside= colors=
```

| Field | Meaning |
|---|---|
| `ok` | 1 if the chart and the panel drawing succeeded and at most 16 colours were used |
| `fb`, `lit` | the chart's 128x64 frame buffer, as in the board's `RUN` line and label strip |
| `writes` | pixels written inside the panel, overwrites included |
| `covered` | distinct pixels written (76800 is the whole panel) |
| `wsum` | order-independent sum over position and colour of every write |
| `frame` | FNV-1a of the final 320x240 picture, row-major, with a written flag per pixel |
| `contiguous` | calls of `fill_contiguous` |
| `outside` | pixels addressed outside the panel (must be 0) |
| `colors` | per RGB565 value: `written/final` pixel counts |

The drawing writes some pixels twice (`writes` exceeds `covered`: text over its
background, borders over the cleared panel). `wsum` therefore covers the
writes, not the picture. The emulated machine has the RAM for a full frame, so
the target also keeps one, and `frame` and the final colour counts describe the
picture itself.

## What fails

A line that differs, is missing or is extra; `ok=0`; `outside` not 0; a command
list that differs from that of `hardware/qemu-an505` or cannot be read from it;
a panic; an emulator error or timeout. Expected values come from the host program of the
same commit (the same binary crate built for the host); none is stored.

`--selftest` builds the image with one `fault-*` feature at a time, under
`target/fault`, and requires exit 1 with the matching message: a stray pixel
(changed checksum), a picture left out (missing line), a panic and an endless
loop (timeout). It also alters the captured output: a picture lost on both
sides, and a command added to, removed from or all commands missing from the
`hardware/qemu-an505` list.

## Checks

```
cargo fmt --check
cargo clippy --all-targets --all-features --target <host triple> -- -D warnings
cargo clippy --release --all-features --target thumbv8m.main-none-eabi -- -D warnings
cargo test --target <host triple>
```
