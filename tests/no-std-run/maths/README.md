# Maths probe

Compares the maths of embedded-charts between the host and two emulated
processors, bit for bit. Charts can only match if these functions do, so a
difference in a chart is looked up here first.

| Machine | Code | Output and exit |
|---|---|---|
| host | this machine's target, library built without `std` | stdout |
| QEMU `mps2-an385` | `thumbv6m-none-eabi`; the emulated core is a Cortex-M3 running Cortex-M0 code | semihosting |
| QEMU riscv32 `virt`, `-bios none` | `riscv32imac-unknown-none-elf` | UART and test device |

An emulator pass is not a result from a board, and its run time is not a
measurement.

## Running

```sh
./check.sh                              # all five backends, both machines
./check.sh fixed-point                  # one backend
./check.sh --dev                        # with overflow checks and debug assertions
./check.sh --inputs libm-math           # also list the inputs behind NaN differences
./check.sh --detail Math::sin/special libm-math   # one group, input by input
./check.sh --self-test                  # prove that the check can fail
```

Nothing is stored: host and targets are built from the same commit and their
lines compared. Exit status:

| Status | Meaning |
|---|---|
| 0 | every bit matches |
| 1 | a value differs, a line is missing, or a run panicked, timed out or failed |
| 2 | the check cannot run (a program is missing, wrong arguments) |
| 3 | every value matches, but NaN results differ in their sign or payload bits |

Status 3 is its own case because Rust does not define those bits for a NaN that
arithmetic produces: x86 makes `0xffc00000`, the software floating point of both
targets `0x7fc00000`. It is still a failure, so that nothing is hidden. Such
lines start with `NANBITS`, those with another value with `DIFF`.

**At present the check exits 3**: every value matches, and only the bits of NaN
results differ. Mostly it is the sign, for example for `Math::sin` of
`f32::from_bits(0xffc00000)` with `floating-point` (host `7fc00000`, both targets
`ffc00000`). In some interpolation results the payload differs as well, such as
`7fc12345` on one side and `ffc00000` on the other.

## Output

One line per function and input group:

```text
Math::sqrt ordinary n=408 fnv=0123456789abcdef values=0123456789abcdef
```

`n` counts the calls. `fnv` is the FNV-1a checksum of the result bits; `values`
is the same with every NaN counted as `f32::NAN`. The first line names the
backend type that the library selected, the last one counts the lines.

With `--detail`, and after a difference, every call is a line of its own with
the raw bits of the arguments and results; a NaN is marked `n`. Interpolated
curves are called `c<number>`; `interpolation::curves/<group>` gives the x and y
bits of their points. `ffffffff` without a mark there stands for an error result.

Covered are all functions of `Math`, the `f32` and `i32` number conversions, and
the functions of `math::interpolation` that compute points. The check reads the
function names from `src/math`, so it fails when a new one has no line.

The groups are in `src/inputs.rs`: `ordinary`, `small`, `large`, `zeros` (both
signs for `f32`), `limits`, `special` (infinities and quiet NaNs, `f32` only) and
`spread` (a fixed walk over all bit patterns). Fixed-point and integer backends
get their own values as raw `Number` bits.

## Requirements

- Rust targets `thumbv6m-none-eabi` and `riscv32imac-unknown-none-elf`
- `qemu-system-arm` and `qemu-system-riscv32`

The last one is taken from `$QEMU_RISCV32` (or `$QEMU_SYSTEM_RISCV32`),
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

`JOBS` sets how many backends are built at once (default: one per core, limited
by free memory) and `QEMU_TIMEOUT` the seconds per run (60).
