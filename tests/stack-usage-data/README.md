# stack-usage-data

Measures, without a board, how much stack the library's non-drawing paths
need: the data pipeline in `src/data/` (ring buffer, sliding windows,
streaming, aggregation and downsampling, bounds), `src/animation.rs` and
`src/interaction.rs` (hit testing, zoom/pan). It applies the board-run lesson
(stack use too large for 24 KiB MCUs) to the rest of the library.
It is a sibling of `tests/stack-usage-charts` with the same method, copied
rather than shared, so the numbers compare with that crate's tables.

```sh
scripts/stack_usage_data.sh              # build, run, print the table
scripts/stack_usage_data.sh --max 8192   # also fail if a scenario needs > 8192 B
scripts/stack_usage_data.sh --frames 15  # also list the 15 largest stack frames
```

QEMU discovery (`$QEMU_SYSTEM_ARM`, `PATH`, or `.deb`s unpacked into
`$STACK_USAGE_DEPS_DIR`/`$CONNECTED_DEPS_DIR`/`target/stack-usage-deps`) and
the `--frames` tooling are the same as for `scripts/stack_usage_charts.sh`.
The script installs the `thumbv8m.main-none-eabi` target with rustup if it
is missing. It exits non-zero if the firmware does not finish, a scenario
reports `ok=false`, the number of scenarios is not the expected 34, or (with
`--max`) a scenario exceeds the limit.

To build by hand: `cargo build --release --target thumbv8m.main-none-eabi`
inside this directory. The crate has no `.cargo/config.toml`; `build.rs`
passes cortex-m-rt's `-Tlink.x`.

## Scenarios

Each scenario is an `#[inline(never)]` function that builds its data on its
own stack, runs the path once and folds the results into an FNV-1a checksum
(`check`), so LTO cannot drop the work; inputs go through
`core::hint::black_box`. Output per scenario:
`<name> ok=<bool> stack=<bytes> check=<hex>`. `ok` is the scenario's own
check of the results (lengths, bounds, counts); the script fails on
`ok=false`. Peak stack includes the data built on the stack.

Capacities: unless a row says otherwise, series, windows and buffers use
N = 256, the capacity the library uses and documents for `StaticDataSeries`
(`data_points!`, the `Interpolatable` impl for series) and the largest it
names. The ring buffer, the sliding windows, `streambuffer` and `streamsource`
get 384 points (1.5 x N), so they wrap. Aggregation takes a full 256-point
series to 66 points (`target_points = 64` plus the two preserved endpoints;
`aggmedianlarge`: to 3), `lttb` and `uniform` take it to 64. All of these
write into a caller-owned `StaticDataSeries<Point2D, 256>` (the output
capacity is the const parameter of `aggregate_into::<N>`,
`downsample_lttb_into::<N>`, `downsample_uniform_into::<N>`).

