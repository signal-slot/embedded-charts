# The platform code on emulated processors

`src/platform` holds a `fast_sqrt`, `fast_sin`, `fast_cos`,
`draw_line_optimized` and `fill_rect_optimized` for each processor family,
picked at compile time. This image takes the type that
`platform::get_platform()` returns and judges it on the target itself: no
allocator, no `std`, and no comparison with the host's `GenericPlatform`,
whose algorithms differ on purpose.

```bash
bash tests/no-std-run/platform/check.sh     # all three targets
bash tests/no-std-run/platform/selftest.sh  # the check fails when it should
```

**At present `check.sh` fails, with status 1, because of one library finding on
`thumbv6m`** (below). Everything else is ok.

| Target | Type | Emulator |
|---|---|---|
| `thumbv6m-none-eabi` | `CortexM0Platform` | QEMU `mps2-an385`: a **Cortex-M3 running Cortex-M0 code**, not a Cortex-M0 |
| `thumbv7em-none-eabihf` | `CortexM4Platform` | QEMU `mps2-an386`: Cortex-M4 with FPU |
| `riscv32imac-unknown-none-elf` | `RiscVPlatform` | QEMU `riscv32`, machine `virt` |

`ESP32Platform` (Xtensa) is **not covered**. An emulator result is not an
on-board result, and emulator times are not measurements.

## What is needed

The three Rust targets, `qemu-system-arm` and `qemu-system-riscv32`. On Ubuntu
26.04 the last is in `qemu-system-riscv`, on older releases such as 24.04 in
`qemu-system-misc`; without root, unpack it, and `check.sh`
finds it through `CONNECTED_DEPS_DIR` (or set `QEMU_SYSTEM_RISCV32`):

```bash
mkdir -p "$CONNECTED_DEPS_DIR/qemu-system-misc/pkg"
cd "$CONNECTED_DEPS_DIR/qemu-system-misc/pkg"
apt-get download qemu-system-riscv || apt-get download qemu-system-misc
dpkg -x qemu-system-*.deb ../root
```

Without it `check.sh` builds the RISC-V image, says it was not run, and fails.

## What is checked

The image prints one line per group: platform, number of cases, largest error
with its input, limit with the line of `src/platform` it comes from, and `ok` or
`FAIL`; then `end groups=22`. `limit=none` means that the code states no limit:
the error is printed and nothing is judged.

* `sqrt.*` (relative error), `sin.*` and `cos.*` (absolute error) against
  `libm` in `f64` for the same `f32` argument.
  * `quadrant`: [0, π/2]. `test`: [-4π, 4π], the range of the host tests, with
    zero, small values and multiples of π/2. `wide`: ±100. `far`: 101 to
    `f32::MAX`.
  * `sqrt.normal`: every exponent with 257 mantissas. `sqrt.test`: 0.01 to
    10000 on ARM (the range of the comment at `arm.rs:525`), 0.001 to 10000 on
    RISC-V.
* `sqrt.zero`, `sqrt.negative`, `*.special`: the results are printed
  (`value` lines) and judged only where the code documents them.
* `line.*` and `rect.*`: the set of pixels equals what `embedded-graphics`
  draws. `line.direction` has every end point within ±24 of three starts,
  `line.point` single points, `line.outside` lines with an end outside a 32×32
  frame, `rect.size` all sizes up to 40×40, `rect.zero` zero sizes,
  `rect.outside` rectangles partly or wholly outside the frame. Nothing clips to
  the frame, so the whole shape is compared. Coordinates are whole numbers.

`check.sh` ends with status 1 if the only failures are `FAIL` groups, and with
status 2 if the check itself failed: build, an image from an earlier build (every
build gets a new id that the image must print), panic or fault, timeout, missing
group, missing end marker, wrong platform type or emulator error.
`selftest.sh` proves each of these with a deliberate fault (the `fault-*`
features, and for the old image a `cargo` that builds nothing), and also that a
wrong value and a wrong pixel are reported.

## Largest errors

| Function and range | `CortexM0Platform` | `CortexM4Platform` | `RiscVPlatform` |
|---|---|---|---|
| sqrt, all normal input (relative) | 1.735e-3 (limit 1.8e-3) | 1.735e-3 (1.8e-3) | 4.645e-6 (none) |
| sqrt, test range | 1.551e-6 (1e-3) | 1.551e-6 (1e-3) | 4.725e-6 (1e-3) |
| sqrt, subnormal | 1.085e3 (none) | 1.085e3 (none) | 9.989e-1 (none) |
| sin, [0, π/2] (absolute) | 1.632e-3 (2e-3) | 1.568e-4 (5e-4) | 4.227e-3 (5e-3) |
| sin, ±4π | 1.632e-3 (2e-3) | 1.569e-4 (5e-4) | 4.227e-3 (6e-3) |
| sin, ±100 | 1.634e-3 (2e-3) | 1.569e-4 (5e-4) | 4.227e-3 (none) |
| sin, beyond ±100 | 1.570 (none) | 1.571 (none) | 1.571 (none) |
| cos, [0, π/2] | 1.632e-3 (2e-3) | 1.568e-4 (5e-4) | 4.227e-3 (none) |
| cos, ±4π | 1.632e-3 (2e-3) | 1.569e-4 (5e-4) | 4.227e-3 (6e-3) |
| cos, ±100 | 1.638e-3 (2e-3) | 1.569e-4 (5e-4) | 4.227e-3 (none) |
| cos, beyond ±100 | 1.840 (none) | 1.840 (none) | 1.838 (none) |

