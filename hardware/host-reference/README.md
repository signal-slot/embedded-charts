# host-reference

**Superseded.** The host reference for the boards' standard set is now
`hardware/chart-bench/examples/reference.rs`, and `hardware/run.sh` check
mode compares a board log against it:

    cargo run --manifest-path hardware/chart-bench/Cargo.toml --example reference -- <frdm-mcxa153|m5stack-core-basic>
    hardware/run.sh check <board> <logfile>

This crate is the older standalone tool; it still builds
(`cargo build --manifest-path hardware/host-reference/Cargo.toml --locked`)
and is kept only for its `--ascii` frame dumps of the three old FRDM-MCXA153
scenarios. Its `REF` lines are not what the firmware prints now
(`RUN ... END`), and `hardware/run.sh check` does not read them; check board
logs as shown above.

The rest of this file describes the old tool.

Renders the three FRDM-MCXA153 scenarios (line 32 points, bar 6 bars
`Fixed(12)`, pie 5 slices radius 28; 128x64, one bit per pixel) on the host
with its own copy of the scenarios (the firmware takes them from
`hardware/chart-bench`), and prints

    REF scn=<line|bar|pie> fnv=<8 hex> lit=<n>

Use it to compare the `fnv`/`lit` a board reports with the host render.

    cargo run --release --locked
    cargo run --release --locked -- --ascii   # also dump each frame as ASCII

The numbers depend on the embedded-charts commit (it is a path dependency on
`../..`), and on the target's float behaviour: the board has no FPU. Re-run
after changing the library and compare against a board built from the same
commit. If the scenarios in `hardware/chart-bench` change, update
`src/main.rs`.

## Current values

The `line` values were recorded at commit `2d06214`, and the program prints
the same at commit `a5ed6ed`. The `bar` values were measured at commit
`443fc21`, where bars start at zero. The `pie` values were measured at commit
`3586856`; they include commit `be0eb53`, which gives the centre pixel of a
solid pie a slice colour. Firmware built before the bar or pie change draws
the old frame, so its checksum and photos must not be compared with the new
values. All three equal the `fnv=` and `lit=` of the `line32`, `bar6` and
`pie5r28` lines of the chart-bench host reference (`floating-point`):

    REF scn=line fnv=0072c9ca lit=371
    REF scn=bar fnv=e7dd3be0 lit=2244
    REF scn=pie fnv=0a974213 lit=1522
