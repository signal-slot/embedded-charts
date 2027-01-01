# Stack use and code size of the non-drawing paths

## Purpose and background

[ROADMAP.md](../ROADMAP.md) (v0.5.0) and [hardware/README.md](../hardware/README.md)
record the lesson of the first board run: the stack use was too large for
24 KiB MCUs. [STACK_AND_DRAW_CALLS.md](STACK_AND_DRAW_CALLS.md) applied that
to the chart draw paths. This document applies it to the paths that do not
draw: the data pipeline in `src/data/` (ring buffer, series, sliding windows,
streaming, aggregation and downsampling, bounds), `src/animation.rs`,
`src/interaction.rs` and `src/memory.rs` with `src/memory/pool.rs`. It is the
"before" record and, after the cuts, the "after" record for the cut items of plan #522; each outlier has an id
(O1, O2, ...) that those items refer to.

**Nothing here was measured on a board.** All numbers come from QEMU
`mps2-an505` (Cortex-M33) and from the disassembly of the firmware. Board
numbers can be a few dozen bytes higher; they say nothing about time.

## Method and how to reproduce

The harness is the standalone crate `tests/stack-usage-data` (modelled on
`tests/stack-usage-charts`). Each scenario is an `#[inline(never)]` function
that builds its data on its own stack, runs one path and folds the output
into an FNV-1a checksum. The free stack is painted before the run and the
touched depth is read afterwards, so the peak **includes the data the
scenario builds on its stack**. Scenario definitions are in
[tests/stack-usage-data/README.md](../tests/stack-usage-data/README.md).
All containers use N = 256 (the capacity the library documents); the ring
buffer and windows get 384 points so they wrap.

Build: `thumbv8m.main-none-eabi`, release, opt-level `s`, LTO, floating-point
backend. Toolchain: rustc 1.100.1, `llvm-tools` component.

```sh
scripts/stack_usage_data.sh               # table of peak stack per scenario
scripts/stack_usage_data.sh --max 8192    # fail if a scenario needs more
scripts/stack_usage_data.sh --frames 40   # also list the largest stack frames
cargo test --test data_type_sizes         # host size_of pins
```

The static tables come from the firmware ELF
(`tests/stack-usage-data/target/thumbv8m.main-none-eabi/release/stack-usage-data`),
with `S=$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin`:

```sh
# code size per function (bytes)
$S/llvm-nm -S -C --radix=d $ELF | grep -E 'embedded_charts::(data|animation|interaction|memory)'
# stack frame per function: push + sub sp in the prologue, as --frames does
$S/llvm-objdump -d --no-show-raw-insn -C $ELF | awk ...   # the awk of scripts/stack_usage_data.sh
```

## Peak stack per scenario (dynamic)

"Before" is the run on the commit that published this document; "After" is one
run of the committed `scripts/stack_usage_data.sh` at commit `ee38669`
(rustc 1.100.1, QEMU 8.2.2), which printed 34 scenarios, all `ok`, except for
the `streambuffer`, `streamsource`, `pipeline`, `pipelineadd16` and
`pipelineaddwith16` rows, which are from a later run with the same compiler
(the streaming paths expand their bounds without a second NaN check). A run of
commit `ee38669` with rustc 1.101.0 gave the same checks and, except for
`sortbyx256` (3504 B), the same peaks. The check column is the output
fingerprint: a cut that keeps behaviour unchanged keeps the check and lowers the
stack.

Six checks differ from the "Before" run, each because the output was changed on
purpose by a `fix:` commit:

- `ringpush` (`55dd57b4` -> `60b4bea7`): `a4c7d24` (`moving_average` and
  `rate_of_change` use time order after a wrap), then `0a47dd8` (the bounds
  shrink when an extreme point is evicted).
- `streamsource` (`689d3cd7` -> `09883632`): `aebde0f`, explained below the
  table.
- `lttb` (`dca0a463` -> `eeb8de7f`): `a2c5bae` (sign error in the triangle area;
  a point is no longer selected twice).
- `uniform` (`2668a1de` -> `e24c0a62`): `3e921b3` (with `preserve_endpoints`,
  the default, the last point is kept).
- `bounds256` (`d892db70` -> `95b8d1db`): `95c9681` (`nice_bounds` rounds both
  ends outwards to a nice step).
- `zoompan` (`be43bcfd` -> `ba5bf6e5`): `8aa03d1` (`screen_to_data` returns a
  value that maps back to the same pixel).

