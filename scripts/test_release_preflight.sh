#!/usr/bin/env bash
# Tests scripts/release_preflight.sh: its arguments, the changelog section and
# clean tree checks, and that it runs the commands it shares with
# .github/workflows/release.yml as that file writes them. Needs git and jq, but
# no network: stand-ins for cargo, rustc and rustup only record their calls.
#
# Usage: bash scripts/test_release_preflight.sh

set -euo pipefail

export LC_ALL=C
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

root=$(cd "$(dirname "$0")/.." && pwd)
script=$root/scripts/release_preflight.sh
workflow=$root/.github/workflows/release.yml
command -v jq > /dev/null || { echo "error: jq is needed" >&2; exit 1; }

# Scratch files go to $TMPDIR, or to target/ if that would be /tmp itself
base=${TMPDIR:-$root/target}
[ "${base%/}" != /tmp ] || base=$root/target
mkdir -p "$base"
work=$(mktemp -d "$base/test-release-preflight.XXXXXX")
trap 'rm -rf "$work"' EXIT

failures=0
case_name=

fail() {
  echo "FAIL: $case_name: $1"
  failures=$((failures + 1))
}

# --- Stand-ins ---------------------------------------------------------------

mkdir "$work/bin"

# One line per call that release.yml may share: TOOLCHAIN|ENVIRONMENT|COMMAND
cat > "$work/bin/record" <<'END'
#!/usr/bin/env bash
toolchain=$1
shift
environment=
for name in DOCS_RS RUSTDOCFLAGS RUSTFLAGS RUSTUP_TOOLCHAIN; do
  [ -z "${!name+set}" ] || environment+="$name=${!name} "
done
echo "$toolchain|${environment% }|$*" >> "$STUB_LOG"
END

cat > "$work/bin/cargo" <<'END'
#!/usr/bin/env bash
toolchain=default
case ${1-} in +*) toolchain=${1#+}; shift ;; esac
case $* in
  'metadata --locked '*)
    echo "$toolchain|lock" >> "$STUB_CALLS"
    exit "${STUB_LOCK_STATUS:-0}" ;;
  'metadata '*)
    echo "$toolchain|$*" >> "$STUB_CALLS"
    printf '{"packages":[{"name":"embedded-charts","version":"%s"}]}\n' "$STUB_VERSION" ;;
  'install cargo-audit '*)
    # Without --root DIR, which only says where the tool goes
    args=() tools=
    while [ $# -gt 0 ]; do
      if [ "$1" = --root ]; then tools=$2; shift 2; else args+=("$1"); shift; fi
    done
    record "$toolchain" cargo "${args[@]}"
    mkdir -p "$tools/bin"
    cat > "$tools/bin/cargo-audit" <<'AUDIT'
#!/usr/bin/env bash
[ "$1" != --version ] || { echo "cargo-audit 0.23.0"; exit 0; }
# Without --db DIR, which only says where the advisories go
[ "$2" != --db ] || set -- "$1" "${@:4}"
record stable cargo "$@"
AUDIT
    chmod +x "$tools/bin/cargo-audit" ;;
  *) record "$toolchain" cargo "$@" ;;
esac
END

cat > "$work/bin/rustup" <<'END'
#!/usr/bin/env bash
echo "rustup $*" >> "$STUB_CALLS"
END

