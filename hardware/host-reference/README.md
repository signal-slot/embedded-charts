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
