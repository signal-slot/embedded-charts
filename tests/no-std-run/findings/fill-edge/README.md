# Finding: the edge of an area fill depends on where the chart sits

**State:** open on main (`e5e7efc`). [`fill-edge.patch`](fill-edge.patch) cures
it and brings the test. It is not applied, because `src/` is held by other work.

The correction is the `src/` part of commit `d078da0`, by the work on line charts
with large data. That commit is not on main. The review branches at `93acec7`,
`d7f8717` and `a5eedf2` contain the same correction already: **whoever lands one
of them does not need this patch**, and only the test is of interest.

This is finding 3 of [`../sweep-place.md`](../sweep-place.md). Nothing here ran on
a board; emulator results are not on-board results.

## The fault

A filled `LineChart` or `CurveChart` drawn above y = 0 of the display (a viewport
with a negative y, or a scrolled plane) starts its fill one pixel lower in some
columns than the same chart further down.

**Source:** `draw_area_fill`, `src/chart/line.rs:859-860`:

```rust
let t = (x - p1.x) as f32 / (p2.x - p1.x) as f32;
curve_y = (p1.y as f32 + t * (p2.y - p1.y) as f32) as i32;
```

`as i32` rounds towards zero: up where the absolute y is positive, down where it
is negative. The sum also holds the absolute position in `f32`, which loses
fractions far from the origin.

**Smallest calls.** Zero margins, line and fill in the same colour, the viewport
at (0, 0) against the same viewport at (0, -100):

| Data | Viewport | Wrong pixels on main | With `fill-cost` and `smooth-fill-holes` |
|---|---|---|---|
| (0, 0), (1, 1) | 3x2 | 1 | 1 |
| (0, 0), (1, 0), (0, 1) | 5x3 | 0 | 2 |

All five maths backends show it alike; the fill does not use the maths backend.

`smooth-fill-holes` makes the fault more visible, because it fills every pass of
a line over a column. The sweep case `moved curve 28` has 46 wrong pixels on main
and 90 with it (89 with `integer-math`), according to the reports of
`patched-emu-3` and `patched-emu-4`.

## The patch

The edge is interpolated in integers, relative to the first point, and rounded
towards negative infinity:

```rust
let dx = i64::from(p2.x) - i64::from(p1.x);
let num = (i64::from(x) - i64::from(p1.x)) * i64::from(p2.y - p1.y);
curve_y = p1.y + (num * dx.signum()).div_euclid(dx.abs()) as i32;
```

No `alloc` and no public API change.

**It cannot overflow.** `draw` draws nothing for a viewport beyond ±2^20, and
`transform_point` keeps every point within 2^16 pixels of the plot area, whose
size it counts as at most 2^20. So two points are at most 2^20 + 2^17 = 1,179,648
apart on each axis:

- `p2.y - p1.y` fits `i32`;
- the product is at most 1.4 × 10^12, far below the limit of `i64`;
- `x` lies between the two points, so the result does too.

This relies on those two limits. For arbitrary `i32` points `p2.y - p1.y` could
overflow.

The patch changes three files:

- `src/chart/line.rs`;
- `tests/area_fill_place.rs`, new: both smallest calls; 40 seeded random charts
  each as line, smoothed line and curve, sorted and unsorted; and data far outside
  the axes in the tallest viewport there is. Each chart but that tallest one is
  drawn at (0, 0) and at nine other places and compared; no picture is stored;
- `tests/chart_metamorphic.rs`: two tests that were ignored because of this fault
  run now (`translation_to_negative_coordinates` of filled lines and curves).

## Landing order

| Tree | Text |
|---|---|
| main (`e5e7efc`) | `fill-edge.patch` |
| main with `fill-cost` (`84662aa`) and `on-fill-cost.patch` of `smooth-fill-holes` (`dfd8781`) | the same file, unchanged; no variant is needed |
| `93acec7`, `d7f8717`, `a5eedf2` | nothing: they have the correction |
| main with `fill-from-the-top.patch` of `smooth-fill-holes` | does not apply, in neither order; see below |

**Land it before `smooth-fill-holes`, or together with it**, so that no version
shows the larger fault. With `fill-cost` and `on-fill-cost.patch` the order does
not matter for the text.

`fill-from-the-top.patch` moves the two lines into a closure, `row_at`. If that
text lands instead, replace the two `f32` lines there by the three lines above,
with the last one as the value of the branch (without `curve_y =` and the
semicolon), and take the tests with
`git apply --include='tests/*' fill-edge.patch`. With that,
`area_fill_place`, `chart_metamorphic` and `smoothed_fill_turning_back` pass
(default features).

## Existing tests and pictures

