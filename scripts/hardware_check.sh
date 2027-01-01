#!/usr/bin/env bash
# Build (release) and clippy the Cortex-M hardware crates under hardware/, and
# build (release) the ESP32 crate (m5stack-core-basic) if the esp toolchain is
# installed (see hardware/README.md); without it that crate is skipped, which
# is not a failure. Runs every row even when one fails, prints a summary table,
# and exits non-zero if any row failed.
#
# Image size: after each build of frdm-mcxa153 a 'size' row gives the flash size
# of the linked ELF (text + data as `size` counts them; a link-time figure, not
# an on-board measurement). The default image, which is flashed over slow
# USB/IP, fails above 28672 bytes (28 KiB, see hardware/README.md). The shield
# image has no documented limit, so its size is only printed. The limit applies
# from rustc 1.100 (stable when it was set) on: older compilers make a much
# larger image, so there the row says SKIP (1.88.0 gives an image well over the
# limit: 45580 bytes at commit 18bdcf4c). The size tool is looked for as in
# scripts/board_sizes.sh (rust-size, the toolchain's llvm-size, llvm-size,
# arm-none-eabi-size); if there is none, 'rustup component add llvm-tools' is
# tried. Still none: SKIP, or FAIL when the CI variable is set.
set -euo pipefail

# Flash limit of the default frdm-mcxa153 image, and the oldest rustc 1.x minor
# version it applies to.
frdm_limit=28672
frdm_limit_min_minor=100

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
log_dir="$(mktemp -d "${TMPDIR:-${root}/target}/hardware_check.XXXXXX")"

# crate|features ("" = default)
rows=(
  "frdm-mcxa153|"
  "frdm-mcxa153|shield"
  "qemu-an505|"
)

results=()
failed=0

# Target = [build] target of the crate's .cargo/config.toml.
crate_target() {
  sed -n 's/^target *= *"\(.*\)"/\1/p' "$1/.cargo/config.toml" | head -n1
}

run_step() { # crate dir, crate, features, step name, command...
  local dir=$1 crate=$2 feat=$3 step=$4
  shift 4
  local log="$log_dir/${crate}_${feat:-default}_${step}.log" status=PASS
  echo "==> ${crate} [${feat:-default}] ${step}: $*"
  if ! (cd "$dir" && "$@") >"$log" 2>&1; then
    status=FAIL
    failed=1
    tail -n 15 "$log" | sed 's/^/    /'
  fi
  results+=("${crate}|${feat:-default}|${step}|${status}")
  step_status=$status
}

# Prints the size tool, or nothing. Run it in the crate dir: the sysroot is that
# of the crate's toolchain.
find_size_tool() {
  local cand
  if command -v rust-size >/dev/null 2>&1; then
    echo rust-size
    return
  fi
  for cand in "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-size; do
    if [ -x "$cand" ]; then
      echo "$cand"
      return
    fi
  done
  for cand in llvm-size arm-none-eabi-size; do
    if command -v "$cand" >/dev/null 2>&1; then
      echo "$cand"
      return
    fi
  done
}

