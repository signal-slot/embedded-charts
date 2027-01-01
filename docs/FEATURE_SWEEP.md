# Feature sweep and check scripts

embedded-charts has many Cargo features (charts, rendering, memory, five math
backends) and the project's rule is that every combination builds without
warnings, that code and tests hold for every math backend, and that no feature
adds a use of `alloc`. The scripts in `scripts/` check this. Run them from
anywhere inside the repository; each one `cd`s to the repo root.

All scripts keep going after a failing check, print a summary at the end, and
exit non-zero if anything failed. What the summary holds differs: the sweeps list
each failing combination with its first error, `no_alloc_check.sh`,
`hardware_check.sh` and `backend_combos.sh` list every row with its result, and
`check_sweep_coverage.sh` lists features.

Run times below are approximate, measured on a 4-core machine with debug symbols
off (`CARGO_PROFILE_DEV_DEBUG=0`, as in the `Features` workflow); warm caches are
much faster. Take them as a rough guide: several were measured while other sweeps
were running on the same machine.

`feature_pairs.sh`, `backend_combos.sh`, `target_sweep.sh`, `msrv_sweep.sh` and
`no_alloc_check.sh` build in their own `target/<name>` directory unless
`CARGO_TARGET_DIR` is set. `feature_sweep.sh` builds in
`target/feature-sweep-build/`, or in `$CARGO_TARGET_DIR/feature-sweep-build/`
when that is set, because it runs `cargo clean`. The others do not:
`rustdoc_sweep.sh` uses your normal target directory, and `hardware_check.sh`
builds in each crate's own target directory.

Math backends: `floating-point`, `libm-math`, `fixed-point`, `cordic-math`,
`integer-math`. They may be enabled together; the winner by precedence is
floating-point > libm-math > fixed-point > cordic-math > integer-math.

| Script | Covers | Quick form | Time |
|---|---|---|---|
| `feature_sweep.sh` | features alone; chart x backend; host and thumb | `--quick` | ~141 min full, host and thumb together |
| `feature_pairs.sh` | pairs of chart features | `--quick` | ~32 min with `--all-backends` |
| `backend_combos.sh` | several backends enabled together; each non-float backend alone on the host | none | ~71 min |
| `target_sweep.sh` | chart x backend on thumbv7em and riscv32imac | `--quick` | ~1 min quick, ~4 min full |
| `msrv_sweep.sh` | `cargo +1.88.0 check` per feature set | `--quick` | ~2.5 min quick, ~28 min full |
| `no_alloc_check.sh` | no feature uses `alloc` | default is the shorter form, `--full` | ~2 min with `--full` |
| `hardware_check.sh` | two Cortex-M crates under `hardware/` and the FRDM image size; the ESP32 crate if the esp toolchain is installed | none | not measured |
| `rustdoc_sweep.sh` | `cargo doc` with `-D warnings`: default, all features, each chart feature alone | `--quick` | under 1 min; exit 0 ok, 1 failed, 2 bad argument |
| `check_sweep_coverage.sh` | every `Cargo.toml` feature is in the lists of `feature_sweep.sh` or the allowlist | none | about 1 s (builds nothing); exit 0 ok, 1 uncovered/stale/missing backend, 2 setup problem |

The gate (`scripts/ci/gate.sh`, see docs/CI.md) runs these on pull requests and
pushes to `main` and on manual dispatch, using `--quick`
where there is one (`no_alloc_check.sh` runs in its default form).
`backend_combos.sh` runs only weekly and on manual dispatch; the weekly run also
does `check_sweep_coverage.sh`.

## scripts/feature_sweep.sh

The main sweep. Always builds with `--no-default-features`.

- (a) each feature in the script's `single` list alone, plus `capture` (which
  pulls in std, so it is host-only). The math backends, `std`, `no_std`, `alloc`,
  `default` and the `*-charts` umbrellas other than `stacked-charts` are not in
  it;
- (b) each feature in the script's `chart` list (every chart feature, including
  `pie` and `stacked-charts`, but not `basic-charts` or `advanced-charts`) with
  each math backend alone, no `std`/`no_std`;
- (c) set (b) and the non-capture features of (a) for `thumbv6m-none-eabi` and
  `thumbv8m.main-none-eabi`.

