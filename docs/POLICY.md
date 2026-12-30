# Policy

This document defines the MSRV policy and the policy for dependencies that appear in the public API of `embedded-charts`. It complements [ROADMAP.md](https://github.com/signal-slot/embedded-charts/blob/main/ROADMAP.md) and [CHANGELOG.md](CHANGELOG.md).

## MSRV policy

- The minimum supported Rust version (MSRV) is declared as `rust-version` in `Cargo.toml` (currently **1.88.0**).
- CI checks it with the tests on 1.88.0 and the MSRV sweep (`scripts/msrv_sweep.sh`) of the gate, `scripts/ci/gate.sh`. These and `rust-version` must always be changed together.
- Before 1.0, the MSRV may be raised in a minor release. After 1.0, it may be raised only in a minor release, and only when the new toolchain has been stable for at least 6 months, or when a public dependency requires it (as heapless 0.9.4 did for 1.83 -> 1.88 in 0.4.0).
- The MSRV is never raised in a patch release.
- Every MSRV raise is a breaking change for the changelog (see [Breaking changes](#breaking-changes)).

## Public dependency policy

These dependencies appear in the public API:

- **heapless**: `heapless::Vec` and `heapless::String` appear in items such as the tick generators (`axes::LinearTickGenerator::generate_ticks`), `axes::traits::Tick::label` and the `animation::Interpolatable` impl for `heapless::Vec`.
- **embedded-graphics**: `PixelColor`, `DrawTarget`, `Point`, `Size`, `Rectangle` and others appear in signatures.
- **fixed** (only with the `fixed-point` or `cordic-math` feature enabled): `fixed::types::I16F16` appears in the methods of `math::FixedPointBackend` and `math::CordicBackend`, and is `math::Number` when `fixed-point` is the active backend.

heapless and embedded-graphics are re-exported at the crate root (`embedded_charts::heapless`, `embedded_charts::embedded_graphics`). fixed is not re-exported.

- A major (or semver-incompatible 0.x) upgrade of a public dependency is a breaking change of `embedded-charts`. It is released as a semver-breaking version and marked `Changelog (breaking):`, naming the old and new versions.
- Compatible upgrades (same major, or same 0.x minor) are allowed in any release.
- Users must use a version of each dependency compatible with the one `embedded-charts` depends on, otherwise their types are distinct from ours. For heapless and embedded-graphics, prefer the re-exports (`embedded_charts::heapless`, `embedded_charts::embedded_graphics`), which always match.
- Raising the minimum version of a public dependency within its compatible range is allowed in a minor release.

## Private dependencies

Dependencies that do not appear in the public API (`micromath`, `libm`, `cordic`) may be upgraded in patch or minor releases, subject to the MSRV policy above.

## Feature flags

- Removing or renaming a Cargo feature is a breaking change and is marked `Changelog (breaking):`.
- Enabling a feature may add names to the prelude. This is not a breaking change. If such a name clashes with another glob import, import the name you mean explicitly.
- Cargo unifies features, so one maths backend is active for the whole program. The order is `floating-point`, `libm-math`, `fixed-point`, `cordic-math`, `integer-math`.
- Numeric results and pixels may differ between backends, and with `std`.
- Libraries that use this crate should set `default-features = false`. They should not enable a backend, `std`, `no_std` or `alloc` unless they need it. This includes features that enable one of these: `anti-aliasing`, `smooth-curves` and `capture`.
- `alloc` needs a global allocator, and `std` needs a target with `std`.
- Known exception, under review for 1.0: `math::Number`, `Math::backend()`, `math::DefaultBackend` and `math::FallbackBackend` follow the active backend. A library should not rely on their concrete type, or on `FallbackBackend` being there.

## Public API policy

### Prelude

- `embedded_charts::prelude` holds what a typical chart user needs: chart types and builders, data series and points, the core chart traits, styles, common embedded-graphics types, and the error and result types.
- Specialised items (platform code, optimized renderers, optional-feature internals, rarely used helpers) are reached by their module path, not through the prelude.
- Adding a name to the prelude is a minor change. Removing one is a breaking change and is marked `Changelog (breaking):`.
- The prelude stays small because glob imports (`use embedded_charts::prelude::*`) collide with user names and with each other, and every added name can break a downstream crate.

### `#[non_exhaustive]`

- Public enums that may grow are `#[non_exhaustive]`: error enums, error kinds and configuration enums.
- Adding a variant to a `#[non_exhaustive]` enum is not a breaking change.
- Adding `#[non_exhaustive]` to an existing enum or struct is a breaking change, because downstream `match` and struct-literal code stops compiling. It is marked `Changelog (breaking):`.
- Public structs with public fields that may grow are `#[non_exhaustive]`, or have private fields and constructors or builders.

#### Convention for the v1.0.0 pass

- New public enums are `#[non_exhaustive]`.
- Config and output structs are `#[non_exhaustive]` and offer a constructor (`new`), a builder or `Default`, so downstream code can still create them. Fields stay readable and writable; only struct literals outside the crate are lost.
- Plain value types (points, colors) may stay exhaustive. Users build them with struct literals and their shape is not expected to change. Keep a type exhaustive on purpose, not by omission.
- Adding a field to a `#[non_exhaustive]` struct is not a breaking change, as for variants.
- Marking an existing type `#[non_exhaustive]` is breaking and needs a `Changelog (breaking):` entry in the commit message (see [Breaking changes](#breaking-changes)).
- Any change to the prelude also updates `tests/prelude_api.rs`.

### Breaking changes

These are breaking changes of the public API:

- Removing or renaming a public item (including a prelude name, see above).
- Changing a function or method signature, a trait bound, or a public field.
- Removing a trait impl.
- A behaviour change that callers depend on.

Every breaking change is listed under "Breaking changes" in [CHANGELOG.md](CHANGELOG.md). The change does not edit that file: it writes a [`Changelog (breaking):` entry](https://github.com/signal-slot/embedded-charts/blob/main/docs/CONTRIBUTING.md#changelog-entries) in its commit message, and the entry is moved into the changelog at release time.

### Releases

- Before 1.0, breaking changes are released in a minor release (`0.x.0`).
- From 1.0 on, breaking changes are released only in a major release.
- Patch releases never contain breaking changes.
