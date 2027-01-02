#!/usr/bin/env bash
# Runs the unchanged FRDM-MCXA153 firmware on an emulated Cortex-M33 (QEMU
# mps2-an505, FPU and DSP off) and compares fnv and lit of every kernel run
# with expected.txt. Then it compares the chart commands with the host reference
# (chart-bench), limits every stack= value and checks the answer to an over-long
# line. A pass is not an on-board result, and the cycle counts in the log are
# not measurements. QEMU runs with -icount, so they follow executed
# instructions: where a kernel's checksum is the same with its switch off and
# on, their difference shows that the switch changed the code path.
# Before the build, settings-check.sh compares the build settings of this crate
# with the firmware's.
#
#   check.sh                             build, run in QEMU, compare
#   check.sh --compare LOG [EXPECTED]    compare a saved log only
#
# Environment: LOG=<file> saves the emulator's output, QEMU=<program> replaces
# qemu-system-arm, QEMU_TIMEOUT=<seconds> (a whole number above 0, default 60).
# A CARGO_TARGET_DIR, relative to the caller, gets one subdirectory per
# checkout. CARGO_PROFILE_* and rustflags from the caller are not used. The
# release profile is that of Cargo.toml: a Cargo configuration file that adds to
# it stops the check. The emulator's output is limited to 1 MiB.
#
# Exit status: 0 everything matches; 1 a wrong value, a missing or extra run or
# answer, a switch without effect, a stack= value missing or over the limit, an
# unexpected ERR, PANIC, HARDFAULT, a timeout, too much output, or a build or
# QEMU failure; 2 a tool is missing, QEMU is older than 6.0, a Cargo
# configuration file has a release profile setting that cannot be overridden (or
# Cargo accepts the file and this script cannot read it), or wrong usage.
# 129, 130 or 143 if stopped by SIGHUP, SIGINT or SIGTERM.
#
# Needs: cargo, the Rust target thumbv8m.main-none-eabi, qemu-system-arm 6.0 or
# later, timeout, python3 3.11 or later. --compare needs only cargo, for the
# host reference.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
target=thumbv8m.main-none-eabi
# `run 25` in rtt-target/src/lib.rs.
runs=25
# A stack= value of this many bytes or more fails. An overflowing run can still
# report ok=1, so this and the comparisons are the only signs of an overflow.
stack_limit=8192
# One byte longer than the firmware accepts.
long_line=$(printf 'x%.0s' {1..81})
# The end of COMMANDS in rtt-target/src/lib.rs, from `std` on, in order.
chart_commands=(
    "std"
    "run kind=line n=1"
    "run kind=line n=256"
    "run kind=bar n=256"
    "run kind=pie n=16 radius=1"
    "run kind=pie n=16 radius=32"
    "scn line"
    "run 2"
    "$long_line"
    "run kind=bar n=1"
)

fail() {
    echo "check.sh: $*" >&2
    exit 1
}

missing() {
    echo "check.sh: $* not found" >&2
    exit 2
}

usage() {
    echo "usage: check.sh [--compare <log> [<expected>]]" >&2
    exit 2
}

