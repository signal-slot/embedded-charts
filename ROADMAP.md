# embedded-charts Roadmap

This roadmap describes where embedded-charts is heading. It favors shipping what already exists and keeping the `no_std` promise over adding new features.

## Released

| Version | Date | Theme |
|---------|------|-------|
| v0.1.0 | 2025-06-02 | Chart types (line, bar, pie, scatter, gauge, stacked), axes, grids, legends, animations |
| v0.2.0 | 2025-06-15 | Smooth curve interpolation, test infrastructure |
| v0.3.0 | 2025-06-23 | Gradients, axis scales, dashboard layouts, data aggregation, streaming |
| v0.4.0 | 2026-12-13 | No allocator required on `no_std`, anti-aliasing, platform optimizations, heapless 0.9, MSRV 1.88 |

See [docs/CHANGELOG.md](docs/CHANGELOG.md) for details.

## Planned

`main` carries unreleased work since v0.4.0, with breaking changes, so under the [release policy](docs/POLICY.md#releases) the next release is not a patch release. Its version number is an owner decision.

### v0.4.x: Lower the maintenance cost

Done:
- The two benchmark workflows and the overlapping benches are merged. Pull requests run no benchmarks and only check that the benches compile; the benchmarks run in the weekly set of the nightly workflow, on Mondays or by hand ([CI](docs/CI.md)).
- GitHub Actions are updated (Node 20 deprecation) and the archived `actions/create-release` is replaced.
- Outdated planning documents under `docs/` are removed.
- The Dependabot configuration is fixed.

### v0.5.0: Proof on real hardware

- Add examples that run on real boards (for example STM32 or ESP32 with SSD1306 / ST7789).
- Measure flash and RAM usage on those boards and publish the numbers in the README.
- Extend anti-aliasing from line charts to bar, pie, and scatter charts. **Done** in 0.4.0 for pie charts and circular scatter markers; bars are axis-aligned and need none.
- Validate the platform and display-specific optimizations by measurement; remove the ones that show no benefit.
- Apply the board-run lesson (stack use too large for small MCUs, pie far slower; see `hardware/README.md`) on the host to the other chart types (gauge, scatter, stacked, curve, heatmap, box plot, error bars, legends, dashboard). Numbers are in `docs/STACK_AND_DRAW_CALLS.md`; stack use is measured with the QEMU harness `tests/stack-usage-charts`.

Status:
- Done (no device needed, unreleased): board examples under `examples/boards/` (STM32F4 + SSD1306, RP2040 + ST7789), which the CI gate builds ([CI](docs/CI.md)), link-time sizes in the README (`scripts/board_sizes.sh`, run at `98d5b42`), and the [policy document](docs/POLICY.md).
- Open (needs the boards and a person): running the examples; measuring and publishing runtime RAM, stack depth and frame timings; and filling in the tables of [hardware/MEASURING.md](hardware/MEASURING.md), which decide whether the platform/display optimizations stay. The board measurements in [hardware/README.md](hardware/README.md) are from version 0.4.0 and the `hardware/` firmware, not from these examples.
- Open: the board-run lesson. The other chart types are measured on the host and several use less stack and fewer draw calls, but the stacked bar and line scenarios still peak at about 36.6 KB and 36.8 KB of stack in QEMU (at `2b6b86e`), more than the 24 KiB of RAM on the MCXA153. Most of that comes from building the data set by value in the scenario ([measurements](docs/STACK_AND_DRAW_CALLS.md)).

### v0.6.0: Focused feature additions

- New chart types with clear embedded use cases: heatmap, box plot, error bars. **Implemented** (on main, unreleased) as the opt-in features `heatmap`, `box-plot` and `error-bars`.
- Minimal, input-device-independent interactivity: viewport zoom / pan and data point hit testing. **Implemented** (on main, unreleased) as the opt-in feature `interaction`.

### v1.0.0: API stability

- Review and narrow the public API (prelude, error types). The rules are in the [public API policy](docs/POLICY.md#public-api-policy). The review is [docs/API_REVIEW.md](docs/API_REVIEW.md).
  - Done: the review, the narrowed prelude pinned by `tests/prelude_api.rs`, the error enums marked `#[non_exhaustive]` with dead variants and types removed, and `data::streaming::ErrorRecovery` marked `#[non_exhaustive]`. The breaking changes are listed under Unreleased in the [changelog](docs/CHANGELOG.md).
  - Done (also): `GridSpacing`, `LinearGrid` and `GridOrientation` left the prelude (import them from `embedded_charts::grid`). The interaction names left the prelude, and the heatmap, box plot and error bar names stay. Each chart type has one public path, `embedded_charts::chart::<Name>`, and the per-type modules are private. `Math` is only at `embedded_charts::math::Math`. The crate docs in `src/lib.rs` are fixed.
  - Done (also): the `memory` module is no longer public (API review 15.5). `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage` and `memory::pool` are removed, `ManagedSlidingWindow` is internal, and `MemoryStats` stays at `data::streaming::MemoryStats`. This breaking change is listed in the changelog.
  - Done (also): the `fluent` module stays public and covered by semver, pinned by `tests/fluent_api.rs` (API review 15.4). Its builders and `fluent::quick` configure style only: the data, series and title inputs that `build()` discarded are removed, and the data goes to `draw`. This breaking change is listed in the changelog.
  - Open (owner): merging the `ChartError` variants that repeat `DataError` ones (D2/B7). The [API review](docs/API_REVIEW.md) (13.2) names two, `MemoryFull` and `InvalidData`; `RenderingError` and `InsufficientData` stay (10.2). The review has the merge wait for the robustness changes to the chart files.
  - Open: keeping or removing `src/platform` and the optimized renderers (D3), which follows the measurements under v0.5.0.
  - Open (owner): `ErrorRecovery` and `PipelineConfig`. The recommendation ([API review](docs/API_REVIEW.md) 15.3) is to keep both as they are for 1.0, with the recovery strategy stored and not acted on. The streaming stack work it waited for is finished ([stack of the data paths](docs/STACK_DATA_PATHS.md)), and keeping both needs no code change.
  - Open (owner): public enums that are still exhaustive, `GaugeType`, `AxisPosition` and `PointShape` among them. The [policy](docs/POLICY.md#non_exhaustive) wants configuration enums that may grow marked `#[non_exhaustive]`, and adding the attribute is a breaking change.
  - Open (owner): the [API review](docs/API_REVIEW.md) questions on the direction of `GaugeType::Semicircle` (13.2), `StreamingDataPipeline::current_data` (16) and the animation, streaming and gauge behaviour (17).
- Release 1.0.0 once the open items above are settled and the v0.5.0 measurements are done.
- Done: the MSRV policy and the policy for dependencies that appear in the public API (such as heapless) are written in [docs/POLICY.md](docs/POLICY.md).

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
*Last updated: December 31, 2026*
