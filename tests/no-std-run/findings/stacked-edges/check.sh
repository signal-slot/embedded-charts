#!/usr/bin/env bash
# Checks stacked-edges.patch: applies it to a scratch copy of the library,
# compares line_intersection_x of src/chart/stacked.rs without and with the
# patch over many edges, with overflow checks on, and runs the stacked tests
# with the patch.
#
#   check.sh [--tree <checkout>] [configuration...]
#   check.sh --self-test
#
#   configuration  all-features or a maths backend (default: all six)
#   --tree         check the library of another checkout (default: this one)
#   --self-test    damage the patch in four ways; each must be refused
#
# The library is only read. Everything is built in a new directory under $TMPDIR,
# which must be set, and removed at the end. Host only.
#
# Exit status:
#   0  all of this is so, or the library contains the change already
#   1  a result differs, the comparison panics, or a test fails
#   2  wrong usage, or a tool is missing
#   3  the patch does not apply, or a build failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 3' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
all=(all-features floating-point libm-math fixed-point integer-math cordic-math)

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

configs=()
self_test=
patch=${STACKED_EDGES_PATCH:-$here/stacked-edges.patch} # set by --self-test
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then stop 2 "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        *)
            [[ " ${all[*]} " == *" $1 "* ]] || stop 2 "unknown argument '$1' (${all[*]})"
            configs+=("$1")
            ;;
    esac
    shift
done
[ "${#configs[@]}" -gt 0 ] || configs=("${all[@]}")
[ -d "${TMPDIR:-}" ] || stop 2 "TMPDIR must name a directory; the builds go there"
for tool in cargo rustc git tar; do
    command -v "$tool" >/dev/null || stop 2 "$tool not found"
done
[ -f "$patch" ] || stop 2 "$patch not found"
# Settings from outside that would change what is built, or where.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR \
    RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