**No picture stored in an existing test changes.** In a copy of `e5e7efc` with the
patch, all of these pass:

- `cargo test`: 2,693 passed, 0 failed, 70 ignored;
- `cargo test --all-features`: 4,020 passed, 0 failed, 118 ignored;
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`;
- `cargo +1.88.0 check --all-features`;
- the thumbv6m-none-eabi build with `no_std,basic-charts`.

With `fill-cost`, `on-fill-cost.patch` and this patch, `cargo test --all-features`
has 4,023 passed, 1 failed, 118 ignored. The failure is not from this patch: it is
`a_line_that_steps_back_fills_each_column_from_its_first_segment`, which
`smooth-fill-holes` has to rewrite. With the two rows that its README gives, the
test passes with this patch too.

At y >= 0 a picture can change only in a column whose exact edge is a whole pixel
row that `f32` missed (from the message of `d078da0`; no existing test shows it).

**`sweep-place/check.sh`** exits 0 with the patch on all five backends, on
thumbv6m-none-eabi (QEMU `mps2-an385`, a Cortex-M3 running Cortex-M0 code) and
riscv32imac (QEMU `virt`). Of its `known` list, `moved curve 9` and
`moved curve 28` pass now, on every backend: the script asks to remove them.
Still needed: `clipped scatter 12`, and the five `4 floating-point` lines. The
result is the same with `fill-cost` and `smooth-fill-holes`.

## Cost

**Stack**, `scripts/stack_usage.sh` (emulated Cortex-M33), peak bytes. All other
rows, `line32` (3,684) among them, and all frame checksums are unchanged.

| Scenario | main | main + patch | with `fill-cost`, `smooth-fill-holes` | the same + patch |
|---|---:|---:|---:|---:|
| `smooth_line_bw` | 4,140 | 4,108 | 4,108 | 4,108 |
| `smooth_line_565` | 4,436 | 4,396 | 4,396 | 4,396 |

On the tree with all 65 library patches `patched-emu-4` measured 8 bytes more for
the smoothed line and nothing for `line32`.

**FRDM flash** (`hardware/frdm-mcxa153`, release, text + data): 23,780 → 23,784
bytes, with and without the other two patches. No scenario of this image fills an area.

**An image that does fill an area** pays more on a Cortex-M0, which has no
64-bit division. Image `size` of `smooth-fill-holes` (one smoothed, filled line,
thumbv6m-none-eabi, `opt-level = "s"`, LTO), text + data:

| Backend | main | + patch | Difference | with the other two | + patch | Difference |
|---|---:|---:|---:|---:|---:|---:|
| `floating-point` | 28,932 | 30,420 | +1,488 | 28,220 | 29,264 | +1,044 |
| `libm-math` | 29,728 | 31,220 | +1,492 | 29,016 | 30,060 | +1,044 |
| `fixed-point` | 30,316 | 30,788 | +472 | 29,604 | 29,628 | +24 |
| `integer-math` | 30,060 | 30,532 | +472 | 29,348 | 29,372 | +24 |
| `cordic-math` | 29,008 | 30,500 | +1,492 | 28,296 | 29,340 | +1,044 |

The difference is smaller for `fixed-point` and `integer-math`, probably because
those images hold a 64-bit division already. Instructions were not counted.

## Running it

```sh
./check.sh                          # this tree, all five backends
./check.sh --backend fixed-point    # one backend
./check.sh /path/to/other/checkout
./check.sh --self-test              # damages the patch in three ways; 0 if each is refused
```

The script copies the library twice under `$TMPDIR` (which must be set), applies
the patch to one copy and runs `tests/area_fill_place.rs` in both. It runs on the
host only and takes about a minute on four cores.

On main 4 of the 6 tests must fail without the patch. The line that turns back
fails as well once `smooth-fill-holes` is in; the overflow test passes in both.
**Today it ends with status 0**: the fault is there and the patch cures it.

| Status | Meaning |
|---|---|
| 0 | as above; or the fix is already in `src/`: the script says so |
| 1 | the patch is damaged, does not apply or does not help, or the test does not see the fault |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a test program timed out (`RUN_TIMEOUT`, default 120 s) |
| 5 | a step of the script failed |

## Proposed commit message

```
fix: give the area fill the same edge wherever the chart sits

draw_area_fill cast the interpolated edge with `as i32`, which rounds
towards zero, so a filled line or curve chart at a negative y started one
pixel lower in some columns. Interpolate in integers, relative to the
first point, and round towards negative infinity.

Changelog:
- **The area fill of line and curve charts no longer depends on the chart's position.** A filled `LineChart` or `CurveChart` at a negative screen y started one pixel lower in some columns than the same chart further down the display.
```
