//! What differs between the host and the two emulated machines: the output, the
//! end of the program, the clock and the stack measurement.

pub use imp::{exit, now, Out};

use core::fmt;

/// Runs `body` and ends the program.
pub fn run(body: impl FnOnce(&mut Out) -> fmt::Result) -> ! {
    let mut out = Out::new();
    exit(body(&mut out).is_ok())
}

/// Bytes of stack that `f` uses, without the call itself; 0 on the host.
///
/// Paints [`WATCHED`] bytes below the stack pointer, calls `f`, and looks for the
/// deepest word that changed. Space that is reserved but never written does not
/// count.
pub fn stack_of<F: FnMut()>(mut f: F) -> u32 {
    extern "C" fn call<F: FnMut()>(f: *mut F) {
        // SAFETY: `stack_of` passes a pointer to its own closure, which it does
        // not use meanwhile.
        unsafe { (*f)() }
    }
    imp::stack_of(call::<F>, &mut f)
}

/// Checks the stack measurement on two calls whose use is known, and the clock on
/// a loop of known length. check.sh judges the lines.
pub fn self_check(out: &mut Out) -> fmt::Result {
    imp::self_check(out)
}

/// Bytes that are watched for a change.
#[cfg(target_os = "none")]
const WATCHED: usize = 64 * 1024;

/// The parts that are the same on both emulated machines.
#[cfg(target_os = "none")]
mod image {
    use super::{exit, Out, WATCHED};
    use core::fmt::Write;
    use core::hint::black_box;

    extern "C" {
        /// `stack_frames_measure(f, context, bytes)`: see [`super::stack_of`].
        fn stack_frames_measure(f: *const (), context: *mut (), bytes: usize) -> u32;
        /// Writes one word, `bytes` below the stack pointer at its entry.
        fn stack_frames_poke(bytes: usize);
    }

    pub fn stack_of<F>(call: extern "C" fn(*mut F), f: *mut F) -> u32 {
        // SAFETY: both memory layouts have megabytes of free RAM below the stack
        // pointer, and no interrupt is enabled. `call` takes one pointer.
        let used = unsafe { stack_frames_measure(call as *const (), f.cast(), WATCHED) };
        assert!((used as usize) < WATCHED);
        used
    }

    #[inline(never)]
    fn array_of_1024() {
        let mut array = [0u8; 1024];
        black_box(&mut array);
    }

    pub fn check_stack(out: &mut Out) -> core::fmt::Result {
        for bytes in [4, 64, 1000, 4096, 40000] {
            // SAFETY: as in `stack_of`; the function only writes to free RAM.
            let used = unsafe {
                stack_frames_measure(stack_frames_poke as *const (), bytes as *mut (), WATCHED)
            };
            writeln!(out, "PROBE poke={bytes} stack={used}")?;
        }
        writeln!(out, "PROBE array=1024 stack={}", stack_of_fn(array_of_1024))
    }

    fn stack_of_fn(f: fn()) -> u32 {
        super::stack_of(|| black_box(f)())
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        // Without core::fmt, which the small images would else link.
        let mut out = Out::new();
        let _ = out.write_str("\nPANIC ");
        if let Some(at) = info.location() {
            let _ = out.write_str(at.file());
            let mut digits = [b' '; 10];
            let mut line = at.line();
            for d in digits.iter_mut().rev() {
                *d = b'0' + (line % 10) as u8;
                line /= 10;
            }
            let _ = out.write_str(" line ");
            let _ = out.write_str(core::str::from_utf8(&digits).unwrap_or(""));
        }
        let _ = out.write_str("\n");
        exit(false)
    }
}

/// QEMU mps2-an385: semihosting, and SysTick as the clock.
#[cfg(all(target_arch = "arm", target_os = "none"))]
mod imp {
    pub use super::image::stack_of;
    use core::fmt::{self, Write};
    use cortex_m::peripheral::{syst::SystClkSource, SYST};
    use cortex_m_semihosting::{debug, hio};

    core::arch::global_asm!(
        ".section .text.stack_frames, \"ax\"",
        ".global stack_frames_measure",
        ".type stack_frames_measure, %function",
        ".thumb_func",
        "stack_frames_measure:",
        "push {{r4, r5, r6, lr}}",
        "mov r4, sp",
        "subs r5, r4, r2",
        "ldr r6, =0xc5c5c5c5",
        "mov r2, r5",
        "1: str r6, [r2]",
        "adds r2, #4",
        "cmp r2, r4",
        "blo 1b",
        "mov r3, r0",
        "mov r0, r1",
        "blx r3",
        "2: ldr r0, [r5]",
        "cmp r0, r6",
        "bne 3f",
        "adds r5, #4",
        "cmp r5, r4",
        "blo 2b",
        "3: subs r0, r4, r5",
        "pop {{r4, r5, r6, pc}}",
        ".pool",
        ".global stack_frames_poke",
        ".type stack_frames_poke, %function",
        ".thumb_func",
        "stack_frames_poke:",
        "mov r1, sp",
        "subs r1, r1, r0",
        "str r0, [r1]",
        "bx lr",
    );

