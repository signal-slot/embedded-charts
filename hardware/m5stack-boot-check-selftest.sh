#!/usr/bin/env bash
# Proves that hardware/m5stack-boot-check.sh passes on the unchanged tree and
# fails, for the right reason, when a fault is planted in the firmware.
#
#   hardware/m5stack-boot-check-selftest.sh [SCRIPT]
#
# SCRIPT is the check to test (default: the one next to this file), for example
# an older version of it.
#
# Everything happens in a scratch copy of the tracked files under $TMPDIR
# (default: target/ of the repository); the checkout is only read. All cases
# share one build directory. It starts with a copy of the target/ directories of
# hardware/m5stack-core-basic and hardware/kernel-reference if they exist,
# which saves building the dependencies again. With them it takes four to eight
# minutes on four CPUs, without them several more. The cases that are about the
# build or the host's checksum let the check build. The other faults go into one
# firmware, each behind a digit that is then set in a copy of the ELF: linking
# takes far longer than booting. With digit 0 that firmware must pass, so a case
# can only fail because of its own fault. Those copies boot at the same time, up
# to three.
#
# Needs git and what m5stack-boot-check.sh needs without an ELF argument; its
# QEMU_XTENSA and QEMU_CACHE_DIR work here too. The wrong-backend case may
# download a crate. No board is used.
#
# Exit codes: 0 every case behaved as expected; 1 one did not, or a fault could
# not be planted; 2 a tool is missing or the arguments are wrong.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/.." && pwd)

if [ $# -gt 1 ] || { [ $# -eq 1 ] && [ ! -f "$1" ]; }; then
    echo "usage: ${0##*/} [SCRIPT]" >&2
    exit 2
fi
command -v git >/dev/null || { echo "missing tool: git" >&2; exit 2; }

# Absolute, because cargo runs in other directories and gets paths below it.
case ${TMPDIR:-/} in /*) ;; *) export TMPDIR=$PWD/$TMPDIR ;; esac
mkdir -p "${TMPDIR:-$root/target}"
work=$(mktemp -d "${TMPDIR:-$root/target}/m5-boot-selftest.XXXXXX")
cleanup() {
    local rc=$? pids
    pids=$(jobs -p)
    # shellcheck disable=SC2086
    [ -z "$pids" ] || kill $pids 2>/dev/null || true
    wait || true
    rm -rf "$work"
    exit "$rc"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

broken() {
    echo "FAIL: $1" >&2
    exit 1
}

# ----------------------------------------------------------- scratch copy
tree=$work/tree
out=$work/out
mkdir "$tree" "$out" "$work/orig"
git -C "$root" ls-files -z |
    while IFS= read -r -d '' f; do
        if [ -e "$root/$f" ]; then printf '%s\0' "$f"; fi
    done | tar -C "$root" --null -T - -cf - | tar -C "$tree" -xf -
cp "${1:-$here/m5stack-boot-check.sh}" "$tree/hardware/m5stack-boot-check.sh"

check=$tree/hardware/m5stack-boot-check.sh
crate=$tree/hardware/m5stack-core-basic
main=$crate/src/main.rs
switches=$crate/src/switches.rs
manifest=$crate/Cargo.toml
lock=$crate/Cargo.lock
cp "$main" "$switches" "$manifest" "$lock" "$work/orig/"

target=$work/target
mkdir "$target"
for t in m5stack-core-basic kernel-reference; do
    if [ -d "$here/$t/target" ]; then cp -a "$here/$t/target/." "$target/"; fi
done
built=$target/xtensa-esp32-none-elf/release/m5stack-core-basic-demo
unset CARGO_BUILD_TARGET_DIR
export CARGO_TARGET_DIR=$target BOOT_TIMEOUT=10 ANSWER_TIMEOUT=10
if ! command -v xtensa-esp32-elf-gcc >/dev/null &&
    [ -f "${ESPUP_EXPORT_FILE:-$HOME/export-esp.sh}" ]; then
    # shellcheck disable=SC1090
    . "${ESPUP_EXPORT_FILE:-$HOME/export-esp.sh}"
fi

# ------------------------------------------------------------------ cases
names=()
failed=0

# run_check <case> <command...>: leaves <case>.txt, .log and .rc in $out.
run_check() {
    local name=$1 rc=0
    shift
    BOOT_LOG=$out/$name.log "$@" >"$out/$name.txt" 2>&1 || rc=$?
    echo "$rc" >"$out/$name.rc"
}

# expect <case> <exit status> <extended regex for a line of the output>
expect() {
    names+=("$1")
    printf '%s\n' "$2" >"$out/$1.want"
    printf '%s\n' "$3" >"$out/$1.pattern"
}

# plant <file> <sed script>: edits the scratch copy and requires a change.
plant() {
    cp "$1" "$work/before"
    sed -i "$2" "$1"
    if cmp -s "$1" "$work/before"; then broken "the edit of ${1##*/} changed nothing: $2"; fi
}