work=$(mktemp -d "$TMPDIR/stacked-edges.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT

if [ -n "$self_test" ]; then
    # damage <name> <expected status> <expected text> <sed command>
    damage() {
        local got=0 dir=$work/$1
        mkdir "$dir"
        sed "$4" "$here/stacked-edges.patch" >"$dir/patch"
        if cmp -s "$dir/patch" "$here/stacked-edges.patch"; then
            echo "FAIL $1: the patch was not changed"
            return 1
        fi
        TMPDIR=$dir STACKED_EDGES_PATCH=$dir/patch "$here/check.sh" --tree "$tree" all-features \
            >"$dir/log" 2>&1 || got=$?
        if [ "$got" -eq "$2" ] && grep -q "$3" "$dir/log"; then
            echo "REFUSED $1: status $got, $(grep -m 1 "$3" "$dir/log")"
        else
            cat "$dir/log"
            echo "FAIL $1: status $got instead of $2, or no '$3'"
            return 1
        fi
    }
    failed=0
    # Halves rounded down, not up.
    damage round-down 1 '^DIFF ' \
        's/^\(+.*\)(2 \* num + den)\.div_euclid/\1(2 * num + den - 1).div_euclid/' || failed=1
    # Negative quotients rounded towards zero.
    damage truncate 1 '^DIFF ' 's/^\(+.*(2 \* num + den)\)\.div_euclid(2 \* den)/\1 \/ (2 * den)/' ||
        failed=1
    # A limit at which the 32-bit path overflows.
    damage wide-limit 1 'overflow' 's/^\(+.*\)-0x3fff\.\.=0x3fff/\1-0x3ffff..=0x3ffff/' || failed=1
    damage other-context 3 'does not apply' 's/^             let mut num/             let mut numerator/' ||
        failed=1
    [ "$failed" -eq 0 ] || exit 1
    echo "== self-test passed"
    exit 0
fi

# The files of the checkout as they are now, without ignored build trees.
copy=$work/tree
mkdir "$copy"
(cd "$tree" && git ls-files -z --cached --others --exclude-standard |
    while IFS= read -r -d '' f; do [ ! -e "$f" ] || printf '%s\0' "$f"; done |
    tar --null -T - -cf -) | tar -x -C "$copy"
[ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$copy"

# git must not take the copy for a part of a repository around it, or it would
# skip a patch silently.
in_copy() { (cd "$copy" && GIT_CEILING_DIRECTORIES=$work git apply "$@"); }

# Without its part for src/ the patch would count as landed.
grep -q '^+++ b/src/chart/stacked\.rs' "$patch" || stop 3 "the patch has no change of src/chart/stacked.rs"
if in_copy --reverse --check "$patch" 2>/dev/null; then
    echo "LANDED the library contains the change of stacked-edges.patch"
    echo "== nothing to check; this directory can be deleted"
    exit 0
fi
in_copy --check "$patch" || stop 3 "stacked-edges.patch does not apply"

# The text of line_intersection_x, as a free function.
function_of() {
    awk '/^    fn line_intersection_x\(/ { on = 1 } on { print } on && /^    }$/ { exit }' "$1" |
        sed 's/fn line_intersection_x(&self, /pub fn line_intersection_x(/'
}
old=$(function_of "$copy/src/chart/stacked.rs")
in_copy "$patch"
echo "PATCH stacked-edges.patch applied"
new=$(function_of "$copy/src/chart/stacked.rs")
[[ $old == *'pub fn line_intersection_x('* && $new == *'pub fn line_intersection_x('* ]] ||
    stop 3 "line_intersection_x not found in src/chart/stacked.rs"

{
    echo '#[derive(Clone, Copy, Debug)] pub struct Point { pub x: i32, pub y: i32 }'
    printf 'mod old { use super::Point;\n%s\n}\n' "$old"
    printf 'mod new { use super::Point;\n%s\n}\n' "$new"
    cat <<'EOF'

const LIMIT: i64 = 0x3fff;

#[derive(Default)]
struct Count {
    /// Comparisons with both lengths within the limit, and the others.
    near: u64,
    far: u64,
}

impl Count {
    fn row(&mut self, a: Point, b: Point, y: i32) {
        let (old, new) = (old::line_intersection_x(a, b, y), new::line_intersection_x(a, b, y));
        if old != new {
            println!("DIFF edge {a:?} {b:?} row {y}: {old:?} without, {new:?} with the patch");
            std::process::exit(1);
        }
        let dx = i64::from(b.x) - i64::from(a.x);
        let dy = i64::from(b.y) - i64::from(a.y);
        if dx.abs() <= LIMIT && dy.abs() <= LIMIT {
            self.near += 1;
        } else {
            self.far += 1;
        }
    }

    /// The edge from `a` over (`dx`, `dy`), both ways, at the rows at and next
    /// to its ends and its middle, at `more` rows of it, or at every row.
    /// Nothing if the end is not an `i32` point.
    fn edge(&mut self, a: (i64, i64), dx: i64, dy: i64, every_row: bool, more: &[u64]) {
        let point = |x: i64, y: i64| {
            Some(Point { x: i32::try_from(x).ok()?, y: i32::try_from(y).ok()? })
        };
        let (Some(a), Some(b)) = (point(a.0, a.1), point(a.0 + dx, a.1 + dy)) else {
            return;
        };
        let low = i64::from(a.y.min(b.y));
        let high = i64::from(a.y.max(b.y));
        let span = (high - low) as u64 + 1;
        let mid = low + (high - low) / 2;
        let ends = [low - 1, low, low + 1, mid - 1, mid, mid + 1, high - 1, high, high + 1];
        let mut check = |y: i64| {
            if let Ok(y) = i32::try_from(y) {
                self.row(a, b, y);
                self.row(b, a, y);
            }
        };
        if every_row {
            (low - 1..=high + 1).for_each(&mut check);
        } else {
            ends.into_iter().for_each(&mut check);
            more.iter().for_each(|r| check(low + (r % span) as i64));
        }
    }
}

fn main() {
    const MIN: i64 = i32::MIN as i64;
    const MAX: i64 = i32::MAX as i64;
    let mut count = Count::default();

    // Every short edge at every row: on screen, and against the i32 limits.
    let origins = [0, -7, 1000, MIN, MIN + 48, MAX - 48, MAX];
    for &x in &origins {
        for &y in &origins {
            for dx in -48..=48 {
                for dy in -48..=48 {
                    count.edge((x, y), dx, dy, true, &[]);
                }
            }
        }
    }

    // Both sides of the limit of the 32-bit path, at every row.
    let lengths = [0, 1, 2, 3, LIMIT - 1, LIMIT, LIMIT + 1, LIMIT + 2, 2 * LIMIT + 1, 2 * LIMIT + 2];
    let signed: Vec<i64> = lengths.iter().flat_map(|&n| [n, -n]).collect();
    for &dx in &signed {
        for &dy in &signed {
            // At the origin and with an end on each i32 limit.
            for a in [
                (0, 0),
                (if dx < 0 { MIN - dx } else { MIN }, if dy < 0 { MIN - dy } else { MIN }),
                (if dx > 0 { MAX - dx } else { MAX }, if dy > 0 { MAX - dy } else { MAX }),
            ] {
                count.edge(a, dx, dy, a == (0, 0), &[5, 1000, 8191, 12345]);
            }
        }
    }

    // Seeded random edges: each length from a range of its own, up to 2^30, so
    // that the 64-bit path cannot overflow; anywhere, or close to a limit.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..1_000_000 {
        let mut length = || {
            let bits = [4, 8, 13, 14, 15, 17, 30][(next() % 7) as usize];
            (next() % (2 << bits)) as i64 - (1 << bits)
        };
        let (dx, dy) = (length(), length());
        let mut origin = || match next() % 4 {
            0 => MIN + (next() % 40_000) as i64,
            1 => MAX - (next() % 40_000) as i64,
            2 => (next() % 4096) as i64 - 2048,
            _ => i64::from(next() as i32),
        };
        let a = (origin(), origin());
        let rows = [next(), next(), next(), next()];
        count.edge(a, dx, dy, false, &rows);
    }

    // A length that is no i32 at all, on one axis at a time (on both, the 64-bit
    // product overflows without the patch).
    for short in -40..=40 {
        count.edge((MIN, 5), MAX - MIN, short, true, &[]);
        count.edge((MAX, 5), MIN - MAX, short, true, &[]);
        count.edge((5, MIN), short, MAX - MIN, false, &[1, 1 << 20, 1 << 31]);
        count.edge((5, MAX), short, MIN - MAX, false, &[1, 1 << 20, 1 << 31]);
    }

    println!(
        "SAME {} comparisons: {} with both lengths up to {LIMIT}, {} with a longer one",
        count.near + count.far,
        count.near,
        count.far
    );
}
EOF
} >"$work/compare.rs"
rustc --edition 2021 -C opt-level=2 -C overflow-checks=on -C debug-assertions=on \
    -o "$work/compare" "$work/compare.rs" >"$work/compare.log" 2>&1 || {
    cat "$work/compare.log" >&2
    stop 3 "the comparison does not build"
}
"$work/compare" >"$work/compare.log" 2>&1 || {
    cat "$work/compare.log"
    stop 1 "the comparison failed"
}
cat "$work/compare.log"

status=0
for c in "${configs[@]}"; do
    if [ "$c" = all-features ]; then
        features=(--all-features)
    else
        features=(--no-default-features --features "$c,stacked-charts,line,animations")
    fi
    # The test files of the stacked charts, then the tests inside the module.
    ran=0
    : >"$work/tests.$c"
    (cd "$copy" && cargo test --no-fail-fast "${features[@]}" --target-dir "$work/target" \
        --test 'stacked_*') >>"$work/tests.$c" 2>&1 || ran=1
    (cd "$copy" && cargo test "${features[@]}" --target-dir "$work/target" \
        --lib chart::stacked) >>"$work/tests.$c" 2>&1 || ran=1
    if ! grep -q '^test result' "$work/tests.$c"; then
        cat "$work/tests.$c" >&2
        stop 3 "the tests do not build ($c)"
    fi
    passed=$(awk '/^test result/ { n += $4 } END { print n + 0 }' "$work/tests.$c")
    if [ "$ran" -eq 0 ] && [ "$passed" -gt 0 ]; then
        echo "TESTS $c: $passed passed"
    else
        echo "DIFF $c: the stacked tests fail ($passed passed)"
        grep -E -A 4 '^error|panicked' "$work/tests.$c" | head -n 30 || true
        status=1
    fi
done

if [ "$status" -eq 0 ]; then echo "== passed"; else echo "== failed" >&2; fi
exit "$status"
