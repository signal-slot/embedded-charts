# A radial gradient colour depends on `color-support`

Checked against `main` at `2094b516` on 2026-12-26. `src/` is held by other
work, so the fault is kept here with a patch; the library is unchanged.

## Fault

`RadialGradient::color_at_distance` (`src/style/gradient.rs:317-364`) has two
`cfg` branches. Exactly half way between two stops it returns the stop with the
lower position without the `color-support` feature and the one with the higher
position with it. Its doc comment says so (lines 309-310).

Drawing reaches it through `ChartRenderer::draw_filled_rectangle` with a
`FillStyle::radial_gradient` (`src/render/base.rs:326`). Cargo unifies features,
so a dependency that enables `color-support` changes what a firmware draws.

Smallest case:

```rust
let g = RadialGradient::<Rgb565>::simple(Rgb565::WHITE, Rgb565::BLUE, Point::new(0, 0))?;
let rect = Rectangle::new(Point::zero(), Size::new(8, 6));
ChartRenderer::draw_filled_rectangle(rect, &FillStyle::radial_gradient(g), &mut display)?;
// Pixel (4, 3): WHITE without color-support, BLUE with it
```

## Size

The effect is small. No chart type uses radial fills; only code that calls the
renderer or the method itself sees it.

| Rectangle | Pixels that differ |
|-----------|--------------------|
| 8x6 | 4 of 48: (5,0), (4,3), (3,4), (0,5) |
| 100x80 | 6 of 8000 |

The numbers are the same with all five maths backends, on the host and on the
emulated target. The study that found the fault reported 2 of 8000 pixels for
its own rectangles, which were not recorded.

## Check

```sh
bash tests/no-std-run/findings/radial-halfway/check.sh            # exit 1 today
bash tests/no-std-run/findings/radial-halfway/check.sh --patched  # exit 0
```

It builds the program in `src/` with and without `color-support`, runs it on the
host and as a thumbv6m-none-eabi image on QEMU `mps2-an385` (a Cortex-M3
running Cortex-M0 code; nothing was run on a board), with each maths backend,
and compares the colours of the direct call `color_at_distance(0.5)` and of
both rectangles. `--backend <name>` limits the backends. A full run from a clean
build took one to three minutes on four cores. It needs the `thumbv6m-none-eabi` Rust target and
`qemu-system-arm` (`QEMU_SYSTEM_ARM` names another one).

| Exit status | Meaning |
|-------------|---------|
| 0 | Fault gone: every pair of builds gives the same colours |
| 1 | Fault present: `color-support` changes a colour |
| 2 | The check could not run: wrong usage, missing tool, patch that does not apply, build error, timeout, crash or unexpected output |

`--patched` copies the library from the working tree to `target/` (ignored by
git), applies the patch there and checks the copy.

## Patch

`radial-halfway.patch` removes both `cfg` branches and always uses the rule of
the `color-support` branch, which is also that of `LinearGradient::color_at`. It
corrects the doc comment, and the half-way assertion in
`tests/gradient_values.rs` now expects the higher stop in both builds.

```sh
git apply tests/no-std-run/findings/radial-halfway/radial-halfway.patch
```

It applies to `2094b516`, and also after patches 1 to 9 of
[`../library-patches`](../library-patches), none of which touches these two
files.

With the patch, in a scratch copy: `cargo fmt --check`,
`cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`
(2451 passed, 62 ignored), `cargo test --all-features` (3594 passed, 91
ignored), `cargo +1.88.0 check --all-features`, the thumbv6m-none-eabi build with
`no_std,basic-charts`, and `gradient_values` with and without `color-support`
pass. With only the test change, `gradient_values` fails without
`color-support`.

### Trade-off

Builds **without** `color-support`, which includes the default features, change:

- At exact half-way pixels they now get the stop with the higher position.
- The two old rules also round differently. The old default compared the
  distance with `(a + b) / 2`, the patch compares `(distance - a) / (b - a)`
  with 0.5. For stop positions that `f32` cannot hold exactly, a distance one
  unit in the last place from the middle can now give the other stop. With stops
  at 0.01 and 0.05, the distance 0.03 is such a case.
