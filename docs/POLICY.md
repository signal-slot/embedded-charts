# Policy

This document defines the MSRV policy and the policy for dependencies that appear in the public API of `embedded-charts`. It complements [ROADMAP.md](../ROADMAP.md) and [CHANGELOG.md](CHANGELOG.md).

## MSRV policy

- The minimum supported Rust version (MSRV) is declared as `rust-version` in `Cargo.toml` (currently **1.88.0**).
- CI checks it with the `1.88.0` entry of the matrix in `.github/workflows/ci.yml`. The two must always be changed together.
- Before 1.0, the MSRV may be raised in a minor release. After 1.0, it may be raised only in a minor release, and only when the new toolchain has been stable for at least 6 months, or when a public dependency requires it (as heapless 0.9.4 did for 1.83 -> 1.88 in 0.4.0).
- The MSRV is never raised in a patch release.
- Every MSRV raise is listed under "Breaking changes" in [CHANGELOG.md](CHANGELOG.md).

## Public dependency policy

These dependencies appear in the public API:

- **heapless**: `heapless::Vec` and `heapless::String` appear in types such as `StaticDataSeries`.
- **embedded-graphics**: `PixelColor`, `DrawTarget`, `Point`, `Size`, `Rectangle` and others appear in signatures.

Both are re-exported at the crate root (`embedded_charts::heapless`, `embedded_charts::embedded_graphics`).

- A major (or semver-incompatible 0.x) upgrade of a public dependency is a breaking change of `embedded-charts`. It is released as a semver-breaking version and listed under "Breaking changes" in the changelog, naming the old and new versions.
- Compatible upgrades (same major, or same 0.x minor) are allowed in any release.
- Users must use a version of each dependency compatible with the one `embedded-charts` depends on, otherwise their types are distinct from ours. Prefer the re-exports (`embedded_charts::heapless`, `embedded_charts::embedded_graphics`), which always match.
- Raising the minimum version of a public dependency within its compatible range is allowed in a minor release.

## Private dependencies

Dependencies that do not appear in the public API (`micromath`, `libm`, `fixed`, `cordic`) may be upgraded in patch or minor releases, subject to the MSRV policy above.

## Feature flags

Removing or renaming a Cargo feature is a breaking change and is listed under "Breaking changes".
