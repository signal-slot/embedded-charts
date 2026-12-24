#!/bin/bash
# Check that enabling a Cargo feature does not remove or change public API.
# Cargo unifies features, so another crate in the same program may enable any
# of them.
#
# Usage: scripts/feature_additivity.sh
#
# Lists the public API, auto traits included, for these feature sets: none,
# each feature alone, each feature with `basic-charts`, and all features. The
# names are read from Cargo.toml, so a new feature is covered without editing
# this script. Each set is compared with every larger set that contains it.
# The script fails when
#   - a line of the smaller listing is missing from the larger one,
#   - a struct that can be built with a literal gains a public field, or can no
#     longer be built that way,
#   - an entry of the exception lists below is no longer needed.
# Not covered: other feature subsets (so an item gated on two features at once
# can slip through), new variants of exhaustive enums, and changes in results.
#
# Needs: jq and the pinned nightly of .github/workflows/public-api.yml
#   rustup toolchain install nightly-2026-12-13 --profile minimal
# The listing tool (the `public-api` library) is built by the script, so the
# first run needs access to crates.io. PUBLIC_API_NIGHTLY and
# PUBLIC_API_VERSION override the pins; change both together.
# Build output goes to CARGO_TARGET_DIR if set (and is kept), otherwise to a
# directory under ${TMPDIR:-/tmp} that is removed on exit.
# Takes about 2 minutes on 4 cores.

set -euo pipefail
export LC_ALL=C

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

nightly="${PUBLIC_API_NIGHTLY:-nightly-2026-12-13}"
public_api_version="${PUBLIC_API_VERSION:-0.53.0}"

