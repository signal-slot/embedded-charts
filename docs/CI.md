# CI

Since 2026-12-28 the CI runs on self-hosted machines, not on GitHub's own
runners. connected lends an orion VM for each job and starts a just-in-time
runner in it. Each job asks for its run's own label
(`connected-run-${{ github.run_id }}`), so a machine started for a run takes
only that run's job.

There are two workflows. Each is one job, so each run boots one machine and
reuses one build directory (`target/`) for all its checks.

| Workflow | When | Script |
|---|---|---|
| `gate.yml` | every pull request to `main`, every push to `main`, by hand | `scripts/ci/gate.sh` |
| `nightly.yml` | daily at 02:00 UTC; the weekly set on Mondays or by hand (input `weekly`) | `scripts/ci/nightly.sh` |

`release.yml` (on a `v*` tag) is unchanged.

## How the scripts report

- Every check runs, also after one failed.
- Each check prints `PASS` or `FAIL` with its time, in its own log group, and
  names the workflow and job it replaced (for example `clippy (ci.yml clippy)`).
- The summary at the end lists every check. The job fails if any check failed.
- Checks that GitHub ran only when certain paths changed still run only then.
  The gate compares the change with its base: on a pull request, the base's tip
  that the head was merged into. A push to `main` runs them all, because its
  runs do not cover every push: a running gate on `main` is never cancelled,
  and only the newest waiting push waits behind it. A change to `scripts/ci/`
  or to the two workflows runs them all.
- Reports and logs go to `target/ci-reports/`. The gate keeps them when it
  fails; the nightly always keeps them, with `target/feature-sweep/`.

## What the gate runs

fmt, the sweep coverage check and the camera check self-test, the changelog
fragments (path-limited), clippy, the tests on stable, the public API listings,
the no-std target builds, the math backend checks, the no-allocator link for
four targets, the board examples, the Xtensa build, the stack usage check, the
benches build, the feature pairs (host and thumbv6m), the no-alloc check, the
rustdoc and target sweeps, the hardware crates, the MSRV sweep, the robustness
tests in six variants, and then, path-limited: the stack
usage of data paths and other charts, the hardware crates' builds and
`run.sh` checks, the M5Stack boot and pixel checks in QEMU, the FRDM firmware
checks (`hardware/qemu-frdm-firmware/`: the emulator, ELF and real-ELF checks
and their self-tests), the FRDM shield pixel check
(`hardware/qemu-frdm-shield-pixels/`, with its self-test) and the cycle counter
check (`hardware/cycle-counter-patch/check.sh`) in QEMU, the security audit and
cargo deny,
the newest and the minimal dependency versions.

The feature sweep and the whole test suite on 1.88.0 run in the nightly, not
in the gate: on the first runs on a VM they took 46 and 19 of the gate's 145
minutes, and the machines are what every pull request waits for. The gate
still builds on 1.88.0 (the MSRV sweep) and checks the feature pairs.

The release checks that `release.yml` runs only after a tag is pushed run in
the gate too, path-limited: the tests of the release notes script (also on a
change to `docs/CHANGELOG.md`) and of the changelog entries script, and the
package check (on a change to the manifest, the lock file, the README, a licence,
the changelog, the migration guide or its script; not for `src/`). The test of
the doc links script runs the same way. The package check refuses uncommitted
changes, also in a local run.

## What the nightly runs

Daily: the feature sweep, the tests on 1.88.0, the 17 feature combinations,
the examples, the math backends on no-std
targets and on the host, the tests on beta, the documentation, the tests on
i686, the no-allocator guard scripts and extra targets, the `tests/no-std-run`
scenarios on QEMU mps2-an385 compared with the host (all five math backends),
the camera tool crates, the self-test of the M5Stack boot check
(`hardware/m5stack-boot-check-selftest.sh`: the check must fail on faults planted
in the firmware, booted in QEMU), the security audit, cargo deny, the supply chain and licence reports, and
coverage (`lcov.info`, no upload).

Weekly: the backend combinations, the no-std QEMU checks, the minimal and newest
dependency versions, the beta compiler, and the benchmarks (full, memory,
test timing, memory use, compile time). Also weekly: the release checks above
(release notes, changelog entries, doc links and package check).

### Disk use

All checks of a run share one disk, and until 2026-12-31 the nightly filled it:
nothing was removed, and each feature combination left 5 to 10 GiB of test
programs that no later check uses. Now the nightly:

- writes no debug information and no incremental data. A backtrace in a failed
  test still names the functions, without files and lines; the panic message
  keeps its file and line.
- removes this crate's builds after each check that makes test programs or
  examples (`cargo clean -p embedded-charts`), and keeps the dependencies.
- removes the target directory of a check that has its own (the sweep, i686,
  coverage, the guard, scenario, camera and weekly crates), but not the reports
  in `target/ci-reports` and `target/feature-sweep`.

A check added to `nightly.sh` should do the same. The compile time check cleans
between its builds, so it uses `target/compile-time`; it keeps debug information
and incremental data, because it measures an ordinary dev build. A local run
removes these builds from your checkout too.

## Run them locally

`bash scripts/ci/gate.sh` runs the gate on a Linux machine with rustup. It
installs missing toolchains, targets and packages (packages with `sudo`).