Host sets run `cargo clippy --lib --tests ... -- -D warnings`, then
`cargo test --no-fail-fast`. Thumb sets run
`cargo clippy --lib --target T ... -- -D warnings` (no `--all-targets`:
benches and examples need std).

```sh
scripts/feature_sweep.sh                 # host and thumb, with tests
scripts/feature_sweep.sh --host          # host combinations only
scripts/feature_sweep.sh --thumb         # thumb combinations only
scripts/feature_sweep.sh --no-test       # skip cargo test
scripts/feature_sweep.sh --quick         # one backend per chart feature (for CI)
scripts/feature_sweep.sh --host --quick --no-test
```

`-k` (keep going) is accepted and is the default. Logs go to
`target/feature-sweep/`.

The script builds in its own directory, `target/feature-sweep-build/`, and runs
`cargo clean -p embedded-charts` there after each host combination. If you set
`CARGO_TARGET_DIR`, it uses the subdirectory `feature-sweep-build/` of it, so
that the clean never removes what you built yourself.

Needs: `rustup target add thumbv6m-none-eabi thumbv8m.main-none-eabi` (the
script warns if one is missing), clippy, and for the host tests the SDL2
development package (`libsdl2-dev`). Time: the full run, host and thumb
together, about 141 min on 4 cores. `--quick` took about 35 min from a cold
build.

A failure means that feature set does not build cleanly (a missing cfg gate, an
import used only under one feature, a test needing a backend it does not gate
on). The table's first error line says which.

## scripts/feature_pairs.sh

Runs `cargo clippy --lib --tests --no-default-features --features A,B,BACKEND
-- -D warnings` for every unordered pair of distinct chart features. The list of
13 chart features is hard-coded in the script and has no `*-charts` umbrella.

```sh
scripts/feature_pairs.sh [--backend NAME] [--all-backends] [--target TRIPLE] [--quick]
```

- `--backend NAME`: `floating-point` (default), `libm-math`, `fixed-point`,
  `integer-math` or `cordic-math`
- `--all-backends`: loop over all five
- `--target TRIPLE`: `cargo clippy --lib --target TRIPLE` instead (no
  `--tests`); the target is installed with rustup if missing
- `--quick`: only pairs that include `line` or `bar` (for CI)

Uses `target/feature-pairs` as the target dir unless `CARGO_TARGET_DIR` is set.
In the default directory it runs `cargo clean -p embedded-charts` after each
combination; a directory you set is not cleaned and grows with every combination
(24 GB after about 210 of the 390).
Time: about 32 min with `--all-backends`. A failure means two features
interfere (for example an item defined or imported twice, or gated on only one
of them).

## scripts/backend_combos.sh

Takes no flags. For every pair of math backends and for all five together it
runs `cargo test --no-fail-fast --no-default-features --features
std,<charts>,<backends>` and `cargo clippy --lib --target thumbv6m-none-eabi
--no-default-features --features <charts>,<backends> -- -D warnings`.

`std` enables `floating-point`, so in each of those `cargo test` sets
`floating-point` is the active backend, whichever backends are listed.
Precedence among the other four in combination is only checked by the thumbv6m
clippy run, which compiles the library and runs no tests.

So that tests also run with the other backends active, it then runs, for each of
`libm-math`, `fixed-point`, `integer-math` and `cordic-math` alone, without
`std`: `cargo test --no-fail-fast --no-default-features --features
basic-charts,scatter,animations,<backend>`.

```sh
scripts/backend_combos.sh
KEEP_ARTIFACTS=1 scripts/backend_combos.sh   # keep test artifacts between sets
```

Env: `CARGO_TARGET_DIR` (default `target/backend-combos`), `KEEP_ARTIFACTS=1`.
Without `KEEP_ARTIFACTS=1` the script deletes `$CARGO_TARGET_DIR/debug` after
each test run. It does so in its default directory, or when that `debug/` did
not exist when the script started. A `debug/` that already exists in a
`CARGO_TARGET_DIR` you set is kept, and grows by the test binaries of every set
(many GB). Needs `thumbv6m-none-eabi` (the script tries `rustup target add`) and
`libsdl2-dev`. Time: about 71 min on 4 cores. A failure means a combination of
backends does not build or pass its tests, e.g. code gated on a backend without
excluding the stronger one, or a test that fails when several backends are
enabled.