# compare LOG EXPECTED: prints one MATCH or DIFF line per variant of EXPECTED
# and returns 1 on any difference.
compare() {
    local log=$1 expected=$2 status=0 line key i
    local scn opt val fnv lit rest bad variants=0 ready=0 done_=0
    local cmd="" long_answered=0
    local -A got=() cyc=() least=() sum=() switch=([sqrt]=off [sin]=off [cos]=off [line]=off [rect]=off)
    local run_re='^RUN (scn=[a-z_]+ sqrt=[a-z]+ sin=[a-z]+ cos=[a-z]+ line=[a-z]+ rect=[a-z]+ i=[0-9]+) cycles=([0-9]+) stack=[0-9]+ (fnv=[0-9a-f]{8} lit=[0-9]+)$'
    [ -r "$log" ] || fail "cannot read $log"
    [ -r "$expected" ] || fail "cannot read $expected"

    while IFS= read -r line || [ -n "$line" ]; do
        line=${line%$'\r'}
        # Lines that compare_charts checks. Only one ERR is expected: the
        # first answer to the over-long line.
        case $line in
        "# cmd: "*) cmd=${line#"# cmd: "} ;;
        "ERR line too long")
            if [ "$cmd" = "$long_line" ] && [ "$long_answered" -eq 0 ]; then
                long_answered=1
                continue
            fi
            ;;
        "RUN scn=line "*) continue ;;
        esac
        case $line in
        *PANIC* | *HARDFAULT* | *"ERR "*)
            echo "DIFF the log has: $line"
            status=1
            ;;
        "READY frdm-mcxa153") ready=1 ;;
        "# commands done") done_=1 ;;
        esac
        if [[ $line =~ $run_re ]]; then
            key=${BASH_REMATCH[1]}
            if [ -n "${got[$key]:-}" ]; then
                echo "DIFF extra run: $line"
                status=1
            fi
            cyc[$key]=${BASH_REMATCH[2]}
            got[$key]=${BASH_REMATCH[3]}
        elif [[ $line == *"RUN scn="* ]]; then
            echo "DIFF damaged RUN line: $line"
            status=1
        fi
    done <"$log"

    if [ "$ready" -eq 0 ]; then
        echo "DIFF no 'READY frdm-mcxa153' line: the firmware did not start"
        status=1
    fi
    if [ "$done_" -eq 0 ]; then
        echo "DIFF no '# commands done' line: the run did not finish"
        status=1
    fi

    while read -r scn opt val fnv lit rest || [ -n "$scn" ]; do
        case $scn in '' | '#'*) continue ;; esac
        [[ $scn =~ ^k_[a-z]+$ && $opt =~ ^(sqrt|sin|cos|line|rect)$ &&
            $val =~ ^(on|off)$ && $fnv =~ ^[0-9a-f]{8}$ && $lit =~ ^[0-9]+$ &&
            -z $rest ]] || fail "bad line in $expected: $scn $opt $val $fnv $lit $rest"
        variants=$((variants + 1))
        switch[$opt]=$val
        bad=""
        local min=""
        for ((i = 0; i < runs; i++)); do
            key="scn=$scn sqrt=${switch[sqrt]} sin=${switch[sin]} cos=${switch[cos]}"
            key+=" line=${switch[line]} rect=${switch[rect]} i=$i"
            if [ -z "${got[$key]:-}" ]; then
                bad="missing run: $key"
            elif [ "${got[$key]}" != "fnv=$fnv lit=$lit" ]; then
                bad="run i=$i: expected fnv=$fnv lit=$lit, got ${got[$key]}"
            elif [ -z "$min" ] || [ "${cyc[$key]}" -lt "$min" ]; then
                min=${cyc[$key]}
            fi
            unset 'got[$key]'
            [ -z "$bad" ] || break
        done
        # After a DIFF, the variant's other runs are not extra ones.
        for ((i = 0; i < runs; i++)); do
            key="scn=$scn sqrt=${switch[sqrt]} sin=${switch[sin]} cos=${switch[cos]}"
            key+=" line=${switch[line]} rect=${switch[rect]} i=$i"
            unset 'got[$key]'
        done
        if [ -z "$bad" ]; then
            echo "MATCH $scn $opt=$val fnv=$fnv lit=$lit ($runs runs)"
            least["$scn $val"]=$min
            sum["$scn $val"]="$fnv $lit"
        else
            echo "DIFF $scn $opt=$val: $bad"
            status=1
        fi
    done <"$expected"

    # Equal checksums cannot show a switch that has no effect; the lowest
    # -icount cycle counts can. More than 2 % apart counts as a different path.
    local off on diff
    for key in "${!least[@]}"; do
        [[ $key == *" off" ]] || continue
        scn=${key% off}
        [ "${sum["$scn on"]-}" = "${sum[$key]}" ] || continue
        off=${least[$key]}
        on=${least["$scn on"]}
        diff=$((on > off ? on - off : off - on))
        if [ $((diff * 50)) -le "$off" ]; then
            echo "DIFF $scn: switch without effect (lowest cycles off=$off on=$on)"
            status=1
        fi
    done

    for key in "${!got[@]}"; do
        echo "DIFF extra run: $key ${got[$key]}"
        status=1
    done
    if [ "$variants" -eq 0 ]; then
        echo "DIFF no variants in $expected"
        status=1
    fi

    if [ "$status" -eq 0 ]; then
        echo "== all $variants variants match"
    else
        echo "== differences found" >&2
    fi
    return "$status"
}

