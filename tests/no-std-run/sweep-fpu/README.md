# Seeded chart sweep with a hardware FPU

Runs the cases of [`../sweep-charts`](../sweep-charts/README.md) as
`thumbv7em-none-eabihf` code on QEMU `mps2-an386` (a Cortex-M4 with FPU) and
compares every line with a host build of the same tree and the same maths
backend, without the `std` feature. No expected value is stored.

```sh
./check.sh                          # all five backends
./check.sh fixed-point libm-math    # only these
./check.sh --self-test              # proves that the check can fail
SWEEP_SEED=7 SWEEP_CASES=400 ./check.sh    # other and more cases
```

The cases, the frame, the generator and the line format come from the library
of `sweep-charts`, the semihosting code and the linker script from its files.
An emulator pass is not an on-board result and emulator times are not
measurements.

## The FPU

The reset handler of `cortex-m-rt` switches the FPU on in an `eabihf` image,
before it calls the entry point. For each image `check.sh` disassembles it and
fails if there is no single-precision FPU instruction, if the reset handler does
not write `CPACR`, or if an FPU instruction runs before that. The disassembly
stays in `target/check/<backend>/disassembly.txt` (`reset.txt`: the reset
handler).

## check.sh

Exit status: 0 all lines match; 1 a difference, missing case, panic, timeout,
failed build or an image without FPU code; 2 wrong usage or a tool is missing.
It also fails if a backend runs fewer than 200 cases. The outputs stay in
`target/check/<backend>/` (`host.txt`, `arm.txt`).

Requirements: the target `thumbv7em-none-eabihf`, `qemu-system-arm`
(`QEMU_SYSTEM_ARM` names another) and `llvm-objdump` from
`rustup component add llvm-tools` (`LLVM_OBJDUMP` names another).
`QEMU_TIMEOUT` is the limit in seconds for one emulator run (120, in the
self-test 10).

A difference is a finding: reduce it to the smallest call, and do not store or
tolerate it.
