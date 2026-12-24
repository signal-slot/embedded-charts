# A failing display on a small processor

A display bus can fail in the middle of a drawing. embedded-charts must then
return the error: no panic, no hang, no success. This crate checks that with
the same no_std library on the host and on an emulated processor.

```sh
tests/no-std-run/draw-fail/check.sh              # both maths backends
tests/no-std-run/draw-fail/check.sh --self-test  # the check notices injected faults
```

Needs `qemu-system-arm` and `rustup target add thumbv6m-none-eabi`.
`DRAW_FAIL_TIMEOUT` is the time limit of each host or emulator run in seconds
(default 60). The script works from any directory.

## What runs

QEMU's mps2-an385 is a **Cortex-M3 that runs Cortex-M0 code**
(`thumbv6m-none-eabi`): the instructions are those of a Cortex-M0, the processor
model is not. A pass is not an on-board result.

`src/lib.rs` has a `DrawTarget` of 160x120 pixels that returns an error from its
N-th drawing call (`draw_iter`, `fill_contiguous`, `fill_solid` or `clear`);
the failing call draws nothing and later calls work again. `src/cases.rs` has
one scene each for line, smoothed line, curve, bar, stacked bars, stacked
lines, pie, donut, scatter, gauge, heatmap, box plot, error bars, axes, grid,
legend and dashboard. `SimpleDashboard` only lays out viewports, so the
dashboard scene is four charts drawn into its panels, with `?` between them in
this crate.

For each scene the library draws once without a fault and counts the calls K,
then fails call 1, call (K+1)/2 and call K, and after each draws the same chart
object again into a working display.

Backends: floating-point (through the `no_std` feature) and integer-math
(without it). The library's `std` and `alloc` features are never on, on the host
either; `check.sh` checks that with `cargo tree`, and the image has no
allocator.

## Lines

| Line | Meaning |
|------|---------|
| `START` | The backend of the build |
| `REF` | The drawing without a fault: calls K, result, frame checksum, lit pixels |
| `FAILAT` | Call N fails: the result, the calls made after call N (`after`, -1 if call N was never made), and the result and checksum of the next drawing |
| `END` | Number of cases |

The check fails on an `Ok` from a failed drawing, a next drawing that differs
from the first, a call N that was not reached, a missing or unlisted case or
position, any line that differs between host and target, a panic, a hard fault
and a timeout. Expected lines come from the host build of the same commit; no
checksum is stored. `after` is reported and compared, not judged.

## Not covered

Only three call numbers per scene fail. `tests/draw_error_propagation.rs` and
`tests/render_error_propagation.rs` fail many more, on the host. Anti-aliased
drawing and the other maths backends are not run here.