# The unchanged sources, with new times so that cargo sees the change.
restore() {
    cp "$work/orig/main.rs" "$main"
    cp "$work/orig/switches.rs" "$switches"
    cp "$work/orig/Cargo.toml" "$manifest"
    cp "$work/orig/Cargo.lock" "$lock"
}

# build <what>: builds the planted firmware into $built.
build() {
    (cd "$crate" && cargo +esp build -q --release --locked) >"$out/build.txt" 2>&1 || {
        cat "$out/build.txt" >&2
        broken "$1 does not build"
    }
}

# background <case> <command...>: run_check, at most three at a time.
background() {
    while [ "$(jobs -rp | wc -l)" -ge 3 ]; do wait -n || true; done
    run_check "$@" &
}

# fault <case> <digit>: checks the planted firmware with one fault turned on.
fault() {
    LC_ALL=C sed "s/planted-fault=0/planted-fault=$2/" "$work/faults.elf" >"$work/$1.elf"
    [ "$(LC_ALL=C grep -aoc "planted-fault=$2" "$work/$1.elf")" = 1 ] ||
        broken "case '$1': the fault cannot be turned on in the ELF"
    background "$1" bash "$check" "$work/$1.elf"
}

echo "testing ${1:-$here/m5stack-boot-check.sh}"

# ---------------------------------------------------------- unchanged tree
expect unchanged 0 '^OK: started'
run_check unchanged bash "$check"
if [ "$(cat "$out/unchanged.rc")" = 2 ]; then
    cat "$out/unchanged.txt" >&2
    exit 2
fi
[ -f "$built" ] || broken "the unchanged tree built no $built"
cp "$built" "$work/good.elf"

expect given-elf 0 '^OK: started'
background given-elf bash "$check" "$work/good.elf"

# --------------------------------------------- arguments and missing tools
expect empty-argument 2 '^usage: '
run_check empty-argument bash "$check" ""

# without <case> <tool>: the check with a PATH that lacks one tool.
without() {
    local t path
    mkdir "$work/bin-$2"
    for t in awk bash cargo cat cp curl dd dirname espflash grep head mkdir mkfifo mktemp mv rm sed \
        sha256sum sleep sort tail tar timeout tr uname uniq wc xz; do
        [ "$t" != "$2" ] || continue
        path=$(type -P "$t") || continue
        ln -s "$path" "$work/bin-$2/$t"
    done
    expect "$1" 2 "^missing tool: $2\$"
    background "$1" env -u QEMU_XTENSA PATH="$work/bin-$2" bash "$check" "$work/good.elf"
}
without no-head head
if [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ]; then without no-tar tar; fi

# ------------------------------------------------- cases the check builds
# The target directory set the other way, with nothing in the crate's target/.
expect build-target-dir 0 '^OK: started'
run_check build-target-dir env -u CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR="$target" bash "$check"

# Without an ELF, because only then is the log compared with the host's values.
expect relative-tmpdir 0 '^OK: started'
run_check relative-tmpdir env TMPDIR="$(realpath --relative-to=. "$work")" bash "$check"

# The good program above stays in the build directory under its old name.
expect old-elf 1 '^FAIL: the firmware panicked$'
plant "$manifest" 's/^name = "m5stack-core-basic-demo"/name = "m5stack-core-basic-new"/'
plant "$lock" 's/^name = "m5stack-core-basic-demo"/name = "m5stack-core-basic-new"/'
plant "$main" 's/^    write_banner(BOARD/    if core::hint::black_box(true) { panic!("planted"); }\n&/'
run_check old-elf bash "$check"
[ -f "$built" ] || broken "case 'old-elf': the old program is gone"
restore

expect fnv-esp32-only 1 "^FAIL: the checksums differ from the host's"
plant "$switches" 's/^    hash.bytes(&acc.to_le_bytes());/    #[cfg(target_arch = "xtensa")]\n    let acc = acc ^ 1;\n&/'
run_check fnv-esp32-only bash "$check"
restore

# k_cos with platform=math is a variant that only the kernel commands run: every
# other comparison passes.
expect fnv-k-cos-math 1 '^FAIL: the kernel checksums differ from hardware/m5stack-kernels/expected.txt'
plant "$switches" 's/^        _ => scalar(s, Math::cos, hash),/        _ => scalar(s, |x| Math::cos(x) + 1.0, hash),/'
run_check fnv-k-cos-math bash "$check"
restore

# Both give the same checksums as the unchanged firmware: only the times of the
# emulator show them. The check reads those only without an ELF.
expect switch-no-effect 1 '^FAIL: kernel times: k_line native none \(us=[0-9]+\) is within 0\.5 % of k_line - tft '
plant "$switches" 's/^                (Rend::Tft, _) => shapes_tft(s, &mut hash),/                (Rend::Tft, _) => shapes_platform::<ESP32Platform>(s, \&mut hash),/'
run_check switch-no-effect bash "$check"
restore