# Adds the 'size' row for the ELF that the last build of frdm-mcxa153 linked.
# Both feature sets link to the same path, so call it right after the build.
size_step() { # crate dir, crate, features, target
  local dir=$1 crate=$2 feat=${3:-default} target=$4
  local size_tool target_dir elf out bytes="" minor status note
  echo "==> ${crate} [${feat}] size"

  size_tool=$(cd "$dir" && find_size_tool)
  if [ -z "$size_tool" ]; then
    (cd "$dir" && rustup component add llvm-tools) || true
    size_tool=$(cd "$dir" && find_size_tool)
  fi
  if [ -z "$size_tool" ]; then
    note="no size tool (install one: rustup component add llvm-tools)"
    status=SKIP
    if [ -n "${CI:-}" ]; then
      status=FAIL
      failed=1
    fi
    echo "    ${status}: ${note}"
    results+=("${crate}|${feat}|size|${status}: ${note}")
    return
  fi

  # cargo metadata honours CARGO_TARGET_DIR and build.target-dir.
  target_dir=$( (cd "$dir" && cargo metadata --no-deps --format-version 1) |
    sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p') || target_dir=""
  elf="$target_dir/$target/release/frdm-mcxa153-measure"
  if [ -f "$elf" ] && out=$(cd "$dir" && "$size_tool" --format=berkeley "$elf"); then
    bytes=$(awk 'NR == 2 && $1 ~ /^[0-9]+$/ && $2 ~ /^[0-9]+$/ { print $1 + $2 }' <<<"$out")
  fi
  if [ -z "$bytes" ]; then
    failed=1
    note="could not measure ${elf}"
    echo "    FAIL: ${note}"
    results+=("${crate}|${feat}|size|FAIL: ${note}")
    return
  fi

  minor=$( (cd "$dir" && rustc -V) | sed -n 's/^rustc 1\.\([0-9]*\)\..*/\1/p')
  if [ "$feat" != default ]; then
    status=INFO
    note="${bytes} bytes (no limit)"
  elif [ -z "$minor" ] || [ "$minor" -lt "$frdm_limit_min_minor" ]; then
    status=SKIP
    note="${bytes} bytes; limit ${frdm_limit} not applied: rustc older than 1.${frdm_limit_min_minor} or version unknown"
  elif [ "$bytes" -gt "$frdm_limit" ]; then
    status=FAIL
    failed=1
    note="${bytes} bytes, $((bytes - frdm_limit)) over the limit of ${frdm_limit} (text + data)"
  else
    status=PASS
    note="${bytes} bytes, limit ${frdm_limit} (text + data)"
  fi
  echo "    ${status}: ${note}"
  results+=("${crate}|${feat}|size|${status}: ${note}")
}

# The linker of the ESP32 build is on the PATH that espup's export file sets.
# RUSTUP_TOOLCHAIN would override the crate's rust-toolchain.toml.
# shellcheck disable=SC2317 # called through run_step
esp_cargo() {
  if [ -f "${HOME:-}/export-esp.sh" ]; then
    # shellcheck disable=SC1091 # written by espup, not part of the repository
    . "$HOME/export-esp.sh"
  fi
  env -u RUSTUP_TOOLCHAIN cargo "$@"
}

for row in "${rows[@]}"; do
  crate=${row%%|*}
  feat=${row#*|}
  dir="$root/hardware/$crate"
  target=$(crate_target "$dir")
  if [ -n "$target" ] && ! rustup target list --installed | grep -qx "$target"; then
    rustup target add "$target" || true
  fi
  fargs=()
  [ -n "$feat" ] && fargs=(--features "$feat")
  run_step "$dir" "$crate" "$feat" build cargo build --release --locked "${fargs[@]}"
  if [ "$crate" = frdm-mcxa153 ] && [ "$step_status" = PASS ]; then
    size_step "$dir" "$crate" "$feat" "$target"
  fi
  run_step "$dir" "$crate" "$feat" clippy cargo clippy --locked "${fargs[@]}" -- -D warnings
done

toolchains=$(rustup toolchain list 2>/dev/null || true)
if grep -qE '^esp([[:space:]]|$)' <<<"$toolchains"; then
  run_step "$root/hardware/m5stack-core-basic" m5stack-core-basic "" build esp_cargo build --release --locked
else
  echo "SKIP: hardware/m5stack-core-basic not built: no 'esp' toolchain in 'rustup toolchain list' (ESP32, install with espup)"
fi

echo
printf '%-20s %-10s %-8s %s\n' CRATE FEATURES STEP RESULT
for r in "${results[@]}"; do
  IFS='|' read -r c f s st <<<"$r"
  printf '%-20s %-10s %-8s %s\n' "$c" "$f" "$s" "$st"
done
echo "logs: $log_dir"
exit "$failed"