## scripts/target_sweep.sh

Runs `cargo clippy --lib --target T --no-default-features --features <set>
-- -D warnings` on `thumbv7em-none-eabihf` and `riscv32imac-unknown-none-elf`
for every chart feature alone and with each backend alone. Chart features are
read from the "Chart type features" block of `Cargo.toml` (without the
`*-charts` umbrellas); the five backends are listed in the script, which exits 2
if `Cargo.toml` lacks one.

```sh
scripts/target_sweep.sh            # full
scripts/target_sweep.sh --quick    # chart features alone, no backends
TARGETS="thumbv7em-none-eabihf" scripts/target_sweep.sh
```

Env: `TARGETS` (space-separated list), `CARGO_TARGET_DIR` (default
`target/target-sweep`). Missing targets are installed with `rustup target add`.
Time: about 4 min, `--quick` about 1 min. A failure means a feature set breaks on that
architecture (often a `std` or float assumption).

## scripts/msrv_sweep.sh

Runs `cargo +1.88.0 check --lib --tests --no-default-features` for each chart
feature alone and with each backend alone. The full run also runs
`cargo +1.88.0 check --lib --tests` once with `--all-features` and once with the
default features. The chart list is hard-coded in the script.

```sh
scripts/msrv_sweep.sh            # full
scripts/msrv_sweep.sh --quick    # chart features alone only
```

Env: `CARGO_TARGET_DIR` (default `target/msrv-sweep`). Installs the 1.88.0
toolchain (minimal profile) with rustup if missing. Time: `--quick` about
2.5 min, full about 28 min on 4 cores. A failure means code uses a language or
library feature newer than the MSRV.

## scripts/no_alloc_check.sh

Checks that no chart, rendering or memory feature uses the `alloc` crate. It
builds a scratch copy of the `thumbv6m-none-eabi` sysroot with `liballoc`
removed and runs `cargo check --lib --target thumbv6m-none-eabi
--no-default-features` against it.

```sh
scripts/no_alloc_check.sh          # each feature with floating-point and integer-math,
                                   # plus all non-std features together
scripts/no_alloc_check.sh --full   # every feature with every math backend
```

A self-test asserts that `alloc,line` fails, proving the check detects alloc.
Env: a preset `CARGO_TARGET_DIR` (for example under `$TMPDIR`) is used as is;
otherwise the script uses `target/no-alloc-check`.
The script adds the `thumbv6m-none-eabi` target with `rustup target add`.
Time: `--full` about 2 min; the default form runs fewer checks. A failure means a feature references
`alloc` (`extern crate alloc`, `Vec`, `Box`, `String`, `format!`). Fix it by
removing the use of alloc; do not add it.

## scripts/hardware_check.sh

Runs `cargo build --release --locked` and `cargo clippy --locked -- -D warnings`
in `hardware/frdm-mcxa153` (default features and `shield`) and
`hardware/qemu-an505`. It also runs `cargo build --release --locked` (no clippy)
in the ESP32 crate `hardware/m5stack-core-basic` if `rustup toolchain list` shows
an `esp` toolchain (install it with espup, see
[hardware/README.md](../hardware/README.md)). Without it the script prints a
`SKIP:` line above the summary table, which is not a failure. The other crates
under `hardware/` have no rows of their own. It takes no flags.

```sh
scripts/hardware_check.sh
```

After each `frdm-mcxa153` build that passes, a `size` row gives the flash size of
the linked ELF (text + data). This is a link-time figure, not an on-board
measurement.

- Default image: from rustc 1.100 on, FAIL above 28672 bytes (28 KiB). With an
  older compiler, or one whose version cannot be read, the row is SKIP.
- `shield` image: the size is only printed (INFO); it has no limit.
- The size tool is the first found of `rust-size`, the toolchain's `llvm-size`,
  `llvm-size` and `arm-none-eabi-size`. If there is none, the script tries
  `rustup component add llvm-tools`. If there is still none, the row is SKIP, or
  FAIL when the `CI` environment variable is set.
- A size that cannot be measured (no ELF, or the size tool fails on it) is FAIL.

For the Cortex-M crates it needs the target named in each crate's
`.cargo/config.toml` (installed with rustup if missing). A failure means a board
crate no longer builds against the library, a Cortex-M crate has new clippy
warnings, or a size row failed.

