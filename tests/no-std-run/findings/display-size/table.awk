# Turns the RESULT lines of the host program into the rows of the README's
# table: one row per chart, one cell per backend.
#
# A cell is "<last right> / <first wrong>" along the ladder of sizes. A wrong
# 128x64 with a right 320x240 is a fault of the small display, marked with a
# dagger, and the limit is then the first wrong size above it. A double dagger
# marks a cell with a right size above the first wrong one.
BEGIN { split(backends, order, " ") }
/^RESULT/ {
    for (i = 2; i <= NF; i++) { split($i, a, "="); v[a[1]] = a[2] }
    b = v["backend"]; c = v["chart"]
    if (!(c in seen)) { seen[c] = 1; chart[++charts] = c }
    n = ++count[b, c]
    size[b, c, n] = v["size"]
    wrong[b, c, n] = v["verdict"] != "right"
}
END {
    for (i = 1; i <= charts; i++) {
        c = chart[i]
        row = "| " c " |"
        for (j = 1; j in order; j++) {
            b = order[j]
            n = count[b, c]
            small = n > 1 && wrong[b, c, 1] && !wrong[b, c, 2]
            first = 0
            for (k = small ? 2 : 1; k <= n; k++)
                if (wrong[b, c, k]) { first = k; break }
            again = 0
            for (k = first + 1; first && k <= n; k++)
                if (!wrong[b, c, k]) again = 1
            if (!first) cell = size[b, c, n] " / -"
            else cell = (first == 1 ? "none" : size[b, c, first - 1]) " / " size[b, c, first]
            row = row " " cell (small ? " †" : "") (again ? " ‡" : "") " |"
        }
        print row
    }
}
