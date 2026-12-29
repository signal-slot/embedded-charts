#!/usr/bin/env bash
# Run the integration tests with the real maths of each backend.
#
# Usage: scripts/backend_outside_tests.sh [PREFIX...]
#
# PREFIX chooses the files of tests/ whose names start with it, for example
# "aggregation" or "math_ nice". Without one, all files are used.
#
# Why not `cargo test --no-default-features --features <backend>`: the
# dev-dependencies of this repository enable the `std` feature of num-traits and
# byteorder, which the library also uses through embedded-graphics and heapless.
# As soon as one dependency links std, the methods that std gives f32 (floor,
# sqrt, log, powf, ...) win over the library's own versions of the same names
# (src/math/f32ops.rs, micromath::F32Ext), so every backend gets std's results.
#
# This script therefore copies the tests to an outside crate that depends on
# this checkout by path and has no dependency that links std into the library.
# It runs them once per backend: floating-point, libm-math, fixed-point,
# integer-math and cordic-math. Each run enables every feature of Cargo.toml
# that does not bring in std or another backend. So anti-aliasing and
# smooth-curves are on for floating-point only, and std and capture never.
#
# Every run contains a probe that compares the logarithm and the power of a
# logarithmic scale with those of std. It fails if all are equal, because the
# library then uses std maths. A control run with the feature std checks that
# the probe notices that.
#
# Left out, and listed in the output: files that need another dev-dependency,
# files whose #![cfg] is off for a backend, and single tests that need std.
#
# proptest is the one dependency that would link std into the library, through
# num-traits/std. The tests get a temporary copy of it with num-traits/libm
# instead. PROPTEST_CASES and the *.proptest-regressions files work as usual.
#
# Exits 1 if a test or the probe fails, if a backend runs no test, or if
# nothing matches a prefix. Writes only below a temporary directory under
# $TMPDIR (default: <repo>/target), which is removed on exit (KEEP_WORK=1
# keeps it, with one log per backend).
set -euo pipefail

usage() { sed -n '2,/^set -/p' "${BASH_SOURCE[0]}" | sed -e '$d' -e 's/^# \{0,1\}//'; }

for arg in "$@"; do
    case "$arg" in
        -h | --help) usage; exit 0 ;;
        -* | "") echo "usage: $0 [PREFIX...]" >&2; exit 2 ;;
    esac
done

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifest="$repo_root/Cargo.toml"
backends=(floating-point libm-math fixed-point integer-math cordic-math)
command -v cargo >/dev/null 2>&1 || { echo "error: 'cargo' not found on PATH" >&2; exit 2; }

# --- Choose the test files -------------------------------------------------
shopt -s nullglob
chosen=()
for prefix in "${@:-}"; do
    found=0
    for f in "$repo_root"/tests/*.rs; do
        name="$(basename "$f" .rs)"
        [[ "$name" == "$prefix"* ]] || continue
        found=1
        [[ " ${chosen[*]} " == *" $name "* ]] || chosen+=("$name")
    done
    if [ "$found" = 0 ]; then
        echo "error: no file in tests/ starts with '$prefix'" >&2
        exit 1
    fi
done

# The body of one table of Cargo.toml, without comments.
table() {
    awk -v head="[$1]" '
        /^\[/ { on = ($0 == head); next }
        on { sub(/[ \t]*#.*/, ""); if ($0 != "") print }
    ' "$manifest"
}

# Files that use a dev-dependency the outside crate does not have.
others="$(table dev-dependencies | sed -nE 's/^([A-Za-z0-9_-]+)[ \t]*=.*/\1/p' |
    grep -vx proptest | tr '-' '_' | paste -sd'|' -)"
tests=()
left_out=()
for name in "${chosen[@]}"; do
    dep=""
    if [ -n "$others" ]; then
        dep="$(grep -oE "^[^/]*\b($others)::" "$repo_root/tests/$name.rs" |
            grep -oE "($others)::" | head -n 1 || true)"
    fi
    if [ -n "$dep" ]; then
        left_out+=("$name: needs the dev-dependency ${dep%::}")
    else
        tests+=("$name")
    fi
