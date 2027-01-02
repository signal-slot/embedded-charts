#!/usr/bin/env bash
# The gate: every check that a pull request ran on GitHub's runners until
# 2026-12-28, in one job on one self-hosted machine (.github/workflows/gate.yml).
# It also runs on each push to main. Cheap checks first, long sweeps last; all
# run even when one fails. Each check names the old workflow and job it comes
# from. docs/CI.md describes the layout.
#
# Usage: scripts/ci/gate.sh   (from anywhere inside the repository)

# shellcheck source=scripts/ci/lib.sh
. "$(dirname "$0")/lib.sh"

ci_find_base

BARE_TARGETS=(thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf)

setup() {
    need_toolchain stable rustfmt clippy llvm-tools
    need_targets stable "${BARE_TARGETS[@]}"
    need_toolchain 1.88.0
    need_pkgs libsdl2-dev
}

# --- Fast checks -----------------------------------------------------------

# ci.yml fmt
fmt() { cargo fmt --all -- --check; }

# features.yml sweep-coverage
sweep_coverage() {
    bash scripts/check_sweep_coverage.sh
    bash hardware/camera-check/check-selftest.sh
}

# changelog-fragments.yml (path-limited)
changelog_fragments() {
    scripts/test_changelog_fragments.sh
    scripts/test_changelog_from_commits.sh
    scripts/changelog_fragments.sh check
}

# ci.yml clippy
clippy() { cargo clippy --all-targets --all-features -- -D warnings; }

# ci.yml test (stable)
test_stable() {
    cargo test --verbose
    cargo test --all-features --verbose
}

# public-api.yml listings
PUBLIC_API_NIGHTLY=nightly-2026-12-13
PUBLIC_API_VERSION=0.53.0
public_api() {
    need_toolchain "$PUBLIC_API_NIGHTLY"
    # docs/api/generate.sh calls "cargo +nightly": make that name the pinned
    # toolchain ("nightly" cannot be a "rustup toolchain link" name). The
    # machine is single-use, so another nightly here may be replaced.
    local pinned link
    pinned=$(rustc "+$PUBLIC_API_NIGHTLY" --print sysroot)
    link="${RUSTUP_HOME:-$HOME/.rustup}/toolchains/nightly-x86_64-unknown-linux-gnu"
    if [ "$(rustc +nightly -V 2>/dev/null)" != "$(rustc "+$PUBLIC_API_NIGHTLY" -V)" ]; then
        if [ -L "$link" ]; then
            rm "$link"
        elif [ -e "$link" ]; then
            rustup toolchain uninstall nightly
        fi
        ln -s "$pinned" "$link"
    fi
    rustc +nightly -V
    # Same wrapper as docs/API_REVIEW.md section 7 (no OpenSSL dependency).
    local d="$TMPDIR/public-api-list"
    mkdir -p "$d/src"
    cat >"$d/Cargo.toml" <<EOF
[package]
name = "public-api-list"
version = "0.1.0"
edition = "2021"

[dependencies]
public-api = "=${PUBLIC_API_VERSION}"
EOF
    cat >"$d/src/main.rs" <<'EOF'
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::env::args()
        .nth(1)
        .ok_or("usage: public-api-list <rustdoc.json>")?;
    let api = public_api::Builder::from_rustdoc_json(json)
        .omit_blanket_impls(true)
        .omit_auto_trait_impls(true)
        .build()?;
    for item in api.items() {
        println!("{item}");
    }
    Ok(())
}
EOF
    cargo build --release --manifest-path "$d/Cargo.toml"
    PUBLIC_API_LIST="$d/target/release/public-api-list" docs/api/generate.sh
    if ! git diff --exit-code -- docs/api; then
        echo "::error::docs/api/public-api-*.txt are out of date. Run docs/api/generate.sh (see docs/api/README.md) and commit the result."
        return 1
    fi
}

# --- Bare-metal builds ------------------------------------------------------

# ci.yml no-std-targets
no_std_targets() {
    local target features
    for target in thumbv7em-none-eabihf thumbv6m-none-eabi riscv32imac-unknown-none-elf thumbv8m.main-none-eabi; do
        for features in "no_std,basic-charts" "no_std,minimal-memory" "no_std,static-only"; do
            echo "--- target $target, features $features"
            cargo build --target "$target" --no-default-features --features "$features"
        done
    done
}

# ci.yml backend-standalone-check
backend_standalone() {
    local runtime backend features
    for runtime in std no_std; do
        for backend in fixed-point integer-math cordic-math libm-math; do
            if [ "$runtime" = std ]; then features="std,$backend"; else features="$backend"; fi
            echo "--- $runtime, $backend"
            cargo check --lib --tests --no-default-features --features "$features"
        done
    done
}

