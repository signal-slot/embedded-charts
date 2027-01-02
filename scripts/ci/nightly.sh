#!/usr/bin/env bash
# The nightly: every check that until 2026-12-28 ran on GitHub's runners only
# on pushes to main or on a schedule (.github/workflows/nightly.yml). It runs
# once a day; the weekly set (what ran weekly before: QEMU sweeps, dependency
# version checks, the beta compiler, benchmarks) runs on Mondays or when asked
# for. All checks run even when one fails. docs/CI.md describes the layout.
#
# Usage: scripts/ci/nightly.sh [--weekly]
#   --weekly (or CI_WEEKLY=1): also run the weekly set, whatever the day.

# shellcheck source=scripts/ci/lib.sh
. "$(dirname "$0")/lib.sh"

weekly=${CI_WEEKLY:-0}
[ "${1:-}" = --weekly ] && weekly=1
[ "$(date -u +%u)" = 1 ] && weekly=1
[ "$weekly" = true ] && weekly=1

# Disk (docs/CI.md): all checks run on one machine's disk, so none writes what
# it does not use (debug information, incremental data), and what no later
# check can reuse is removed after it, also when it failed.
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

# drop_crate_builds [+TOOLCHAIN]: removes this crate's libraries, test programs
# and examples from ./target and keeps the dependencies. Another feature set or
# compiler builds them anew. TOOLCHAIN is the one that built them.
drop_crate_builds() {
    cargo "$@" clean -p embedded-charts
    cargo "$@" clean -p embedded-charts --release # not covered by the line above
}

setup() {
    need_toolchain stable rustfmt clippy llvm-tools
    need_targets stable thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf
    need_pkgs libsdl2-dev
}

# --- Daily: what ran on every push to main ------------------------------------

# ci.yml feature-combinations
FEATURE_COMBINATIONS=(
    "no_std,floating-point" "fixed-point" "integer-math" "libm-math" "cordic-math"
    "std,basic-charts" "std,advanced-charts" "no_std,basic-charts"
    "no_std,line,minimal-memory" "std,line,animations" "gauge,fixed-point"
    "std,color-support,anti-aliasing" "std,smooth-curves,animations"
    "no_std,static-only" "no_std,minimal-memory,gauge" "std,pie" "pie,fixed-point"
)
feature_combination() {
    cargo build --no-default-features --features "$1"
    cargo test --no-default-features --features "$1"
}

# ci.yml examples
examples() {
    local e
    for e in \
        "line_chart std,line" "bar_chart std,bar" "pie_chart std,pie" "donut_chart std,pie" \
        "scatter_chart std,scatter" "gauge_chart std,gauge" \
        "stacked_line_chart std,stacked-charts" "stacked_bar_chart std,stacked-charts" \
        "bubble_chart std,scatter" "temperature_monitor std,line" "axis_demo std,line" \
        "legend_demo std,line" "production_ready_demo std,line" "theme_showcase std,line,bar,pie" \
        "streaming_animation_demo std,line,animations" "data_transition_demo std,line,animations" \
        "time_provider_demo std,line,animations" "multi_series_chart std,line" \
        "multi_series_dashboard std,line,bar,animations" "real_time_dashboard std,line,gauge,animations" \
        "unified_streaming_demo std,line,animations" "interactive_scatter_demo std,scatter"; do
        # shellcheck disable=SC2086 # "example features"
        set -- $e
        cargo check --example "$1" --features "$2"
    done
    timeout 15m bash scripts/run_examples.sh
}

# ci.yml no-std-backends
no_std_backends() {
    local backend target charts
    for backend in libm-math fixed-point integer-math cordic-math; do
        for target in thumbv6m-none-eabi thumbv8m.main-none-eabi; do
            for charts in basic-charts advanced-charts; do
                echo "--- $backend, $target, $charts"
                cargo build --target "$target" --no-default-features --features "$charts,$backend"
            done
        done
    done
}

