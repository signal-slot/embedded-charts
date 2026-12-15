#!/usr/bin/env bash
# Build (release) and clippy the Cortex-M hardware crates under hardware/.
# Runs every row even when one fails, prints a summary table, and exits
# non-zero if any row failed. The ESP32 crate (m5stack-core-basic) is skipped:
# it needs the esp toolchain.
set -euo pipefail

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
}

echo "SKIP: hardware/m5stack-core-basic (ESP32, needs the esp toolchain)"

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
  run_step "$dir" "$crate" "$feat" clippy cargo clippy --locked "${fargs[@]}" -- -D warnings
done

echo
printf '%-16s %-10s %-8s %s\n' CRATE FEATURES STEP RESULT
for r in "${results[@]}"; do
  IFS='|' read -r c f s st <<<"$r"
  printf '%-16s %-10s %-8s %s\n' "$c" "$f" "$s" "$st"
done
echo "logs: $log_dir"
exit "$failed"