cat > "$work/bin/rustc" <<'END'
#!/usr/bin/env bash
echo "rustc 0.0.0 (stand-in)"
END
chmod +x "$work"/bin/*

export STUB_LOG=$work/log STUB_CALLS=$work/calls
export PATH=$work/bin:$PATH

# --- A scratch checkout ------------------------------------------------------

repo=$work/repo
mkdir -p "$repo/scripts" "$repo/docs"
cp "$script" "$repo/scripts/release_preflight.sh"
echo 'record - bash scripts/test_release_notes.sh' > "$repo/scripts/test_release_notes.sh"
echo 'target/' > "$repo/.gitignore"

git_repo() {
  git -C "$repo" -c user.name=test -c user.email=test@example.invalid "$@"
}
git_repo init -q

# changelog TEXT: commits TEXT, a printf format, as the changelog.
changelog() {
  # shellcheck disable=SC2059 # the format is the text
  printf "$1" > "$repo/docs/CHANGELOG.md"
  git_repo add -A
  git_repo commit -q --allow-empty -m changelog
}

# preflight ARGUMENT...: output in $work/out, exit status in $status.
preflight() {
  : > "$STUB_LOG"
  : > "$STUB_CALLS"
  status=0
  RUSTFLAGS=leak RUSTDOCFLAGS=leak RUSTUP_TOOLCHAIN=leak \
    STUB_VERSION=${STUB_VERSION-${1-}} \
    bash "$repo/scripts/release_preflight.sh" "$@" > "$work/out" 2>&1 || status=$?
}

passes() {
  [ "$status" -eq 0 ] || fail "exit status $status, not 0: $(grep -E 'FAILED|error' "$work/out" | head -n 5)"
  grep -qxF "release preflight: all checks passed for $1" "$work/out" || fail "does not report success"
}

# fails_only NAME: exit status 1, and NAME is the only failed check.
fails_only() {
  [ "$status" -eq 1 ] || fail "exit status $status, not 1"
  local failed
  failed=$(grep '^FAILED: ' "$work/out" | sort -u) || true
  [ "$failed" = "FAILED: $1" ] || fail "expected only '$1' to fail, got: ${failed:-nothing}"
}

# --- Arguments ---------------------------------------------------------------

filled='## [Unreleased]\n\n## [9.9.9] - 2030-01-01\n\n### Added\n- One.\n'
changelog "$filled"

# refused ARGUMENT...: wrong usage, and nothing was run.
refused() {
  preflight "$@"
  [ "$status" -eq 2 ] || fail "'$*': exit status $status, not 2"
  grep -q '^usage: ' "$work/out" || fail "'$*': no usage"
  [ -z "$(cat "$STUB_LOG" "$STUB_CALLS")" ] || fail "'$*': ran a command"
}

case_name="no argument"
refused

case_name="two arguments"
refused 9.9.9 9.9.9

case_name="bad version"
for bad in '' v9.9.9 9.9 9.9.9.9 09.9.9 9.9.9- 9.9.9-01 9.9.9-rc..1 '9.9.9 ' --force ９.9.9; do
  refused "$bad"
done

case_name="help"
for option in -h --help; do
  preflight "$option"
  [ "$status" -eq 0 ] || fail "$option: exit status $status, not 0"
  grep -q '^usage: ' "$work/out" || fail "$option: no usage"
  [ -z "$(cat "$STUB_LOG" "$STUB_CALLS")" ] || fail "$option: ran a command"
done

case_name="pre-release version"
changelog '## [9.9.9-rc.1] - 2030-01-01\n- One.\n'
preflight 9.9.9-rc.1
passes 9.9.9-rc.1
changelog "$filled"
preflight 9.9.9-rc.1
fails_only "changelog section"

case_name="another version in Cargo.toml"
STUB_VERSION=9.9.8 preflight 9.9.9
fails_only "version in Cargo.toml"

# --- The changelog section ---------------------------------------------------

# no_text NAME CHANGELOG
no_text() {
  case_name=$1
  changelog "$2"
  preflight 9.9.9
  fails_only "changelog section"
  grep -qF "section for 9.9.9 in docs/CHANGELOG.md is missing or empty" "$work/out" || fail "no reason given"
}

no_text "missing section" '## [Unreleased]\n- Not released.\n\n## [9.9.8]\n- Old.\n'
no_text "empty section" '## [9.9.9]\n\n## [9.9.8]\n- Old.\n'
no_text "empty last section" '## [9.9.9]\n\n'
no_text "headings only" '## [9.9.9]\n\n### Added\n\n### Fixed\n<!-- none\nyet -->\n[9.9.9]: https://example.com\n\n## [9.9.8]\n- Old.\n'

case_name="filled section"
changelog "$filled"
preflight 9.9.9
passes 9.9.9

# --- The clean tree ----------------------------------------------------------

case_name="untracked file"
: > "$repo/new"
preflight 9.9.9
fails_only "clean working tree"
rm "$repo/new"

case_name="changed file"
echo '- Two.' >> "$repo/docs/CHANGELOG.md"
preflight 9.9.9
fails_only "clean working tree"

case_name="staged file"
git_repo add docs/CHANGELOG.md
preflight 9.9.9
fails_only "clean working tree"
git_repo commit -q -m staged

case_name="ignored file"
mkdir -p "$repo/target"
: > "$repo/target/ignored"
preflight 9.9.9
passes 9.9.9

case_name="stale Cargo.lock"
STUB_LOCK_STATUS=101 preflight 9.9.9
fails_only "Cargo.lock is up to date"

# --- The commands shared with release.yml ------------------------------------

# The commands of the jobs that all-checks-passed waits for, one line each as
# TOOLCHAIN|ENVIRONMENT|COMMAND, with "-" for a command that names no cargo.
# Left out: the installation of system packages, and the two steps that are
# compared further down.
release_commands() {
  awk '
function flush(    i, line, env) {
  env = (docs_rs != "" ? "DOCS_RS=" docs_rs " " : "") (flags != "" ? "RUSTDOCFLAGS=" flags : "")
  sub(/ $/, "", env)
  for (i = 1; i <= n; i++) {
    line = run[i]
    if (name == "Verify version matches tag" ||
        name == "Check that the changelog has a section for this version" ||
        line ~ /apt_install\.sh/)
      continue
    gsub(/"/, "", line)
    print job, (line ~ /^cargo / ? toolchain : "-") "|" env "|" line
  }
  n = 0; name = flags = docs_rs = ""
}
function value(    v) {
  v = $0
  sub(/^[^:]*: */, "", v)
  gsub(/"/, "", v)
  return v
}
{ indent = match($0, /[^ ]/) - 1 }
block && (indent < 0 || indent > run_indent) {
  line = $0
  sub(/^ */, "", line)
  if (line != "" && line !~ /^#/) run[++n] = line
  next
}
{ block = 0 }
/^jobs:/ { jobs = 1 }
!jobs { next }
/^  [a-z0-9-]+:$/ { flush(); job = $1; sub(/:$/, "", job); toolchain = "" }
/^    - / { flush() }
/^    (- |  )name: / { name = value() }
/^ +toolchain: / { toolchain = value() }
/^ +RUSTDOCFLAGS: / { flags = value() }
/^ +DOCS_RS: / { docs_rs = value() }
/^ +(- )?run: / {
  run_indent = index($0, "run:") - 1
  if (value() == "|") block = 1
  else { line = $0; sub(/^[^:]*: */, "", line); run[++n] = line }
}
END { flush() }
  ' "$workflow" > "$work/all"
  local jobs
  jobs=$(sed -n '/^  all-checks-passed:/,/needs:/s/^ *needs: *\[\(.*\)\]/\1/p' "$workflow" | tr ',' ' ')
  for job in $jobs; do
    sed -n "s/^$job //p" "$work/all"
  done
}