| Scenario | Path |
|---|---|
| `ringpush` | `RingBuffer<Point2D, 256>` (`PointRingBuffer`): 384 `push_point` (wraps, tracks bounds), `iter_chronological`, `bounds`, `moving_average(16)`, `rate_of_change` |
| `ringdownsample` | The same ring, then `downsample_into(4)` into a caller-owned `heapless::Vec<Point2D, 256>` |
| `slidingwindow` | `SlidingWindowSeries<Point2D, 256>` (`src/data/series.rs`): 384 `push`, `iter_chronological`, `DataSeries::get` |
| `slidingseriesiter` | The same window read through `DataSeries::iter`, which collects it into a `heapless::Vec<Point2D, 256>` |
| `streambuffer` | `UnifiedStreamingBuffer<256>` with `memory_threshold = 101.0` (the default, 100.0, lets the window wrap too): 384 `push_with_timestamp` (a push extends the cached bounds and rescans the window only when they are not known to be exact or when the overwritten point lay on a bound), `data`, `bounds` |
| `streamsource` | `StreamingDataSource<256>` with the default config: 384 `update` (the full buffer overwrites its oldest point), one rejected NaN point, `data` |
| `pipeline` | `StreamingDataPipeline<Point2D, 256>`: two `StreamingDataSource<256>` of 64 points each, built in the pipeline with `add_source_with`, the pipeline and the source slot reset in place (`reset_with_config`) and fed through `source_mut`, 4 `update`, `current_data`. The pipeline holds up to 8 sources inline |
| `aggmean` … `aggmin` | `aggregate_into::<256>` (in-place output) with each `AggregationStrategy` (`Mean`, `Median`, `MinMax`, `First`, `Last`, `Max`, `Min`), `target_points = 64`. All seven share one scenario function (the strategy is a runtime argument, as in an application) |
| `aggmedianlarge` | `aggregate_into::<256>` with `Median`, `target_points = 1`: the output is the first point, the median of one group of the 254 points between, and the last point. Same scenario function as the seven rows above |
| `downsampleiter` | The same ring as `ringpush`, `downsample_iter(4)`: every 4th point (64), consumed without a buffer |
| `lttb` | `downsample_lttb_into::<256>` (in-place output), `max_points = 64` |
| `uniform` | `downsample_uniform_into::<256>` (in-place output), `max_points = 64` |
| `bounds256` | `calculate_bounds` over 256 points, `StaticDataSeries::bounds`, `calculate_multi_series_bounds` over two halves, `merge`, `with_padding(10.0)`, `nice_bounds`, `expand_to_include`, `contains` |
| `animvec` | `ChartAnimator<heapless::Vec<f32, 256>>::value_at` (clones both states, returns by value) |
| `animvecinto` | The same animator's in-place `value_into` |
| `animseries` | `ChartAnimator<StaticDataSeries<Point2D, 256>>::value_at` |
| `animseriesinto` | The same animator's in-place `value_into` |
| `animkeyframes` | `ChartAnimator` of `f32`, `i32` and `IntPoint` at 5 progress values; `MultiStateAnimator<Point2D, 8>` with 8 keyframes, `value_at` and `value_into` at 21 progress values |
| `animstream` | `StreamingAnimator<Point2D>` (fixed 100-point window): 150 `push_data`, `set_interpolation_progress`, `update_with_delta`, `current_data`; `TimeBasedProgress` (one-shot: `progress_from_time` with a `ManualTimeProvider`, then `is_complete`; looping: `progress_from_elapsed`) |
| `hittest256` | `find_nearest_point` over a 256-point `StaticDataSeries`, 8 queries at full view and 8 after a 4x `zoom` (`DataViewport::new` from the series bounds) |
| `zoompan` | `DataViewport`: `with_zoom_limits`, `zoom`, `zoom_at_screen`, `pan`, `pan_screen`, 16 `data_to_screen`/`screen_to_data`/`contains`, a zoom clamped at the limit, `reset` |
| `streamnew16` | `StreamingDataSource<16>::new` (N = 16: the 256 pipeline is 18352 B by size alone), result through `black_box` |
| `pipelineadd16` | `StreamingDataPipeline<Point2D, 16>::add_source`: one 8-point `StreamingDataSource<16>` moved in by value; the peak includes building it. The points are read back through `source_mut` and folded into the check (an earlier version read only `current_data()`, which is empty, so LLVM dropped the pipeline) |
| `pipelineaddwith16` | the in-place twin: `add_source_with` builds the source inside the pipeline, `source_mut` feeds and reads it |
| `sortbyx256` | `StaticDataSeries<IntPoint, 256>::sort_by_x`, 256 points in descending X (the merge-sort path) |
| `multiaddseries` | `MultiSeries<Point2D, 4, 256>::push_series`, three series of 64, 65 and 66 points filled in place |
| `multistateseries` | `MultiStateAnimator<StaticDataSeries<Point2D, 256>, 3>::value_at` between series keyframes (clones both states, returns by value) |
| `multistateseriesinto` | The same keyframes as `multistateseries`, through `MultiStateAnimator::value_into` into a caller-owned series (same check) |

