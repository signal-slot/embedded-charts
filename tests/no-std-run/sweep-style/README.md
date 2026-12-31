# sweep-style

Compares colours, themes, time providers, series iterators, preset builders and
text between the host and two emulated processors, for all five maths backends.
These are paths that the scenarios of `tests/no-std-run` leave out or call with
one fixed input. The crate is standalone and uses none of the files next to it.

| Machine | Code | Output and exit |
|---|---|---|
| host | this machine's target, library built without `std` | stdout |
| QEMU `mps2-an385` | `thumbv6m-none-eabi`; the emulated processor is a **Cortex-M3 running Cortex-M0 code** | semihosting |
| QEMU riscv32 `virt`, `-bios none` | `riscv32imac-unknown-none-elf` | UART and test device |

**An emulator pass is not an on-board result**, and its run time is not a
measurement of the library.

## Running

```sh
./check.sh                             # all five backends, both machines
./check.sh fixed-point libm-math       # only these backends
./check.sh --self-test                 # prove that the check finds faults
./check.sh --help                      # options and exit status
cargo test --no-default-features --features fixed-point    # the generator itself
```

`check.sh` builds the host program and both images from the same sources and
compares every line. No expected value is stored and no difference tolerated. It
exits with 1 on

- a different line (`DIFF`), or one that only one side has (`MISSING`, `EXTRA`),
- a family without exactly its cases, or an unlisted family, even when host and
  images agree (`families` in `check.sh` is a second copy of the list),
- a family with fewer than half of its cases useful (`ok`, and lighting a pixel
  if the family draws),
- a library built with `std` or with a second maths backend, which may change no
  value (`cargo tree` lists its features),
- a program built for another maths backend, a panic, a fault, an incomplete
  output or any other failed run (`FAILED`, with the case it was in),
- a run that takes longer than 60 s (`TIMEOUT`, `--timeout`),
- a failed build.

`--self-test` expects the check to fail, on both machines, with the message of
each fault: `sum` (changed checksum), `missing` (the images drop a family),
`lost` (the host drops it too), `backend` (images with another backend),
`panic` and `hang`. The `fault-*` features are off by default.

Every check deletes `target/build/` first and compiles everything again, so no
program of an earlier run or another checkout can count. On a machine with 4
cores a check of five backends took 135 to 145 s, nearly all of it compiling,
and the self-test, which checks one backend seven times, 6 to 8 minutes. The
outputs of the last check are in `target/results/<backend>/`.

Needed are the Rust targets `thumbv6m-none-eabi` and
`riscv32imac-unknown-none-elf`, `qemu-system-arm` and `qemu-system-riscv32`.

`qemu-system-riscv32` is taken from `$QEMU_RISCV32` (or `$QEMU_SYSTEM_RISCV32`),
then `PATH`, then a copy unpacked in `$CONNECTED_DEPS_DIR/qemu-riscv32/root`
(without that variable: in `$CARGO_TARGET_DIR` or `target/`). One counts only
if it runs and has the `virt` machine; a variable that names one that does not
is an error. If none is there, the script unpacks the package into that directory, which needs no root
(about 60 MB to download).
Ubuntu 26.04 has the program in the package `qemu-system-riscv`, older
releases such as 24.04 in `qemu-system-misc`.
It asks for the first and then for the second.

## Families

The library is built with `line`, `bar`, `color-support`, `animations` and one
maths backend, without `std`, `no_std` or `alloc`.

