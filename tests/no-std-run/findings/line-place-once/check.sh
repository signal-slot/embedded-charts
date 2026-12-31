#!/usr/bin/env bash
# Says whether line-place-once.patch is still open and applies, no longer
# applies, or has landed. It only asks git and changes nothing; it builds and
# measures nothing.
#
#   check.sh [--tree <checkout>]
#
#   --tree  look at the library of another checkout (default: this one)
#
# Exit status:
#   0  OPEN: the patch applies; or LANDED: the library contains the change
#   2  wrong usage, or git or the patch is missing
#   3  STALE: the patch does not apply
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
patch=$here/line-place-once.patch

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

while [ $# -gt 0 ]; do
    case $1 in
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then stop 2 "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        *) stop 2 "unknown argument '$1'" ;;
    esac
    shift
done
command -v git >/dev/null || stop 2 "git not found"
[ -f "$patch" ] || stop 2 "$patch not found"

# git must not take the tree for a part of a repository around it, or it would
# skip the patch silently.
in_tree() { (cd "$tree" && GIT_CEILING_DIRECTORIES=$(dirname "$tree") git apply --check "$@" "$patch" 2>/dev/null); }

# One line of context is enough to recognise the change: line-direct-fill.patch
# edits the lines right after it.
if in_tree --reverse -C1; then
    echo "LANDED the library contains the change of line-place-once.patch; this directory can be deleted"
elif in_tree; then
    echo "OPEN line-place-once.patch is not applied, and applies"
else
    echo "STALE line-place-once.patch does not apply"
    if in_tree -C1; then
        echo "  'git apply -C1' accepts it: see 'With line-direct-fill' in README.md, then run the tests"
    fi
    exit 3
fi