# ci.yml backend-host-tests (one backend)
backend_host_test() { cargo test --no-default-features --features "basic-charts,$1"; }

# ci.yml test (beta: pushes ran stable, beta and 1.88.0; the gate runs the other two)
test_beta() {
    need_toolchain beta
    cargo +beta test --verbose
    cargo +beta test --all-features --verbose
}

# ci.yml docs
docs() { RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps --document-private-items; }

# ci.yml coverage (the Codecov upload is gone; lcov.info is kept as a report)
coverage() {
    need_cargo_tool cargo-llvm-cov cargo-llvm-cov
    cargo llvm-cov --all-features --workspace --lcov --output-path "$CI_REPORTS/lcov.info"
}

# hardware/m5stack-boot-check-selftest.sh: the M5Stack boot check fails on faults
# planted in the firmware. Same tools as m5stack_boot in gate.sh. Not in the
# gate: it boots many firmware variants. It removes its scratch copy and build
# itself.
m5stack_boot_selftest() {
    need_esp
    need_pkgs libgcrypt20 libglib2.0-0 libpixman-1-0 libsdl2-2.0-0 libslirp0 shellcheck
    shellcheck hardware/m5stack-boot-check-selftest.sh
    export CARGO_INCREMENTAL=0
    export QEMU_CACHE_DIR="$CI_ROOT/.cache/esp-qemu"
    bash hardware/m5stack-boot-check-selftest.sh
}

# tests-32bit.yml
tests_32bit() {
    need_targets stable i686-unknown-linux-musl
    export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    local status=0
    cargo test --no-fail-fast --target i686-unknown-linux-musl --all-features --lib --tests || status=1
    cargo test --target i686-unknown-linux-musl --all-features --doc || status=1
    return "$status"
}

# no-alloc-guard.yml scripts
no_alloc_guard_scripts() {
    cd tests/no-alloc-link
    local status=0
    # --all (the four targets) in the weekly set, thumbv6m only otherwise.
    if [ "$weekly" = 1 ]; then
        bash ./check-coverage-selftest.sh --all || status=1
    else
        bash ./check-coverage-selftest.sh || status=1
    fi
    bash ./check-backends.sh || status=1
    # The link check above must fail when a fault is put into a copy of the crate.
    bash ./check-backends-selftest.sh || status=1
    bash ./check-negative.sh || status=1
    return "$status"
}

# no-alloc-guard.yml extra-targets (one target)
no_alloc_extra() {
    need_targets stable "$1"
    export CARGO_TARGET_THUMBV7M_NONE_EABI_RUSTFLAGS="-C link-arg=-Tlink.x"
    export CARGO_TARGET_RISCV32IMC_UNKNOWN_NONE_ELF_RUSTFLAGS="-C link-arg=-Tmemory.x -C link-arg=-Tlink.x"
    cd tests/no-alloc-link
    cargo build --release --target "$1"
    bash ./check-coverage.sh "$1"
}

# The scenarios of tests/no-std-run as thumbv6m-none-eabi code on QEMU
# mps2-an385 (a Cortex-M3 running Cortex-M0 code), compared with a host build
# for all five maths backends. New on the self-hosted CI: no old workflow ran it.
no_std_an385() {
    need_pkgs qemu-system-arm
    local status=0
    cargo test --locked --manifest-path tests/no-std-run/Cargo.toml || status=1
    bash tests/no-std-run/compare-selftest.sh || status=1
    bash tests/no-std-run/an385/check.sh || status=1
    bash tests/no-std-run/an385/selftest.sh || status=1
    return "$status"
}

# camera-tools.yml crates (one crate directory); its check-selftest job runs
# in the gate's sweep coverage check.
camera_crate() {
    cd "$1"
    local status=0
    cargo fmt --check || status=1
    cargo clippy --locked --all-targets -- -D warnings || status=1
    cargo test --locked || status=1
    return "$status"
}