# Known exceptions, which the 1.0 owner has still to decide about. Do not add
# to these lists to silence a new finding; remove entries as they are fixed.
# Format: SCOPE, a space, then the exact line. SCOPE limits when the line may
# go missing, so that the same line removed by another feature still fails:
#   backend  the two sets have different active maths backends
#   alloc    the larger set adds `alloc`
known_removals() {
    cat <<'EOF'
# `Number` is the value type of the active backend. Signatures that use it are
# listed by this name, so its change shows here only.
backend pub type embedded_charts::math::Number = f32
backend pub type embedded_charts::math::Number = fixed::types::I16F16
backend pub type embedded_charts::math::Number = i32
# `Math::backend()` returns the struct of the active backend.
backend pub fn embedded_charts::math::Math::backend() -> embedded_charts::math::CordicBackend
backend pub fn embedded_charts::math::Math::backend() -> embedded_charts::math::FallbackBackend
backend pub fn embedded_charts::math::Math::backend() -> embedded_charts::math::FixedPointBackend
backend pub fn embedded_charts::math::Math::backend() -> embedded_charts::math::IntegerBackend
backend pub fn embedded_charts::math::Math::backend() -> embedded_charts::math::LibmBackend
# `DefaultBackend` names the struct of the active backend.
backend pub use embedded_charts::math::backends::DefaultBackend = embedded_charts::math::backends::CordicBackend
backend pub use embedded_charts::math::backends::DefaultBackend = embedded_charts::math::backends::FallbackBackend
backend pub use embedded_charts::math::backends::DefaultBackend = embedded_charts::math::backends::FixedPointBackend
backend pub use embedded_charts::math::backends::DefaultBackend = embedded_charts::math::backends::IntegerBackend
backend pub use embedded_charts::math::backends::DefaultBackend = embedded_charts::math::backends::LibmBackend
# `FallbackBackend` only exists while no backend is enabled.
backend impl core::marker::Send for embedded_charts::math::FallbackBackend
backend impl core::marker::Sync for embedded_charts::math::FallbackBackend
backend impl core::marker::Unpin for embedded_charts::math::FallbackBackend
backend impl core::panic::unwind_safe::RefUnwindSafe for embedded_charts::math::FallbackBackend
backend impl core::panic::unwind_safe::UnwindSafe for embedded_charts::math::FallbackBackend
backend impl embedded_charts::math::traits::MathBackend<f32> for embedded_charts::math::FallbackBackend
backend pub fn embedded_charts::math::FallbackBackend::abs(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::atan2(&self, f32, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::ceil(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::cos(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::floor(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::ln(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::log10(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::max(&self, f32, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::min(&self, f32, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::pow(&self, f32, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::sin(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::sqrt(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::tan(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::to_degrees(&self, f32) -> f32
backend pub fn embedded_charts::math::FallbackBackend::to_radians(&self, f32) -> f32
backend pub struct embedded_charts::math::FallbackBackend
backend pub struct embedded_charts::math::backends::FallbackBackend
# With `alloc`, `AxisScale::Custom` holds a `Box<dyn ScaleTransform>`, which
# has none of these auto traits.
alloc impl core::marker::Send for embedded_charts::axes::AxisScale
alloc impl core::marker::Sync for embedded_charts::axes::AxisScale
alloc impl core::panic::unwind_safe::RefUnwindSafe for embedded_charts::axes::AxisScale
alloc impl core::panic::unwind_safe::UnwindSafe for embedded_charts::axes::AxisScale
EOF
}

# Public fields a feature adds to a struct that can be built with a literal.
# Format: FEATURE (the one that adds it), a space, then the field.
known_fields() {
    cat <<'EOF'
# `anti_alias` only exists with the renderer it configures, `render::aa`.
anti-aliasing embedded_charts::chart::line::LineChartStyle::anti_alias
anti-aliasing embedded_charts::chart::pie::PieChartStyle::anti_alias
anti-aliasing embedded_charts::chart::scatter::ScatterChartStyle::anti_alias
EOF
}

# Same order as the backend precedence described in Cargo.toml.
backends="floating-point libm-math fixed-point cordic-math integer-math"

command -v jq >/dev/null || { echo "error: jq is not installed" >&2; exit 2; }
cargo "+$nightly" --version >/dev/null || {
    echo "error: run: rustup toolchain install $nightly --profile minimal" >&2
    exit 2
}

work="$(mktemp -d "${TMPDIR:-/tmp}/feature-additivity.XXXXXX")"
trap 'rm -rf "$work"' EXIT
target="${CARGO_TARGET_DIR:-$work/target}"
case "$target" in
    /*) ;;
    *) target="$repo_root/$target" ;;
esac
export CARGO_TARGET_DIR="$target"

# The listing tool: like the wrapper in public-api.yml, but it keeps the auto
# trait impls, so that losing Send or Sync shows up.
tool="$target/feature-additivity-tool"
mkdir -p "$tool/src"
cat >"$tool/Cargo.toml" <<EOF
[package]
name = "public-api-list-auto"
version = "0.1.0"
edition = "2021"

[dependencies]
public-api = "=$public_api_version"

[workspace]
EOF
cat >"$tool/src/main.rs" <<'EOF'
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::env::args()
        .nth(1)
        .ok_or("usage: public-api-list-auto <rustdoc.json>")?;
    let api = public_api::Builder::from_rustdoc_json(json)
        .omit_blanket_impls(true)
        .build()?;
    for item in api.items() {
        println!("{item}");
    }
    Ok(())
}
EOF
cargo "+$nightly" build --quiet --release --manifest-path "$tool/Cargo.toml" \
    --target-dir "$tool/target"
list_tool="$tool/target/release/public-api-list-auto"

# One line per set: name, then every feature it enables. Sets that enable the
# same features are listed once.
cargo "+$nightly" metadata --no-deps --format-version 1 >"$work/metadata.json"
jq -r --arg manifest "$repo_root/Cargo.toml" '
    (.packages[] | select(.manifest_path == $manifest) | .features) as $f
    | def closure:
        . as $have
        | ([ .[] | $f[.][] | select(startswith("dep:") | not)
             | select(contains("?/") | not) | split("/")[0]
             | select($f[.] != null) ] + $have | unique) as $next
        | if $next == $have then $have else $next | closure end;
    [ {name: "none", on: []} ]
    + [ $f | keys[] | {name: ., on: [.]} ]
    + [ $f | keys[] | select(. != "basic-charts")
        | {name: (. + "+basic-charts"), on: [., "basic-charts"]} ]
    + [ {name: "all", on: ($f | keys)} ]
    | map(.on |= (unique | closure))
    | reduce .[] as $s ([]; if any(.[]; .on == $s.on) then . else . + [$s] end)
    | .[] | "\(.name) \(.on | join(" "))"
' "$work/metadata.json" >"$work/sets"

# The listing shows a renamed re-export, such as `DefaultBackend`, as an item of
# its own and does not say what it names, so these lines are added to it.
alias_filter='
    . as $doc
    | .index | to_entries[] | .key as $id | .value
    | select(.crate_id == 0 and .inner.module != null)
    | ($doc.paths[$id].path // empty | join("::")) as $module
    | .inner.module.items[] | $doc.index[tostring].inner.use // empty
    | select(.is_glob | not) | .name as $name
    | ($doc.paths[.id | tostring].path // empty) as $path
    | select($path[-1] != $name)
    | "pub use \($module)::\($name) = \($path | join("::"))"
'

# From the rustdoc JSON: the structs, those that a literal can build from
# outside the crate, and their public fields.
struct_filter='
    . as $doc
    | .index | to_entries[] | .key as $id | .value
    | select(.crate_id == 0 and .inner.struct != null)
    | ($doc.paths[$id].path // empty | join("::")) as $path
    | .inner.struct.kind as $kind
    | (if $kind == "unit" then {ids: [], hidden: false}
       elif $kind.tuple then
         {ids: [$kind.tuple[] | values], hidden: any($kind.tuple[]; . == null)}
       else
         {ids: $kind.plain.fields, hidden: $kind.plain.has_stripped_fields}
       end) as $fields
    | "struct \($path)",
      (if $fields.hidden or any(.attrs[]; . == "non_exhaustive") then empty
       else "literal \($path)" end),
      ($fields.ids[] | "field \($path)::\($doc.index[tostring].name)")
'

total="$(wc -l <"$work/sets")"
n=0
while read -r name features; do
    n=$((n + 1))
    echo "[$n/$total] listing $name"
    args=(--no-default-features)
    if [ "$name" = all ]; then
        args=(--all-features)
    elif [ -n "$features" ]; then
        args+=(--features "${features// /,}")
    fi
    # Without this cargo can call the unit fresh and leave the JSON that the
    # previous feature set wrote.
    cargo "+$nightly" clean --quiet -p embedded-charts
    if ! cargo "+$nightly" rustdoc --lib "${args[@]}" -- \
        -Z unstable-options --output-format json >"$work/log" 2>&1; then
        cat "$work/log" >&2
        echo "error: the documentation build for feature set $name failed" >&2
        exit 2
    fi
    json="$target/doc/embedded_charts.json"
    "$list_tool" "$json" >"$work/listing"
    jq -r "$alias_filter" "$json" >>"$work/listing"
    # Nightly-only marker traits, which no user code can name, are dropped. On a
    # type without generics, a `where` clause of an auto trait impl already
    # holds, so it is dropped too: `AxisScale` stays `Unpin` with `alloc`. A line
    # listed twice (once more under a re-export) counts once.
    sed -E \
        -e '/^impl.* core::marker::(Forget|Freeze|Move|UnsafeUnpin) for /d' \
        -e 's/^(impl core::(marker|panic::unwind_safe)::[A-Za-z]+ for [^ <]+) where .*/\1/' \
        "$work/listing" | sort -u >"$work/$n.api"
    jq -r "$struct_filter" "$json" | sort >"$work/$n.structs"
    sed -n 's/^struct //p' "$work/$n.structs" >"$work/$n.all"
    sed -n 's/^literal //p' "$work/$n.structs" >"$work/$n.literal"
    sed -n 's/^field //p' "$work/$n.structs" >"$work/$n.fields"
    printf '%s\n' "$features" | tr ' ' '\n' | sed '/^$/d' | sort >"$work/$n.on"
    printf '%s\n' "$name" >"$work/$n.name"
done <"$work/sets"

active_backend() { # set number
    local b
    for b in $backends; do
        if grep -qx -- "$b" "$work/$1.on"; then
            echo "$b"
            return
        fi
    done
    echo none
}
for ((i = 1; i <= total; i++)); do
    backend[i]="$(active_backend "$i")"
done

known_removals | sed '/^#/d;/^$/d' | sort >"$work/known-removals"
known_fields | sed '/^#/d;/^$/d' | sort >"$work/known-fields"
: >"$work/used-removals"
: >"$work/used-fields"
# Findings: kind, item, number of added features, those features, the two sets.
: >"$work/findings"

finding() { # kind, file with one item per line
    sed "s|.*|$1\t&\t$count\t$added\t${set_name}\t${larger_name}|" "$2" >>"$work/findings"
}

echo "comparing $total feature sets"
for ((i = 1; i <= total; i++)); do
    set_name="$(<"$work/$i.name")"
    for ((j = 1; j <= total; j++)); do
        # j must enable everything i does.
        [ "$i" != "$j" ] || continue
        [ -z "$(comm -23 "$work/$i.on" "$work/$j.on")" ] || continue
        larger_name="$(<"$work/$j.name")"
        comm -13 "$work/$i.on" "$work/$j.on" >"$work/added"
        count="$(wc -l <"$work/added")"
        added="$(paste -sd, "$work/added")"
        [ "$larger_name" != all ] || added="one of the $count added by --all-features"

        # Removed or changed lines, minus the known ones that are in scope.
        comm -23 "$work/$i.api" "$work/$j.api" >"$work/removed"
        if [ -s "$work/removed" ]; then
            {
                if [ "${backend[i]}" != "${backend[j]}" ]; then
                    sed -n 's/^backend //p' "$work/known-removals"
                fi
                if grep -qx alloc "$work/added"; then
                    sed -n 's/^alloc //p' "$work/known-removals"
                fi
            } | sort >"$work/allowed"
            comm -12 "$work/removed" "$work/allowed" >>"$work/used-removals"
            comm -23 "$work/removed" "$work/allowed" >"$work/new"
            finding removed "$work/new"
        fi

        # Fields gained by a struct that the smaller set can build.
        comm -13 "$work/$i.fields" "$work/$j.fields" |
            awk -v literal="$work/$i.literal" '
                BEGIN { while ((getline s < literal) > 0) is_literal[s] = 1 }
                { s = $0; sub(/::[^:]*$/, "", s); if (s in is_literal) print }
            ' >"$work/gained"
        : >"$work/new"
        while IFS= read -r field; do
            known=0
            while read -r feature name; do
                if [ "$name" = "$field" ] && grep -qx -- "$feature" "$work/added"; then
                    echo "$feature $name" >>"$work/used-fields"
                    known=1
                fi
            done <"$work/known-fields"
            [ "$known" = 1 ] || echo "$field" >>"$work/new"
        done <"$work/gained"
        finding field "$work/new"

        # Structs that lose literal syntax without gaining a public field
        # (a private field or `non_exhaustive`).
        comm -23 "$work/$i.literal" "$work/$j.literal" |
            comm -12 - "$work/$j.all" |
            while IFS= read -r s; do
                grep -qF -- "$s::" "$work/gained" || echo "$s"
            done >"$work/new"
        finding sealed "$work/new"
    done
done

status=0

if [ -s "$work/findings" ]; then
    status=1
    echo
    echo "FAIL: enabling a feature changes existing public API:"
    # One report per item, for the comparison that adds the fewest features.
    sort -t "$(printf '\t')" -k1,2 -k3,3n -k4 "$work/findings" |
        awk -F '\t' '
            $1 != kind || $2 != item {
                kind = $1; item = $2
                what["removed"] = "public API line removed or changed"
                what["field"] = "literal-constructible struct gains a public field"
                what["sealed"] = "struct can no longer be built with a literal"
                printf "\nfeature: %s  (feature set %s -> %s)\n", $4, $5, $6
                printf "  change: %s\n  item:   %s\n", what[kind], item
            }'
fi

# A used removal is recorded as the line alone, without its scope.
sort -u "$work/used-removals" >"$work/used"
sed 's/^[^ ]* //' "$work/known-removals" | sort | comm -23 - "$work/used" |
    while IFS= read -r line; do
        grep -xF -e "backend $line" -e "alloc $line" "$work/known-removals"
    done >"$work/stale-removals"
sort -u "$work/used-fields" | comm -23 "$work/known-fields" - >"$work/stale-fields"

for list in removals fields; do
    if [ -s "$work/stale-$list" ]; then
        status=1
        echo
        echo "FAIL: these entries of known_$list no longer occur; delete them:"
        sed 's/^/  /' "$work/stale-$list"
    fi
done

if [ "$status" = 0 ]; then
    echo "OK: $total feature sets, only the known exceptions"
fi
exit "$status"
