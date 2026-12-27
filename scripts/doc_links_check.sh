#!/usr/bin/env bash
# Find broken relative links and images in the documents of the package.
#
# Usage: scripts/doc_links_check.sh [DIR [FILE_LIST]]
#
# DIR is the package (default: this checkout). Its files are those that
# `cargo package --list` names, or the lines of FILE_LIST if one is given.
# Every Markdown file among them is read:
#
#   - the target of a relative link or image must be in the package;
#   - a #heading must exist in the Markdown file it points to;
#   - README.md must not use relative links at all, because it is also the
#     front page on docs.rs, where they lead nowhere.
#
# Inline links and images, reference definitions and the href and src of HTML
# tags are read. Code blocks, inline code, HTML comments and absolute URLs are
# ignored, and no network is used (cargo runs with --offline).
#
# Prints "file:line: link: reason" for each fault. Exits 1 if there is one,
# 2 if the check could not run.
set -euo pipefail

# Read bytes, whatever the caller's locale is.
export LC_ALL=C

case "${1:-}" in
    -h | --help)
        sed -n '2,21p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
        exit 0
        ;;
esac
[ $# -le 2 ] || { echo "usage: $0 [DIR [FILE_LIST]]" >&2; exit 2; }

root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
[ -d "$root" ] || { echo "error: $root is not a directory" >&2; exit 2; }

work="$(mktemp -d "${TMPDIR:-/tmp}/doc-links.XXXXXX")"
trap 'rm -rf "$work"' EXIT

if [ $# -eq 2 ]; then
    [ -f "$2" ] || { echo "error: $2 not found" >&2; exit 2; }
    cp "$2" "$work/files"
else
    command -v cargo >/dev/null 2>&1 || { echo "error: 'cargo' not found on PATH" >&2; exit 2; }
    if ! (cd "$root" && cargo package --list --allow-dirty --offline) >"$work/files" 2>"$work/log"; then
        cat "$work/log" >&2
        echo "error: cargo package --list failed (it runs offline: try 'cargo fetch' first)" >&2
        exit 2
    fi
fi

# Reads one Markdown file and prints, tab separated:
#   L <line> <destination>   for each link and image
#   A <anchor>               for each heading and named HTML anchor
cat >"$work/scan.awk" <<'EOF'
function anchor(name) { print "A\t" name }

function link(line, dest) {
    gsub(/&amp;/, "\\&", dest)
    if (dest != "") print "L\t" line "\t" dest
}

# The anchor GitHub gives a heading.
function slug(text,    s) {
    s = tolower(text)
    # Punctuation and symbols: ASCII, Latin-1, U+2000 to U+2BFF, CJK and emoji.
    gsub(/\302[\200-\251\253-\264\266-\271\273-\277]/, "", s)
    gsub(/\303[\227\267]/, "", s)
    gsub(/\342[\200-\257][\200-\277]/, "", s)
    gsub(/\343\200[\200-\277]/, "", s)
    gsub(/[\360-\364][\200-\277][\200-\277][\200-\277]/, "", s)
    gsub(/[^a-z0-9 _\200-\377-]/, "", s)
    gsub(/ /, "-", s)
    return s
}

function heading(text,    s, n) {
    s = slug(text)
    if (s in seen) {
        do n = s "-" (++seen[s]); while (n in seen)
        s = n
    }
    seen[s] = 0
    anchor(s)
}

# The destination that starts at position i of s, just after "](". Sets
# "after" to the position behind the closing ")"; returns "" if this is not
# a link after all.
function destination(s, i,    c, d, depth, n, q) {
    n = length(s)
    while (i <= n && substr(s, i, 1) ~ /[ \t\n]/) i++
    if (substr(s, i, 1) == "<") {
        for (i++; i <= n && (c = substr(s, i, 1)) != ">"; i++) {
            if (c == "\n") return ""
            d = d c
        }
        i++
    } else {
        for (; i <= n; i++) {
            c = substr(s, i, 1)
            if (c ~ /[ \t\n]/) break
            if (c == "\\" && substr(s, i + 1, 1) ~ /[^a-zA-Z0-9 \t\n]/) { d = d substr(s, ++i, 1); continue }
            if (c == "(") depth++
            if (c == ")" && !depth--) break
            d = d c
        }
    }
    while (i <= n && substr(s, i, 1) ~ /[ \t\n]/) i++
    q = substr(s, i, 1)
    if (q == "\"" || q == "'" || q == "(") {
        if (q == "(") q = ")"
        for (i++; i <= n && substr(s, i, 1) != q; i++)
            if (substr(s, i, 1) == "\\") i++
        for (i++; i <= n && substr(s, i, 1) ~ /[ \t\n]/; i++) ;
    }
    if (substr(s, i, 1) != ")") return ""
    after = i + 1
    return d
}

# Links, images and anchors of the HTML tag that starts on line "line".
function tag(t, line,    name, value, before, q) {
    while (match(t, /[ \t\n](href|src|id|name)[ \t\n]*=[ \t\n]*("[^"]*"|'[^']*'|[^ \t\n"'>]+)/)) {
        before = substr(t, 1, RSTART)
        value = substr(t, RSTART + 1, RLENGTH - 1)
        t = substr(t, RSTART + RLENGTH)
        line += gsub(/\n/, "", before)
        name = value
        sub(/[ \t\n]*=.*/, "", name)
        sub(/^[^=]*=[ \t\n]*/, "", value)
        q = substr(value, 1, 1)
        if (q == "\"" || q == "'") value = substr(value, 2, length(value) - 2)
        if (name == "href" || name == "src") link(line, value)
        else anchor(value)
    }
}

# Scans a block of text that starts on line "line" for links. Returns it as
# the reader sees it, for the anchor of a heading.
function inline(s, line,    i, j, n, c, run, k, out, depth, d, skip) {
    n = length(s)
    for (i = 1; i <= n; i++) {
        c = substr(s, i, 1)
        if (c == "\n") line++
        if (c == "\\" && substr(s, i + 1, 1) ~ /[^a-zA-Z0-9 \t\n]/) {
            out = out substr(s, ++i, 1)
            continue
        }
        if (c == "`") {
            # A code span ends at the next run of as many backticks.
            for (run = 1; substr(s, i + run, 1) == "`"; run++) ;
            for (j = i + run; j <= n; j += k) {
                for (k = 0; substr(s, j + k, 1) == "`"; k++) ;
                if (k == run) break
                if (!k) k = 1
            }
            if (j <= n) {
                d = substr(s, i + run, j - i - run)
                out = out d
                line += gsub(/\n/, "", d)
                i = j + run - 1
            } else {
                i += run - 1
            }
            continue
        }
        if (c == "<") {
            if (substr(s, i, 4) == "<!--") {
                j = index(substr(s, i + 4), "-->")
                if (j) {
                    d = substr(s, i, j + 6)
                    line += gsub(/\n/, "", d)
                    i += j + 5
                    continue
                }
            }
            if (match(substr(s, i), /^<\/?[a-zA-Z][a-zA-Z0-9-]*([ \t\n\/]([^>"']|"[^"]*"|'[^']*')*)?>/)) {
                d = substr(s, i, RLENGTH)
                i += RLENGTH - 1
                tag(d, line)
                line += gsub(/\n/, "", d)
                continue
            }
        }
        if (c == "[") {
            depth++
        } else if (c == "]" && depth) {
            depth--
            if (substr(s, i + 1, 1) == "(") {
                d = destination(s, i + 2)
                if (d != "") {
                    link(line, d)
                    skip = substr(s, i, after - i)
                    line += gsub(/\n/, "", skip)
                    i = after - 1
                }
            }
            continue
        } else if (c == "!" && substr(s, i + 1, 1) == "[") {
            # The alternative text of an image is not part of an anchor.
            if (match(substr(s, i), /^!\[[^]]*\]\(/)) {
                d = destination(s, i + RLENGTH)
                if (d != "") {
                    link(line, d)
                    skip = substr(s, i, after - i)
                    line += gsub(/\n/, "", skip)
                    i = after - 1
                }
            }
            continue
        } else {
            # Underscores around a word are emphasis; inside a word they stay.
            if (c == "_" && (substr(s, i - 1, 1) !~ /[a-zA-Z0-9]/ || substr(s, i + 1, 1) !~ /[a-zA-Z0-9]/))
                continue
            out = out c
        }
    }
    return out
}

function flush() {
    if (block != "") inline(block, start)
    block = ""
}

{ sub(/\r$/, "") }

comment {
    if (!(i = index($0, "-->"))) next
    comment = 0
    $0 = substr($0, i + 3)
}

{
    # Quote markers do not change what a line is.
    text = $0
    while (sub(/^ ? ? ?> ?/, "", text)) ;
}

fence != "" {
    s = text
    sub(/^[ \t]+/, "", s)
    sub(/[ \t]+$/, "", s)
    if (index(s, fence) == 1) {
        gsub(substr(fence, 1, 1), "", s)
        if (s == "") fence = ""
    }
    next
}

# A fence, also one that is indented as part of a list item.
match(text, /^[ \t]*(```+|~~~+)/) {
    s = substr(text, RSTART, RLENGTH)
    sub(/^[ \t]+/, "", s)
    if (!(substr(s, 1, 1) == "`" && index(substr(text, RSTART + RLENGTH), "`"))) {
        flush()
        fence = s
        next
    }
}

text ~ /^[ \t]*$/ { flush(); blank = 1; next }

# An indented code block cannot interrupt a paragraph, and inside a list the
# indentation belongs to the list item.
text ~ /^(    |\t)/ && !list && (code || block == "") && (code || blank || NR == 1) {
    code = 1
    next
}

{
    code = 0
    item = (text ~ /^[ \t]*([-+*]|[0-9]+[.)])[ \t]/)
    if (item) list = 1
    else if (blank && text !~ /^[ \t]/) list = 0
    blank = 0
}

text ~ /^[ \t]*<!--/ && !index(text, "-->") {
    flush()
    comment = 1
    next
}

# A reference definition.
block == "" && text ~ /^ ? ? ?\[[^]^][^]]*\]:[ \t]*[^ \t]/ {
    sub(/^ *\[[^]]*\]:[ \t]*/, "", text)
    if (text ~ /^</) { sub(/^</, "", text); sub(/>.*/, "", text) }
    else sub(/[ \t].*/, "", text)
    link(NR, text)
    next
}

text ~ /^ ? ? ?##?#?#?#?#?([ \t]|$)/ {
    flush()
    sub(/^ *#+[ \t]*/, "", text)
    sub(/[ \t]+#+[ \t]*$/, "", text)
    sub(/[ \t]+$/, "", text)
    heading(inline(text, NR))
    next
}

# The underline of a heading of the other kind.
block != "" && !item && text ~ /^ ? ? ?(=+|-+)[ \t]*$/ {
    s = block
    sub(/^[ \t]+/, "", s)
    sub(/[ \t]+$/, "", s)
    heading(inline(s, start))
    block = ""
    next
}

# A list item or a table row ends the block before it.
item || text ~ /^[ \t]*\|/ { flush() }

{
    if (block == "") { block = text; start = NR }
    else block = block "\n" text
}

END { flush() }
EOF

# Sets $path to the file or directory that $1, written in $2, points to.
# Fails if it is above the package.
resolve() {
    local target=$1 dir='' part
    local -a parts stack=()
    case $2 in */*) dir=${2%/*} ;; esac
    case $target in /*) dir='' ;; esac
    IFS=/ read -r -a parts <<<"$dir/$target"
    for part in ${parts[@]+"${parts[@]}"}; do
        case $part in
            '' | .) ;;
            ..)
                [ ${#stack[@]} -gt 0 ] || return 1
                unset "stack[$((${#stack[@]} - 1))]"
                ;;
            *) stack+=("$part") ;;
        esac
    done
    path=$(IFS=/; printf '%s' "${stack[*]-}")
}

# Sets $decoded to $1 with its %XX escapes replaced.
decode() {
    decoded=$1
    if [[ $1 =~ %[0-9A-Fa-f]{2} ]]; then
        decoded=$(printf '%s' "$1" | sed 's/\\/\\\\/g; s/%\([0-9A-Fa-f][0-9A-Fa-f]\)/\\x\1/g')
        printf -v decoded '%b' "$decoded"
    fi
}

is_markdown() {
    case $1 in *.[mM][dD] | *.[mM][aA][rR][kK][dD][oO][wW][nN]) return 0 ;; esac
    return 1
}

# In the package: a listed file, or a directory that holds one.
in_package() {
    [ -z "$1" ] && return 0
    P=$1 awk '$0 == ENVIRON["P"] || index($0, ENVIRON["P"] "/") == 1 { found = 1; exit }
        END { exit !found }' "$work/files"
}

documents=()
while IFS= read -r file; do
    if is_markdown "$file"; then documents+=("$file"); fi
done <"$work/files"
[ ${#documents[@]} -gt 0 ] || { echo "error: the package has no Markdown file" >&2; exit 2; }

# Scan every document before any #heading is looked up.
for doc in "${documents[@]}"; do
    [ -f "$root/$doc" ] || { echo "error: $root/$doc is listed but does not exist" >&2; exit 2; }
    mkdir -p "$work/scan/$(dirname "$doc")"
    awk -f "$work/scan.awk" "$root/$doc" >"$work/scan/$doc"
done

links=0
faults=0
fault() {
    printf '%s:%s: %s: %s\n' "$doc" "$line" "$dest" "$1"
    faults=$((faults + 1))
}

for doc in "${documents[@]}"; do
    while IFS=$'\t' read -r kind line dest; do
        [ "$kind" = L ] || continue
        # Absolute URLs have a scheme, or start with //.
        if [[ $dest =~ ^([A-Za-z][A-Za-z0-9+.-]*:|//) ]]; then continue; fi
        links=$((links + 1))

        fragment=''
        target=$dest
        case $target in *'#'*) fragment=${target#*#} target=${target%%#*} ;; esac
        decode "${target%%\?*}"
        target=$decoded

        if [ -z "$target" ]; then
            path=$doc
        elif ! resolve "$target" "$doc"; then
            fault "target is outside the package"
            continue
        fi

        if ! in_package "$path"; then
            if [ -e "$root/$path" ]; then
                fault "target is not in the package"
            else
                fault "target does not exist"
            fi
            continue
        fi

        if [ -n "$fragment" ] && is_markdown "$path" && [ -f "$work/scan/$path" ]; then
            decode "$fragment"
            if ! A=$decoded awk -F '\t' '$1 == "A" && $2 == ENVIRON["A"] { found = 1; exit }
                    END { exit !found }' "$work/scan/$path"; then
                fault "no such heading in $path"
                continue
            fi
        fi

        if [ "$doc" = README.md ]; then
            fault "relative link, which does not work on docs.rs"
        fi
    done <"$work/scan/$doc"
done

echo "doc links: ${#documents[@]} Markdown files, $links relative links, $faults faults" >&2
[ "$faults" -eq 0 ]