# security.yml security-audit (the daily schedule) and cargo-deny
security_audit() {
    need_cargo_tool cargo-audit cargo-audit
    cargo audit
    cargo audit --json >"$CI_REPORTS/audit-results.json" || true
}
cargo_deny() {
    need_cargo_tool cargo-deny cargo-deny
    cargo deny check
}

# security.yml supply-chain (report only, it never failed the run)
supply_chain() {
    need_cargo_tool cargo-supply-chain cargo-supply-chain
    cargo supply-chain crates >"$CI_REPORTS/supply-chain-report.txt" || echo "::warning::cargo supply-chain failed (report only)"
}

# security.yml license-report (report only)
license_report() {
    need_cargo_tool cargo-license cargo-license
    cargo license --all-features --json >"$CI_REPORTS/licenses.json"
}

# --- Weekly -------------------------------------------------------------------

# features.yml backend-combos
backend_combos() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/backend_combos.sh; }

# no-std-weekly.yml: DIR, PACKAGES, TARGETS, COMPONENTS, RUN, SELFTEST
NO_STD_WEEKLY=(
    "tests/no-std-run/sweep-charts|qemu-system-arm qemu-system-riscv|thumbv6m-none-eabi riscv32imac-unknown-none-elf||./check.sh|./check.sh --self-test"
    "tests/no-std-run/sweep-view|qemu-system-arm qemu-system-riscv|thumbv6m-none-eabi riscv32imac-unknown-none-elf||./check.sh|./check.sh --self-test"
    "tests/no-std-run/sweep-aa|qemu-system-arm qemu-system-riscv|thumbv6m-none-eabi riscv32imac-unknown-none-elf||./check.sh|./check.sh --self-test"
    "tests/no-std-run/soak|qemu-system-arm|thumbv6m-none-eabi||./check.sh|./check.sh --self-test"
    "tests/no-std-run/draw-fail|qemu-system-arm|thumbv6m-none-eabi||./check.sh|./check.sh --self-test"
    "tests/no-std-run/colours|qemu-system-arm|thumbv6m-none-eabi||./check.sh|./check.sh --self-test"
    "tests/no-std-run/extreme|qemu-system-arm qemu-system-riscv|thumbv6m-none-eabi riscv32imac-unknown-none-elf||./check.sh|./check.sh --self-test"
    "tests/no-std-run/an505-fpu|qemu-system-arm|thumbv8m.main-none-eabihf|llvm-tools|./check.sh|./check.sh selftest"
    "tests/no-std-run/microbit|qemu-system-arm|thumbv6m-none-eabi||./check.sh|./check.sh --self-test"
    "tests/no-std-run/an386|qemu-system-arm|thumbv7em-none-eabihf|llvm-tools|./check.sh|./check.sh selftest"
    "tests/no-std-run/no-backend|qemu-system-arm|thumbv6m-none-eabi||./check.sh|./selftest.sh"
    "tests/no-std-run/sweep-place|qemu-system-arm qemu-system-riscv|thumbv6m-none-eabi riscv32imac-unknown-none-elf||./check.sh|./check.sh --self-test"
    "tests/no-std-run/sweep-style|qemu-system-arm qemu-system-riscv|thumbv6m-none-eabi riscv32imac-unknown-none-elf||./check.sh|./check.sh --self-test"
    "tests/no-std-run/sweep-ops|qemu-system-arm qemu-system-riscv|thumbv6m-none-eabi riscv32imac-unknown-none-elf||./check.sh && cargo test --locked --features libm-math|./check.sh --self-test"
    "tests/no-std-run/m0-full|qemu-system-arm|thumbv6m-none-eabi||./check.sh|./selftest.sh"
    "tests/no-std-run/interrupts|qemu-system-arm|thumbv6m-none-eabi thumbv7em-none-eabihf||./check.sh|./check.sh --self-test"
    "tests/no-std-run/drivers|qemu-system-arm|thumbv6m-none-eabi||./check.sh|./check.sh --self-test"
    "tests/no-std-run/sweep-fpu|qemu-system-arm|thumbv7em-none-eabihf|llvm-tools|./check.sh|./check.sh --self-test"
    "tests/no-std-run/riscv-virt|qemu-system-riscv|riscv32imac-unknown-none-elf||./check.sh|bash ./selftest.sh"
    "tests/no-std-run/riscv-virt-imc|qemu-system-riscv|riscv32imc-unknown-none-elf|llvm-tools|bash ./check.sh|bash ./selftest.sh"
    "tests/no-std-run/an385-v7m|qemu-system-arm|thumbv7m-none-eabi||./check.sh|./selftest.sh"
    "hardware/qemu-an505-m5stack|qemu-system-arm|thumbv8m.main-none-eabi||./check.sh|./check.sh --selftest"
    "hardware/qemu-an505-shield|qemu-system-arm|thumbv8m.main-none-eabi||./check.sh --selftest|"
)
# qemu-system-riscv32 is in qemu-system-riscv since Ubuntu 26.04, and in
# qemu-system-misc before it (24.04 has no qemu-system-riscv package).
need_qemu_riscv() {
    command -v qemu-system-riscv32 >/dev/null 2>&1 && return
    need_pkgs qemu-system-riscv || need_pkgs qemu-system-misc
}
no_std_weekly() {
    local dir packages targets components run selftest p status=0
    IFS='|' read -r dir packages targets components run selftest <<<"$1"
    for p in $packages; do
        case $p in
        qemu-system-riscv) need_qemu_riscv ;;
        *) need_pkgs "$p" ;;
        esac
    done
    # shellcheck disable=SC2086
    need_targets stable $targets
    if [ -n "$components" ]; then
        # shellcheck disable=SC2086
        rustup component add $components
    fi
    cd "$dir"
    bash -c "$run" || status=1
    if [ -n "$selftest" ]; then
        bash -c "$selftest" || status=1
    fi
    return "$status"
}