# reference COMMAND: what the board should print for COMMAND, computed on the
# host. From hardware/, so that this crate's .cargo/config.toml (the firmware's
# target) does not apply.
reference() {
    local -a words
    read -r -a words <<<"$1"
    (cd "$here/.." && cargo run -q --locked --manifest-path chart-bench/Cargo.toml \
        --target-dir "${CARGO_TARGET_DIR:-chart-bench/target}" \
        --example reference -- frdm-mcxa153 "${words[@]}")
}

board_re='^RUN board=frdm-mcxa153 (name=[a-z0-9]+ kind=[a-z]+ n=[0-9]+ radius=[0-9]+) reps=[0-9]+ (ok=[01]) cycles=[^ ]+ us=[^ ]+ stack=[^ ]+ (draw=[0-9a-f]{8} fnv=[0-9a-f]{8} lit=[0-9]+)$'

# board_fields LINE: the fields of a chart RUN line that must equal the host's.
board_fields() {
    [[ $1 =~ $board_re ]] || return 1
    echo "${BASH_REMATCH[1]} ${BASH_REMATCH[2]} ${BASH_REMATCH[3]}"
}

# check_stack LOG: every RUN line needs a stack= value below stack_limit.
check_stack() {
    local line value largest=0 count=0 status=0
    local stack_re=' stack=([0-9]+)( |$)'
    while IFS= read -r line || [ -n "$line" ]; do
        line=${line%$'\r'}
        [[ $line == *"RUN scn="* || $line == *"RUN board="* ]] || continue
        if ! [[ $line =~ $stack_re ]]; then
            echo "DIFF no stack= value: $line"
            status=1
            continue
        fi
        value=${BASH_REMATCH[1]}
        count=$((count + 1))
        if [ "${#value}" -gt 9 ] || [ "$((10#$value))" -ge "$stack_limit" ]; then
            echo "DIFF stack=$value is not below $stack_limit: $line"
            status=1
        elif [ "$((10#$value))" -gt "$largest" ]; then
            largest=$((10#$value))
        fi
    done <"$1"
    if [ "$count" -eq 0 ]; then
        echo "DIFF no stack= value in the log"
        status=1
    fi
    if [ "$status" -eq 0 ]; then
        echo "== all $count stack values are below $stack_limit (largest $largest)"
    fi
    return "$status"
}

# compare_charts LOG: from `# cmd: std` on, the commands must be
# chart_commands, each with its expected answer.
compare_charts() {
    local log=$1 line cmd="" n=-1 i status=0 before bad text ref
    local line32="" want got
    local -a answers=() seen=() expected actual
    [ -r "$log" ] || fail "cannot read $log"

    # answers[n] holds the output lines of seen[n], one per line.
    while IFS= read -r line || [ -n "$line" ]; do
        line=${line%$'\r'}
        case $line in
        "# cmd: "*)
            cmd=${line#"# cmd: "}
            if [ "$n" -ge 0 ] || [ "$cmd" = "${chart_commands[0]}" ]; then
                n=$((n + 1))
                seen[n]=$cmd
                answers[n]=""
            fi
            ;;
        "#"*) ;;
        *)
            if [ "$n" -ge 0 ]; then
                answers[n]+=$line$'\n'
            elif [[ $line == *"RUN board="* ]]; then
                echo "DIFF chart line before the chart commands: $line"
                status=1
            fi
            ;;
        esac
    done <"$log"

    # The standard line chart, for the runs of `scn line`.
    text=$(reference std) || fail "the host reference failed for: std"
    while IFS= read -r line; do
        if [[ $line == *" name=line32 "* && $line =~ $board_re ]]; then
            line32=${BASH_REMATCH[3]#* }
        fi
    done <<<"$text"
    [ -n "$line32" ] || fail "the host reference has no line32 line"

    for ((i = 0; i < ${#chart_commands[@]}; i++)); do
        cmd=${chart_commands[i]}
        before=$status
        if [ "${seen[i]-}" != "$cmd" ]; then
            echo "DIFF chart command $((i + 1)): expected '$cmd', got '${seen[i]-nothing}'"
            status=1
            continue
        fi
        actual=()
        [ -z "${answers[i]}" ] || mapfile -t actual <<<"${answers[i]%$'\n'}"

        expected=()
        case $cmd in
        "scn line") expected=("OK scn=line" "END") ;;
        "run 2") expected=("RUN scn=line i=0 $line32" "RUN scn=line i=1 $line32" "END n=2") ;;
        "$long_line") expected=("ERR line too long" "END") ;;
        *)
            ref=$(reference "$cmd") || fail "the host reference failed for: $cmd"
            while IFS= read -r line; do
                case $line in
                "READY "*) ;;
                "RUN "*)
                    want=$(board_fields "$line") || fail "unexpected reference line: $line"
                    expected+=("RUN $want")
                    ;;
                *) expected+=("$line") ;;
                esac
            done <<<"$ref"
            [[ ${expected[0]-} == "RUN "* ]] ||
                fail "the host reference draws nothing for: $cmd"
            ;;
        esac

        bad=""
        for ((n = 0; n < ${#expected[@]} || n < ${#actual[@]}; n++)); do
            want=${expected[n]-nothing}
            got=${actual[n]-nothing}
            line=$got
            if [[ $cmd == "run 2" && $line =~ ^RUN\ scn=line\ .*\ (i=[0-9]+)\ cycles=[0-9]+\ stack=[0-9]+\ (fnv=[0-9a-f]{8}\ lit=[0-9]+)$ ]]; then
                got="RUN scn=line ${BASH_REMATCH[1]} ${BASH_REMATCH[2]}"
            elif [[ $line == "RUN board="* ]] && got=$(board_fields "$line"); then
                got="RUN $got"
            else
                got=$line
            fi
            if [ "$got" != "$want" ]; then
                bad="expected '$want', got '$got'"
                break
            fi
        done
        if [ -n "$bad" ]; then
            echo "DIFF chart '$cmd': $bad"
            status=1
        elif [ "$status" -eq "$before" ]; then
            if [ "$cmd" = "$long_line" ]; then
                echo "MATCH line of ${#cmd} bytes: ERR line too long, END"
            else
                for want in "${expected[@]}"; do
                    [[ $want != "RUN "* ]] || echo "MATCH chart '$cmd': ${want#RUN }"
                done
            fi
        fi
    done
    for ((i = ${#chart_commands[@]}; i < ${#seen[@]}; i++)); do
        echo "DIFF extra command: ${seen[i]}"
        status=1
    done

    if [ "$status" -eq 0 ]; then
        echo "== all chart commands match the host reference"
    else
        echo "== chart differences found" >&2
    fi
    return "$status"
}

# compare_all LOG EXPECTED: kernels, charts and stack, reported separately.
compare_all() {
    local status=0
    echo "== kernels, compared with ${2##*/}"
    compare "$1" "$2" || status=1
    echo "== charts, compared with the host reference"
    compare_charts "$1" || status=1
    echo "== stack"
    check_stack "$1" || status=1
    return "$status"
}

# In a shared target directory, another checkout can replace the ELF or the host
# reference before it is run. So each checkout gets its own directory there. A
# relative CARGO_TARGET_DIR is relative to the caller.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    command -v cksum >/dev/null || missing cksum
    case $CARGO_TARGET_DIR in /*) ;; *) CARGO_TARGET_DIR=$PWD/$CARGO_TARGET_DIR ;; esac
    checkout=$(printf %s "$here" | cksum)
    export CARGO_TARGET_DIR=$CARGO_TARGET_DIR/qemu-frdm-${checkout%% *}
fi
# Newer cargo can keep intermediate files elsewhere, shared between checkouts.
export CARGO_BUILD_BUILD_DIR=${CARGO_TARGET_DIR:-$here/target}
# The caller's profile settings must not change what is built.
for var in "${!CARGO_PROFILE_@}"; do unset "$var"; done
export CARGO_INCREMENTAL=0

# A signal must end the run with a failure, also while a child handles it.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

if [ "$#" -gt 0 ]; then
    if [ "$1" != --compare ] || [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
        usage
    fi
    command -v cargo >/dev/null || missing cargo
    # Relative paths are the caller's; reference() changes directory itself.
    status=0
    compare_all "$2" "${3:-$here/expected.txt}" || status=1
    exit "$status"
fi

qemu=${QEMU:-qemu-system-arm}
qemu_timeout=${QEMU_TIMEOUT:-60}
# Bytes; `ulimit -f` below counts KiB.
log_limit=$((1024 * 1024))

# 0 would switch the limit off.
if ! [[ $qemu_timeout =~ ^0*[1-9][0-9]*$ ]]; then
    echo "check.sh: QEMU_TIMEOUT must be a whole number of seconds above 0" >&2
    exit 2
fi

for tool in cargo rustc timeout "$qemu"; do
    command -v "$tool" >/dev/null || missing "$tool"
done

# Before 6.0, QEMU does not take the firmware's accesses to the DWT registers:
# it hard-faults at its start. An unreadable version is left to the run.
qemu_version=$(timeout -k 5 5 "$qemu" --version 2>/dev/null </dev/null) || qemu_version=
if [[ $qemu_version =~ ^QEMU\ emulator\ version\ (([0-9]+)\.[0-9.]+) ]] &&
    [ "${BASH_REMATCH[2]}" -lt 6 ]; then
    echo "check.sh: $qemu is QEMU ${BASH_REMATCH[1]}, 6.0 or later is needed" >&2
    exit 2
fi

echo "== build settings, compared with ../frdm-mcxa153"
"$here/settings-check.sh"

# A relative LOG is relative to the caller's directory, not to this one.
log=${LOG:-}
case $log in '' | /*) ;; *) log=$PWD/$log ;; esac

# Cargo reads .cargo/config.toml, and rustup the toolchain, from here.
cd "$here"
libdir=$(rustc --print target-libdir --target "$target") || fail "rustc failed"
compgen -G "$libdir/libcore-*.rlib" >/dev/null ||
    missing "Rust target $target (rustup target add $target)"

# The build gets the rustflags of .cargo/config.toml and no others:
# CARGO_ENCODED_RUSTFLAGS replaces every other variable and config file,
# including a parent directory's and the user's.
rustflags=$(python3 -I -c '
import sys, tomllib
with open(".cargo/config.toml", "rb") as file:
    flags = tomllib.load(file)["target"][sys.argv[1]]["rustflags"]
print("\x1f".join(flags), end="")
' "$target") || fail "cannot read the rustflags of .cargo/config.toml"
export CARGO_ENCODED_RUSTFLAGS=$rustflags

# A [profile.release] of a parent directory's or the user's Cargo configuration
# beats Cargo.toml, but CARGO_PROFILE_RELEASE_* beats both. So each value of
# Cargo.toml is exported. A key that only a configuration file sets, or one of
# its package or build-override tables, cannot be overridden that way. Giving
# such a key "Cargo's default" would repeat defaults here that depend on the
# platform and on other keys, and there is no variable for the tables, so the
# check stops and names the file.
profile=$(python3 -I - <<'PY'
import os
import sys
import tomllib


def stop(message):
    print(f"check.sh: {message}", file=sys.stderr)
    sys.exit(2)


def load(path):
    try:
        with open(path, "rb") as file:
            return tomllib.load(file)
    except (OSError, ValueError) as error:
        stop(f"cannot read {path}: {error}")


def config_files():
    """The configuration files Cargo reads when it runs in this directory."""
    directories = []
    directory = os.getcwd()
    while True:
        directories.append(os.path.join(directory, ".cargo"))
        if directory == os.path.dirname(directory):
            break
        directory = os.path.dirname(directory)
    home = os.environ.get("CARGO_HOME") or os.path.expanduser("~/.cargo")
    directories.append(os.path.abspath(home))
    for directory in directories:
        # Cargo prefers the old name if both exist.
        for name in ("config", "config.toml"):
            path = os.path.join(directory, name)
            if os.path.exists(path):
                yield path
                break


release = load("Cargo.toml")["profile"]["release"]
values = {k: v for k, v in release.items() if not isinstance(v, dict)}
# CARGO_INCREMENTAL, set above, beats every profile.
covered = values.keys() | {"incremental"}

pending, seen = list(config_files()), set()
while pending:
    path = pending.pop(0)
    if os.path.realpath(path) in seen:
        continue
    seen.add(os.path.realpath(path))
    config = load(path)
    for key in config.get("profile", {}).get("release", {}):
        if key not in covered:
            stop(
                f"{path} sets [profile.release] {key}, which would change the "
                "tested program: remove it to run this check"
            )
    # Files named by `include` are configuration files too.
    included = config.get("include", [])
    for entry in [included] if isinstance(included, str) else included:
        optional = False
        if isinstance(entry, dict):
            entry, optional = entry["path"], entry.get("optional", False)
        entry = os.path.join(os.path.dirname(path), entry)
        if not optional or os.path.exists(entry):
            pending.append(entry)

for key, value in values.items():
    if isinstance(value, bool):
        value = "true" if value else "false"
    print(f"CARGO_PROFILE_RELEASE_{key.upper().replace('-', '_')}={value}")
PY
) || exit "$?"
while IFS= read -r line; do
    export "${line?}"
done <<<"$profile"

echo "== build (release, $target)"
target_dir=${CARGO_TARGET_DIR:-target}
cargo build --quiet --release --locked --target "$target" --target-dir "$target_dir" ||
    fail "build failed"
elf=$target_dir/$target/release/frdm-mcxa153-measure

tmp_log=
# Stops the emulator, if it still runs, and removes the temporary log.
# shellcheck disable=SC2317,SC2329 # called by the EXIT trap
cleanup() {
    local pid
    for pid in $(jobs -p); do
        kill "$pid" 2>/dev/null || true
    done
    wait
    [ -z "$tmp_log" ] || rm -f "$tmp_log"
}
trap cleanup EXIT
if [ -z "$log" ]; then
    tmp_log=$(mktemp)
    log=$tmp_log
fi

echo "== QEMU mps2-an505, cortex-m33, FPU and DSP off"
rc=0
# In the background, so that a signal interrupts `wait` and cleanup stops it.
# ulimit: firmware that prints without end would otherwise fill the disk. With
# SIGXFSZ ignored, writes past the limit fail instead of dumping core.
(
    trap '' XFSZ
    ulimit -f $((log_limit / 1024))
    exec timeout -k 5 "$qemu_timeout" "$qemu" -machine mps2-an505 -cpu cortex-m33 \
        -global iotkit.CPU0_FPU=off -global iotkit.CPU0_DSP=off \
        -nographic -semihosting-config enable=on,target=native -icount shift=6 \
        -kernel "$elf" </dev/null >"$log" 2>&1
) &
wait "$!" || rc=$?
# Not compared: going through that much output takes far longer than the run.
if [ -f "$log" ] && [ "$(wc -c <"$log")" -ge "$log_limit" ]; then
    head -n 20 "$log"
    fail "the emulator printed 1 MiB or more"
fi
cat "$log"

status=0
compare_all "$log" "$here/expected.txt" || status=1
case $rc in
0) ;;
124 | 137) fail "QEMU timed out after $qemu_timeout s" ;;
*) fail "QEMU failed (exit $rc)" ;;
esac
exit "$status"