The internal `ManagedSlidingWindow` (`src/memory.rs`) is private to the crate;
`streambuffer`, `streamsource` and `animstream` measure it through the public
types that hold it. Its direct rows (`managedwindow`, `managedclear`) and the
rows of the removed memory pools (`pool`, `poolmanager`) are gone; their last
numbers are in docs/STACK_DATA_PATHS.md.

The rows from `streamnew16` on are the per-candidate scenarios of the
stack-outlier audit: they give the step-3 cuts a measured 'before' number,
except `pipelineadd16` (its old scenario let LLVM drop the pipeline, so its
Baseline figure is not a valid 'before') and the in-place twins
`pipelineaddwith16` and `multistateseriesinto`, which have none. The other
candidates already have a row:
`ChartAnimator::value_at` / `value_into` on `StaticDataSeries<Point2D, 256>`
(`animseries`, `animseriesinto`), `aggregate_into` / `downsample_lttb_into` /
`downsample_uniform_into` (`aggmean`…`aggmin`, `lttb`, `uniform`),
`RingBuffer::downsample_into` (`ringdownsample`) and
`SlidingWindowSeries::iter` through `DataSeries` (`slidingseriesiter`).
`MultiStateAnimator<Point2D, 8>::value_at` is in `animkeyframes`, but a
`Point2D` state is tiny, so `multistateseries` is the row that shows the
whole-series clones.

