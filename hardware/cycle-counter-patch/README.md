# Patch for lost counter wraps in the FRDM-MCXA153 firmware

`hardware/frdm-mcxa153/src/main.rs` can report far too few cycles for a long
draw. Other open work holds that crate, so the fix is kept here as a patch.

**Nothing here was verified on a board.** In particular, two things are not
verified: whether the boot ROM starts the image with PRIMASK set, and the DWT
path (QEMU has no DWT cycle counter, so every emulator run uses SysTick).

## The fault

The firmware reads the DWT cycle counter if the core has one. This patch does
not change that path. **It matters only when the boot line says
`clock=systick`.**

Without a DWT counter it uses SysTick. SysTick has 24 bits, so it starts again
every 2^24 = 16,777,216 cycles (a "wrap"). An interrupt handler counts the
wraps. The firmware never enables interrupts itself: it relies on finding them
enabled. If the boot ROM starts the image with interrupts off (PRIMASK = 1),
the handler never runs and every wrap is lost:

- a draw longer than one wrap reports 2^24 cycles too few for each wrap;
- a shorter draw that happens to cross a wrap reports a huge number, just
  below 2^32 = 4,294,967,296.

The patch enables interrupts after it has started SysTick. It also reads the
counter and the wrap count with interrupts off and adds a wrap that has
happened but is not counted yet.

With interrupts on, a wrap in the middle of a draw puts a small exception
frame on the stack, so `stack=` can be a few dozen bytes higher in such a run.
The firmware as it is does the same if the boot ROM leaves interrupts on.

## Apply and check

From the repository root:

```sh
git apply hardware/cycle-counter-patch/cycle-counter.patch
```

`check.sh` tests the patch on a copy of the last commit and leaves the working
tree alone; it works from any directory and needs `qemu-system-arm`:

```sh
bash hardware/cycle-counter-patch/check.sh
```

It builds the firmware with and without the patch and checks the size limit.
Then it times loops of 0.1, 1 and 3.3 wraps on an emulated Cortex-M33 (QEMU
mps2-an505), each from six start phases. `repro/build.rs` takes the counting
code from the firmware source, so there is no second copy of it. The emulator
runs with a fixed time per instruction, so the right answer is known.

Wraps lost per loop, on `b68169e` with QEMU 8.2.2 and the patch as stored:

| Loop | Before, PRIMASK = 1 | Before, PRIMASK = 0 | After, both |
|---|---|---|---|
| 0.1 wraps | 0 or 1, by start phase | 0 | 0 |
| 1 wrap | 1 | 0 | 0 |
| 3.3 wraps | 3 or 4, by start phase | 0 | 0 |

The ticks that `repro` prints are emulator ticks, **not** cycles of the board.

Delete this directory when the change has landed.

## At the board

**Not tested on a board.** These steps come from reading the firmware.

**(a) Read the boot line.** It is
`embedded-charts FRDM-MCXA153 128x64 1bpp clock=<dwt|systick> msp=<hex>`.
`hardware/run.sh` does not print it, but `RUN_RAWLOG` keeps it:

```sh
RUN_RAWLOG=frdm.raw hardware/run.sh frdm-mcxa153 'std; std'
grep -a clock= frdm.raw
```

`clock=dwt`: the fault described here cannot occur. `clock=systick`: apply the
patch before you measure.

**(b) Send `std` twice** (the command above does). [probe-rs issue
#4757](https://github.com/probe-rs/probe-rs/issues/4757) reports that probe-rs
can stop the DWT counter when it releases the core after a reset. The boot line
then still says `clock=dwt`. If `cycles=` is 0, or the same number for line,
bar and pie, the counter stands still. Reset the board with its button, attach
without a reset, and send `std` again:

```sh
probe-rs attach --chip MCXA153 hardware/frdm-mcxa153/target/thumbv8m.main-none-eabi/release/frdm-mcxa153-measure
```

**(c) Compare with a wall clock.** Send each command by hand and stop the time
from Enter to its `RUN` line:

```text
run kind=pie n=5 radius=28 reps=1000
run kind=pie n=16 radius=32 reps=1000
```

`cycles=` is the **mean per draw**, not the total: chart-bench divides the sum
by `reps`. So the total is `cycles × 1000`. With the times `s5` and `s16` in
seconds and the printed values `c5` and `c16`:

```text
clock period in seconds = (s16 - s5) / ((c16 - c5) × 1000)
```

Taking the difference removes the work outside the timed draws (clearing the
frame, painting the stack), which is the same for both commands.

- The part's maximum is 96 MHz, so the period must be at least 10.4 ns. The
  firmware does not set the clock, so a slower clock is possible.
- A shorter, negative or absurdly long period means that the cycle values are
  wrong.
- If both commands lose the same number of wraps per draw, the difference does
  not show it. So also work out `s5 / (c5 × 1000)` and `s16 / (c16 × 1000)`.
  Both should be only a little longer than the period above.

A command can take minutes. `hardware/run.sh` gives up after 300 s; set
`RUN_CMD_TIMEOUT=3600` if you send these through it.

## The published pie value

`hardware/README.md` gives 11,122,894 cycles for the pie chart. The firmware of
that run (commit `0fa795b`) had only the SysTick path, with the same fault. The
value is **unreliable**. Do **not** correct it by adding 2^24: one or two lost
wraps are both possible, and it is not proven that any was lost. Only a new
measurement can replace it.