# ci.yml no-alloc-link (one target)
no_alloc_link() {
    cd tests/no-alloc-link
    cargo build --release --target "$1"
    bash ./check-coverage.sh "$1"
}

# ci.yml board-examples
board_examples() {
    local d
    for d in examples/boards/*/; do
        echo "--- $d"
        (cd "$d" && cargo fmt --check && cargo build --release --locked)
    done
}

# ci.yml xtensa-build
xtensa_build() {
    need_esp
    RUSTFLAGS="-D warnings" cargo +esp build -Zbuild-std=core --target xtensa-esp32-none-elf --no-default-features --features "no_std,line,bar,pie"
}

# ci.yml stack-usage
stack_usage() {
    need_pkgs qemu-system-arm
    scripts/stack_usage.sh --max 4096 --frames 10
}

# --- features.yml (pull request jobs) ----------------------------------------
# features.yml set CARGO_PROFILE_DEV_DEBUG=0 for all of its jobs.

benches() { CARGO_PROFILE_DEV_DEBUG=0 cargo check --benches --all-features; }
feature_pairs() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/feature_pairs.sh --quick "$@"; }
no_alloc() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/no_alloc_check.sh; }
rustdoc_sweep() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/rustdoc_sweep.sh --quick; }
target_sweep() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/target_sweep.sh --quick; }
hardware_sweep() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/hardware_check.sh; }
msrv_sweep() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/msrv_sweep.sh --quick; }


# robustness.yml (one variant)
robustness() {
    local features="basic-charts,advanced-charts,heatmap,box-plot,error-bars,interaction,animations"
    local tests=() f
    for f in tests/robustness_*.rs; do
        f=${f##*/}
        tests+=(--test "${f%.rs}")
    done
    export PROPTEST_CASES=1024
    # Release builds wrap integer overflow silently; keep the panic in the tests.
    export CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true
    case $1 in
    default) cargo test --release "${tests[@]}" ;;
    all-features) cargo test --release --all-features "${tests[@]}" ;;
    *) cargo test --release --no-default-features --features "$features,$1" "${tests[@]}" ;;
    esac
}

# --- Path-limited workflows ---------------------------------------------------

# stack-usage.yml
stack_usage_data_charts() {
    need_pkgs qemu-system-arm
    local status=0
    scripts/stack_usage_data.sh --max 20480 || status=1
    scripts/stack_usage_charts.sh --max 40448 || status=1
    return "$status"
}

# hardware.yml chart-bench
hw_chart_bench() {
    cargo test --manifest-path hardware/chart-bench/Cargo.toml
    cargo build --manifest-path hardware/chart-bench/Cargo.toml --target thumbv6m-none-eabi
    cargo test --manifest-path hardware/kernel-reference/Cargo.toml
}

# hardware.yml frdm-mcxa153
hw_frdm() {
    need_pkgs binutils-arm-none-eabi
    cd hardware/frdm-mcxa153
    cargo build --release
    local elf=target/thumbv8m.main-none-eabi/release/frdm-mcxa153-measure
    arm-none-eabi-size "$elf"
    arm-none-eabi-size -A -d "$elf" | grep -E '^(section|\.vector_table|\.text|\.rodata|\.data|\.bss|\.uninit) '
    echo 'Flash use is text + data; RAM use is data + bss.'
}

# hardware.yml host-checks
hw_host_checks() {
    need_pkgs qemu-system-arm shellcheck
    export CARGO_INCREMENTAL=0
    shellcheck hardware/run.sh hardware/run-selftest.sh
    shellcheck hardware/measure-tables.sh hardware/measure-tables-selftest.sh
    bash hardware/measure-tables-selftest.sh
    bash hardware/tests/run_sh_mock.sh
    bash hardware/run-selftest.sh
    bash hardware/qemu-an505/check.sh
}