## scripts/rustdoc_sweep.sh

Runs `cargo doc --no-deps --lib` with `RUSTDOCFLAGS='-D warnings'` for the
default features, for `--all-features` and for each chart feature alone
(`--no-default-features --features <name>`; the chart list is hard-coded in
the script). It catches broken intra-doc links
to items that only exist under another feature, such as a module doc that
links a chart which is compiled out.

```sh
scripts/rustdoc_sweep.sh           # default, all, and every chart feature alone
scripts/rustdoc_sweep.sh --quick   # default, all, line, pie, heatmap, stacked-bars
```

Exit 0: all sets documented cleanly; 1: at least one set failed; 2: unknown
argument (usage is printed). It uses the default `target/` directory. The summary table prints only
the first `error`/`warning` line of each failing set; re-run that set by hand
(`RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --lib --no-default-features
--features <name>`) to see all of them. Fix a failure by unlinking the
feature-gated name in the docs (plain backticks, no `[...]` link) or gating
the doc text.

## scripts/check_sweep_coverage.sh

Fails when a `Cargo.toml` feature is in none of the feature lists of
`scripts/feature_sweep.sh` and not in the script's allowlist. It builds
nothing, so it runs in about a second.

```sh
scripts/check_sweep_coverage.sh
```

It takes no arguments (any argument is ignored) and always checks the
`Cargo.toml` at the repo root. Features come from `cargo metadata --no-deps`
(needs `jq`); without `jq` or `cargo` it parses the `[features]` table
directly. The sweep lists it reads are `single`, `chart`, `backends` and
`backends_quick` in `feature_sweep.sh`. It prints one line per covered or
allowlisted feature, then a summary (uncovered features are listed at the end). It also fails, naming them, when
a sweep list holds a feature `Cargo.toml` no longer defines, or when one of
`floating-point`, `libm-math`, `fixed-point`, `integer-math`, `cordic-math` is
missing from the sweep's `backends` list. Exit codes:

| Exit | Meaning |
|---|---|
| 0 | every feature is covered or allowlisted, no stale names, all math backends swept |
| 1 | a feature is uncovered, a swept name is stale, or a math backend is missing (listed at the end) |
| 2 | setup problem: `scripts/feature_sweep.sh` not found, no features found in `Cargo.toml` (or `Cargo.toml` unreadable), or no feature lists found in the sweep |

Features that are in none of those lists on purpose (`default`, `std`, `no_std`,
`alloc`, the umbrellas `basic-charts` and `advanced-charts`, `capture`, and the
implicit dependency features `micromath`, `libm`, `fixed`, `cordic`) are in the
`allowlist` array at the top of the script, one `feature|reason` entry each.
(`capture` is still swept on the host: `feature_sweep.sh` names it outside its
lists.)
When a new feature should not be swept, add an entry with a reason; otherwise
add it to the sweep lists.

## Adding a feature: checklist

1. Add it to `Cargo.toml` in the right block. `target_sweep.sh` and
   `backend_combos.sh` read chart features from the "Chart type features" block,
   so put chart features there. The other sweeps have hard-coded lists: add the
   feature to `feature_sweep.sh`, `feature_pairs.sh`, `msrv_sweep.sh`,
   `no_alloc_check.sh` and `rustdoc_sweep.sh` as it applies.
   `check_sweep_coverage.sh` only checks the lists of `feature_sweep.sh`.
2. Run `scripts/feature_sweep.sh --host --quick` and
   `scripts/target_sweep.sh --quick` while developing; run the full sweeps
   before merging.
3. Gate code and tests on the math backend they need. Float-only tests need
   `floating-point` (or `libm-math`); do not assume a particular backend is the
   active one, since several may be enabled and one wins by precedence.
4. Run `scripts/check_sweep_coverage.sh`: it fails if the new feature is in no
   list of `feature_sweep.sh` and not in the script's `allowlist` array.
5. Never add a use of `alloc`. Run `scripts/no_alloc_check.sh`.
6. Check the MSRV with `scripts/msrv_sweep.sh --quick`.
7. If the change is user-visible, write a `Changelog:` entry in the commit
   message ([CONTRIBUTING.md](CONTRIBUTING.md#changelog-entries)).