The firmware also prints a `sizes` line with `size_of` of the main types
(`series256` = `StaticDataSeries<Point2D, 256>`, `ring256`,
`slidingwindow256`, `streambuffer256`, `streamsource256`,
`pipeline256` = `StreamingDataPipeline<Point2D, 256>`, `streamanimator` =
`StreamingAnimator<Point2D>`, `vecanimator256` =
`ChartAnimator<heapless::Vec<f32, 256>>`, `seriesanimator256` =
`ChartAnimator<StaticDataSeries<Point2D, 256>>`, `keyframes8` =
`MultiStateAnimator<Point2D, 8>`, `viewport` = `DataViewport`,
and the candidates'
`streamsource16`, `pipeline16`, `intseries256`, `multiseries4x256`,
`multistateseries3`, `chartanimatorf32`); the script prints it as a separate
`size_of` table under the stack table (target sizes differ from the host's).

The config structs are set up as `Default::default()` plus field
assignments rather than struct literals, so the crate keeps building when
they become `#[non_exhaustive]`.

## Method

As in `tests/stack-usage-charts/README.md`: standalone `no_std` crate (own
`[workspace]`, own `Cargo.lock`, built with `--locked`), embedded-charts by
path with `default-features = false` and features `no_std` (the default
micromath math backend), `animations` (needed by `src/data/streaming.rs`,
`SlidingWindowSeries` and `src/animation.rs`) and `interaction`; no global
allocator. Built for `thumbv8m.main-none-eabi` with the board's profile
(release, `opt-level = "s"`, LTO, `codegen-units = 1`, `panic = "abort"`),
run on QEMU `mps2-an505` (Cortex-M33). The free stack is painted with
`0xA5A5A5A5` before each scenario and scanned afterwards; SysTick is off.
Painting measures the stack the run used, not a static bound.

RAM in `memory.x` is 256 KiB (the chart harness has 64 KiB) so that a path
far above the board's 24 KiB is measured instead of crashing: `pipeline`, with
its eight `StreamingDataSource<256>` slots inline, needed 33400 B in the
Baseline below. No scenario is above 24 KiB now; `pipeline` is still the
largest, at 18536 B (rustc 1.101.0, QEMU 8.2.2).

All scenarios run from one image. They do not share a scenario function
except the eight aggregation rows, so adding a scenario should not move the
others; if it ever does, split the image with a cargo feature as
`tests/stack-usage-charts` does with `parts`.

## Baseline

This section is a historical record, not the current figures: it was measured
on the commit that added this crate, and some rows were added later (see the
note under the table). Several scenarios have since been changed to in-place
calls (the `Path` column above describes what they call now). Current numbers
are in [docs/STACK_DATA_PATHS.md](../../docs/STACK_DATA_PATHS.md).

Measured on the commit that adds this crate (main at `c20ee8d`), rustc
1.100.1, heapless 0.9.4, QEMU 8.2.2:

| Scenario | Peak stack (bytes) | Check (FNV-1a) |
|---|---:|---|
| ringpush | 2256 | 55dd57b4 |
| ringdownsample | 6328 | 804a62db |
| slidingwindow | 6304 | c3855fb7 |
| slidingseriesiter | 8328 | 5d334d42 |
| streambuffer | 6416 | 4261ebc7 |
| streamsource | 6440 | 689d3cd7 |
| pipeline | 33400 | 56a42fa7 |
| aggmean | 6568 | 1a693a80 |
| aggmedian | 6568 | 9420d82b |
| aggminmax | 6568 | 87772324 |
| aggfirst | 6568 | d9e5f6b5 |
| agglast | 6568 | f78bcc00 |
| aggmax | 6568 | 87772324 |
| aggmin | 6568 | 48ec5996 |
| lttb | 6472 | dca0a463 |
| uniform | 6416 | 2668a1de |
| bounds256 | 2448 | d892db70 |
| animvec | 7308 | 57ee004e |
| animvecinto | 4228 | 57ee004e |
| animseries | 18888 | e94ef573 |
| animseriesinto | 8512 | e94ef573 |
| animkeyframes | 320 | 0568ed27 |
| animstream | 2600 | 57a22431 |
| hittest256 | 2464 | f1e84b3a |
| zoompan | 304 | be43bcfd |
| streamnew16 | 832 | 4b95f515 |
| pipelineadd16 | 792 | fb69b604 |
| sortbyx256 | 4732 | f036567f |
| multiaddseries | 12712 | ec005d15 |
| multistateseries | 21024 | 67090e30 |

`size_of`: `StaticDataSeries<Point2D, 256>` 2092, `RingBuffer<Point2D, 256>`
2120, `SlidingWindowSeries<Point2D, 256>` 3124,
`UnifiedStreamingBuffer<256>`
3184, `StreamingDataSource<256>` 3208, `StreamingDataPipeline<Point2D, 256>`
26944, `StreamingAnimator<Point2D>` 1232,
`ChartAnimator<heapless::Vec<f32, 256>>` 2060,
`ChartAnimator<StaticDataSeries<Point2D, 256>>` 4188,
`MultiStateAnimator<Point2D, 8>` 112, `DataViewport` 40,
`StreamingDataSource<16>` 328,
`StreamingDataPipeline<Point2D, 16>` 3904, `StaticDataSeries<IntPoint, 256>`
2092, `MultiSeries<Point2D, 4, 256>` 8372,
`MultiStateAnimator<StaticDataSeries<Point2D, 256>, 3>` 6300,
`ChartAnimator<f32>` 12.

Those sizes are part of the baseline. These types have changed size since
(measured on main at `11f471e`, rustc 1.101.0, `thumbv8m.main-none-eabi`);
the other types above still have the size listed:
`RingBuffer<Point2D, 256>` 2136, `SlidingWindowSeries<Point2D, 256>` 2096,
`UnifiedStreamingBuffer<256>` 2160, `StreamingDataSource<256>` 2184,
`StreamingDataPipeline<Point2D, 256>` 18352, `StreamingAnimator<Point2D>` 832,
`StreamingDataSource<16>` 264, `StreamingDataPipeline<Point2D, 16>` 2992.

The six candidate rows were added later (rustc 1.100.1, QEMU 8.2.2). Adding
them moved `streambuffer` from 6416 to 6432 and `streamsource` from 6440 to
6456 (LTO layout; the checks are unchanged).

`aggmax` and `aggminmax` have the same check: both strategies pick the point
with the largest Y in each group. `animvec`/`animvecinto` and
`animseries`/`animseriesinto` have the same check: `value_into` writes what
`value_at` returns.

The numbers are measurements, not the analysis: which of them are outliers
and where in the source they come from is for docs/STACK_DATA_PATHS.md.