# minimal-versions.yml
minimal_versions() { bash scripts/minimal_versions.sh; }

# newest-versions.yml
newest_versions() {
    need_toolchain 1.88.0
    need_targets 1.88.0 thumbv6m-none-eabi
    bash scripts/newest_versions.sh
}

# next-rust.yml
next_rust() {
    need_toolchain beta clippy
    need_targets beta thumbv6m-none-eabi
    export RUSTUP_TOOLCHAIN=beta
    cargo -V
    cargo clippy -V
    rustc -vV
    rustc -V | grep -e '-beta'
    local status=0
    cargo clippy --all-targets --all-features -- -D warnings || status=1
    RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps --document-private-items || status=1
    cargo test --all-features || status=1
    cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts || status=1
    return "$status"
}

# benchmarks.yml benchmark-full
bench_full() {
    cargo bench --all-features
    mkdir -p "$CI_REPORTS/criterion-full"
    cp -r target/criterion/. "$CI_REPORTS/criterion-full/" 2>/dev/null || true
}

# benchmarks.yml memory-benchmarks (one feature set)
bench_memory() {
    cargo bench --no-default-features --features "$1" --bench memory_benchmarks
    mkdir -p "$CI_REPORTS/criterion-memory"
    cp -r target/criterion/. "$CI_REPORTS/criterion-memory/" 2>/dev/null || true
}

# benchmarks.yml test-timing
bench_test_timing() {
    local r="$CI_REPORTS/benchmark-results.md" l="$CI_REPORTS/test-timing.log"
    {
        echo "## Performance Test Results"
        echo
        echo "### Default features performance"
    } >"$r"
    cargo test --release --no-fail-fast 2>&1 | tee -a "$l" | grep "finished in" | tee -a "$r"
    printf '\n### All features performance\n' >>"$r"
    cargo test --all-features --release --no-fail-fast 2>&1 | tee -a "$l" | grep "finished in" | tee -a "$r"
    printf '\n### Minimal features performance\n' >>"$r"
    cargo test --no-default-features --features "integer-math" --release --no-fail-fast 2>&1 | tee -a "$l" | grep "finished in" | tee -a "$r"
}