| Scenario | Path | Before (B) | After (B) | Check |
|---|---|---:|---:|---|
| ringpush | `RingBuffer<Point2D,256>`: 384 push_point, iter_chronological, bounds, moving_average, rate_of_change | 2256 | 2400 | 60b4bea7 |
| ringdownsample | the same ring, `downsample_into(4)` filling `heapless::Vec<Point2D,256>` | 6328 | 4432 | 804a62db |
| slidingwindow | `SlidingWindowSeries<Point2D,256>`: 384 push, iter_chronological, get | 6304 | 2224 | c3855fb7 |
| slidingseriesiter | the same, read through `DataSeries::iter` | 8328 | 6304 | 5d334d42 |
| managedwindow | `ManagedSlidingWindow<Point2D,256>`: 384 push, iter, memory_stats | 6264 | 2176 | aef8f9ba |
| streambuffer | `UnifiedStreamingBuffer<256>`: 384 push_with_timestamp, data, bounds | 6432 | 2320 | 4261ebc7 |
| streamsource | `StreamingDataSource<256>`: 384 update, data | 6456 | 2352 | 09883632 |
| pipeline | `StreamingDataPipeline<Point2D,256>`: 2 sources x 64 points built in place (`add_source_with`, `reset_with_config`, `source_mut`), 4 update | 33416 | 18536 | 56a42fa7 |
| aggmean | `aggregate_into::<256>` Mean, 256 -> 64 | 6568 | 4416 | 1a693a80 |
| aggmedian | Median | 6568 | 4592 | 9420d82b |
| aggmedianlarge | Median, 256 -> 3 (one group of 254 points between the endpoints; new scenario, no before) | n/a | 4416 | 3f8c3949 |
| aggminmax | MinMax | 6568 | 4416 | 87772324 |
| aggfirst | First | 6568 | 4416 | d9e5f6b5 |
| agglast | Last | 6568 | 4416 | f78bcc00 |
| aggmax | Max | 6568 | 4416 | 87772324 |
| aggmin | Min | 6568 | 4416 | 48ec5996 |
| downsampleiter | the same ring, `downsample_iter(4)` consumed without a buffer (new scenario, no before) | n/a | 2384 | 804a62db |
| lttb | `downsample_lttb_into::<256>`, 256 -> 64 | 6472 | 4472 | eeb8de7f |
| uniform | `downsample_uniform_into::<256>`, 256 -> 64 | 6416 | 4376 | e24c0a62 |
| bounds256 | calculate_bounds, series/multi-series bounds, merge, with_padding, nice_bounds over 256 points | 2448 | 2448 | 95b8d1db |
| animvec | `ChartAnimator<heapless::Vec<f32,256>>::value_at` | 7308 | 5252 | 57ee004e |
| animvecinto | the same through `value_into` | 4228 | 4228 | 57ee004e |
| animseries | `ChartAnimator<StaticDataSeries<Point2D,256>>::value_at` | 18888 | 12664 | e94ef573 |
| animseriesinto | the same through `value_into` | 8512 | 8512 | e94ef573 |
| animkeyframes | ChartAnimator of f32/i32/IntPoint, `MultiStateAnimator<Point2D,8>` | 320 | 320 | 0568ed27 |
| animstream | `StreamingAnimator<Point2D>` (100-point window), 150 push_data | 2600 | 1000 | 57a22431 |
| hittest256 | `find_nearest_point` over 256 points, 16 queries | 2464 | 2544 | f1e84b3a |
| zoompan | `DataViewport` zoom, zoom_at_screen, pan, conversions, reset | 304 | 440 | ba5bf6e5 |
| pool | `MemoryPool<64,32>`: 33 allocate, 16 deallocate | 136 | 136 | 358e4a3d |
| poolmanager | `MemoryPoolManager<16,8,4,2>`: 12 allocate, 6 deallocate, stats | 720 | 720 | 68f2f44d |
| streamnew16 | `StreamingDataSource<16>::new` by value | 832 | 312 | 4b95f515 |
| pipelineadd16 | `StreamingDataPipeline<Point2D,16>::add_source`, one 8-point source by value, read back through `source_mut` | n/a (see below) | 3680 | 360bbaf5 |
| pipelineaddwith16 | the same through `add_source_with` (source built in place), fed and read back through `source_mut` | n/a | 3160 | 360bbaf5 |
| managedclear | `ManagedSlidingWindow<Point2D,256>::clear` on a full window | 6256 | 2160 | 9be17165 |
| sortbyx256 | `StaticDataSeries<IntPoint,256>::sort_by_x`, 256 descending points | 4732 | 3448 | f036567f |
| multiaddseries | `MultiSeries<Point2D,4,256>::push_series`, 3 series filled in place | 12712 | 8528 | ec005d15 |
| multistateseries | `MultiStateAnimator<StaticDataSeries<Point2D,256>,3>::value_at` | 21024 | 14804 | 67090e30 |
| multistateseriesinto | the same through `value_into` into a caller-owned series | n/a | 12732 | 67090e30 |

The rows `managedwindow`, `managedclear`, `pool` and `poolmanager`, their
`size_of` lines and their static-size lines are kept as the record of the last
run. The harness no longer has those scenarios (34 remain): the memory pools
were removed and `ManagedSlidingWindow` became private to the crate
([API_REVIEW.md](API_REVIEW.md), section 15). `streambuffer`, `streamsource`
and `animstream` still measure the window through its public users.

The `streamsource` check differs from the earlier `689d3cd7` because a full
default buffer now evicts its oldest point instead of refusing new ones (commit
`aebde0f`), so the scenario takes all 384 updates.

Some peaks are higher than in the previous "After" run, mostly because of later
changes to the library. The commits below were found by running the harness
before and after them (bytes added by each):

- `ringpush` 2256 -> 2400: `0a47dd8` +88, `b19d658` +64 (no rescan on each push
  into a full ring) and `73a7f9e` +40 (`moving_average` stays inside its
  window); other commits took some of it back.
- `ringdownsample` 4280 -> 4432 and `downsampleiter` 2232 -> 2384: `0a47dd8` +88
  and `b19d658` +64, the other changes adding up to nothing.
- `aggmedian` 4424 -> 4592: `f857f39` +176 (groups of up to 56 points are
  selected in a stack buffer), after `c2be35f` -8.
- `lttb` 4424 -> 4472: several small steps, none of 32 B or more (`a2c5bae` -8,
  `c246dff` +24, `bf78c87` +16, `c2be35f` +16).
- `hittest256` 2464 -> 2544: `66e12f5` +64 (a `DataViewport` window stays open
  where `f32` is coarse) and `f8db1b3` +16.
- `zoompan` 304 -> 440: `8aa03d1` +24, `66e12f5` +56 and `f8db1b3` +56 (zoom,
  pan and pixel mapping near the `f32` limit).

The other peaks that rose did so by 16 B or less; no reason is given for them
here.