done
[ ${#tests[@]} -gt 0 ] || { printf 'left out  %s\n' "${left_out[@]}"; echo "error: no test file left" >&2; exit 1; }

# --- Write the outside crate -----------------------------------------------
base="${TMPDIR:-$repo_root/target}"
mkdir -p "$base"
work="$(mktemp -d "$base/backend-outside.XXXXXX")"
# shellcheck disable=SC2317 # called by the trap
cleanup() {
    local pids
    pids="$(jobs -p)"
    # shellcheck disable=SC2086 # one word per process
    [ -z "$pids" ] || { kill $pids 2>/dev/null || true; wait || true; }
    if [ "${KEEP_WORK:-0}" = 1 ]; then echo "kept: $work"; else rm -rf "$work"; fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM
mkdir -p "$work/src" "$work/tests" "$work/docs"
: >"$work/src/lib.rs"

for name in "${tests[@]}"; do
    cp "$repo_root/tests/$name.rs" "$work/tests/"
    seeds="$repo_root/tests/$name.proptest-regressions"
    [ ! -f "$seeds" ] || cp "$seeds" "$work/tests/"
done
for dir in common robustness_support; do
    [ ! -d "$repo_root/tests/$dir" ] || cp -r "$repo_root/tests/$dir" "$work/tests/"
done
# tests/display_guide.rs includes this file.
cp "$repo_root/docs/DISPLAYS.md" "$work/docs/"
# tests/migration_examples.rs includes this file.
cp "$repo_root/docs/MIGRATION.md" "$work/docs/"
# A test of the private module in src/memory.rs reads the file with #[path].
# The empty lib.rs does not name it, so Cargo builds it only for such a test.
cp "$repo_root/src/memory.rs" "$work/src/"
# The same dependency versions as in the repository.
[ ! -f "$repo_root/Cargo.lock" ] || cp "$repo_root/Cargo.lock" "$work/"

# The path goes into a TOML string.
toml_root="${repo_root//\\/\\\\}"
toml_root="${toml_root//\"/\\\"}"

# The tests ask for the features of the crate they belong to, so the outside
# crate has the same features and passes each one on. Entries that are not
# features (optional dependencies) are dropped.
forward_features() {
    table features | tr '\n' ' ' | sed 's/\]/]\n/g' | awk '
        /=/ {
            name = $0; sub(/[ \t]*=.*/, "", name); gsub(/[ \t"]/, "", name)
            list = $0; sub(/^[^[]*\[/, "", list); sub(/\].*/, "", list); gsub(/[ \t"]/, "", list)
            order[++n] = name; items[name] = list
        }
        END {
            for (i = 1; i <= n; i++) {
                name = order[i]; line = ""
                count = split(items[name], part, ",")
                for (j = 1; j <= count; j++) if (part[j] in items) line = line "\"" part[j] "\", "
                if (name == "default") continue
                printf "%s = [%s\"embedded-charts/%s\"]\n", name, line, name
            }
        }'
}

{
    cat <<EOF
[package]
name = "backend-outside-tests"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
embedded-charts = { path = "$toml_root", default-features = false }
EOF
    table dependencies | grep -E '^(embedded-graphics|heapless)[ \t]*='
    # Tests also name types of `fixed`. It is optional in the library, but the
    # outside crate needs it under every backend that such a file builds for.
    table dependencies | grep -E '^fixed[ \t]*=' | sed -E 's/,[ \t]*optional[ \t]*=[ \t]*true//'
    table dev-dependencies | grep -E '^proptest[ \t]*='
    printf '\n[features]\n'
    forward_features
    cat <<'EOF'

[profile.dev]
debug = false
incremental = false

# Saves time in the property tests. Overflow checks and debug assertions stay
# on, as in `cargo test`.
[profile.dev.package."*"]
opt-level = 1

[workspace]
exclude = ["proptest"]
EOF
} >"$work/Cargo.toml"

# With base 2 and the range 1..2 a logarithmic scale is just log and powf.
probe=zz_own_maths_probe
cat >"$work/tests/$probe.rs" <<'EOF'
use embedded_charts::axes::scale::{LogarithmicScale, ScaleConfig, ScaleTransform};

#[test]
fn the_library_does_not_use_the_maths_of_std() {
    const N: u32 = 10_000;
    let scale = LogarithmicScale::new(ScaleConfig::new(1.0, 2.0), 2.0).unwrap();
    let (mut log, mut powf) = (0, 0);
    for i in 1..N {
        let t = i as f32 / N as f32;
        let own = scale.transform(1.0 + t).unwrap();
        log += u32::from(own.to_bits() != (1.0 + t).log(2.0).to_bits());
        let own = scale.inverse(t).unwrap();
        powf += u32::from(own.to_bits() != 2f32.powf(t).to_bits());
    }
    let report = format!("log differs from std in {log}, powf in {powf} of {} values", N - 1);
    std::fs::write(std::env::var("PROBE_REPORT").unwrap(), &report).unwrap();
    assert!(log > 0 && powf > 0, "the library uses std maths: {report}");
}
EOF

# All features that need neither std nor a backend other than $1.
features_for() {
    sed -n '/^\[features\]/,/^$/p' "$work/Cargo.toml" | awk -v own="$1" -v all="${backends[*]}" '
        function bad(f,    part, count, j) {
            if (f == "std" || (f in backend && f != own)) return 1
            count = split(items[f], part, ",")
            for (j = 1; j <= count; j++) if (part[j] in items && bad(part[j])) return 1
            return 0
        }
        BEGIN { count = split(all, names, " "); for (i = 1; i <= count; i++) backend[names[i]] }
        / = \[/ {
            name = $1; list = $0
            sub(/^[^[]*\[/, "", list); sub(/\].*/, "", list); gsub(/[ "]/, "", list)
            order[++n] = name; items[name] = list
        }
        END { for (i = 1; i <= n; i++) if (!bad(order[i])) { printf "%s%s", sep, order[i]; sep = "," } }'
}

# --- Run -------------------------------------------------------------------
# One target directory: cargo builds one backend after the other in it, sharing
# the dependencies, while the tests of finished backends already run.
export CARGO_TARGET_DIR="$work/target" CARGO_TERM_COLOR=never
unset CARGO_BUILD_TARGET
cd "$work"
resolve() {
    if ! cargo metadata --format-version 1 >"$work/metadata.json" 2>"$work/metadata.log"; then
        cat "$work/metadata.log" >&2
        echo "error: cannot resolve the outside crate" >&2
        exit 1
    fi
}
resolve
proptest_manifest="$(grep -oE '"manifest_path":"[^"]*/proptest-[0-9][^/"]*/Cargo\.toml"' "$work/metadata.json" |
    head -n 1 | cut -d'"' -f4 || true)"
[ -f "$proptest_manifest" ] || { echo "error: the sources of proptest were not found" >&2; exit 1; }
cp -r "$(dirname "$proptest_manifest")" "$work/proptest"
chmod -R u+w "$work/proptest"
# If a later version enables std in another way, the probe fails.
sed -i 's|"num-traits/std"|"num-traits/libm"|' "$work/proptest/Cargo.toml"
printf '\n[patch.crates-io]\nproptest = { path = "proptest" }\n' >>Cargo.toml
resolve

targets=(--test "$probe")
for name in "${tests[@]}"; do targets+=(--test "$name"); done

echo "test files: ${#tests[@]} of $(find "$repo_root/tests" -maxdepth 1 -name '*.rs' | wc -l)"
PROBE_REPORT="$work/control.probe" cargo test --features std --test "$probe" >"$work/control.log" 2>&1 &
control_pid=$!
pids=()
for backend in "${backends[@]}"; do
    features="$(features_for "$backend")"
    echo "$backend: features $features"
    PROBE_REPORT="$work/$backend.probe" cargo test --no-fail-fast --features "$features" \
        "${targets[@]}" >"$work/$backend.log" 2>&1 &
    pids+=($!)
done

failed=0
echo
if wait "$control_pid"; then
    echo "control: FAIL, the probe does not notice std maths" >&2
    failed=1
elif grep -q 'the library uses std maths' "$work/control.log"; then
    echo "control: ok, the probe notices std maths"
else
    tail -n 20 "$work/control.log" >&2
    echo "control: FAIL, the probe did not run with the feature std" >&2
    failed=1
fi

# "<file> <passed> <failed> <ignored>" per test file, "crashed" without a result.
summary() {
    awk '
        function flush() { if (file != "") print file, "crashed" }
        /^ +Running tests\// { flush(); file = $2; sub(/^tests\//, "", file); sub(/\.rs$/, "", file); next }
        /^test result:/ && file != "" { print file, $4, $6, $8; file = "" }
        END { flush() }
    ' "$1"
}

rows=()
for i in "${!backends[@]}"; do
    backend="${backends[i]}"
    log="$work/$backend.log"
    status=0
    wait "${pids[i]}" || status=$?
    summary "$log" >"$work/$backend.txt"
    read -r run bad ignored crashed files < <(awk -v probe="$probe" '
        $1 == probe { next }
        $2 == "crashed" { crashed++; next }
        { run += $2 + $3; bad += $3; ignored += $4; if ($2 + $3 > 0) files++ }
        END { print run + 0, bad + 0, ignored + 0, crashed + 0, files + 0 }' "$work/$backend.txt")
    result=PASS
    maths="own"
    if ! grep -qE "^$probe 1 0 " "$work/$backend.txt"; then
        result=FAIL
        if grep -q 'the library uses std maths' "$log"; then maths="STD"; else maths="unknown"; fi
    fi
    if [ "$status" -ne 0 ] || [ "$run" -eq 0 ]; then result=FAIL; fi
    [ "$result" = PASS ] || failed=1
    rows+=("$(printf '%-15s %6d %7d %8d %8d %6d  %-7s %s' "$backend" "$run" "$bad" "$ignored" "$crashed" "$files" "$maths" "$result")")

    echo
    echo "== $backend"
    [ ! -f "$work/$backend.probe" ] || echo "probe: $(cat "$work/$backend.probe")"
    if [ "$maths" = STD ]; then echo "error: the library uses std maths, so these results do not count" >&2; fi
    if [ "$run" -eq 0 ]; then echo "error: no test ran" >&2; fi
    # Files without a test: say which condition switched them off.
    while read -r name; do
        gate="$(awk '
            /^#!\[cfg\(/ { on = 1 }
            on { sub(/^[ \t]+/, ""); printf "%s%s", $0, (/,$/ ? " " : "") }
            on && /\)\]$/ { exit }' "$work/tests/$name.rs")"
        echo "left out  $name: ${gate:-all its tests are switched off or ignored}"
    done < <(awk '$2 != "crashed" && $2 + $3 == 0 { print $1 }' "$work/$backend.txt")
    awk '$2 == "crashed" { print "crashed   " $1 }' "$work/$backend.txt"
    if [ "$status" -ne 0 ]; then
        # The message of each failed test, or the compiler errors.
        awk '
            /^failures:$/ { block++; on = (block % 2 == 1); next }
            /^test result:/ { block = 0; on = 0 }
            / Running tests\// { print "in " $2 }
            on && NF' "$log" | awk '/^in / { head = $0; next } head != "" { print head; head = "" } { print "    " $0 }'
        grep -qE '^ +Finished ' "$log" || grep -E -A6 '^error' "$log" | head -n 60 || true
    fi
done

echo
for entry in "${left_out[@]}"; do echo "left out  $entry"; done
for name in "${tests[@]}"; do
    count="$(grep -cE '^[ \t]*#\[cfg\(feature = "std"\)\]' "$work/tests/$name.rs" || true)"
    [ "$count" = 0 ] || echo "left out  $name: $count single item(s) behind cfg(feature = \"std\")"
done

echo
printf '%-15s %6s %7s %8s %8s %6s  %-7s %s\n' backend tests failed ignored crashed files maths result
printf '%s\n' "${rows[@]}"
echo
if [ "$failed" -ne 0 ]; then echo "RESULT: FAIL"; exit 1; fi
echo "RESULT: PASS"
