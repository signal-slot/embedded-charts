//! Peak stack of a call, by painting. The assembly routine `stack_peak` (one
//! per architecture, in `an385.rs` and `virt.rs`) paints [`REGION`] bytes below
//! its stack pointer, calls a function and searches upwards from the bottom for
//! the lowest changed word. No compiled code runs between painting and
//! searching except the called function.

use crate::machine::{stack_peak, write_below};
use crate::ops::{Op, World};
use core::ffi::c_void;
use core::fmt::Write;
use core::hint::black_box;

/// Painted bytes. The stack of both machines has megabytes of room for it.
const REGION: u32 = 512 * 1024;
/// A peak that comes this close to the bottom may have gone past it.
const RESERVE: u32 = 1024;

/// The peak of `f(arg)` in bytes; `None` if the region is nearly used up.
fn peak(f: unsafe extern "C" fn(*mut c_void), arg: *mut c_void) -> Option<u32> {
    // SAFETY: the machines' stacks are larger than REGION plus everything above
    // it, nothing else uses that memory and no interrupt is enabled. `arg` is
    // what `f` expects, see the callers.
    let bytes = unsafe { stack_peak(f, arg, REGION) };
    (bytes <= REGION - RESERVE).then_some(bytes)
}

struct Call<'a> {
    run: fn(&mut World) -> bool,
    world: &'a mut World,
    ok: bool,
}

unsafe extern "C" fn call(arg: *mut c_void) {
    // SAFETY: `operation` passes a `Call` that nothing else uses meanwhile.
    let call = unsafe { &mut *arg.cast::<Call>() };
    call.ok = (call.run)(call.world);
}

/// Result and peak of an operation.
pub fn operation(op: &Op, world: &mut World) -> (bool, Option<u32>) {
    let mut c = Call {
        run: op.run,
        world,
        ok: false,
    };
    let bytes = peak(call, (&raw mut c).cast());
    // The compiler cannot see that the assembly changed it.
    (black_box(&c).ok, bytes)
}

#[inline(never)]
fn array_1024(_: &mut World) -> bool {
    let mut a = [0u8; 1024];
    black_box(&mut a);
    a[0] == 0
}

/// Measures functions of known depth; `check.sh` knows what must come out.
pub fn probes(out: &mut impl Write) {
    for depth in [4u32, 8, 16, 64, 1000, 4096, 40_000, 400_000, REGION - 512] {
        // `write_below` takes the depth itself in place of a pointer.
        let bytes = peak(write_below, depth as usize as *mut c_void);
        print(out, format_args!("write_{depth}"), bytes);
    }
    let mut world = World::new();
    for (name, run) in [
        ("empty", (|_| true) as fn(&mut World) -> bool),
        ("array_1024", array_1024),
    ] {
        let mut c = Call {
            run: black_box(run),
            world: &mut world,
            ok: false,
        };
        print(out, format_args!("{name}"), peak(call, (&raw mut c).cast()));
    }
}

fn print(out: &mut impl Write, name: core::fmt::Arguments, bytes: Option<u32>) {
    let _ = match bytes {
        Some(n) => writeln!(out, "PROBE name={name} peak={n}"),
        None => writeln!(out, "PROBE name={name} peak=overflow"),
    };
}
