//! One atomic instruction, to prove that the emulated CPU of `check.sh` traps
//! on it. QEMU exits with status 0 if the instruction ran, and with 10 plus
//! `mcause` (12: illegal instruction) if it trapped.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// The writes go to the `virt` machine's test device at 0x100000.
core::arch::global_asm!(
    ".section .text.start, \"ax\"",
    ".global _start",
    "_start:",
    "la t0, 2f",
    "csrw mtvec, t0",
    "li t0, 0x80100000",
    ".option push",
    ".option arch, +a",
    "amoadd.w zero, zero, (t0)",
    ".option pop",
    "li t1, 0x5555",
    "j 3f",
    ".balign 4",
    "2:",
    "csrr t1, mcause",
    "addi t1, t1, 10",
    "slli t1, t1, 16",
    "li t0, 0x3333",
    "or t1, t1, t0",
    "3:",
    "li t0, 0x100000",
    "sw t1, 0(t0)",
    "4: j 4b",
);
