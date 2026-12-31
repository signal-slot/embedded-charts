# Seeded sweep of anti-aliased drawing and fills

Draws generated gradient and pattern fills, anti-aliased marks and anti-aliased
charts on the host and on two emulated processors and compares the frames. No
expected value is stored: all programs are built from this tree in the same run,
with the same maths backend and without the `std` feature.

```sh
./check.sh                          # all five backends
./check.sh fixed-point libm-math    # only these
./check.sh --self-test              # proves that the check can fail
SWEEP_SEED=7 SWEEP_CASES=400 ./check.sh    # other and more cases
```

| Target | Machine |
|---|---|
| `thumbv6m-none-eabi` | QEMU `mps2-an385`: a Cortex-M3 that runs Cortex-M0 code |
| `riscv32imac-unknown-none-elf` | QEMU riscv32 `virt` with `-bios none` |

An emulator pass is not an on-board result, emulator times are not measurements,
and the images use far more memory than a small processor has.

## Cases

Every family has 40 cases.

| Group | Families | Cases | Backends |
|---|---|---|---|
| Fills (`FILLS` in `src/cases.rs`) | 6: linear and radial gradients, each with the nearest and with the blended colour, patterns, colour lists | 240 | all five |
| Anti-aliased (`MARKS` in `src/aa.rs`) | 12: line, polyline (slice and iterator), circle, ring, sector; line, smoothed line, animated line, pie, donut and scatter chart | 480 | `floating-point` |

The library's `anti-aliasing` and `no_std` features force the `floating-point`
backend, so the other four are built without them and draw only the fills.

Each case has its own xorshift32 generator, seeded from the seed, the family and
the case number: a case stays the same whatever runs before it. The generator uses
integers only; a random real number is one integer divided by another, so it is
finite and never -0.0.

A line is `<family> <case> <result> sum=<FNV-1a of the frame> lit=<pixels>`. The
result is `ok` or the library's error. The frame is 128x64 Rgb565; the checksum
covers the colour of every pixel, and lit pixels are those that are not black.

## check.sh

Exit status: 0 all lines match; 1 a difference, missing case, panic, timeout or
failed build; 2 wrong usage or an emulator is missing. It also fails if the host
draws fewer than 100 fill cases, or fewer than 200 anti-aliased ones with
`floating-point`. The outputs stay in `target/check/<backend>/` (`host.txt`,
`arm.txt`, `riscv.txt`).

Requirements: both Rust targets, `qemu-system-arm` and `qemu-system-riscv32`.
`qemu-system-riscv32` is taken from `$QEMU_SYSTEM_RISCV32` (or `$QEMU_RISCV32`),
then `PATH`, then a copy unpacked in `$CONNECTED_DEPS_DIR/qemu-riscv32/root`
(without that variable: in `target/`). One counts only if it runs and has the
`virt` machine; a variable that names one that does not is an error.
Ubuntu 26.04 has the program in the package `qemu-system-riscv`, older
releases such as 24.04 in `qemu-system-misc`.
Without root, unpack it there:

```sh
mkdir -p "$CONNECTED_DEPS_DIR/qemu-riscv32"
cd "$CONNECTED_DEPS_DIR/qemu-riscv32"
apt-get download qemu-system-riscv || apt-get download qemu-system-misc
dpkg-deb -x qemu-system-*.deb root
```

`QEMU_TIMEOUT` is the limit in seconds for
one emulator run (600; the hanging image of the self-test gets 10). The
anti-aliased cases take most of the time.

A difference is a finding: reduce it to the smallest call, and do not store or
tolerate it.
