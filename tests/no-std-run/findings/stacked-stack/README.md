# Finding: animated and stacked charts in 16 KiB of RAM

**State:** present on main (`b0995fb`). The two patches here are not applied:
`src/` is held by other work.

A chart's data has a fixed capacity: 256 points per series, and 8 layers of 256
points for stacked data, however few are used. On a 32-bit processor a
`StaticDataSeries<Point2D, 256>` takes 2,092 bytes and a
`StackedData<Point2D, 256>` 17,052. Some functions hold further copies while they
work. Drawing itself needs little.

- An animated line and stacked areas **do fit 16 KiB** with the public API of
  today: [`src/example.rs`](src/example.rs).
- The library's own stacked charts cannot: their data alone is larger than the
  RAM. In a static they fit 24 KiB.
- [Patch A](01-series-clone-in-place.patch) takes about 2 KB off every animation
  that uses `value_at`, [patch C](02-cumulative-in-place.patch) 1 KB off
  `calculate_cumulative`.
- The real fix is to make the capacity a type parameter of the line and stacked
  charts. That changes the public API, so there is no patch for it here.

All figures come from QEMU's `microbit` machine, a Cortex-M0 model. **They are
emulator results, not on-board results.**

## What fits

Bytes of chart data in statics plus peak stack of the case. The **reserve is
2,048 bytes**: 1 KiB for a 128x64 one-bit frame buffer and 1 KiB for `main`,
interrupts and other statics. That leaves 14,336 bytes of 16 KiB and 22,528 of
24 KiB. An RGB565 frame buffer of that size takes 16 KiB and rules out all of it.

| Case (name in `check.sh`) | Data in statics | Peak stack | Sum | 16 KiB | 24 KiB |
|---|--:|--:|--:|---|---|
| Animated line, three series in statics (`animated_line_*`) | 6,276 | 1,772 | 8,048 | **yes**, run | yes |
| Stacked areas as filled lines, one series (`stacked_areas`) | 2,092 | 2,044 | 4,136 | **yes**, run | yes |
| Library stacked bars or lines, data in a static (`fill_stack` is the peak) | 17,052 | 2,268 | 19,320 | no | **yes**, run |
| Library stacked bars, all on the stack (`stacked_bars_on_stack`) | 0 | 19,372 | 19,372 | no | yes |
| Animated line with `value_at`, all on the stack (`line_value_at`) | 0 | 18,948 | 18,948 | no | yes |
| The same with patch A | 0 | 16,924 | 16,924 | no | yes |
| `calculate_cumulative`, data in a static (`cumulative`) | 17,052 | 17,624 | 34,676 | no | no |
| The same with patch C | 17,052 | 16,600 | 33,652 | no | no |
| Animated `StackedData`: the two states alone | 34,104 | – | – | no | no |

"Run" means that `check.sh` runs the case in an image of that size. The other
answers compare the sum, measured with enlarged RAM, with the limit.

The whole 16 KiB example has 7,312 bytes of statics (three series and the frame
buffer) and uses at most 2,300 bytes of stack, with 6,404 never touched. These
are the figures of rustc 1.100.1, `opt-level = "s"`, LTO and the floating-point
backend. They depend on inlining: the study behind this finding (plan #595,
`stacked-stack`) measured 17,028 bytes for a series animation that needs 18,924
here. Leave a margin. With `./check.sh all` the example gives the host's picture with every
maths backend; fixed-point needs the most stack, 2,444 bytes.

## The example

1. Keep each series in a `static mut ...: MaybeUninit<Series>` and write it once
   with `MaybeUninit::write(Series::new())` in an `#[inline(never)]` function.
2. Make each animation frame with `from.interpolate_into(to, t, frame)`. It only
   borrows. `ChartAnimator::value_at` returns a whole series by value.
3. Draw it with `LineChart`. `AnimatedLineChart` holds one more series.
4. Draw stacked areas as one filled line chart per running total, the highest
   first, all with the same fixed y axis. One series is enough for any number of
   layers. The result is not pixel-identical to `AnimatedStackedLineChart`.

