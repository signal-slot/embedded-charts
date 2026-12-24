# riscv-virt-imc

Runs the scenarios of [`tests/no-std-run`](../README.md) as
`riscv32imc-unknown-none-elf` code, the target of chips without atomic
instructions such as the ESP32-C3, and compares every line with the host program
of the same sources and maths backend.

A pass means that emulated RV32IMC code computed the same results as the host.
**It is not an on-board result** and says nothing about timing.

## Running

```sh
bash tests/no-std-run/riscv-virt-imc/check.sh               # all five backends
bash tests/no-std-run/riscv-virt-imc/check.sh fixed-point   # only this one
bash tests/no-std-run/riscv-virt-imc/check.sh --compare     # compare the last outputs again
bash tests/no-std-run/riscv-virt-imc/check.sh --help        # options, exit status
```

There is no second crate: `check.sh` builds [`../riscv-virt`](../riscv-virt)
with another `--target` into its own `target/<backend>/`, where `target.out` and
`host.out` are the outputs of the last run. The image, its memory layout, its
exit statuses, the deliberate faults (`--fault`) and the way QEMU is found are
described there. `check.sh` takes the QEMU functions from that directory's
`check.sh`, so they exist once. Backends are built and run one after another.

## No atomic instructions

Two things show it, and a pass needs both:

- Every image is disassembled, with the atomic extension enabled in the
  disassembler, and must contain no `lr`, `sc` or `amo` instruction.
- QEMU runs with `-cpu rv32,a=false,zawrs=false`, where such an instruction
  traps as illegal.

Before the backends, `atomic-probe.rs` (one `amoadd.w`) proves that the scan
finds an atomic instruction and that this CPU traps on it. If not, the script
stops with exit status 2.
