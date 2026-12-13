# host-reference

Renders the three FRDM-MCXA153 scenarios (line 32 points, bar 6 bars
`Fixed(12)`, pie 5 slices radius 28; 128x64, one bit per pixel) on the host
with the same code as `hardware/frdm-mcxa153/src/main.rs`, and prints

    REF scn=<line|bar|pie> fnv=<8 hex> lit=<n>

Use it to compare the `fnv`/`lit` a board reports with the host render.

    cargo run --release --locked
    cargo run --release --locked -- --ascii   # also dump each frame as ASCII

The numbers depend on the embedded-charts commit (it is a path dependency on
`../..`), and on the target's float behaviour: the board has no FPU. Re-run
after changing the library and compare against a board built from the same
commit. If the scenarios in the FRDM firmware change, update `src/main.rs`.

## Current host reference values

These are **host** values (x86-64 with an FPU), not board values. They are
the output of `cargo run --release --locked` for embedded-charts at commit
`2d06214` (`2d0621429ef0`):

    REF scn=line fnv=0072c9ca lit=371
    REF scn=bar fnv=20baa026 lit=1788
    REF scn=pie fnv=1d158da2 lit=1521

Compared with the earlier values for commit `0bc54ab` (the old README
carried none; they were re-derived by building this crate against `0bc54ab`):
`line` and `bar` are unchanged; `pie` changed from `fnv=56d98751 lit=1498`
to `fnv=1d158da2 lit=1521` (the pie slices are now filled as horizontal
spans). A board's RUN line is only comparable with the REF line of the same
library commit.
