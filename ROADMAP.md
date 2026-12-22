# embedded-charts Roadmap

This roadmap describes where embedded-charts is heading. It favors shipping what already exists and keeping the `no_std` promise over adding new features.

## Released

| Version | Date | Theme |
|---------|------|-------|
| v0.1.0 | 2025-06-02 | Chart types (line, bar, pie, scatter, gauge, stacked), axes, grids, legends, animations |
| v0.2.0 | 2025-06-15 | Smooth curve interpolation, test infrastructure |
| v0.3.0 | 2025-06-23 | Gradients, axis scales, dashboard layouts, data aggregation, streaming |

See [docs/CHANGELOG.md](docs/CHANGELOG.md) for details.

## Planned

### v0.4.0: Ship what is on `main`

`main` carries unreleased work since v0.3.0: anti-aliased line rendering, platform optimizations, heapless 0.9, and MSRV 1.88.

- Fix [#50](https://github.com/signal-slot/embedded-charts/issues/50): the crate must build on `no_std` targets without a global allocator.
  - Move `alloc` usage (custom grids, custom scale transforms, legend layout, optimized renderers) behind an optional `alloc` feature, or replace it with static storage.
- Add a CI job that links a minimal allocator-free binary for `thumbv6m-none-eabi`, so the regression cannot return.
- Clean up the feature flags.
  - The math backends are documented as mutually exclusive, yet the default feature set enables two of them.
  - Remove the unused `nb` dependency.
- Rewrite the changelog to match what is implemented, and document the breaking changes (heapless 0.9, MSRV 1.88).

### v0.4.x: Lower the maintenance cost

- Merge the two benchmark workflows and the overlapping benches; run only a light subset on pull requests.
- Update GitHub Actions (Node 20 deprecation) and replace the archived `actions/create-release`.
- Remove outdated planning documents under `docs/`.
- Fix the Dependabot configuration (assignee and labels that do not exist).

Status:
- Done: the overlapping benches are merged. `v0_4_0_performance`, `baseline_performance` and `platform_benchmarks` are removed; the platform display and streaming scenarios that draw real charts moved into `chart_benchmarks`, and the cases that only simulated work without calling the library were dropped.

### v0.5.0: Proof on real hardware

- Add examples that run on real boards (for example STM32 or ESP32 with SSD1306 / ST7789).
- Measure flash and RAM usage on those boards and publish the numbers in the README.
- Extend anti-aliasing from line charts to bar, pie, and scatter charts.
- Validate the platform and display-specific optimizations by measurement; remove the ones that show no benefit.
- Apply the board-run lesson (stack use too large for small MCUs, pie far slower; see `hardware/README.md`) on the host to the other chart types (gauge, scatter, stacked, curve, heatmap, box plot, error bars, legends, dashboard). Numbers are in `docs/STACK_AND_DRAW_CALLS.md`; stack use is measured with the QEMU harness `tests/stack-usage-charts`.

Status:
- Done (no device needed): board examples under `examples/boards/` (STM32F4 + SSD1306, RP2040 + ST7789), a CI job that builds them, link-time sizes in the README (`scripts/board_sizes.sh`), and the [policy document](docs/POLICY.md).
- Open: running the examples on boards, on-board runtime RAM, stack depth and frame timings, and keeping or removing platform/display optimizations based on measurement.

### v0.6.0: Focused feature additions

- New chart types with clear embedded use cases: heatmap, box plot, error bars. **Implemented** (on main, unreleased) as the opt-in features `heatmap`, `box-plot` and `error-bars`.
- Minimal, input-device-independent interactivity: viewport zoom / pan and data point hit testing. **Implemented** (on main, unreleased) as the opt-in feature `interaction`.

### v1.0.0: API stability

- Review and narrow the public API (prelude, error types). The rules are in the [public API policy](docs/POLICY.md#public-api-policy). The review is [docs/API_REVIEW.md](docs/API_REVIEW.md).
  - Done: the review, the narrowed prelude pinned by `tests/prelude_api.rs`, the error enums marked `#[non_exhaustive]` with dead variants and types removed, and `data::streaming::ErrorRecovery` marked `#[non_exhaustive]`. The breaking changes are listed under Unreleased in the [changelog](docs/CHANGELOG.md).
  - Done (also): `GridSpacing`, `LinearGrid` and `GridOrientation` left the prelude (import them from `embedded_charts::grid`). The interaction names left the prelude, and the heatmap, box plot and error bar names stay. Each chart type has one public path, `embedded_charts::chart::<Name>`, and the per-type modules are private. `Math` is only at `embedded_charts::math::Math`. The crate docs in `src/lib.rs` are fixed.
  - Done (also): the `memory` module is no longer public (API review 15.5). `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage` and `memory::pool` are removed, `ManagedSlidingWindow` is internal, and `MemoryStats` stays at `data::streaming::MemoryStats`. This breaking change is listed in the changelog.
  - Done (also): the `fluent` module stays public and covered by semver, pinned by `tests/fluent_api.rs` (API review 15.4). Its doc comments say what `build()` drops (data, series and title).
  - Open: merging `ChartError::RenderingError`, `InsufficientData`, `MemoryFull` and `InvalidData` (D2/B7). It waits for the robustness error paths still being added to the chart files.
  - Open: keeping or removing `src/platform` and the optimized renderers (D3), which follows the measurements under v0.5.0.
  - Open: `ErrorRecovery` and `PipelineConfig`. The recommendation ([API review](docs/API_REVIEW.md) 15.3) is to keep both as they are for 1.0, with the recovery strategy stored and not acted on. It is carried out after the streaming measurements (plan #522).
  - Open: the data, series and title that the `fluent` builders drop. The builders accept `data_from_tuples`, `title` and, for line charts, `series`, and the `fluent::quick` functions accept `data`, but `build()` drops them: `LineChart` and `BarChart` hold no data, and neither draws a title. Before 1.0, decide whether to make them work, remove them (a breaking change) or keep them documented as they are ([API review](docs/API_REVIEW.md) 15.4).
- Release 1.0.0 once the open items above are settled and the v0.5.0 measurements are done.
- Define the MSRV policy and the policy for dependencies that appear in the public API (such as heapless). The policy is written in [docs/POLICY.md](docs/POLICY.md).

## Out of scope

The following items appeared in earlier roadmaps and are no longer planned. They do not fit the size and purpose of this library.

- 3D visualization
- Cloud connectivity
- Machine learning integration
- Formal verification and safety certification

## Development Principles

1. **Embedded-first**: every feature must work efficiently on resource-constrained systems.
2. **No allocator required**: the core must build and run on `no_std` targets without a global allocator.
3. **Measured performance**: optimizations are kept only when measurements on embedded targets support them.
4. **Honest documentation**: the README, changelog, and roadmap describe what is implemented.
5. **Compatibility**: support a wide range of embedded platforms and displays.

## Contributing

Contributions are welcome. See [docs/CONTRIBUTING.md](docs/CONTRIBUTING.md) for guidelines.

## Versioning

This project follows [Semantic Versioning](https://semver.org/). While the version is below 1.0, minor releases may contain breaking changes.

---
*Last updated: December 22, 2026*
