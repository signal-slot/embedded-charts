# Benchmark Tracking

How benchmarks are run in CI and locally. The bench targets and what they measure
are described in [`benches/README.md`](../benches/README.md).

## CI workflow

A single workflow, `.github/workflows/benchmarks.yml` ("Performance Benchmarks"),
runs on push to `main`, pull requests to `main`, a weekly schedule
(`0 3 * * 0`, Sunday 03:00 UTC) and manual dispatch (`workflow_dispatch`, input
`compare_to`, default `main`; it is currently informational only, no comparison
is done).

| Job | Pull request | Push to main, schedule, dispatch |
|---|---|---|
| `benchmark-light`: `cargo bench --all-features --bench simple_benchmarks`, plus the PR comment | yes | no |
| `memory-benchmarks`: `--bench memory_benchmarks` over 4 feature sets | yes | yes |
| `benchmark-full`: `cargo bench --all-features` (every bench target) | no | yes |
| `test-timing`: release-mode `cargo test` timings (default, all features, minimal) | no | yes |
| `memory-usage`: example builds, `cargo check` of embedded feature sets, `cargo tree` | no | yes |
| `compile-time`: `cargo build --timings` for default, minimal and all features | no | yes |

The PR comment is posted only for pull requests from the same repository that are
not opened by Dependabot (those get a read-only token).

### Artifacts

| Artifact | Job | Content |
|---|---|---|
| `benchmark-light-results` | `benchmark-light` | `target/criterion` |
| `benchmark-full-results` | `benchmark-full` | `target/criterion` |
| `memory-benchmark-<n>` | `memory-benchmarks` (one per feature set) | `target/criterion` |
| `test-timing-results` | `test-timing` | `benchmark-results.md` |
| `memory-analysis` | `memory-usage` | `memory-report.md` |
| `compile-time-analysis` | `compile-time` | `compile-time-report.md` and cargo timing HTML |

Criterion artifacts are kept for 30 days. Download them from the run page in the
Actions tab.

## Bench targets

| Target | Subset |
|---|---|
| `simple_benchmarks` | Light (pull requests) |
| `memory_benchmarks` | Light (pull requests), feature matrix |
| `chart_benchmarks` | Full |
| `platform_benchmarks` | Full |
| `v0_4_0_performance` | Full |
| `baseline_performance` | Full |
| `display_optimizations` | Full |
| `simple_display_bench` | Full |
| `platform_optimizations` | Full |
| `chart_types_draw` | Full (needs `std`, `line`, `gauge`, `scatter`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars`; `--all-features` covers them) |

`chart_benchmarks` compiles with any feature set, but its pie benchmarks need the `pie` feature (and the scatter and gauge ones need `scatter` and `gauge`), so it is not part of the memory matrix.

## Running locally

```bash
# Everything (what the full job runs)
cargo bench --all-features

# The light PR subset
cargo bench --all-features --bench simple_benchmarks

# One memory feature set
cargo bench --no-default-features --features "no_std,basic-charts,integer-math" --bench memory_benchmarks

# Compile only
cargo bench --all-features --no-run
```

Compare against a saved Criterion baseline:

```bash
cargo bench --bench chart_benchmarks -- --save-baseline before
# ...change code...
cargo bench --bench chart_benchmarks -- --baseline before
```

Criterion HTML reports are written to `target/criterion/report/index.html`.

## Analysis tools

```bash
# Flamegraph (needs `cargo install flamegraph`)
cargo flamegraph --bench chart_benchmarks -- --bench

# Memory profiling
cargo build --release --examples
valgrind --tool=massif target/release/examples/line_chart
ms_print massif.out.*

```

## Embedded targets

The benches cannot run on a bare-metal target such as `thumbv7em-none-eabihf`:
Criterion needs `std` and a host operating system. `platform_benchmarks` and
`platform_optimizations` measure the platform-specific code paths on the host. To
check that the library still builds for a target, use `cargo build --target
thumbv7em-none-eabihf --no-default-features --features "no_std,basic-charts"`; CI
does this in the `no-std-targets` job of `ci.yml`.

## Notes

- Mock displays are used to remove I/O variability.
- Shared CI runners are noisy; treat single-run differences with caution.
- CI does not fail on regressions; there is no automated comparison.
