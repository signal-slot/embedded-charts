#!/usr/bin/env bash
# Tests for scripts/changelog_fragments.sh, on temporary copies only.
#
# Usage: scripts/test_changelog_fragments.sh
#
# Each case builds a small repository below ${TMPDIR:-/tmp}, which is removed
# on exit. Exits 1 if a case fails.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tool="$here/changelog_fragments.sh"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/changelog-fragments-test.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
fails=0

verdict() { # NAME STATUS DETAIL
    if [ "$2" -eq 0 ]; then echo "ok   $1"
    else echo "FAIL $1: $3"; fails=$((fails + 1)); fi
}

same() { # NAME WANT GOT: two files or directories are equal
    local rc=0
    diff -r "$2" "$3" > "$tmp/diff" 2>&1 || rc=1
    verdict "$1" "$rc" "$(cat "$tmp/diff")"
}

run() { # REPO COMMAND: sets rc; output in $tmp/out and $tmp/err
    rc=0
    bash "$tool" --root "$1" "$2" > "$tmp/out" 2> "$tmp/err" || rc=$?
}

new_repo() { # DIR: a repository with a changelog and no fragments
    mkdir -p "$1/docs/changelog.d"
    echo "# Guide" > "$1/docs/changelog.d/README.md"
    cat > "$1/docs/CHANGELOG.md" <<'EOF'
# Changelog

## [Unreleased]

### A free-form heading
- **Old free entry.** Text.

### Added
- **Old added entry.** Text.

### Documentation
- Old documentation entry.

## [0.1.0] - 2025-01-01

### Fixed
- **Old release.** Text.
EOF
}

# --- A normal gathering: an existing and a missing section -------------------
repo="$tmp/normal"
new_repo "$repo"
cat > "$repo/docs/changelog.d/b-change.md" <<'EOF'
### Fixed
- **Fix B.** Text.

  Second paragraph.

### Added
- **Entry B.** Text.
EOF
printf '### Added\n- **Entry A.** Text.\n' > "$repo/docs/changelog.d/a-change.md"
cat > "$tmp/want" <<'EOF'
# Changelog

## [Unreleased]

### A free-form heading
- **Old free entry.** Text.

### Added
- **Old added entry.** Text.
- **Entry A.** Text.
- **Entry B.** Text.

### Fixed
- **Fix B.** Text.

  Second paragraph.

### Documentation
- Old documentation entry.

## [0.1.0] - 2025-01-01

### Fixed
- **Old release.** Text.
EOF
sed -n '/^## \[Unreleased\]/,/^## \[0/p' "$tmp/want" | sed '$d' > "$tmp/want-preview"

cp -R "$repo" "$tmp/original"
run "$repo" check
verdict check-exit "$rc" "exit $rc: $(cat "$tmp/err")"
run "$repo" preview
verdict preview-exit "$rc" "exit $rc: $(cat "$tmp/err")"
same preview-text "$tmp/want-preview" "$tmp/out"
same check-and-preview-write-nothing "$tmp/original" "$repo"

run "$repo" assemble
verdict assemble-exit "$rc" "exit $rc: $(cat "$tmp/err")"
same assemble-text "$tmp/want" "$repo/docs/CHANGELOG.md"
left="$(cd "$repo/docs" && find . -type f | sort | tr '\n' ' ')"
rc=0; [ "$left" = "./CHANGELOG.md ./changelog.d/README.md " ] || rc=1
verdict assemble-removes-fragments "$rc" "files: $left"

# --- A second run ------------------------------------------------------------
cp -R "$repo" "$tmp/gathered"
run "$repo" assemble
verdict second-run-exit "$rc" "exit $rc: $(cat "$tmp/err")"
same second-run-changes-nothing "$tmp/gathered" "$repo"

# --- No fragments ------------------------------------------------------------
repo="$tmp/none"
new_repo "$repo"
cp -R "$repo" "$tmp/none-original"
for command in check preview assemble; do
    run "$repo" "$command"
    verdict "no-fragments-$command-exit" "$rc" "exit $rc: $(cat "$tmp/err")"
done
same no-fragments-changes-nothing "$tmp/none-original" "$repo"

# --- A fault: reported with file and line, and nothing is gathered ------------
repo="$tmp/fault"
new_repo "$repo"
printf '### Added\n- **Good.** Text.\n\n### Improved\n- **Bad.** Text.\n' > "$repo/docs/changelog.d/bad.md"
cp -R "$repo" "$tmp/fault-original"
for command in check preview assemble; do
    run "$repo" "$command"
    ok=0
    [ "$rc" -eq 1 ] && grep -q '^docs/changelog\.d/bad\.md:4: unknown section' "$tmp/err" || ok=1
    verdict "unknown-section-$command" "$ok" "exit $rc: $(cat "$tmp/err")"
done
same fault-changes-nothing "$tmp/fault-original" "$repo"

echo
if [ "$fails" -gt 0 ]; then
    echo "$fails test(s) failed"
    exit 1
fi
echo "all tests passed"
