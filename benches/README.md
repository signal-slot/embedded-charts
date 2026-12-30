# Performance Benchmarks

Criterion benchmarks of the embedded-charts library.

All times are host times, and numbers from before the benchmarks were corrected (when several drew nothing or timed something other than their name said, and were then fixed, renamed or removed) cannot be compared with new ones.

## Benchmark Targets

All targets are declared in `Cargo.toml` with `harness = false`. Because of
`autobenches`, every file in `benches/` is also a bench target, so only add a file
here if it is intended to be one.

| Target | Measures | Subset |
|---|---|---|
| `simple_benchmarks` | Line/bar rendering, data series operations, cubic-spline interpolation (`smooth-curves`) | Full |
| `memory_benchmarks` | A table of type sizes, printed once and not timed; filling a `StaticDataSeries`, pushes into a full `SlidingWindowSeries` (`animations`) and mean aggregation; the feature matrix target | Full, memory matrix |
| `chart_benchmarks` | Line, curve, bar, pie, scatter (`scatter`) and gauge (`gauge`) rendering, OLED / e-paper / TFT display profiles, small line charts (`memory_constrained`), ECG streaming and 3-chart dashboard scenarios (formerly `platform_benchmarks`), one animation transition step, series push and refill, coordinate transforms, `MultiSeries`, sliding windows (`animations`), interpolation types and input scaling (`smooth-curves`) | Full |
| `display_optimizations` | Lines and filled rectangles through the OLED, TFT and e-paper renderers, and one line chart draw, each on a `MockDisplay`. The renderers draw plain `embedded-graphics` primitives straight through; no display is refreshed, and the time includes creating the `MockDisplay` | Full |
| `simple_display_bench` | 50 lines through the OLED renderer and 50 through the TFT renderer, on a `MockDisplay` | Full |
| `platform_optimizations` | The generic host fallback in `platform` (square root, sine, line, rectangle fill), with `std` square root and sine for reference; no target-specific code is measured | Full |
| `chart_types_draw` | One draw of gauge (`gauge_default` with its 3 default zones; `gauge_3_zones` adds 3 more, so it has 6), scatter, stacked bars/lines, curve, heatmap, box plot, error bars, line with legend+axes+grid and a 2-panel dashboard into a 320x240 `Rgb565` call-counting target and frame buffer; needs `std`, `line`, `gauge`, `scatter`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars` (`cargo bench --all-features --bench chart_types_draw -- --quick`) | Full |
| `aa_smooth_draw` | One draw of an anti-aliased 32-point line, 5-slice pie, donut, 32 circle scatter markers and a 32-point smoothed line into an in-memory frame buffer, at 128x64 `BinaryColor` (`_bw`) and 320x240 `Rgb565` (`_565`); needs `std`, `line`, `pie`, `scatter`, `anti-aliasing` (`cargo bench --bench aa_smooth_draw --all-features`) | Full |

The former `platform_benchmarks` groups (`oled_display`, `epaper_display`, `tft_display`, `memory_constrained`, `streaming`, `dashboard`) keep their names inside `chart_benchmarks`, but criterion stores them under that target, so old baselines saved with `--save-baseline` against `platform_benchmarks` do not carry over.

The bar benchmark in `chart_benchmarks` is the group `bar_chart_bar_count`, with
ids `5`, `10`, `20`, `50` and `100`: the number of bars, each 2 px wide and 1 px
apart in a 320 px wide viewport. Every size is checked to draw all its bars. The
group was formerly `bar_chart_rendering`; results saved under that name do not
carry over.

`aa_smooth_draw` scenarios are `aa_line`, `aa_pie`, `aa_donut`, `aa_scatter` and
`smooth_line`, each with the suffix `_bw` or `_565`. Host-only numbers (AMD Ryzen 9
9955HX, Linux, release profile, `--warm-up-time 1 --measurement-time 2`; not
representative of any MCU), Criterion's central estimate per draw:

| Scenario | `_bw` (128x64) | `_565` (320x240) |
|---|---|---|
| `aa_line` | 32.4 µs | 143.9 µs |
| `aa_pie` | 67.2 µs | 715.5 µs |
| `aa_donut` | 45.5 µs | 488.2 µs |
| `aa_scatter` | 19.5 µs | 18.2 µs |
| `smooth_line` | 12.1 µs | 12.6 µs |

Use them only to compare the same scenario before and after a change on one machine.

CI runs no benchmarks on pushes or pull requests. The full set and the memory
matrix run weekly and on manual dispatch. The gate
(`scripts/ci/gate.sh`, "benches build") only checks that they compile.

## Running Benchmarks

### Run All Benchmarks
```bash
cargo bench --all-features
```

### Run Specific Benchmark Suite
```bash
cargo bench --bench simple_benchmarks
cargo bench --bench memory_benchmarks
cargo bench --bench chart_benchmarks
```

### Run Specific Test Within a Suite
```bash
cargo bench --bench chart_benchmarks -- line_chart
cargo bench --bench simple_benchmarks --all-features -- cubic_spline
```

### Feature matrix (memory benchmarks)
```bash
for set in "no_std,line,bar,minimal-memory" "basic-charts,integer-math" \
           "std,basic-charts,floating-point" "std,basic-charts,advanced-charts,animations"; do
  cargo bench --no-default-features --features "$set" --bench memory_benchmarks --no-run