All rectangles match on all three, and all lines on `CortexM4Platform` and
`RiscVPlatform`.

## Finding: lines of `CortexM0Platform`

Smallest calls (also `(0, 0)` to `(2, 1)`, the example in the doc comment):

```rust
// thumbv6m, where get_platform() returns CortexM0Platform
CortexM0Platform::draw_line_optimized(Point2D::new(0.0, 0.0), Point2D::new(-1.0, -2.0), plot);
// plots              (0, 0), (-1, -1), (-1, -2)
// embedded-graphics: (0, 0), ( 0, -1), (-1, -2)
```

It is not only the smallest case: 2544 of 7203 lines in `line.direction` and
1736 of 6480 in `line.outside` differ (up to 82 pixels in the symmetric
difference of one long line).

Source: the error term of `CortexM0Platform::draw_line_optimized`,
`src/platform/arm.rs:94`, with the two step conditions `e2 >= dy` (line 118) and
`e2 <= dx` (line 122). It rounds ties and half steps differently from
`embedded-graphics`. The doc comment (`arm.rs:92-93`) admits a difference; the
host test `pixel_sets_match_embedded_graphics` passes only because none of its
lines is one of those that differ. The library's own drawing does not call this
function; code that calls `get_platform` does.

### Proposed patch (not applied)

Use the loops of `CortexM4Platform`, which are plain integer code and match.
Tried on a copy of the sources: `check.sh` then passes on all three targets and
the host tests of `platform::` pass.

```diff
--- a/src/platform/arm.rs
+++ b/src/platform/arm.rs
@@ -89,41 +89,9 @@
 
     /// Bresenham line, both end points included.
     ///
-    /// Some lines differ by one pixel from `embedded-graphics`, for example
-    /// (0, 0) to (2, 1). Spans above about 2^30 pixels overflow the error term.
-    fn draw_line_optimized(start: Point2D, end: Point2D, mut plot: impl FnMut(i32, i32)) {
-        // Integer arithmetic after the coordinate conversion
-        let x0 = start.x as i32;
-        let y0 = start.y as i32;
-        let x1 = end.x as i32;
-        let y1 = end.y as i32;
-
-        let dx = (x1 - x0).abs();
-        let dy = -(y1 - y0).abs();
-        let sx = if x0 < x1 { 1 } else { -1 };
-        let sy = if y0 < y1 { 1 } else { -1 };
-
-        let mut x = x0;
-        let mut y = y0;
-        let mut err = dx + dy;
-
-        loop {
-            plot(x, y);
-
-            if x == x1 && y == y1 {
-                break;
-            }
-
-            let e2 = err << 1;
-            if e2 >= dy {
-                err += dy;
-                x += sx;
-            }
-            if e2 <= dx {
-                err += dx;
-                y += sy;
-            }
-        }
+    /// Same code as [`CortexM4Platform`]. Spans above `i32::MAX` pixels overflow.
+    fn draw_line_optimized(start: Point2D, end: Point2D, plot: impl FnMut(i32, i32)) {
+        CortexM4Platform::draw_line_optimized(start, end, plot);
     }
 
     /// Calls `plot` once for each pixel, row by row.
@@ -444,6 +412,8 @@
         lines_equal::<P>((-5, -3), (7, 9));
         lines_equal::<P>((-3, 2), (-12, -9));
         lines_equal::<P>((0, 0), (1, 1));
+        lines_equal::<P>((0, 0), (2, 1));
+        lines_equal::<P>((0, 0), (-1, -2));
         lines_equal::<P>((0, 0), (13, 5));
         lines_equal::<P>((0, 0), (5, 13));
         lines_equal::<P>((0, 0), (7, 7));
```

## Also seen, not judged

* `fast_sqrt` of subnormal input is far off (documented for ARM; on RISC-V
  nothing says so).
* `RiscVPlatform` documents nothing for NaN and infinite input. It returns NaN
  for `sqrt(NaN)`, `inf` for `sqrt(inf)`, 0 for `sqrt(-inf)` and NaN for sin and
  cos of all three.
* `CortexM0Platform` and `CortexM4Platform` return NaN for `sqrt(inf)`, as
  documented.