# What release.yml runs and the preflight leaves to others. The comments say
# where each group runs before the tag. A command that is new or changed in
# release.yml is in neither place and fails the test.
cat > "$work/elsewhere" <<'END'
# docs/CONTRIBUTING.md, release steps 2, 7 and 5
-||bash scripts/version_lock_check.sh
stable||cargo package --locked
-||bash scripts/package_check.sh
# scripts/ci/gate.sh, on each push to main
-||bash scripts/test_changelog_entries.sh
stable||cargo fmt --all -- --check
stable||cargo clippy --all-targets --all-features -- -D warnings
stable||cargo test
stable||cargo test --all-features
stable||cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts
stable||cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,minimal-memory
stable||cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,static-only
-||for target in thumbv7em-none-eabihf riscv32imac-unknown-none-elf thumbv8m.main-none-eabi; do
-||for features in no_std,basic-charts no_std,minimal-memory no_std,static-only; do
stable||cargo build --target $target --no-default-features --features $features
-||done
-||scripts/no_alloc_check.sh
# The same code as no_std,basic-charts, which only names these three features
stable||cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,line,bar,pie
stable||cargo build --no-default-features --features no_std,line,bar,pie
# scripts/ci/nightly.sh
1.88.0||cargo test
1.88.0||cargo test --all-features
stable||cargo test --no-default-features --features basic-charts,libm-math
stable||cargo test --no-default-features --features basic-charts,fixed-point
stable||cargo test --no-default-features --features basic-charts,integer-math
stable||cargo test --no-default-features --features basic-charts,cordic-math
stable||cargo build --no-default-features --features no_std,basic-charts
stable||cargo check --no-default-features --features std,pie
stable||cargo check --no-default-features --features std,basic-charts
stable||cargo check --no-default-features --features std,advanced-charts
stable||cargo check --no-default-features --features no_std,basic-charts
stable||cargo check --no-default-features --features libm-math
stable||cargo check --no-default-features --features fixed-point
stable||cargo check --no-default-features --features integer-math
stable||cargo check --no-default-features --features cordic-math
# nightly.sh too, as std,line,animations: std includes animations
stable||cargo check --no-default-features --features std,line
# The same code as std, which the preflight checks
stable||cargo check --no-default-features --features std,animations
# nightly.sh too, as no_std,line,minimal-memory: that feature adds no code
stable||cargo check --no-default-features --features no_std,line
END