done
```
`simple_benchmarks` and `chart_benchmarks` require `std`, so they do not build with
the two sets that lack it (`no_std,line,bar,minimal-memory` and
`basic-charts,integer-math`). `no_std` and `std` both enable `floating-point`, which
takes precedence, so only the `basic-charts,integer-math` set, which names neither,
runs the integer maths backend.

### Generate HTML Reports
Criterion automatically generates detailed HTML reports in `target/criterion/`:
```bash
# After running benchmarks, open the report
open target/criterion/report/index.html
```

## Benchmark Configuration

### Feature Flags
Some benchmarks require specific features:
```bash
# Run with all features for comprehensive testing
cargo bench --all-features

# Without `std`: of the bench targets only memory_benchmarks is built (still for the host)
cargo bench --no-default-features --features "no_std,basic-charts"
```

### Custom Parameters
You can modify benchmark parameters in the source files:
- Data sizes in scaling benchmarks
- Number of iterations
- Viewport sizes
- Feature combinations

## Interpreting Results

### Performance Metrics
- **Time**: Criterion's estimate of the time per iteration, with a confidence interval
- **Throughput**: elements per second, reported only for `input_size_scaling` in
  `chart_benchmarks`
- **Outliers**: how many samples were far from the rest

### Baseline Comparisons
After the first run, subsequent runs will show:
- Performance changes vs previous run
- Statistical significance of changes

### Memory
`memory_benchmarks` prints a table of `size_of` values when it starts. These are
sizes of the types on the host (they differ on a 32-bit target and can vary with
the enabled features), not stack use, heap use or peak memory; no benchmark
measures those.

## Embedded System Considerations

When evaluating benchmarks for embedded deployment:

1. **Target Architecture**: Results on x86_64 may differ from ARM Cortex-M
2. **Memory Constraints**: Host type sizes are only a first hint; for stack use see
   [`docs/STACK_AND_DRAW_CALLS.md`](https://github.com/signal-slot/embedded-charts/blob/main/docs/STACK_AND_DRAW_CALLS.md) (drawing) and
   [`docs/STACK_DATA_PATHS.md`](https://github.com/signal-slot/embedded-charts/blob/main/docs/STACK_DATA_PATHS.md) (data, animation, interaction)
3. **Real-time Requirements**: Criterion does not report a worst case; measure on the target
   (see [`hardware/README.md`](https://github.com/signal-slot/embedded-charts/blob/main/hardware/README.md))
4. **Feature Selection**: Test with your specific feature combination

## Adding New Benchmarks

To add a new benchmark:

1. Create a new file in `benches/` or add to existing file
2. Use the Criterion macros:
   ```rust
   use criterion::{black_box, criterion_group, criterion_main, Criterion};
   
   fn bench_my_feature(c: &mut Criterion) {
       c.bench_function("my_feature", |b| {
           b.iter(|| {
               // Code to benchmark
           });
       });
   }
   
   criterion_group!(benches, bench_my_feature);
   criterion_main!(benches);
   ```
3. Add the benchmark to `Cargo.toml` if it's a new file
4. Document the benchmark purpose and parameters

## CI Integration

Which benchmarks CI runs, when, and which artifacts it uploads is described in
[`docs/BENCHMARK_TRACKING.md`](https://github.com/signal-slot/embedded-charts/blob/main/docs/BENCHMARK_TRACKING.md). CI does not compare
against a baseline; use Criterion's `--save-baseline` / `--baseline` locally.

## Optimization Workflow

1. **Baseline**: Run benchmarks to establish baseline
2. **Profile**: Identify bottlenecks using benchmark results
3. **Optimize**: Make targeted improvements
4. **Verify**: Re-run benchmarks to confirm improvements
5. **Document**: Record optimization rationale and results