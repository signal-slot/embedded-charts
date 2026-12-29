# Finding: the plain pie searches all slices for every pixel

**State:** present on main (`5d5c516`). [`pie-cost.patch`](pie-cost.patch) cures
it without changing a pixel. It is not applied: `src/` is held by other work.

**The patch adds code: 96 bytes in a small `thumbv6m-none-eabi` image and 240
bytes in the FRDM image, which has 8 bytes left.** Land a patch that frees flash
first; see [Flash](#flash).

## The cost

`draw_slices_plain` in `src/chart/pie.rs` asks for each pixel which slice holds
it (`color_at`, lines 296 to 303): it tries the slices from the last to the
first, up to two edges each. A pie of radius 50 with 16 slices tests 68,162
slices for about 8,000 pixels.

## The patch

An edge is a straight line through the centre, and its cross product changes by
at most 2^20 from one pixel to the next. So the cross product of the pixel just
tested, divided by 2^20, is a number of pixels in which that edge cannot be
crossed. The search takes the smallest such number over the edges it evaluated,
and the row skips that many pixels.

This does not assume that the slices close to a wheel. It holds where slices
overlap, leave a gap or are thinner than a pixel, and for every maths backend,
because it only relies on the sign of each evaluated edge staying the same. The
later slice still wins on a shared edge. The row through the centre has rules
of its own (centre pixel, ray at angle 0) and is still tested pixel by pixel.

The patch holds a unit test that compares each skipped pixel with its own search.
There is no public API change, no `alloc` and no new division.

## Check

```sh
tests/no-std-run/findings/pie-cost/check.sh                           # 60 to 90 s on 4 cores
tests/no-std-run/findings/pie-cost/check.sh --backend floating-point
tests/no-std-run/findings/pie-cost/check.sh --help                    # options, exit statuses
```

It needs `qemu-system-arm`, `size` and `rustup target add thumbv6m-none-eabi`.
Two copies of the library, without and with the patch, draw 130 fixed pies and
20,000 seeded random ones on the host, and the 130 and the first 150 random ones
on QEMU `mps2-an385`. **That is an emulated Cortex-M3 running Cortex-M0 code, not
a board.** The 64-bit checksums of the pixels and of the draw calls must be equal
for all five backends, and host and emulator must agree.

The pies have 1 to 16 slices, some empty or thinner than a pixel, radius 0 to 70,
start angles up to 5e8 degrees either way, donut holes, negative coordinates, and
viewports that the target cuts.

Status 0 means that all of this holds and the work went down. Damaged patches
gave:

| Damage | Status |
|---|---:|
| Skips twice as far (`>> 19`) | 1 |
| Skips one pixel too many next to an edge (`-value` for `!value`) | 1 |
| Also skips in the row through the centre | 1 |
| Searches from the first slice | 1 |
| Never skips | 1 |
| Does not compile | 3 |
| Edge pixels left out (`> 0`; the row never ends) | 4 |
| Patch file cut off | 5 |

Status 6 means that the library already has the patch.

## Measured

rustc 1.100.1, QEMU 8.2.2, `5d5c516`. One pie of radius 50, no hole, start angle
17 degrees. Nothing ran on a board.

Edge tests per picture (host, `floating-point`):

| Slices | Slices tested, before | after | Edges tested, before | after |
|---:|---:|---:|---:|---:|
| 2 | 11,029 | 973 | 22,058 | 1,545 |
| 4 | 18,993 | 2,036 | 37,986 | 3,099 |
| 8 | 34,275 | 5,488 | 68,550 | 7,536 |
| 16 | 68,162 | 18,334 | 136,222 | 24,738 |

"Edges before" counts two per slice, as the source is written; the compiler may
leave out the second one.

Emulated instructions for the whole `draw` into a target that throws the pixels
away (`floating-point`; the other backends differ by at most 4 %):

| Slices | before | after | |
|---:|---:|---:|---:|
| 2 | 2,933,240 | 381,440 | 7.7 times fewer |
| 4 | 4,630,000 | 610,920 | 7.6 times fewer |
| 8 | 7,872,760 | 1,266,240 | 6.2 times fewer |
| 16 | 15,041,800 | 3,647,040 | 4.1 times fewer |

These are instruction counts, not times.

**Stack** of `draw`: 1,468 bytes before, 1,460 after, with every backend.

### Flash

Text + data in bytes:

| Image | before | after | change |
|---|---:|---:|---:|
| One pie, `thumbv6m-none-eabi`, `floating-point` (the change is the same for all backends) | 9,324 | 9,420 | +96 |
| `hardware/frdm-mcxa153`, default | 28,664 | 28,904 | +240 |
| `hardware/frdm-mcxa153`, `shield` | 33,496 | 33,740 | +244 |
| Default, on branch commit `ebbc06a` | 22,432 | 22,696 | +264 |
| `shield`, on `ebbc06a` | 29,124 | 29,396 | +272 |

`scripts/hardware_check.sh` allows 28,672 bytes for the default image, so **on
main this patch alone exceeds the limit by 232 bytes**. After `ebbc06a`, which
drops the title code, 5,976 bytes stay free. `check.sh` measures only the first
row; the others were measured once by hand.

### The anti-aliased pie

It shares `Wedge::contains`. Its pictures were the same (3,130 on the host, 280
emulated). Measured once with the `anti-aliasing` feature: +156 bytes of flash,
+24 bytes of stack (1,628 to 1,652), and between 0.1 % more (2 slices) and 1.6 %
fewer instructions (16 slices).

### Other ways that were tried

- **Exact distance by division:** 0.79 times the instructions of the shift with
  16 slices and 0.66 times with 2, but more than twice the added flash (+524
  bytes against +248, both before the search got a function of its own).
- **`holds` not inlined:** saves another 64 bytes in the small image and 92 in
  the FRDM image, but costs the anti-aliased pie 6 to 10 % more instructions
  and another 348 bytes.
- **Trying the last pixel's slice first:** not built. In a simulation it still
  tested at least one slice per pixel (31,933 at radius 100 with 2 slices, against
  2,152), and it needs a proof that no later slice overlaps, which start angles
  far from 0 break.

## With the other pie patches

| Patch or branch | Result |
|---|---|
| [`../pie-title-size`](../pie-title-size/) | That patch no longer applies to main, with or without this one (hunk at line 1205). |
| `ebbc06a`, the same cure on current code, and `d7f8717` on top of it | This patch applies to both. |
| `thin-slices/pie.patch` (`32c4db0`, in review) | **Conflicts** in `Wedge::contains`, in either order. |
| `c692312` to `e7c45f4`, which add `close_wheel` (in review) | **Conflicts** in the row loop and below `Wedge`. |
| `thin-slices/pie-after-close-wheel.patch` on `e7c45f4` | **Conflicts** in these three places. |
| [`../patch-order`](../patch-order/), [`../library-patches`](../library-patches/) | Their stored patches do not touch `pie.rs`. The two branches of `patch-order` were not available here. |

The last three were resolved by hand in scratch copies; `check.sh` then passed on
each with all five backends (6,000 random pies). To resolve:

- **`contains`:** the body becomes `contains_run` with the two `holds` calls. The
  `Ray` test of `thin-slices` stays in front of them and must set `*same = 0`
  before it returns. Without that, pixels next to a thin slice could be skipped.
- **Row loop with `close_wheel`:** the centre pixel is
  `color_at(&wedges, 1, 0, &mut same)` alone, as that branch has it.
- **`color_at` and `holds`:** put them anywhere below `impl Wedge`.

## Tests with the patch

In a scratch copy of `5d5c516`: `cargo test` (2,599 passed), `cargo test
--all-features` (3,812 passed), the pie unit tests with each other backend alone,
`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
`cargo +1.88.0 check --all-features` and the `thumbv6m-none-eabi` build with
`no_std,basic-charts` all pass.

## Proposed commit message

```
perf: skip the slice search for most pixels of a plain pie

Each pixel searched the slices from the last to the first. The cross products
of that search also tell how many pixels to the right no edge can be crossed;
these now take the same colour without a search. No pixel changes.

Adds about 100 bytes of flash on thumbv6m and 240 to 270 in the FRDM image.

Changelog:
- **Pie and donut charts without anti-aliasing draw with less work:** 4 to 8
  times fewer instructions on an emulated Cortex-M0 build for a pie of radius 50
  with 16 to 2 slices. The picture is the same.
```
