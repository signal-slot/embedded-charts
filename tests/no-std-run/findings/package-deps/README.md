# Package and dependency corrections, as patch files

A study linked and ran the crate as `cargo package` builds it and found that the
manifest allowed a version of `fixed` that does not compile. Other open work
holds `Cargo.toml`, `README.md` and `scripts/`, so the changes are stored here.

## The fault, and what is already fixed

`fixed` 1.8.0, 1.9.0 and 1.10.0 do not compile with Rust 1.100.1: E0061
(`carrying_add`) and E0599 (`hi_lo`) inside `fixed`. The `fixed-point` and
`cordic-math` builds fail; the other backends do not use the crate. Version
1.11.0 builds for `thumbv6m-none-eabi` with 1.88.0, 1.100.1 and nightly
1.103.0 (2026-12-26).

**The bound is already `"1.11"`** (commit `b68169e`), so no patch here changes
it, and `docs/CHANGELOG.md` already announces 1.11 instead of 1.8.

Affected: builds of this repository from before `b68169e` whose lock file holds
1.8 to 1.10. The published 0.4.0 allows `fixed = "1.0"`, so its users can hold
such a version too; `cargo update -p fixed` mends it.

It went unnoticed because `scripts/minimal_versions.sh` builds only with 1.88.0,
which compiles the old versions. That is still so without patch 1.

## The patches

| Patch | Change |
|---|---|
| `01-fixed-minimum.patch` | `scripts/minimal_versions.sh` takes the toolchain from `MINIMAL_VERSIONS_TOOLCHAIN` (default 1.88.0). `Cargo.toml` excludes `docs/changelog.d/`, a contributor guide that is packaged by mistake. The name is the planned one; the `fixed` line it was named for has landed. |
| `02-readme.patch` | Adds to the list of what does not hold for 0.4.0: the error types implement `Error` only with the `std` feature. |

`tests/no-std-run/guide-blocks/patches/README.md.patch` already says below the
installation block that the default features need `std` (with the link to
"Embedded System Usage") and puts `"no_std"` in the Feature Flags block, so
patch 2 leaves both out. Without that patch, patch 2 alone does not add them.

Apply from the repository root. The order does not matter:

```sh
git apply tests/no-std-run/findings/package-deps/01-fixed-minimum.patch
git apply tests/no-std-run/findings/package-deps/02-readme.patch
git apply tests/no-std-run/guide-blocks/patches/README.md.patch
```

After patch 1:

```sh
scripts/minimal_versions.sh
MINIMAL_VERSIONS_TOOLCHAIN=stable scripts/minimal_versions.sh
```

## Changelog

`fixed` is a public dependency, so the plan asked for this entry:

- **Higher minimum version of `fixed`: 1.11.** Versions 1.8 to 1.10 do not compile with current stable Rust.

Do **not** add it with patch 1: `[Unreleased]` in `docs/CHANGELOG.md` already
says this in "Higher minimum dependency versions". Patch 1 itself changes
nothing a user of the library sees and needs no entry.

## Check

```sh
bash tests/no-std-run/findings/package-deps/check.sh
```

It works on copies of `HEAD` under `$TMPDIR` (not `/tmp`) and runs the thumb
part of `minimal_versions.sh`. Because `HEAD` already has the new bound, the
failure before patch 1 is reproduced with the script's `--with fixed=1.8`. The
header of `check.sh` lists what it needs and its exit statuses. It does not run
the host or test parts of `minimal_versions.sh`. It expects patch 1 not to have
landed; delete this directory when both patches have.

## Open questions for the owner

- Should `tests/` be left out of the package? In the study the compressed size
  fell from 1,184,448 to 557,757 bytes.
- Should CI run `scripts/minimal_versions.sh` with stable as well? No workflow
  names the script.