# benchmarks.yml memory-usage
bench_memory_usage() {
    need_pkgs valgrind
    local r="$CI_REPORTS/memory-report.md"
    printf '## Library Size and Dependency Analysis\n\n### Default features - Example builds\n' >"$r"
    cargo build --release --examples
    printf 'Example binaries built successfully\n\n' >>"$r"
    printf '### Minimal embedded features (integer-math, crate built no_std)\nFeature set: integer-math, minimal-memory\n' >>"$r"
    cargo check --release --no-default-features --features "integer-math,minimal-memory" 2>&1 | tee -a "$r"
    printf '\n### Balanced embedded features (fixed-point, crate built no_std)\nFeature set: fixed-point, basic-charts\n' >>"$r"
    cargo check --release --no-default-features --features "fixed-point,basic-charts" 2>&1 | tee -a "$r"
    printf '\n### Full embedded features (no_std + floating-point)\nFeature set: no_std, floating-point, scatter, gauge\n' >>"$r"
    cargo check --release --no-default-features --features "no_std,floating-point,scatter,gauge" 2>&1 | tee -a "$r"
    printf '\n### Dependency analysis\nDependency tree for minimal configuration:\n' >>"$r"
    cargo tree --no-default-features --features "integer-math,minimal-memory" >>"$r"
}

# benchmarks.yml compile-time. It cleans between its builds, so it has a target
# directory of its own: cleaning target/ would delete the reports. It measures
# cargo's usual dev build, with debug information and incremental data.
bench_compile_time() {
    local r="$CI_REPORTS/compile-time-report.md"
    export CARGO_TARGET_DIR="$CI_ROOT/target/compile-time"
    unset CARGO_INCREMENTAL CARGO_PROFILE_DEV_DEBUG CARGO_PROFILE_TEST_DEBUG
    printf '## Compile Time Analysis\n\n' >"$r"
    cargo clean
    echo "### Default features" >>"$r"
    { time cargo build --timings; } 2>&1 | tee -a "$r"
    cargo clean
    printf '\n### Minimal embedded features\n' >>"$r"
    { time cargo build --no-default-features --features "integer-math,minimal-memory" --timings; } 2>&1 | tee -a "$r"
    cargo clean
    printf '\n### All features\n' >>"$r"
    { time cargo build --all-features --timings; } 2>&1 | tee -a "$r"
    mkdir -p "$CI_REPORTS/cargo-timings"
    cp "$CARGO_TARGET_DIR"/cargo-timings/cargo-timing-*.html "$CI_REPORTS/cargo-timings/" 2>/dev/null || true
}

# Moved from the gate (2026-12-28): the longest checks, once a day.
# features.yml feature-sweep
feature_sweep() { CARGO_PROFILE_DEV_DEBUG=0 bash scripts/feature_sweep.sh --quick; }

# ci.yml test (1.88.0, the MSRV)
test_msrv() {
    cargo +1.88.0 test --verbose
    cargo +1.88.0 test --all-features --verbose
}

# The release checks (release.yml version-check and the doc links script test).
# package_check is in lib.sh.
release_notes_test() { bash scripts/test_release_notes.sh; }
changelog_entries_test() { bash scripts/test_changelog_entries.sh; }
doc_links_test() { bash scripts/test_doc_links_check.sh; }

# --- The run ----------------------------------------------------------------

check "setup: toolchains and packages" setup