For scale: a 24 KiB MCU has 24576 bytes of RAM in total. Before the cuts,
`pipeline` (33416) and `multistateseries` (21024) did not fit or left almost
nothing, and `animseries` (18888) and `multiaddseries` (12712) took most of it.
After: `pipeline` 18536 and `multistateseries` 14804 (12732 through `value_into`) fit but still take most of
the RAM; `animseries` is 12664.

**Reading the after column.** Apart from the four kept rows, every number is from the committed
`scripts/stack_usage_data.sh` and its harness: the scenarios call the in-place
APIs (`aggregate_into`, `downsample_lttb_into`, `downsample_uniform_into`,
`RingBuffer::downsample_into`, `MultiSeries::push_series`), and the
`animvecinto`/`animseriesinto` rows call `value_into`. `animvec`,
`animseries` and `multistateseries` still call the by-value `value_at` (the
cut made it fill one clone in place), so they show that path's after number;
`value_into` is the further step. The by-value `aggregate`/lttb/uniform
wrappers are not measured separately: they call the `_into` core and are
about 40 B deeper than the old code (6608/6512/6456 in an earlier run).
`pipelineadd16` has no valid before: the old scenario (792 B, later 680 B)
only read `current_data()`, which is empty, so LLVM dropped the pipeline and
the peak covered untouched stack. The scenario now feeds the source, calls
`update`, reads the source back through `source_mut` and folds the points into
the check, so the whole pipeline is live: 3680 B (by value) and 3160 B with
`add_source_with` (the 520 B difference is the source moved through the
caller's frame; the pipeline itself is 2992 B, pinned in
`tests/data_type_sizes.rs`). The 2992 B stays: it is 8 sources of 264 B
inline, sized by `max_sources`, and is the type's storage, not a temporary.
`multistateseries` read 16912 in an earlier harness and 14804 now with the
same check (adding the `value_into` scenario changed LLVM's inlining of the
shared keyframe builder); compare only numbers from one harness run.
`multistateseriesinto` (12732) is only 2.1 KiB lower because the animator
itself (6300 B) and the 2092 B output dominate.

### size_of on the target

Printed by the harness (`thumbv8m.main-none-eabi`); the host pin is
`tests/data_type_sizes.rs`.

| Type | Before (B) | After (B) |
|---|---:|---:|
| `StaticDataSeries<Point2D,256>` | 2092 | 2092 |
| `StaticDataSeries<IntPoint,256>` | 2092 | 2092 |
| `RingBuffer<Point2D,256>` | 2120 | 2120 |
| `SlidingWindowSeries<Point2D,256>` | 3124 | 2096 |
| `ManagedSlidingWindow<Point2D,256>` | 3100 | 2076 |
| `UnifiedStreamingBuffer<256>` | 3184 | 2160 |
| `StreamingDataSource<256>` | 3208 | 2184 |
| `StreamingDataSource<16>` | 328 | 264 |
| `StreamingDataPipeline<Point2D,256>` | 26944 | 18352 |
| `StreamingDataPipeline<Point2D,16>` | 3904 | 2992 |
| `StreamingAnimator<Point2D>` | 1232 | 832 |
| `ChartAnimator<heapless::Vec<f32,256>>` | 2060 | 2060 |
| `ChartAnimator<StaticDataSeries<Point2D,256>>` | 4188 | 4188 |
| `ChartAnimator<f32>` | 12 | 12 |
| `MultiStateAnimator<Point2D,8>` | 112 | 112 |
| `MultiStateAnimator<StaticDataSeries<Point2D,256>,3>` | 6300 | 6300 |
| `MultiSeries<Point2D,4,256>` | 8372 | 8372 |
| `DataViewport` | 40 | 40 |
| `MemoryPoolManager<16,8,4,2>` | 100 | 100 |

## Static sizes (per function)