- If all stops have the same position, a distance beyond it now gives the colour
  of the first stop, not of the last one. `LinearGradient::color_at` does the
  same.

Choosing the lower stop at half way in both builds would keep the default
pictures at those pixels, but then radial and linear gradients would differ, and
`color-support` builds would change instead. That variant was not tested.

### Draft changelog line

For the `Changelog:` entry in the commit message, when the patch lands:

```markdown
- **Radial gradient fills no longer depend on the `color-support` feature.** Exactly half way between two stops, `RadialGradient::color_at_distance`, and so a radial gradient rectangle, now returns the stop with the higher position in every build, as `LinearGradient::color_at` does. Without `color-support` (the default) it returned the lower one, so a few pixels of such a fill change. If all stops share one position, a greater distance now gives the first stop's colour.
```

## Documentation corrections

Found by the same study; none of them is part of the patch. Line numbers are
those of `2094b516`.

### `docs/ROBUSTNESS.md`

`SlidingWindowSeries` (`src/data/series.rs:533`), the module `data::streaming`
(`src/data/mod.rs:195-196`) and the trait `data::Interpolatable` with its
`TimestampedPoint` impl (`src/data/point.rs:199,220`) exist only with
`animations`.

Line 76 lists `data` as always built. Replace it with:

```markdown
| none (always built) | axes, scales, grid, legend, dashboard, layout, data (except `SlidingWindowSeries`, `data::streaming` and `data::Interpolatable`, see `animations`) | all |
```

Line 78 names only the pipeline's timing. Replace it with:

```markdown
| `animations` | animated charts, `SlidingWindowSeries`, the `data::streaming` module (including `StreamingDataPipeline`), `data::Interpolatable` | all |
```

Line 70 names types that do not exist. The exported ones are
`AnimatedStackedBarChart` and `AnimatedStackedLineChart`
(`src/chart/mod.rs:297-301`); they need no `animations`, only their
`AnimatedChart` impls do (`src/chart/stacked.rs:691,1143`):

```markdown
| `stacked-bars` / `stacked-lines` | `AnimatedStackedBarChart`, `AnimatedStackedLineChart` and their builders (`AnimatedChart` also needs `animations`) | all |
```

Line 74 names `ErrorSeries`. The type is `ErrorBarData`
(`src/chart/error_bar.rs:140`):

```markdown
| `error-bars` | `ErrorBarRenderer`, `ErrorBarData` | all |
```

### `docs/STACK_AND_DRAW_CALLS.md`, lines 650-654

The last sentence says a thumbv6m build of another backend needs a separate
`no_std` gate. The gate is there: `src/lib.rs:407` makes the crate `no_std`
whenever `std` is off (and outside tests), and `check.sh` builds and runs all
five backends on thumbv6m without the `no_std` feature. Replace lines 650-654
with:

```markdown
- **The `no_std` feature forces the floating-point backend (#713, #715).**
  `no_std` enables `floating-point`, which wins by precedence. Another backend
  is built for thumb with `--no-default-features` and without `no_std`; the
  crate is `no_std` whenever `std` is off.
```

### `README.md`

Neither place says that data streaming and `data::Interpolatable` need
`animations` (`src/data/series.rs:533`, `src/data/mod.rs:195-196`,
`src/data/point.rs:199,220`). With
`default-features = false` the example under "Real-time Data Streaming" (from
line 675), which imports `SlidingWindowSeries`, therefore needs that feature.

Line 582:

```toml
    "animations",             # Real-time animations, data streaming (SlidingWindowSeries, data::streaming) and data::Interpolatable
```

In the table at lines 616-621, replace the word `` `animations` `` in the
Rendering row (line 620) with:

```markdown
`animations` (animated charts; also `SlidingWindowSeries`, `data::streaming` and `data::Interpolatable`)
```

Line 616 is correct as it is: `std` implies `animations`.