# Weekly, and first: the package check refuses a tree with uncommitted changes
# and notices a stale Cargo.lock only before cargo rewrites it.
if [ "$weekly" = 1 ]; then
    check "release notes script test (release.yml version-check)" release_notes_test
    check "changelog entries script test (release.yml version-check)" changelog_entries_test
    check "doc links script test" doc_links_test
    check "package as a crates.io user gets it (release.yml version-check)" package_check
fi

for f in "${FEATURE_COMBINATIONS[@]}"; do
    check "feature combination $f (ci.yml feature-combinations)" feature_combination "$f"
    drop_crate_builds
done
check "examples (ci.yml examples)" examples
drop_crate_builds
check "math backends on no-std targets (ci.yml no-std-backends)" no_std_backends
for b in libm-math fixed-point integer-math cordic-math; do
    check "math backend $b host tests (ci.yml backend-host-tests)" backend_host_test "$b"
    drop_crate_builds
done
check "tests, beta (ci.yml test)" test_beta
drop_crate_builds +beta
check "tests, 1.88.0 (ci.yml test)" test_msrv
drop_crate_builds +1.88.0
check "feature sweep (features.yml feature-sweep)" feature_sweep
rm -rf target/feature-sweep-build # not target/feature-sweep, the logs
check "documentation (ci.yml docs)" docs
check "tests, i686 (tests-32bit.yml)" tests_32bit
rm -rf target/i686-unknown-linux-musl
check "no-allocator guard scripts (no-alloc-guard.yml scripts)" no_alloc_guard_scripts
for t in thumbv7m-none-eabi riscv32imc-unknown-none-elf; do
    check "no-allocator link $t (no-alloc-guard.yml extra-targets)" no_alloc_extra "$t"
done
rm -rf tests/no-alloc-link/target
check "no-std scenarios, mps2-an385 against the host (tests/no-std-run)" no_std_an385
rm -rf tests/no-std-run/target tests/no-std-run/an385/target
for d in hardware/camera-check/compare hardware/camera-check/calibrate hardware/camera-check/render hardware/camera-check/combined-ref hardware/frdm-shield; do
    check "$d (camera-tools.yml)" camera_crate "$d"
    rm -rf "$d/target"
done
check "M5Stack boot check self-test (QEMU)" m5stack_boot_selftest
check "security audit (security.yml)" security_audit
check "cargo deny (security.yml)" cargo_deny
check "supply chain report (security.yml)" supply_chain
check "licence report (security.yml)" license_report
check "coverage (ci.yml coverage)" coverage
rm -rf target/llvm-cov-target

if [ "$weekly" = 1 ]; then
    check "backend combinations (features.yml backend-combos)" backend_combos
    rm -rf target/backend-combos
    for row in "${NO_STD_WEEKLY[@]}"; do
        check "${row%%|*} (no-std-weekly.yml)" no_std_weekly "$row"
        rm -rf "${row%%|*}/target"
    done
    check "minimal dependency versions (minimal-versions.yml)" minimal_versions
    rm -rf target/minimal-versions
    check "newest dependency versions (newest-versions.yml)" newest_versions
    check "beta compiler (next-rust.yml)" next_rust
    drop_crate_builds +beta
    check "full benchmarks (benchmarks.yml benchmark-full)" bench_full
    drop_crate_builds
    for f in "no_std,line,bar,minimal-memory" "basic-charts,integer-math" "std,basic-charts,floating-point" "std,basic-charts,advanced-charts,animations"; do
        check "memory benchmarks $f (benchmarks.yml memory-benchmarks)" bench_memory "$f"
        drop_crate_builds
    done
    check "test timing (benchmarks.yml test-timing)" bench_test_timing
    # not dropped here: the next check reuses its release builds
    check "memory usage analysis (benchmarks.yml memory-usage)" bench_memory_usage
    drop_crate_builds
    check "compile time analysis (benchmarks.yml compile-time)" bench_compile_time
    rm -rf target/compile-time
else
    skip "weekly set" "not Monday; run with --weekly"
fi

summary
