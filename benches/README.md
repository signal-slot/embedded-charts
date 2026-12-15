# Performance Benchmarks

This directory contains comprehensive performance benchmarks for the embedded-charts library, measuring various aspects of performance critical for embedded systems.

## Benchmark Targets

All targets are declared in `Cargo.toml` with `harness = false`. Because of
`autobenches`, every file in `benches/` is also a bench target, so only add a file
here if it is intended to be one.

| Target | Measures | Subset |
|---|---|---|
| `simple_benchmarks` | Line/bar rendering, data series operations, cubic-spline interpolation (`smooth-curves`) | **Light (pull requests)** |
| `memory_benchmarks` | Chart and series memory footprint, allocation patterns, per-feature overhead; the feature matrix target | **Light (pull requests)**, memory matrix |
| `chart_benchmarks` | Line, curve, bar, pie, scatter and gauge rendering, OLED / e-paper / TFT display profiles, memory-constrained, ECG streaming and 3-chart dashboard scenarios (formerly `platform_benchmarks`), animation updates, coordinate transforms, `MultiSeries`, sliding windows (`animations`), interpolation types and input scaling (`smooth-curves`) | Full |
| `display_optimizations` | Display-specific optimisation paths | Full |
| `simple_display_bench` | Small display rendering smoke benchmark | Full |
| `platform_optimizations` | Platform optimisation paths | Full |
| `chart_types_draw` | One draw of gauge (default, 3 zones), scatter, stacked bars/lines, curve, heatmap, box plot, error bars, line with legend+axes+grid and a 2-panel dashboard into a 320x240 `Rgb565` call-counting target and frame buffer; needs `std`, `line`, `gauge`, `scatter`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars` (`cargo bench --all-features --bench chart_types_draw -- --quick`) | Full |
| `aa_smooth_draw` | One draw of an anti-aliased 32-point line, 5-slice pie, donut, 32 circle scatter markers and a 32-point smoothed line into an in-memory frame buffer, at 128x64 `BinaryColor` (`_bw`) and 320x240 `Rgb565` (`_565`); needs `std`, `line`, `pie`, `scatter`, `anti-aliasing` (`cargo bench --bench aa_smooth_draw --all-features`) | Full |

The former `platform_benchmarks` groups (`oled_display`, `epaper_display`, `tft_display`, `memory_constrained`, `streaming`, `dashboard`) keep their names inside `chart_benchmarks`, but criterion stores them under that target, so old baselines saved with `--save-baseline` against `platform_benchmarks` do not carry over.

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

Pull requests should run only the light subset (`simple_benchmarks`, plus
`memory_benchmarks` for the memory matrix). The full set runs on push to main, on
the schedule and on manual dispatch.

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

### Feature matrix (memory and simple benchmarks)
```bash
for set in "no_std,line,bar,minimal-memory" "no_std,basic-charts,integer-math" \
           "std,basic-charts,floating-point" "std,basic-charts,advanced-charts,animations"; do
  cargo bench --no-default-features --features "$set" --bench memory_benchmarks --no-run
  cargo bench --no-default-features --features "$set" --bench simple_benchmarks --no-run
done
```
Note that `chart_benchmarks` needs the `pie` feature, so it does not build with the
first (`line,bar`) set.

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

# Run with minimal features for embedded baseline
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
- **Throughput**: Elements processed per second
- **Time**: Average time per iteration
- **Variance**: Consistency of performance

### Baseline Comparisons
After the first run, subsequent runs will show:
- Performance changes vs previous run
- Statistical significance of changes
- Trend visualization over multiple runs

### Memory Profiling
Memory benchmarks provide:
- Static memory footprint
- Dynamic allocation patterns
- Peak memory usage
- Memory efficiency ratios

## Embedded System Considerations

When evaluating benchmarks for embedded deployment:

1. **Target Architecture**: Results on x86_64 may differ from ARM Cortex-M
2. **Memory Constraints**: Focus on memory benchmarks for constrained systems
3. **Real-time Requirements**: Check variance and worst-case performance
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
[`docs/BENCHMARK_TRACKING.md`](../docs/BENCHMARK_TRACKING.md). CI does not compare
against a baseline; use Criterion's `--save-baseline` / `--baseline` locally.

## Optimization Workflow

1. **Baseline**: Run benchmarks to establish baseline
2. **Profile**: Identify bottlenecks using benchmark results
3. **Optimize**: Make targeted improvements
4. **Verify**: Re-run benchmarks to confirm improvements
5. **Document**: Record optimization rationale and results