| Family | Cases | Public functions called |
|---|---|---|
| `palette` | 48 | `rgb565_palettes::` `default_palette`, `professional_palette`, `pastel_palette`, `vibrant_palette`, `nature_palette`, `ocean_palette`, `sunset_palette`, `cyberpunk_palette`, `monochrome_palette`, `retro_palette`, `high_contrast_palette`, `minimal_palette`; `ColorPalette::` `new`, `default`, `from_colors`, `add_color`, `next_color`, `get_color`, `len`, `is_empty`, `reset`, `as_slice` |
| `interpolate` | 96 | `ColorInterpolation::interpolate` and `::gradient` for `Rgb565`, with NaN and infinite factors and more than 256 steps |
| `hex` | 64 | `ColorUtils::from_hex`, valid and damaged strings |
| `contrast` | 128 | `ColorUtils::contrasting_color`, **every** `Rgb565` colour once |
| `theme` | 80 | `Theme::` `light`, `dark`, `vibrant`, `pastel`, `nature`, `ocean`, `sunset`, `cyberpunk`, `minimal`, `retro` (as `Rgb565` and `Rgb888`), `new`, `with_accent`, `with_success`, `with_warning`, `with_error`; then `ChartRenderer::clear_area`, a `LineChart` and `TextRenderer::draw_text` in its colours |
| `time_manual` | 96 | `ManualTimeProvider::` `new`, `default`, `with_start_time`, `advance_ms`, `advance_us`, `set_time_us`, `set_time_ms`; `TimeProvider::` `current_time_ms`, `current_time_us`, `elapsed_ms`, `elapsed_us`, `last_time_ms`, `last_time_us`, `update_last_time_ms`, `update_last_time_us`, `reset` |
| `time_monotonic` | 96 | `MonotonicTimeProvider::new` and `::from_ticks`, and the `TimeProvider` methods above |
| `frame_timer` | 64 | `AnimationFrameRenderer::` `new`, `default`, `update`, `frame_rate`, `set_frame_rate`, `reset` |
| `animated_frame` | 48 | `AnimationFrameRenderer::charts_need_update` and `::render_animated_chart` with `AnimatedLineChart` and `AnimatedBarChart` |
| `series_static` | 64 | `StaticDataSeries::` `push`, `iter`, `iter_ref`, `data`; `DataSeries::iter` and `::get`; `MultiSeries::` `add_series`, `iter_series` |
| `series_window` | 64 | `SlidingWindowSeries::` `push`, `iter`, `iter_chronological`, `current_len`, `is_full`, `clear`; `DataSeries::iter` and `::get` |
| `series_ring` | 64 | `RingBuffer::` `with_config`, `push`, `pop`, `iter`, `iter_chronological`, `recent` |
| `fluent_line` | 96 | `fluent::Chart::line` (`color`, `preset` with all five presets, `line_width`, `with_markers`, `marker_size`, `build`); `quick::` `line_chart`, `professional_line_chart`, `embedded_line_chart`; `LineChart::style`, `draw` |
| `fluent_bar` | 80 | `fluent::Chart::bar` (`color`, `preset`, `bar_width`, `build`); `quick::bar_chart`; `BarChart::style`, `draw` |
| `text` | 112 | `TextRenderer::` `draw_text`, `text_size`, `draw_centered_text`, with five mono fonts, multi-byte characters and line breaks |

A line has the family, the case number, the result, a checksum and the number of
lit pixels (`-` if the family does not draw):

```text
BACKEND FixedPointBackend
palette 000 ok sum=0123abcd lit=482
...
END cases=1200
```

`err` means that the library returned an error, which must be the same on both
sides. The checksum is FNV-1a over the bits of the returned values and, for
drawing families, the 128x64 Rgb565 frame.

## Inputs and limits

The inputs come from an integer generator (`src/rng.rs`) with the fixed seed
`SEED`. They depend only on the seed, the family and the case number. To look
into a case, call its function in a host test with
`Rng::new(family, number)`.

- **Time** is always a generated number: `ManualTimeProvider` is set by the case
  and `MonotonicTimeProvider` reads a `Cell<u64>`. No real clock is read.
- **Frame timer:** the clock steps stay below 100 s. `AnimationFrameRenderer`
  adds them in a `u32` without a check; that fault is handed over elsewhere.
- **`render_animated_chart`** needs a chart that implements
  `AnimationRenderer`, and no chart of the library does. `src/cases/frames.rs`
  wraps the two animated charts in one.
- **Chart data** has 2 to 12 points within ±101 and no NaN.
- **Not called:** `EnhancedChartRenderer`, `FontConfig`, gradients and pattern
  fills, `StdTimeProvider` (needs `std`).

## Findings

None: all lines of the five backends matched on both machines.
