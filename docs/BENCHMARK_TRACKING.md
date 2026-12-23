# Benchmark Tracking

How benchmarks are run in CI and locally. The bench targets and what they measure
are described in [`benches/README.md`](../benches/README.md).

## CI workflow

A single workflow, `.github/workflows/benchmarks.yml` ("Performance Benchmarks"),
runs on a weekly schedule (`0 3 * * 0`, Sunday 03:00 UTC) and on manual dispatch
(`workflow_dispatch`, input `compare_to`, default `main`; no job reads it, so no
comparison is done). It does not run on pushes or pull requests and posts no
comments. A newer run on the same ref cancels the older one.

That the benchmarks compile is checked separately: the "Benches build" job of
`.github/workflows/features.yml` runs `cargo check --benches --all-features` on
pushes and pull requests to `main` and `develop`, and on manual dispatch of that
workflow. It runs no benchmark.

| Job | What it runs |
|---|---|
| `memory-benchmarks` | `--bench memory_benchmarks` over 4 feature sets |
| `benchmark-full` | `cargo bench --all-features` (every bench target) |
| `test-timing` | release-mode `cargo test` timings (default, all features, minimal) |
| `memory-usage` | `cargo build --release --examples`, `cargo check --release` of three embedded feature sets, `cargo tree` for the minimal one |
| `compile-time` | `cargo build --timings` for default, minimal and all features |

### Artifacts

| Artifact | Job | Content |
|---|---|---|
| `benchmark-full-results` | `benchmark-full` | `target/criterion` |
| `memory-benchmark-<n>` (`<n>` is the matrix job index, 0 to 3) | `memory-benchmarks` (one per feature set) | `target/criterion` |
| `test-timing-results` | `test-timing` | `benchmark-results.md`, `test-timing.log` (full test output) |
| `memory-analysis` | `memory-usage` | `memory-report.md` |
| `compile-time-analysis` | `compile-time` | `compile-time-report.md`, `target/cargo-timings/cargo-timing-*.html` (of the all-features build only: `cargo clean` removes the earlier ones) |

Criterion artifacts are kept for 30 days; the others follow the repository's default retention. Download them from the run page in the
Actions tab.

## Bench targets

| Target | Subset |
|---|---|
| `simple_benchmarks` | Full |
| `memory_benchmarks` | Full, feature matrix |
| `chart_benchmarks` | Full |
| `display_optimizations` | Full |
| `simple_display_bench` | Full |
| `platform_optimizations` | Full |
| `chart_types_draw` | Full (declares `required-features` in `Cargo.toml`: `std`, `line`, `gauge`, `scatter`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars`; `--all-features` covers them) |
| `aa_smooth_draw` | Full (`required-features`: `std`, `line`, `pie`, `scatter`, `anti-aliasing`) |

`chart_benchmarks` requires `std`, `line`, `bar` and `pie` (`required-features` in `Cargo.toml`), so it is not part of the memory matrix; its scatter, gauge and interpolation cases are compiled in only with `scatter`, `gauge` and `smooth-curves`.

## Running locally

```bash
# Everything (what the full job runs)
cargo bench --all-features

# Line, bar, data series and spline cases only
cargo bench --all-features --bench simple_benchmarks

# One memory feature set
cargo bench --no-default-features --features "std,basic-charts,floating-point" --bench memory_benchmarks

# One bench target (e.g. the per-chart-type draw cost)
cargo bench --all-features --bench chart_types_draw

# Compile only
cargo bench --all-features --no-run
```

Options after the `--` separator go to Criterion instead of cargo. Append `-- --quick` to any command above that names a `--bench` target for a faster, less precise run (for example, to the `chart_types_draw` command).

To compare against a saved Criterion baseline, run the benchmark twice:

```bash
cargo bench --bench chart_benchmarks
```

Append `-- --save-baseline before` to the first run (before changing code) to save the results under the name `before`. After changing code, append `-- --baseline before` to the second run to compare against them.

Criterion HTML reports are written to `target/criterion/report/index.html`.

## Analysis tools

```bash
# Flamegraph (needs `cargo install flamegraph`; on Linux also `perf`)
cargo flamegraph --bench chart_benchmarks -- --bench

# Heap profile of an example that needs no window
cargo build --release --examples
valgrind --tool=massif target/release/examples/simple_line_chart
ms_print massif.out.*
```

The `oled_display`, `epaper_display`, `tft_display`, `streaming` and `dashboard` groups in
`chart_benchmarks` draw charts into an in-memory frame buffer on the host, at the size and colour
type the scenario names. No display driver, bus transfer or refresh is involved, and the times
do not predict those on a board. `cargo bench --target
thumbv7em-none-eabihf` cannot work: Criterion needs `std`, which that bare-metal
target does not have. For on-target numbers see `hardware/README.md`.

## Notes

- All times are host times, and numbers from before the benchmarks were corrected (when several drew nothing or timed something other than their name said) cannot be compared with new ones.
- No benchmark drives a real display: drawing benchmarks write to in-memory targets (a `MockDisplay` in `display_optimizations` and `simple_display_bench`).
- The `chart_benchmarks` group `bar_chart_rendering` is now `bar_chart_bar_count` (ids `5`, `10`, `20`, `50`, `100`); results saved under the old name do not carry over.
- Shared CI runners are noisy; treat single-run differences with caution.
- CI does not fail on regressions; there is no automated comparison.