# m5stack-boot.yml
m5stack_boot() {
    need_esp
    need_pkgs libgcrypt20 libglib2.0-0 libpixman-1-0 libsdl2-2.0-0 libslirp0 shellcheck
    shellcheck hardware/m5stack-boot-check.sh hardware/m5stack-kernels/*.sh
    bash hardware/m5stack-kernels/compare-selftest.sh
    export CARGO_INCREMENTAL=0
    export QEMU_CACHE_DIR="$CI_ROOT/.cache/esp-qemu"
    export BOOT_LOG="$CI_REPORTS/m5stack-serial.log"
    bash hardware/m5stack-boot-check.sh
    # The pixel check boots the firmware built above once more, with a serial
    # log of its own so that the boot check's one is kept.
    shellcheck hardware/m5stack-pixels/check.sh hardware/m5stack-pixels/check-selftest.sh
    bash hardware/m5stack-pixels/check-selftest.sh
    BOOT_LOG="$CI_REPORTS/m5stack-pixels-serial.log" bash hardware/m5stack-pixels/check.sh \
        hardware/m5stack-core-basic/target/xtensa-esp32-none-elf/release/m5stack-core-basic-demo
}

# hardware/qemu-frdm-firmware/: the emulator, ELF and real-ELF checks of the
# FRDM-MCXA153 firmware, each with its self-test. A pass is not an on-board
# result.
frdm_emulator() {
    need_pkgs qemu-system-arm shellcheck binutils python3
    export CARGO_INCREMENTAL=0
    shellcheck hardware/qemu-frdm-firmware/*.sh
    local script
    for script in check check-selftest elf-check elf-check-selftest real-elf-check real-elf-check-selftest; do
        echo "--- $script.sh"
        bash "hardware/qemu-frdm-firmware/$script.sh"
    done
}

# The FRDM shield driver's pixels against the host picture
# (hardware/qemu-frdm-shield-pixels/), with that check's self-test, and the
# firmware's SysTick wrap counting (hardware/cycle-counter-patch/). A pass is
# not an on-board result.
frdm_shield_and_cycle_counter() {
    need_pkgs qemu-system-arm shellcheck python3
    export CARGO_INCREMENTAL=0
    shellcheck hardware/qemu-frdm-shield-pixels/*.sh hardware/cycle-counter-patch/*.sh
    local script
    for script in qemu-frdm-shield-pixels/check qemu-frdm-shield-pixels/check-selftest cycle-counter-patch/check; do
        echo "--- $script.sh"
        bash "hardware/$script.sh"
    done
}

# security.yml security-audit and cargo-deny (the licence report moved to
# the nightly: it is a report and failed nothing)
security_audit() {
    need_cargo_tool cargo-audit cargo-audit
    cargo audit
    cargo audit --json >"$CI_REPORTS/audit-results.json" || true
}
cargo_deny() {
    need_cargo_tool cargo-deny cargo-deny
    cargo deny check
}

# minimal-versions.yml
minimal_versions() { bash scripts/minimal_versions.sh; }

# newest-versions.yml
newest_versions() {
    need_targets 1.88.0 thumbv6m-none-eabi
    bash scripts/newest_versions.sh
}

# --- Release checks -----------------------------------------------------------
# release.yml runs the first three after a tag is pushed; they run here too, so
# that a change that breaks one is found before. package_check is in lib.sh.

# release.yml version-check
release_notes_test() { bash scripts/test_release_notes.sh; }
changelog_entries_test() { bash scripts/test_changelog_entries.sh; }
# no workflow ran it
doc_links_test() { bash scripts/test_doc_links_check.sh; }

# --- The run ----------------------------------------------------------------

check "setup: toolchains and packages" setup

check "fmt (ci.yml fmt)" fmt
check "sweep coverage (features.yml sweep-coverage)" sweep_coverage
if changed docs/CHANGELOG.md docs/changelog.d/ scripts/changelog_fragments.sh scripts/test_changelog_fragments.sh \
    scripts/changelog_from_commits.sh scripts/test_changelog_from_commits.sh; then
    check "changelog fragments (changelog-fragments.yml)" changelog_fragments
else
    skip "changelog fragments (changelog-fragments.yml)" "no change to its paths"
fi
if changed scripts/release_notes.sh scripts/test_release_notes.sh docs/CHANGELOG.md; then
    check "release notes script test (release.yml version-check)" release_notes_test
else
    skip "release notes script test (release.yml version-check)" "no change to its paths"
fi
if changed scripts/changelog_entries.sh scripts/test_changelog_entries.sh; then
    check "changelog entries script test (release.yml version-check)" changelog_entries_test
else
    skip "changelog entries script test (release.yml version-check)" "no change to its paths"
fi
if changed scripts/doc_links_check.sh scripts/test_doc_links_check.sh; then
    check "doc links script test" doc_links_test
else
    skip "doc links script test" "no change to its paths"
fi
# Before clippy: it refuses a tree with uncommitted changes, which a later check
# may leave, and it notices a stale Cargo.lock only before cargo rewrites it.
# The changelog and the migration guide: it fails when one leaves the package.
if changed Cargo.toml Cargo.lock README.md LICENSE-MIT LICENSE-APACHE docs/CHANGELOG.md docs/MIGRATION.md \
    scripts/package_check.sh; then
    check "package as a crates.io user gets it (release.yml version-check)" package_check
else
    skip "package as a crates.io user gets it (release.yml version-check)" "no change to its paths"
fi
check "clippy (ci.yml clippy)" clippy
check "tests, stable (ci.yml test)" test_stable
check "public API listings (public-api.yml)" public_api

check "no-std targets (ci.yml no-std-targets)" no_std_targets
check "math backend checks (ci.yml backend-standalone-check)" backend_standalone
for t in "${BARE_TARGETS[@]}"; do
    check "no-allocator link $t (ci.yml no-alloc-link)" no_alloc_link "$t"
done
check "board examples (ci.yml board-examples)" board_examples
check "xtensa build (ci.yml xtensa-build)" xtensa_build
check "stack usage (ci.yml stack-usage)" stack_usage

check "benches build (features.yml benches)" benches
check "feature pairs host (features.yml feature-pairs)" feature_pairs
check "feature pairs thumbv6m (features.yml feature-pairs)" feature_pairs --target thumbv6m-none-eabi
check "no alloc (features.yml no-alloc)" no_alloc
check "rustdoc sweep (features.yml rustdoc)" rustdoc_sweep
check "other targets (features.yml targets)" target_sweep
check "hardware crates (features.yml hardware)" hardware_sweep
check "MSRV sweep (features.yml msrv)" msrv_sweep

for v in default all-features libm-math fixed-point integer-math cordic-math; do
    check "robustness $v (robustness.yml)" robustness "$v"
done

if changed src/ Cargo.toml scripts/stack_usage_data.sh scripts/stack_usage_charts.sh tests/stack-usage-data/ tests/stack-usage-charts/; then
    check "stack usage, data paths and other charts (stack-usage.yml)" stack_usage_data_charts
else
    skip "stack usage, data paths and other charts (stack-usage.yml)" "no change to its paths"
fi
if changed hardware/; then
    check "chart-bench (hardware.yml)" hw_chart_bench
    check "frdm-mcxa153 image (hardware.yml)" hw_frdm
    check "run.sh checks (hardware.yml host-checks)" hw_host_checks
else
    skip "hardware.yml jobs" "no change under hardware/"
fi
if changed hardware/m5stack-core-basic/ hardware/chart-bench/ hardware/m5stack-boot-check.sh hardware/m5stack-pixels/ hardware/m5stack-kernels/ hardware/kernel-reference/ \
    hardware/run.sh src/ Cargo.toml; then
    check "m5stack boot in QEMU (m5stack-boot.yml)" m5stack_boot
else
    skip "m5stack boot in QEMU (m5stack-boot.yml)" "no change to its paths"
fi
if changed hardware/qemu-frdm-firmware/ hardware/frdm-mcxa153/ hardware/chart-bench/ hardware/frdm-shield/ \
    hardware/run.sh src/ Cargo.toml; then
    check "FRDM firmware in QEMU and its ELF (qemu-frdm-firmware)" frdm_emulator
else
    skip "FRDM firmware in QEMU and its ELF (qemu-frdm-firmware)" "no change to its paths"
fi
if changed hardware/qemu-frdm-shield-pixels/ hardware/cycle-counter-patch/ hardware/frdm-mcxa153/ hardware/frdm-shield/ \
    hardware/chart-bench/ hardware/camera-check/render/ scripts/hardware_check.sh src/ Cargo.toml; then
    check "FRDM shield pixels and cycle counter in QEMU" frdm_shield_and_cycle_counter
else
    skip "FRDM shield pixels and cycle counter in QEMU" "no change to its paths"
fi
if changed Cargo.toml Cargo.lock deny.toml; then
    check "security audit (security.yml)" security_audit
    check "cargo deny (security.yml)" cargo_deny
else
    skip "security audit and cargo deny (security.yml)" "no change to the dependencies"
fi
if changed scripts/newest_versions.sh; then
    check "newest dependency versions (newest-versions.yml)" newest_versions
else
    skip "newest dependency versions (newest-versions.yml)" "no change to its paths"
fi
if changed Cargo.toml scripts/minimal_versions.sh; then
    check "minimal dependency versions (minimal-versions.yml)" minimal_versions
else
    skip "minimal dependency versions (minimal-versions.yml)" "no change to its paths"
fi

# The feature sweep (46 min on a VM) and the whole test suite on the MSRV
# (19 min) run in nightly.sh: on the first VM runs they were 65 of the
# gate's 145 minutes, and the pool's machines are what every pull request
# waits for. Here the MSRV sweep still builds on 1.88.0, and the feature
# pairs cover the feature combinations a change touches.

summary
