# Feature sweep and check scripts

embedded-charts has many Cargo features (charts, rendering, memory, five math
backends) and the project's rule is that every combination builds without
warnings, that code and tests hold for every math backend, and that no feature
adds a use of `alloc`. The scripts in `scripts/` check this. Run them from
anywhere inside the repository; each one `cd`s to the repo root.

All scripts keep going after a failure, print a summary table (one line per
failing combination with its first error), and exit non-zero if anything failed.
Run times below are rough, measured on a cold target directory; warm caches are
much faster. Most scripts use their own `target/<name>` directory, so they do
not disturb your normal build cache.

Math backends: `floating-point`, `libm-math`, `fixed-point`, `cordic-math`,
`integer-math`. They may be enabled together; the winner by precedence is
floating-point > libm-math > fixed-point > cordic-math > integer-math.

| Script | Covers | Quick form | Cold time |
|---|---|---|---|
| `feature_sweep.sh` | each feature alone; chart x backend; host and thumb | `--quick` | host: hours; thumb: minutes |
| `feature_pairs.sh` | pairs of chart features | `--quick` | see below |
| `backend_combos.sh` | several backends enabled together | none | 15-20 min |
| `target_sweep.sh` | chart x backend on thumbv7em and riscv32imac | `--quick` | ~4 min |
| `msrv_sweep.sh` | `cargo +1.88.0 check` per feature set | `--quick` | ~1.5 min quick, ~5.5 min full |
| `no_alloc_check.sh` | no feature uses `alloc` | default vs `--full` | see below |
| `hardware_check.sh` | Cortex-M `hardware/` crates | none | see below |
| `rustdoc_sweep.sh` | `cargo doc` with `-D warnings`: default, all features, each chart feature alone | `--quick` | a few min; exit 0 ok, 1 failed, 2 bad argument |
| `check_sweep_coverage.sh` | every `Cargo.toml` feature is in the sweep lists or the allowlist | none | about 1 s (builds nothing); exit 0 ok, 1 uncovered/stale/missing backend, 2 setup problem |

## scripts/feature_sweep.sh

The main sweep. Always builds with `--no-default-features`.

- (a) each feature alone (`capture` pulls in std, so it is host-only);
- (b) each chart feature with each math backend alone, no `std`/`no_std`;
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

Needs: `rustup target add thumbv6m-none-eabi thumbv8m.main-none-eabi` (the
script warns if one is missing), clippy. Time: host full run about hours when
cold; thumb about minutes.

A failure means that feature set does not build cleanly (a missing cfg gate, an
import used only under one feature, a test needing a backend it does not gate
on). The table's first error line says which.

## scripts/feature_pairs.sh

Runs `cargo clippy --lib --tests --no-default-features --features A,B,BACKEND
-- -D warnings` for every unordered pair of distinct chart features.

```sh
scripts/feature_pairs.sh [--backend NAME] [--all-backends] [--target TRIPLE] [--quick]
```

- `--backend NAME`: `floating-point` (default), `libm-math`, `fixed-point`,
  `integer-math` or `cordic-math`
- `--all-backends`: loop over all five
- `--target TRIPLE`: `cargo clippy --lib --target TRIPLE` instead (no
  `--tests`); the target is installed with rustup if missing
- `--quick`: only pairs that include `line` or `bar` (for CI)

Uses `target/feature-pairs` as the target dir. A failure means two features
interfere (for example an item defined or imported twice, or gated on only one
of them).

## scripts/backend_combos.sh

Takes no flags. For every pair of math backends and for all five together it
runs `cargo test --no-fail-fast --no-default-features --features
std,<charts>,<backends>` and `cargo clippy --lib --target thumbv6m-none-eabi
... -- -D warnings`.

```sh
scripts/backend_combos.sh
KEEP_ARTIFACTS=1 scripts/backend_combos.sh   # keep test artifacts between sets
```

Env: `CARGO_TARGET_DIR` (default `target/backend-combos`), `KEEP_ARTIFACTS=1`.
Needs `thumbv6m-none-eabi` (the script tries `rustup target add`). Time: about
15-20 min. A failure means a combination of backends does not follow the
precedence rule, e.g. code gated on a backend without excluding the stronger
one, or a test that assumes only one backend is active.

## scripts/target_sweep.sh