    pub struct Out(Option<hio::HostStream>);

    impl Out {
        pub(super) fn new() -> Self {
            // SAFETY: nothing else uses SysTick; no interrupt is enabled.
            let mut syst = unsafe { cortex_m::Peripherals::steal() }.SYST;
            syst.set_clock_source(SystClkSource::Core);
            syst.set_reload(0x00ff_ffff);
            syst.clear_current();
            syst.enable_counter();
            Self(hio::hstdout().ok())
        }
    }

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.0.as_mut().ok_or(fmt::Error)?.write_str(s)
        }
    }

    pub fn exit(success: bool) -> ! {
        loop {
            debug::exit(if success {
                debug::EXIT_SUCCESS
            } else {
                debug::EXIT_FAILURE
            });
        }
    }

    /// Instructions so far, modulo 2^24 * 40. Under `-icount shift=0` every
    /// instruction takes 1 ns and the 25 MHz timer ticks every 40.
    #[inline(always)]
    pub fn now() -> u32 {
        (0x00ff_ffff - SYST::get_current()) * 40
    }

    pub fn self_check(out: &mut Out) -> fmt::Result {
        super::image::check_stack(out)?;
        for rounds in [1_000u32, 100_000, 10_000_000] {
            let start = now();
            // SAFETY: only counts a register down to zero; two instructions a round.
            unsafe {
                core::arch::asm!("2:", "subs {n}, #1", "bne 2b", n = inout(reg) rounds => _);
            }
            let counted = now().wrapping_sub(start);
            writeln!(out, "LOOP instructions={} counted={counted}", 2 * rounds)?;
        }
        Ok(())
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        let _ = Out::new().write_str("\nPANIC HardFault\n");
        exit(false)
    }
}

/// QEMU's riscv32 virt machine: its UART and its test device. No clock.
#[cfg(all(target_arch = "riscv32", target_os = "none"))]
mod imp {
    pub use super::image::{check_stack as self_check, stack_of};
    use core::fmt::{self, Write};
    use core::ptr::{read_volatile, write_volatile};

    core::arch::global_asm!(
        ".section .text.stack_frames, \"ax\"",
        ".global stack_frames_measure",
        "stack_frames_measure:",
        "addi sp, sp, -16",
        "sw ra, 12(sp)",
        "sw s0, 8(sp)",
        "sw s1, 4(sp)",
        "li s1, 0xc5c5c5c5",
        "sub s0, sp, a2",
        "mv t0, s0",
        "1: sw s1, 0(t0)",
        "addi t0, t0, 4",
        "bltu t0, sp, 1b",
        "mv t0, a0",
        "mv a0, a1",
        "jalr t0",
        "2: lw t0, 0(s0)",
        "bne t0, s1, 3f",
        "addi s0, s0, 4",
        "bltu s0, sp, 2b",
        "3: sub a0, sp, s0",
        "lw ra, 12(sp)",
        "lw s0, 8(sp)",
        "lw s1, 4(sp)",
        "addi sp, sp, 16",
        "ret",
        ".global stack_frames_poke",
        "stack_frames_poke:",
        "sub a1, sp, a0",
        "sw a0, 0(a1)",
        "ret",
    );

    // As in tests/no-std-run/riscv-virt/src/virt.rs.
    const THR: *mut u8 = 0x1000_0000 as *mut u8;
    const LSR: *const u8 = 0x1000_0005 as *const u8;
    const TEST_DEVICE: *mut u32 = 0x0010_0000 as *mut u32;

    pub struct Out;

    impl Out {
        pub(super) fn new() -> Self {
            Self
        }
    }

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            for &b in s.as_bytes() {
                // SAFETY: registers of the virt machine's UART.
                unsafe {
                    while read_volatile(LSR) & 0x20 == 0 {}
                    write_volatile(THR, b);
                }
            }
            Ok(())
        }
    }

    pub fn exit(success: bool) -> ! {
        // SAFETY: registers of the virt machine; the write ends QEMU, with
        // status 0 or 1.
        unsafe {
            while read_volatile(LSR) & 0x40 == 0 {}
            write_volatile(TEST_DEVICE, if success { 0x5555 } else { 0x1_3333 });
        }
        loop {
            core::hint::spin_loop();
        }
    }

    pub fn now() -> u32 {
        0
    }

    #[no_mangle]
    extern "C" fn ExceptionHandler(_: &riscv_rt::TrapFrame) -> ! {
        let _ = Out.write_str("\nPANIC trap\n");
        exit(false)
    }
}

#[cfg(not(target_os = "none"))]
mod imp {
    use core::fmt;

    pub struct Out;

    impl Out {
        pub(super) fn new() -> Self {
            Self
        }
    }

    impl fmt::Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            print!("{s}");
            Ok(())
        }
    }

    pub fn exit(success: bool) -> ! {
        std::process::exit(i32::from(!success))
    }

    pub fn now() -> u32 {
        0
    }

    pub fn stack_of<F>(call: extern "C" fn(*mut F), f: *mut F) -> u32 {
        call(f);
        0
    }

    pub fn self_check(_: &mut Out) -> fmt::Result {
        Ok(())
    }
}