case_name="commands shared with release.yml"
changelog "$filled"
preflight 9.9.9
passes 9.9.9
release_commands | sort -u > "$work/release"
[ -s "$work/release" ] || fail "found no command in release.yml"
sort -u "$STUB_LOG" > "$work/ran"
grep -v '^#' "$work/elsewhere" | sort -u > "$work/left"

# report FILE MESSAGE: one failure for each line of FILE.
report() {
  local line
  while IFS= read -r line; do
    fail "$2: ${line##*|} (toolchain|environment|command: $line)"
  done < "$1"
}

comm -23 "$work/release" "$work/ran" | comm -23 - "$work/left" > "$work/missing"
report "$work/missing" "release.yml runs this, the preflight does not run it so"
comm -13 "$work/release" "$work/ran" > "$work/extra"
report "$work/extra" "the preflight runs this, release.yml does not"
comm -13 "$work/release" "$work/left" > "$work/stale"
report "$work/stale" "listed as left to others, but not in release.yml"

grep -qx 'rustup toolchain install stable nightly --profile minimal --no-self-update' "$STUB_CALLS" ||
  fail "does not install the newest stable and nightly Rust"

case_name="version command"
metadata='metadata --no-deps --format-version 1'
filter=".packages[] | select(.name == \"embedded-charts\") | .version"
grep -qxF "stable|$metadata" "$STUB_CALLS" || fail "the preflight does not run: cargo $metadata"
for file in "$workflow" "$script"; do
  grep -qF "jq -r '$filter'" "$file" || fail "${file##*/} does not read the version with: jq -r '$filter'"
done
grep -qF "cargo $metadata | jq" "$workflow" || fail "release.yml does not run: cargo $metadata"

case_name="changelog section command"
# awk_program FILE: the program that looks for the section, without indentation.
awk_program() {
  sed -n '/V=.* awk /,/END { exit/p' "$1" | sed '1d;s/^ *//'
}
awk_program "$workflow" > "$work/release.awk"
awk_program "$script" > "$work/preflight.awk"
[ -s "$work/release.awk" ] || fail "found no awk program in release.yml"
cmp -s "$work/release.awk" "$work/preflight.awk" ||
  fail "the awk program differs from release.yml: $(diff "$work/release.awk" "$work/preflight.awk" | head -n 10 || true)"

if [ "$failures" -ne 0 ]; then
  echo "$failures failure(s)"
  exit 1
fi
echo "release preflight: all tests passed"