### The initialisation trap

`Option::insert(value)` on a static takes its argument by value. The compiler may
build the value in the static directly, but nothing obliges it to; otherwise a
full copy is on the stack first, 17,052 bytes for stacked data.

- The study's 24 KiB image overflowed on `Option::insert(StackedData::new())`.
- In this crate that call is built in place (`init_insert`, at most 64 bytes, at
  `opt-level` 1, 2, 3, `s` and `z`). So whether it works is luck.
- A value that is filled before it is inserted is always on the stack:
  `insert_filled` needs 19,372 bytes, and the trap image overflows 24 KiB.

`MaybeUninit::write` also takes its argument by value. It worked in both images,
and it does not look at an old value first, but it is no guarantee either.
Therefore: write an **empty** value, fill it in the static, keep the call in an
`#[inline(never)]` function, and measure the stack of the finished image. Do not
expect any of this from an unoptimised build: with `opt-level = 0` the measuring
image overflows even its 160 KiB stack.

## The patches

| File | Change | Saving here | Regression test |
|---|---|---|---|
| [`01-series-clone-in-place.patch`](01-series-clone-in-place.patch) (A) | `StaticDataSeries::clone` fills the result in place | 2,024 in `series_value_at` (18,924 to 16,900), `line_value_at`, `stacked_clone` and `stacked_value_at` | [`series_clone.rs`](series_clone.rs) |
| [`02-cumulative-in-place.patch`](02-cumulative-in-place.patch) (C) | `StackedData::calculate_cumulative` fills the result in place | 1,024 in `cumulative` (17,624 to 16,600) | [`stacked_cumulative.rs`](stacked_cumulative.rs) |

They are independent, change no public signature and no result, and can land in
either order. From the root of the repository:

```sh
f=tests/no-std-run/findings/stacked-stack
git apply $f/01-series-clone-in-place.patch $f/02-cumulative-in-place.patch
cp $f/series_clone.rs $f/stacked_cumulative.rs tests/
cargo test --all-features --test series_clone --test stacked_cumulative
```

The tests state what must stay the same, so they pass without the patches too.
They do fail when a patch is broken: without the label, without the last point of
a full series, with the totals in the wrong layer. `stacked_cumulative.rs` is
empty without a stacked chart feature. On a copy of `b0995fb` with both patches
and both tests, `cargo test`, `cargo test --all-features`, clippy with
`-D warnings`, `cargo +1.88.0 check --all-features` and the thumbv6m build pass.
A saving of stack cannot be seen in a host test; `check.sh` measures it.

**Patch B, not recommended and not stored:** a hand-written `Clone` for
`StackedData` that copies layer by layer. In the study it saved 4,056 bytes in a
plain clone and 3,704 in a scenario with clones, but it partly undoes patch A:
with A, `value_at` of stacked data needed 38,524 bytes, and with A and B 51,404.

## Running the check

```sh
./check.sh                     # floating-point backend, under a minute
./check.sh all                 # the example with all five maths backends
```

It needs `git`, `qemu-system-arm` and the Rust target `thumbv6m-none-eabi`. It

- runs the example in the machine's own 16 KiB, and the library's stacked charts
  in 24 KiB, and compares each picture with a host build of the same commit;
- runs the trap image and expects a stack overflow;
- runs every case in 256 KiB (`-global nrf51-soc.sram-size=262144`) without a
  patch, with A and with C, compares all results with the host and prints the
  peak stack of each.

No checksum is stored. A patch that has landed is taken out of the copy that is
measured without it, so the comparison keeps working.

The stack lies below the statics and nothing is mapped below it, so an overflow
faults. The fault handler has no stack either: QEMU prints `Lockup` and may then
stay alive, so the script takes that text as the result and ends QEMU.

| Status | Meaning |
|---|---|
| 0 | the example runs in 16 KiB, all results are the host's, the trap overflows, and the patches save at least 1,900 (A) and 900 bytes (C). **Expected today** |
| 1 | one of these is not so |
| 2 | wrong usage, or a tool is missing |
| 3 | build error, or a patch no longer applies |
