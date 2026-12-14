# host-reference

**Superseded.** The host reference for the boards' standard set is now
`hardware/chart-bench/examples/reference.rs`, and `hardware/run.sh` check
mode compares a board log against it:

    cargo run --manifest-path hardware/chart-bench/Cargo.toml --example reference -- <frdm-mcxa153|m5stack-core-basic>
    hardware/run.sh check <board> <logfile>

This crate is the older standalone tool; it still builds
(`cargo build --manifest-path hardware/host-reference/Cargo.toml --locked`)
and is kept only for its `--ascii` frame dumps of the three old FRDM-MCXA153
scenarios. Its `REF` lines are **not** the current expected values and are
not what the firmware prints now (`RUN ... END`); do not compare board logs
against them.

The rest of this file describes the old tool.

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

## Historical values (stale)

Host values from embedded-charts commit `2d06214` only; the library has
changed since (e.g. the pie drawing), so they are not current:

    REF scn=line fnv=0072c9ca lit=371
    REF scn=bar fnv=20baa026 lit=1788
    REF scn=pie fnv=1d158da2 lit=1521