Runs `cargo clippy --lib --target T --no-default-features --features <set>
-- -D warnings` on `thumbv7em-none-eabihf` and `riscv32imac-unknown-none-elf`
for every chart feature alone and with each backend alone. Chart and backend
features are read from `Cargo.toml`.

```sh
scripts/target_sweep.sh            # full
scripts/target_sweep.sh --quick    # chart features alone, no backends
TARGETS="thumbv7em-none-eabihf" scripts/target_sweep.sh
```

Env: `TARGETS` (space-separated list), `CARGO_TARGET_DIR` (default
`target/target-sweep`). Missing targets are installed with `rustup target add`.
Time: about 4 min cold. A failure means a feature set breaks on that
architecture (often a `std` or float assumption).

## scripts/msrv_sweep.sh

Runs `cargo +1.88.0 check --lib --tests --no-default-features` for each chart
feature alone and with each backend alone, plus `--all-features` and the
default features.

```sh
scripts/msrv_sweep.sh            # full
scripts/msrv_sweep.sh --quick    # chart features alone only
```

Env: `CARGO_TARGET_DIR` (default `target/msrv-sweep`). Installs the 1.88.0
toolchain (minimal profile) with rustup if missing. Time: `--quick` about
1.5 min, full about 5.5 min. A failure means code uses a language or library
feature newer than the MSRV.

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
Needs the `thumbv6m-none-eabi` target. A failure means a feature references
`alloc` (`extern crate alloc`, `Vec`, `Box`, `String`, `format!`). Fix it by
removing the use of alloc; do not add it.

## scripts/hardware_check.sh

Builds (`--release --locked`) and runs clippy (`-D warnings`) on the Cortex-M
crates under `hardware/` (`frdm-mcxa153` default and with `shield`,
`qemu-an505`). The ESP32 crate `m5stack-core-basic` is skipped: it needs the
esp toolchain. It takes no flags.

```sh
scripts/hardware_check.sh
```

Needs the target named in each crate's `.cargo/config.toml` (installed with
rustup if missing). A failure means a board crate no longer builds against the
library or has new clippy warnings.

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
`backends_quick` in `feature_sweep.sh`. It prints one line per feature
(`covered` or `allowlist`), then a summary. It also fails, naming them, when
a sweep list holds a feature `Cargo.toml` no longer defines, or when one of
`floating-point`, `libm-math`, `fixed-point`, `integer-math`, `cordic-math` is
missing from the sweep's `backends` list. Exit codes:

| Exit | Meaning |
|---|---|
| 0 | every feature is covered or allowlisted, no stale names, all math backends swept |
| 1 | a feature is uncovered, a swept name is stale, or a math backend is missing (listed at the end) |
| 2 | setup problem: `scripts/feature_sweep.sh` not found, no features found in `Cargo.toml` (or `Cargo.toml` unreadable), or no feature lists found in the sweep |

Features that the sweep skips on purpose (`default`, `std`, `no_std`, `alloc`,
the umbrellas `basic-charts` and `advanced-charts`, `capture`, and the implicit
dependency features `micromath`, `libm`, `fixed`, `cordic`) are in the
`allowlist` array at the top of the script, one `feature|reason` entry each.
When a new feature should not be swept, add an entry with a reason; otherwise
add it to the sweep lists.

## Adding a feature: checklist

1. Add it to `Cargo.toml` in the right block. The sweep scripts read chart
   features from the "Chart type features" block, so put chart features there.
   Update the sweep lists in `scripts/feature_sweep.sh` (and any hard-coded
   feature list in the other scripts) if the feature is not picked up
   automatically.
2. Run `scripts/feature_sweep.sh --host --quick` and
   `scripts/target_sweep.sh --quick` while developing; run the full sweeps
   before merging.
3. Gate code and tests on the math backend they need. Float-only tests need
   `floating-point` (or `libm-math`); do not assume a particular backend is the
   active one, since several may be enabled and one wins by precedence.
4. Run `scripts/check_sweep_coverage.sh`: it fails if the new feature is in no
   sweep list and not in the script's `allow` variable.
5. Never add a use of `alloc`. Run `scripts/no_alloc_check.sh`.
6. Check the MSRV with `scripts/msrv_sweep.sh --quick`.
7. Add a line under Unreleased in `docs/CHANGELOG.md` if the change is
   user-visible.