expect kernel-untimed 1 '^FAIL: kernel times: k_[a-z]+ .*, the kernel was not timed$'
plant "$switches" 's/^        if s\.is_shape() {$/        let early = t0.elapsed().as_micros();\n&/'
plant "$switches" 's/^        (true, t0\.elapsed()\.as_micros(), hash\.value())$/        (true, early, hash.value())/'
run_check kernel-untimed bash "$check"
restore

# ---------------------------------------- faults in one firmware, as ELFs
# fault(n): is digit n set in this ELF? Volatile, so that it is read at run time.
cat >>"$main" <<'RUST'

fn fault(n: u8) -> bool {
    static FAULT: [u8; 15] = *b"planted-fault=0";
    // SAFETY: a plain static.
    let digits = unsafe { core::ptr::read_volatile(&raw const FAULT) };
    digits[14] == b'0' + n
}
RUST

expect fnv-two 1 '^FAIL: the 2 runs of k_sqrt have different checksums$'
plant "$switches" 's/^            let fnv = hex8(fnv);/            let fnv = hex8(if crate::fault(1) { fnv ^ i } else { fnv });/'

expect list-lost 1 "^FAIL: 'list' does not name k_line\$"
plant "$switches" 's/out.write(b"SCN k_line lines=64 [^;]*;/if !crate::fault(2) { & }/'

expect list-cut 1 "^FAIL: 'list' does not name k_sin\$"
plant "$switches" 's/out.write(b"SCN k_sin n=2048 [^;]*;/if crate::fault(3) { out.write(b"SCN k_si\\n"); } else { & }/'

expect err-behind-cut 1 "^FAIL: ERR after 'list'\$"
plant "$switches" 's/out.write(b"SCN k_sin n=2048 [^;]*;/if crate::fault(4) { out.write(b"SCN k_sin n=2ERR planted\\n"); } else { & }/'

expect ready-cut 1 '^FAIL: READY does not end with backend=floating-point$'
plant "$main" 's/^    write_banner(BOARD, &mut out);/    if fault(5) { out.write(b"READY board=m5stack-core-basic backend=floa\\n"); } else { & }/'

expect restart-before 1 '^FAIL: the firmware restarted$'
plant "$main" 's/^    if fault(5)/    if fault(6) \&\& esp_hal::system::reset_reason() == Some(esp_hal::rtc_cntl::SocResetReason::ChipPowerOn) { esp_hal::system::software_reset(); }\n&/'

# The next command is lost in the restart, or answered by the new start.
expect restart-after 1 "^FAIL: (the firmware restarted|no END within [0-9]+ s after 'std')\$"
plant "$switches" '/^        out.write(b"END n=");/,/^    }/s/^        out.write(b"\\n");/&\n        if crate::fault(7) { esp_hal::system::software_reset(); }/'

build "the firmware with the planted faults"
cp "$built" "$work/faults.elf"
restore

expect no-fault-on 0 '^OK: started'
fault restart-after 7
fault no-fault-on 0
fault fnv-two 1
fault list-lost 2
fault list-cut 3
fault err-behind-cut 4
fault ready-cut 5
fault restart-before 6

# ---------------------------------------------------------- wrong backend
expect backend 1 '^FAIL: READY does not end with backend=floating-point$'
plant "$manifest" '/^chart-bench/s/"floating-point"/"libm-math"/'
(cd "$crate" && cargo +esp update -q -w) || broken "case 'backend': cargo cannot update Cargo.lock"
build "the firmware of case 'backend'"
cp "$built" "$work/backend.elf"
background backend bash "$check" "$work/backend.elf"

wait

# ---------------------------------------------------------------- results
for name in "${names[@]}"; do
    rc=$(cat "$out/$name.rc")
    want=$(cat "$out/$name.want")
    problem=
    if [ "$rc" != "$want" ]; then
        problem="exit $rc, want $want"
    elif ! grep -qE -f "$out/$name.pattern" "$out/$name.txt"; then
        problem="exit $rc for another reason"
    fi
    # The emulator must have restarted, or the case shows something else.
    case $name in backend)
        grep -q 'backend=libm-math' "$out/$name.log" ||
            problem="${problem:+$problem; }the log does not name libm-math"
        ;;
    restart-*)
        starts=$(tr -d '\r' <"$out/$name.log" | grep -cE '^(rst:0x|READY )') || true
        [ "$starts" -gt 2 ] || problem="${problem:+$problem; }the log shows no restart"
        ;;
    esac
    said=$(grep -E '^(FAIL: |OK: |usage: |missing tool: )' "$out/$name.txt" | head -n 1) || true
    if [ -z "$problem" ]; then
        echo "ok   $name: exit $rc, $said"
    else
        echo "FAIL $name: $problem; want a line matching '$(cat "$out/$name.pattern")'"
        tail -n 12 "$out/$name.txt" | tr -d '\r' | sed 's/^/     | /'
        failed=$((failed + 1))
    fi
done
if [ "$failed" != 0 ]; then
    echo "$failed of ${#names[@]} cases failed" >&2
    exit 1
fi
echo "all ${#names[@]} cases behaved as expected (emulator, not a board)"