Regenerated on the current tip (after every cut item of plan #522, including the in-place pipeline path) with `scripts/stack_usage_data.sh --frames 1000` for the frames and `llvm-nm -S -C --radix=d` on the same ELF for the code sizes (method above). Frame = pushed registers + `sub sp`; it does not include callees. LTO inlines most of the library into the scenario functions, so a library function appears in the first table only where it stayed a separate symbol (harness helpers `ramp_series` 2136 B / `ramp_vec` 1064 B only build the input series and are not listed).

### Library functions (frame, code size)

| Frame (B) | Code (B) | Function |
|---:|---:|---|
| 2136 | 218 | `MultiStateAnimator<StaticDataSeries<Point2D,256>,3>::add_keyframe` (takes the 2 KiB series by value, see O10) |
| 176 | 574 | `StaticDataSeries<IntPoint,256>::merge_in_place` (`sort_by_x`) |
| 152 | 136 | `MemoryPoolManager<16,8,4,2>::total_memory_usage` |
| 96 | 240 | `MemoryPoolManager<16,8,4,2>::all_stats` |
| 80 | 374 | `UnifiedStreamingBuffer<256>::push_with_timestamp` |
| 72 | 256 | `DataViewport::zoom` |
| 72 | 528 | `StreamingDataSource<16>::update` |
| 72 | 204 | `StreamingDataPipeline<Point2D,256>::add_source_with` |
| 64 | 418 | `DataViewport::data_to_screen` |
| 56 | 146 | `DataViewport::apply_window` |
| 56 | 124 | `StaticDataSeries<Point2D,256> as Interpolatable>::interpolate_into` |
| 48 | 120 | `heapless::Vec<f32,256> as Interpolatable>::interpolate_into` |
| 48 | 164 | `DataViewport::set_zoom_limits` |
| 48 | 220 | `DataViewport::screen_to_data` |
| 48 | 278 | `MultiStateAnimator<Point2D,8>::segment_at` |
| 48 | 272 | `MultiStateAnimator<StaticDataSeries<Point2D,256>,3>::segment_at` |
| 40 | 130 | `DataViewport::pan` |
| 40 | 364 | `RingBuffer<Point2D,256>::push_point` |
| 40 | 126 | `DataBounds<f32,f32>::with_padding` |
| 40 | 162 | `DataBounds<f32,f32>::nice_bounds` |
| 32 | 92 | `interaction::clamp_size` |
| 32 | 120 | `interaction::clamp_axis` |
| 32 | 78 | `Point2D as Interpolatable>::interpolate` |
| 32 | 544 | `DataBounds<f32,f32>::nice_bounds::nice_number` |
| 24 | 56 | `series::merge_sort_in_place::<IntPoint, i32, ..>` (`sort_by_x`) |
| 24 | 80 | `DataViewport::zoom_level` |
| 24 | 78 | `RingBuffer<Point2D,256>::rate_of_change` |
| 16 | 46 | `MemoryStats::utilization_percent` |
| 16 | 68 | `StaticDataSeries<Point2D,256>::copy_into::<256>` |
| 16 | 108 | `EasingFunction::apply` |
| 8 | 266 | `MemoryPoolManager<16,8,4,2>::allocate` |
| 8 | 148 | `ManagedSlidingWindow<Point2D,256>::push` |
| 8 | 62 | `StreamingDataSource<256>::update` |
| 0 | 58-60 | `MemoryPool<N,M>::fragmentation_percent` (4 instances) |
| 0 | 78 | `SlidingWindowSeries<Point2D,256>::push` |

Reading: the only library frame over 240 B is `add_keyframe` (2136 B: it takes a whole series by value, O10); no other separate library function has a frame over 240 B and none is over 3.2 KiB of code. The median sort (`quicksort`, `median3_rec`, `ipnsort`, `heapsort`, `insertion_sort_shift_left` over `f32`) is gone: `Median` no longer sorts, see Known issues. The sort of `sort_by_x` is now `merge_in_place` and `merge_sort_in_place` (176 B and 24 B frames, no scratch buffer). The stack cost is in the scenario functions below, where library code was inlined and the const-capacity data lives.

### Scenario functions (library code inlined; frame, code size)

| Frame (B) | Code (B) | Function |
|---:|---:|---|
| 18424 | 736 | `pipeline` |
| 12616 | 756 | `multistate_series` |
| 10544 | 492 | `multistate_series_into` |
| 10480 | 446 | `anim_series` |
| 8432 | 238 | `multi_add_series` |
| 6328 | 236 | `anim_series_into` |
| 6256 | 394 | `sliding_series_iter` |
| 4328 | 1748 | `aggregate` (all seven strategies, `Median` selection inlined) |
| 4328 | 1140 | `downsample_lttb` |
| 4280 | 518 | `downsample_uniform` |
| 4216 | 312 | `ring_downsample` |
| 4160 | 232 | `anim_vec` |
| 3568 | 778 | `pipeline_add16` |
| 3128 | 188 | `anim_vec_into` |
| 3048 | 684 | `pipeline_add_with16` |
| 2336 | 1480 | `bounds256` |
| 2280 | 828 | `hit_test` |
| 2240 | 422 | `stream_source` |
| 2208 | 402 | `stream_buffer` |
| 2192 | 552 | `ring_push` |
| 2176 | 368 | `sliding_window` |
| 2168 | 254 | `downsample_iter` |
| 2144 | 370 | `sort_by_x256` |
| 2128 | 260 | `managed_window` |
| 2112 | 248 | `managed_clear` |
| 920 | 722 | `anim_stream` |
| 440 | 776 | `pool_manager` |
| 304 | 182 | `stream_new16` |
| 232 | 1044 | `anim_keyframes` |
| 120 | 860 | `zoom_pan` |
| 96 | 364 | `pool` |

The scenario frame is within about 250 B of the measured peak for every scenario of 2 KiB and more (`pool_manager`, `anim_stream` and `anim_keyframes` are small and use callees), so the static table confirms the dynamic one. Every frame over 1 KiB has a row above in the outlier tables: `pipeline`, `pipeline_add16`, `pipeline_add_with16` (O2), `multistate_series*`, `anim_series*`, `anim_vec*` (O1), `multi_add_series` (O8), `sliding_series_iter` (O2b), `aggregate`/`downsample_*` (O3), `ring_downsample` (O6), `sort_by_x256` (O5), `add_keyframe` (O10); `bounds256`, `hit_test`, `stream_*`, `ring_push`, `sliding_window`, `managed_*` and `downsample_iter` are the 2 KiB input they hold plus under 250 B (see "Candidates with no measured cost"). The code column is the size of the library paths inlined into that scenario plus the harness code; `bounds256`, `aggregate` and `downsample_lttb` are the largest.

## Outliers

Ordered by measured bytes. "Extra" is the peak minus what the data itself
must occupy (the scenario's inputs and outputs counted once), or the
difference to the in-place variant of the same path. Locations are the
functions the audit named. The table describes the code before the cuts; some
functions in it (`merge_sort_recursive`) no longer exist.

| Id | Peak | Extra | Where | What |
|---|---:|---:|---|---|
| O2 | 33416 (`pipeline`) | ~6.4 KiB over the 26944 B pipeline | `src/data/streaming.rs`: `StreamingDataPipeline` holds up to 8 `StreamingDataSource<N>` inline; `add_source(source)` takes by value | The type alone is 26944 B at N = 256 (13x a point buffer, 3208 B per source); each by-value source (3208 B) is also on the caller's frame: 2 sources add ~6.4 KiB. Does not fit 24 KiB at all |
| O1 | 21024 (`multistateseries`), 18888 (`animseries`), 7308 (`animvec`) | 14.7 KiB (`MultiStateAnimator<..,3>`, 6300 B), 10.4 KiB (`animseries` vs `animseriesinto` 8512), 3.1 KiB (`animvec` vs 4228) | `src/animation.rs`: `ChartAnimator::value_at`, `MultiStateAnimator::value_at` | `value_at` clones both 2 KiB series (`from`/`to`) and returns the interpolated series by value. `value_into` already avoids two of the copies and halves the peak |
| O8 | 12712 (`multiaddseries`) | ~4.3 KiB over the 8372 B `MultiSeries<Point2D,4,256>` | `src/data/series.rs`: `MultiSeries::add_series(series)` | Each 2092 B series is built by the caller, passed by value (moved into the frame) and then moved into the container. Three adds put two extra copies live |
| O6 | 6328 (`ringdownsample`) | ~4.1 KiB over `ringpush` (2256) | `src/data/ring_buffer.rs`: `RingBuffer::downsample` | Returns a `heapless::Vec<Point2D,256>` (2 KiB) by value; the result plus the temporary build exceed the buffer's own 2120 B. A `downsample_into(&mut out)` would remove it |
| O3 | 6568 (aggregate), 6472 (lttb), 6416 (uniform) | ~2.4 KiB over input + output (2 x 2092) | `src/data/aggregation.rs`: `aggregate::<N>`, `downsample_lttb::<N>`, `downsample_uniform::<N>` | The output `StaticDataSeries<Point2D,N>` is built and returned by value; the same for all seven strategies. `aggregate` also keeps a per-group `f32` buffer and, for Median, the unstable sort (frame 240 B, 3.1 KiB code, not a stack outlier; since removed, see Known issues) |
| O5 | 4732 (`sortbyx256`) | ~2.6 KiB over the 2092 B series | `src/data/series.rs`: `StaticDataSeries::sort_by_x` (`merge_sort_recursive`) | Merge sort needs a full-capacity scratch `Vec`; the recursion itself is only 64 B per level |
| O2b | 8328 (`slidingseriesiter`) | 2.0 KiB over `slidingwindow` (6304) | `src/data/series.rs`: `DataSeries::iter` for `SlidingWindowSeries` | Collects the window into a `heapless::Vec<Point2D,N>` to give a slice iterator. The same code on `StaticDataSeries` is 528 B (`StaticDataSeriesIter<Point2D,64>`: the iterator owns its buffer) |
| O2c | `size_of` 3124 / 3100 | 12 B per point instead of 8 | `src/data/series.rs` `SlidingWindowSeries`, `src/memory.rs` `ManagedSlidingWindow` | `[Option<Point2D>; N]` storage: 3.1 KiB at N = 256 against 2.0 KiB for `StaticDataSeries`. This is the storage part of O2 (the by-value construction is `streamnew16`: 832 B peak for a 328 B source) |
| O9 | 2600 (`animstream`), `size_of` 1232 | 864 B (f32) to 1264 B (Point2D) fixed | `src/animation.rs`: `StreamingAnimator` | No const generic: the capacity is fixed inside the type. Not large by itself, but not tunable |
| O7 | 6256 (`managedclear`) | **none** | `src/memory.rs` `ManagedSlidingWindow::clear`, `src/data/series.rs` | The `[None; N]` temporaries show no cost: `managedclear` (6256) is 8 B under `managedwindow` (6264), so LLVM builds the array in place or elides the copy. No cut is justified by this measurement; the same applies to the `[None; N]` in `SlidingWindowSeries::new` which is only the storage already counted in O2c |
| O10 | 2136 (frame of `add_keyframe`) | one 2092 B series by value | `src/animation.rs`: `MultiStateAnimator::add_keyframe(state: T)` | The keyframe is passed by value, so a 256-point series is a 2 KiB frame during setup (not on the draw/update path; the keyframes themselves are the data) |

### Final status of every outlier

| Id | Status | Before -> after | Change (commit subject) |
|---|---|---|---|
| O1 | cut | `animseries` 18888 -> 12664, `animvec` 7308 -> 5260, `multistateseries` 21024 -> 14800, `multistateseriesinto` 12728 (check unchanged); the `animvec`, `multistateseries` and `multistateseriesinto` figures are from the run of that cut | `perf: value_at of ChartAnimator/MultiStateAnimator fills one clone in place`. Remaining: `value_at` still returns a whole series by value; removing that needs callers to use `value_into` (`animseriesinto` 8512, `animvecinto` 4228, `multistateseriesinto` 12728; the by-value `value_at` is kept for compatibility; 12728 is from the run of that cut) |
| O2 | cut (partly) | `pipeline` 33416 -> 18544 (20728 before the in-place `reset_with_config` path); `size_of` pipeline 26944 -> 18352, source 3208 -> 2184; `streamnew16` 832 -> 312; `streambuffer` 6432 -> 2328; `streamsource` 6456 -> 2360 (the `pipeline` and both stream figures are from the run of that cut) | `perf: build streaming sources in place with StreamingDataPipeline::add_source_with`, plus the `ManagedSlidingWindow`/streaming storage cut below. `pipelineadd16` (3680) and `pipelineaddwith16` (3160), figures from the run of that cut, have no valid before (see above). Still 18.1 KiB at N = 256: the pipeline itself is 18352 B inline; fitting 24 KiB comfortably needs a smaller N or boxed sources, a design change not made here. |
| O8 | cut | `multiaddseries` 12712 -> 8528 with `push_series` (check `ec005d15`) | `perf: in-place SlidingWindowSeries::clear and MultiSeries::push_series`. Reproduced by the committed harness |
| O6 | cut | `ringdownsample` 6328 -> 4280 (check `804a62db`; 4280 is from the run of that cut) | `perf: add RingBuffer::downsample_into and downsample_iter`. Reproduced by the committed harness |
| O3 | cut (API added) | `aggregate`/lttb/uniform 6568/6472/6416 -> 4656/4424/4376 with the `_into` variants (same checks at that cut; 4656 and 4424 are from the run of that cut) | `perf: add aggregate_into/downsample_lttb_into/downsample_uniform_into`. The by-value functions are kept as wrappers (not smaller). Reproduced by the committed harness |
| O5 | cut | `sortbyx256` 4732 -> 3448 (check `f036567f`) | `perf: sort series in place without a full-capacity scratch Vec (O5)`. Reproduced |
| O2b | stays (partly) | `slidingseriesiter` 8328 -> 6304 (the window cut of O2c; the iterator buffer itself is unchanged) | `DataSeries::iter` must return one iterator type for the trait, so the sliding window collects into a `heapless::Vec` (the ~4 KiB left above the window in `slidingseriesiter`); needs a trait API change, deferred to the v1.0 API review (#463/#464). `iter_chronological` (no copy) is the cheap path |
| O2c | cut | `ManagedSlidingWindow<Point2D,256>` `size_of` 3100 -> 2076; `SlidingWindowSeries<Point2D,256>` `size_of` 3124 -> 2096, `slidingwindow` 6304 -> 2224 | `perf: store ManagedSlidingWindow items without Option`, `perf: store SlidingWindowSeries points without Option` |
| O9 | stays | `animstream` 2600 -> 1008 (1008 is from the run of that cut), `size_of` 1232 -> 832 (an effect of the storage cut, not a change to `StreamingAnimator`) | The capacity is still fixed inside the type; making it a const generic is an API change for the v1.0 review (#463/#464) |
| O7 | stays | `managedclear` 6256 -> 2160, but measured as no excess before (8 B under `managedwindow`) | The `[None; N]` temporaries cost nothing; the drop is the storage change of O2c, not removal of the temporary. `SlidingWindowSeries::clear` was made an in-place fill with no measured change |
| O10 | stays | `add_keyframe` frame 2136 B; the setup path holds the series it is given, which is the data itself | By-value keyframes are part of the public API; a `&T`/in-place variant belongs to the v1.0 API review (#463/#464) |

O4 was not used (see the id note below).

**Known issues outside stack** (found by the stack work of plan #522, outside its scope; both fixed by plan #575):

- `UnifiedStreamingBuffer::update_bounds` rescanned the whole buffer
  (`calculate_bounds`) on every push when auto-scaling is on: O(N) per push.
  **Fixed** (plan #575): a push extends the cached bounds with the new point
  and, at first, rescanned only when the point it overwrote lay on a bound
  (ties included; a point with a NaN coordinate never does), or when the
  cached bounds were not exact (after `clear`, a config change, a push with
  auto-scale off, or a window with no valid point). Reported bounds are
  bit-equal to a fresh `calculate_bounds`
  (`tests/streaming_bounds_incremental.rs`). The exactness flag is a private
  field of `StreamingConfig`, in padding, so no `size_of` changed. Stack
  peak, same harness run, base vs fix: `streambuffer` 2328 -> 2328 (check
  4261ebc7 unchanged), `streamsource` 2360 -> 2360 (689d3cd7 unchanged).
  These stack figures and checks are from the run of that fix.

  With increasing x the evicted oldest point always lies on `min_x`, so that
  rule still read all N points on each push of a full buffer. The buffer now
  also records, in a second private flag, whether x of the NaN-free points
  never decreases in window order. In such a window a lost x bound is taken
  from the oldest NaN-free point. On increasing x with sine y (`sin(0.1 i)`,
  mean over 100 000 pushes into a full window) a push reads 12.66, 2.00 and
  3.01 points at N = 16, 64 and 256.

  Remaining cost: a push still reads all N points when the evicted point lay
  on a y bound (so constant y and steadily rising y do on every push), and
  when it lay on an x bound of a window not sorted by x. The two steps of the
  upkeep are kept out of line because the stack peak of a push depends on
  that. Stack peak, same harness run, base vs change: `streambuffer`
  2320 -> 2320 (check 4261ebc7 unchanged), `streamsource` 2352 -> 2352
  (09883632 unchanged), `pipeline` 18536 -> 18536 (56a42fa7 unchanged).

  `4c6b336` (the NaN check in `DataBounds::expand_to_include`) later added 16 B
  to these three peaks for a time, until the upkeep, which already skips NaN
  points, stopped repeating that check.
- `aggregate` with `Median` kept only the first 32 points of a group
  (`heapless::Vec<_, 32>` for the coordinates); larger groups silently dropped
  the rest. **Fixed**: `aggregate` now gives the exact median for any group
  size up to the series capacity. Today `median` (`aggregation.rs`) selects a
  group of up to 56 points in a stack buffer (since `f857f39`) and reads a
  larger group in place, by halving the range of values (`median_by_passes`).
  The first fix counted instead (a function `kth_smallest`, O(n^2) comparisons,
  no buffer; replaced in `c2be35f`). Stack, same harness run, base vs that first
  fix: `aggmedian` 4656 -> 4424 B (check `9420d82b` unchanged: the harness
  groups are 4 points); every `aggregate_into` scenario fell to 4424 B because
  they share the function. With a large group, the `aggmedianlarge` scenario
  (`Median` over one group of 254 points) also peaked at 4424 B (check
  `3f8c3949`). These figures are from the run of that fix; for the current
  peaks see the table. Regression test:
  `tests/aggregation_median_large_group.rs`.

Candidates with no measured cost:

- **O7** (see table): the `[None; N]` temporaries in `memory.rs` and
  `series.rs` are elided.
- **`stream_new16` / `pipeline_add16`**: a 16-point source is small
  (264 B; 312 B and 3680 B peaks, the latter being the whole 2992 B pipeline), so the by-value hop only matters at
  N = 256, where it is O2.
- **`bounds256` (2448), `hittest256` (2544), `zoompan` (440), `pool` (136),
  `poolmanager` (720), `animkeyframes` (320)**: no cut was made or tried for
  them. `bounds256` and `hittest256` are still the input series (2092 B) plus a
  few hundred bytes. `zoompan` holds little data (`DataViewport` is 40 B); it
  is 136 B deeper than before the fixes listed below the table, but small. The
  `pool` and `poolmanager` figures are from their last run.
- **`ringpush` (2400)**: 264 B over the size of the `RingBuffer` it holds
  (2136 B since `b19d658`; the `size_of` table below still shows the earlier
  2120 B). It was 136 B over before; the growth comes with the ring buffer
  changes listed below the table, and no cut was tried.

Id note: O4 was not used by the audit list handed to this item; it is left
unassigned so the ids of the audit stay stable. New outliers found from the
numbers are O2b, O2c and O9.

## Fixed capacities in src/data/ (audit, plan #575)

Which fixed capacities in `src/data/` can lose user data? Checked at commit
`a0b52ba2`; line numbers are for that commit. This is a reading of the source
with the greps below; no stack was re-measured for it.

**Result.** No container in `src/data/` drops points without telling the caller,
apart from the documented sliding windows that overwrite the oldest point. The
median of `Median` in `aggregate_group` uses a fixed stack array of
`MEDIAN_BUFFER` = 56 keys (`aggregation.rs:1185`), but it truncates nothing: a
group of more than 56 points does not go into the array, and `median_by_passes`
reads the whole group in place, so the median is exact for any group size. The
one silent truncation left is the 32-byte series label, as documented. The greps
`heapless::` with a literal capacity, `let _ = ..push` and `[x; K]` (the first
three below) give 10 hits; each has a row in the first table.

### Sites matched by the first three greps

| file:line | Container and capacity | Holds | Overflow behaviour | Verdict | Suggested fix |
|---|---|---|---|---|---|
| `src/data/ring_buffer.rs:421` | `let _ = data.push` in `RingBuffer::with_config`, capacity `N` | preallocation filler | cannot overflow: at most `N` iterations, and `default_value()` returns `None` | no truncation; dead code | optionally remove the `preallocate` loop |
| `src/data/ring_buffer.rs:885` | `let _ = out.push` in `RingBuffer::downsample_into`, `heapless::Vec<Point2D,N>` | downsampled ring points | cannot overflow: at most `len() <= N` points into a cleared `out` | no truncation | none |
| `src/data/series.rs:604` | `let _ = self.buffer.push` in `SlidingWindowSeries::push`, `heapless::Vec<T,N>` | sliding window points | cannot overflow: runs only when the window is not full | no truncation | none |
| `src/data/mod.rs:122` | `let _ = streaming_data.push` | doc example, window of 100 | `push` returns `()` | no truncation | optionally drop the `let _ =` |
| `src/data/aggregation.rs:1185` | `[0; MEDIAN_BUFFER]` in `median_in_buffer`, 56 `i32` keys (`:1159`) | order keys of one coordinate of a group | not reached: `median` (`:1166`) calls it only for at most 56 points, and `median_by_passes` (`:1246`) for more, with no buffer | no truncation, exact median for any group size | none |
| `src/data/aggregation.rs:1330`, `:1367` | `[_; MAX]` (1000), `[_; MEDIAN_BUFFER]` | test data | test only | no truncation | none |
| `src/data/ring_buffer.rs:963` | `[&[Point2D]; 2]`, parameter of `window_mean` | the two slices of a window, not points | cannot overflow: a window of a ring has two parts | no truncation | none |
| `src/data/ring_buffer.rs:1093` | `[Point2D; 40]` | test data | test only | no truncation | none |
| `src/data/ring_buffer.rs:1149` | `heapless::Vec<Point2D,3>` | test collect | test only | no truncation | none |

### Other fixed-capacity sites (found by the other greps and by reading)

| file:line | Container and capacity | Holds | Overflow behaviour | Verdict | Suggested fix |
|---|---|---|---|---|---|
| `src/data/series.rs:93-100`, `:111` | `heapless::String<32>` from `truncated_label` | `StaticDataSeries` label (also through `MultiSeries::push_series`) | silent: cut to at most 32 bytes on a character boundary | documented truncation | a fallible setter, if callers must know (API addition) |
| `src/data/series.rs:553` | `heapless::String<32>` | `SlidingWindowSeries` label | same as above | documented truncation | same as above |
| `src/data/series.rs:681`, `:682` | `let _ = vec.extend_from_slice` in `DataSeries::iter`, `heapless::Vec<T,N>` | the two halves of the window | cannot overflow: together at most `N` points | no truncation | none |
| `src/data/series.rs:544`, `:595` | `SlidingWindowSeries<T,N>` and its `push` | window points | overwrites the oldest point; `N == 0` stores nothing | by design (sliding window) | none |
| `src/data/series.rs:151`, `:156` | `StaticDataSeries<T,N>`: `push`, `extend` | points | error `BufferFull`; `extend` keeps what it added before the error | reported | none |
| `src/data/series.rs:425` | `Vec<_,SERIES>` | series of `MultiSeries` | `add_series`, `push_series`: error `BufferFull` | reported | none |
| `src/data/aggregation.rs:565`, `:624`, `:718`, `:775` | caller-chosen `N` of the output series: `aggregate_into`, `downsample_lttb_into`, `downsample_uniform_into`, `copy_into` | aggregated, downsampled or copied points | error `BufferFull`; the output keeps what was written before the error | reported | none |
| `src/data/ring_buffer.rs:455`, `:558` | `RingBuffer<T,N>`: `push`, `push_point` (both through `store`), `extend` | points | by `overflow_mode`: overwrites the oldest, or `Reject` (`push`: error `BufferFull`; `extend`: stops and returns the number stored). `N == 0`: a push errors and `extend` returns 0 | by design or reported | none |
| `src/data/streaming.rs:496` | `Vec<StreamingDataSource<N>,8>` | pipeline sources | `add_source`, `add_source_with`: error `BufferFull`, also when `max_sources > 8` | reported; the limit of 8 is documented on `max_sources` | none |
| `src/data/streaming.rs:968` | `Vec<ChartInstance,MAX_CHARTS>` | charts | `add_chart`: error `BufferFull` | reported | none |
| `src/data/streaming.rs:52`, `:143`, `:249` | `memory_threshold` (% of `N`), default 100.0 | streaming points | default: none refused, a full buffer overwrites its oldest point. A threshold from 0 to below 100.0 set by the user: error `BufferFull` once the fill is above it; the buffer stops at `floor(threshold / 100 * N) + 1` points (at most `N`) and keeps the oldest data | reported; a lower threshold is the user's choice | none |
| `src/data/streaming.rs:21`, `:138` | `StreamingConfig::buffer_capacity`, default 100 | nothing | stored, never read: the capacity of `UnifiedStreamingBuffer<N>` is `N` | no truncation by this value; documented as having no effect | remove or use it in a breaking release |
| `src/data/bounds.rs:424`, `streaming.rs:1368`, `series.rs:765`, `:772` | `Vec<_,8>`, `<_,10>`, `<_,3>`, `<_,3>` | test data | test only | no truncation | none |
| `.min(..)` at `aggregation.rs:602`, `:675`, `:677`, `:691`, `:693`, `:764`, `:766`, `series.rs:95`, `ring_buffer.rs:315`, `:846`, `:854` | clamps to a length (`series.rs:95`: the label capacity above; `ring_buffer.rs:846`: the window of `moving_average`) | indices, window sizes | no stored points are cut off | no truncation | none |

At `b097d6c` the limit was real: with the default of 80.0 and `N = 256`, a
`UnifiedStreamingBuffer` accepted 205 points and rejected the rest, so it never
evicted. The `streamsource` stack scenario pushes 384 points with the default
config, so it did not measure the eviction path then. `aebde0f` fixed this: a
default buffer now takes all 256 points and then overwrites its oldest one
(`tests/streaming_eviction.rs`), and `streamsource` expects all 384 updates to be
accepted and a full window, so it does run the eviction path. A threshold below
100.0 set by the user with `with_memory_threshold` or the `memory_threshold`
field still gives the `BufferFull` error; `StreamingDataSource` offers no way to
set one. The `streambuffer` scenario sets the threshold to 101 %, which evicts,
as the default now does. This paragraph is the record of that change.

### Hits that have no row

The greps for `heapless|push|..` and `.min(` also match lines that hold no
fixed capacity of their own:

- comments and doc comments, `use` lines, and test code (everything from the
  first `#[cfg(test)]` of a file) other than the test arrays and vectors above;
- types, `impl` blocks, functions and iterators whose capacity is the caller's
  own const generic (`N`, `M`, `SERIES`, `POINTS`, `MAX_CHARTS`), and `const fn`;
- `push` calls whose error goes to the caller (`?`, `map_err`, or as the result
  of the calling function), and calls of the `push` methods that the rows above
  or the paragraph below cover;
- `.min(..)` and `.take()` that act on values, not on a number of stored points:
  float or integer-key minimums (`aggregation.rs:960`, `:974`, `:1262`,
  `ring_buffer.rs:201`, `:203`, `bounds.rs:283`), exponent limits
  (`ring_buffer.rs:992`, `:996`) and `Option::take` (`ring_buffer.rs:596`,
  `:660`);
- the other named constants (`HARDWARE_FLOAT`, `MIN_RELIABLE_AREA`, the bit
  widths in `window_mean`), which are not capacities.

Capacities that `src/data/` takes from other files are outside this audit:
`ManagedSlidingWindow<Point2D,N>` (`src/memory.rs`, caller's `N`) holds the
streaming points, and the `StreamingAnimator` (`src/animation.rs`) inside
`StreamingDataPipeline` gets no data.

### Grep commands

Run from the repository root. The first three give the first table; the others,
with reading the files, give the second.

```sh
grep -rnE 'heapless::(Vec|String|Deque|FnvIndexMap|IndexMap)<[^>]*, *[0-9]+>' src/data/
grep -rnE 'let _ = .*\.push\(|\.push\(.*\)\.ok\(\)' src/data/
grep -rnE '; *[A-Za-z0-9_]+\]' src/data/
grep -rnE 'heapless|\.take\(|\.min\(|push|insert\(|extend|from_slice|collect|MAX_|const ' src/data/
grep -rnE '(Vec|String|Deque)(::)?<[^>]*, *([0-9]+|[A-Z_]{2,})>|; *[^];]+\]|\.take\([0-9]|\.truncate\(|push_str|extend_from_slice|write!' src/data/
grep -rnE '\.min\(|\.take\(' src/data/
grep -rnE 'const [A-Z0-9_]+: *(usize|u[0-9]+)|capacity|memory_threshold' src/data/
```

## What comes next

Plan #522 cuts the outliers one by one (animation, sliding window,
streaming, aggregation, ring `downsample`, series sort and misc); the before/after numbers are recorded above. Still open:
on-board runs once the boards are back, keeping or removing platform
optimizations by measurement (#462), and the v1.0.0 API review
(#463/#464).
