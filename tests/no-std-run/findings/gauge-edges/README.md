# Finding: gauge arcs and needles miss their place

**State:** present on main (`2a1514a`). `src/` is not changed by this
directory; the fixes are the two patch files.

[display-size](../display-size/README.md) found three faults (its G1, G2, N):

- **(a)** the end points of the arc segments are cut towards the centre
  (`arc_offset`), up to 1 px per axis;
- **(b)** arcs are drawn as thick line segments, whatever the size: ragged,
  with holes, at 128x64, chords inside the circle on large displays;
- **(c)** the needle's length and its tip are cut the same way.

## Recommendation

1. **Land patch 1** (`01-round-ends.patch`, for (a) and (c)). It costs next to
   nothing and puts the gauge and its needle right at 320x240.
2. **Then land patch 2** (`02-cached-ring.patch`, for (b)), together with
   `../thin-slices/gauge.patch` (see [Thin zones](#thin-zones)). It draws the
   exact ring at every size, in fewer instructions and less flash, with about
   the same number of window set-ups.

Patch 2 needs a decision by the maintainer: gauges stop looking like those of
0.4.0. `86c6b59` replaced an exact ring by the segments for that reason (and
for fewer set-ups), and `tests/gauge_arc_identity.rs` guards it. Patch 2 deletes
that test. If looking like 0.4.0 matters more, land patch 1 only; 128x64 then
stays wrong.

## What the patches do

| File | Fault | Change | Regression tests |
|---|---|---|---|
| `01-round-ends.patch` | (a), (c) | arc ends, needle tip and arrow-head ends are rounded instead of cut; radius × needle length is no longer cut to whole pixels first | `tests/gauge_edges.rs`: `arcs_are_in_place_at_320x240`, `needle_tip_is_rounded`; in `gauge.rs`: `test_arc_points_are_rounded` |
| `02-cached-ring.patch`, on top of 1 | (b) | the exact ring, so far used only on targets over 8192 px, is always used; its rows go through the band cache that the segments used. The segment code is removed | adds `arcs_are_exact_at_every_size`, `arcs_lie_on_their_radius` |

No public API changes.

## Error

In pixels, by display-size's own judge; limits are 1.5 for the gauge and 1 for
the needle, `*` is wrong. "Others" is `libm-math`, `fixed-point` and
`integer-math`, which differ by 0.002 at most.

| Chart | Display | `floating-point`: before / 1 / 1+2 | Others: before / 1 / 1+2 | `cordic-math`: before / 1 / 1+2 |
|---|---|---|---|---|
| gauge | 128x64 | 3.000\* / 2.068\* / 0.019 | 3.000\* / 2.068\* / 0 | 2.787\* / 2.068\* / 0 |
| gauge | 320x240 | 1.191 / 1.382 / 0.102 | **1.516\*** / 1.317 / 0 | **1.516\*** / 1.317 / 0 |
| gauge | 480x320 | 1.193 / 1.348 / 0.134 | 1.193 / 1.261 / 0 | 1.193 / 1.261 / 0 |
| gauge | 800x480 | 1.198 / 1.308 / 0.211 | 1.411 / 1.255 / 0 | 1.411 / 1.255 / 0 |
| gauge | 1024x1024 | 1.510\* / 1.431 / 0.453 | 1.777\* / 1.446 / 0 | 1.777\* / 1.351 / 0 |
| needle | 128x64 | 0.991 / 0.508 / 0.508 | 0.991 / 0.492 / 0.492 | 1.000 / 0.492 / 0.492 |
| needle | 320x240 | 0.937 / 0.510 / 0.510 | 0.937 / 0.490 / 0.490 | 1.000 / 0.490 / 0.490 |
| needle | 480x320 | 1.032\* / 0.471 / 0.471 | 0.999 / 0.471 / 0.471 | 1.000 / 0.471 / 0.471 |
| needle | 800x480 | 1.046\* / 0.522 / 0.522 | 0.961 / 0.478 / 0.478 | 1.001 / 0.478 / 0.478 |
| needle | 1024x1024 | 0.988 / 0.934 / 0.934 | 0.996 / 0.501 / 0.501 | 1.000 / 0.501 / 0.501 |

- With patch 1 the gauge is right at 320x240 on all five backends.
- **Patch 1 makes some sizes slightly worse, within the limit:** `floating-point`
  at 320x240 to 800x480, all backends at 480x320. embedded-graphics draws a
  thick line half a pixel outwards, and the cut had partly hidden that: the
  ring's mean radius moves from 0.24 px inside to 0.54 px outside (radius 60,
  `libm-math`). Patch 2 removes it.
- Larger displays, patch 1: the gauge is wrong with `floating-point` at
  1280x1280 (1.614) and 2048x2048 (1.804, before 1.619), its needle at 2048x2048
  (1.038, before 1.640). The other backends stay within 1.39 at 2048x2048.
- Larger displays, patch 2: right up to 2560x2560 on all five (measured on an
  earlier version of the patch that drew the same pixels). What is left, 1.149
  at 2560x2560 with `floating-point`, is the error of micromath's sine and
  cosine.

## Cost

Ranges are over the five backends.

| | Before | Patch 1 | Patches 1 and 2 |
|---|---|---|---|
| **Draw calls** = window set-ups, default semicircle, radius 100, `floating-point` | 188 | 187 | 197 |
| the same with 3 zones | 188 | 189 | 197 |
| semicircle, radius 28 | 64–72 | 82–89 | 66 |
| semicircle, radius 40 | 114–124 | 116 | 90 |
| semicircle, radius 230 | 383–394 | 383–386 | 431–434 |
| semicircle, radius 500 | 807–818 | 810–813 | 928–929 |
| three-quarter circle, radius 100 | 262–279 | 275 | 267–268 |
| full circle, radius 100 | 315–332 | 349 | 340 |
| Pixels drawn one by one (`draw_iter`) | 0 | 0 | 0 |
| **Peak stack**, bytes, gauge scenario | 2060–2092 | 2068–2092 | 2144 |
| peak stack, 2x2 dashboard | 4412–4444 | 4420–4444 | 4496 |
| **Instructions**, radius 28 | 4.0–12.4 M | 4.2–12.6 M | 1.1–1.2 M |
| instructions, radius 100 | 7.4–24.5 M | 7.7–24.8 M | 4.0 M |

| **Flash**, bytes, thumbv6m image with one gauge | Before | Patch 1 | Patches 1 and 2 |
|---|---|---|---|
| `floating-point` | 22292 | 22604 (+312) | 19376 (−2916) |
| `libm-math` | 28408 | 28712 (+304) | 25556 (−2852) |
| `fixed-point` | 24012 | 24204 (+192) | 20540 (−3472) |
| `integer-math` | 26308 | 26500 (+192) | 19260 (−7048) |
| `cordic-math` | 23292 | 23552 (+260) | 20660 (−2632) |

- The dearer side of patch 2 is the semicircle from about radius 60 up: 5 % more
  set-ups at radius 100, up to 15 % at radius 500. Small gauges get cheaper
  (radius 40: 21–27 % fewer).
- Patch 1 adds set-ups to some small gauges (semicircle of radius 28: 72 to 89
  with `libm-math`) and removes them from others.
- Stack: +52 to +84 bytes with patch 2, at most +8 with patch 1.

Draw calls come from the repository's `chart_draw_call_counts` and from the
program in this directory; they agree. Stack is from
`scripts/stack_usage_charts.sh` (QEMU mps2-an505). Instructions are counted by
QEMU mps2-an385, an emulated Cortex-M3 running Cortex-M0 code. **Nothing was
measured on a board.**

### Alternatives for (b)

| Alternative | Outcome |
|---|---|
| More and shorter segments on large displays | not built here: display-size found that 360 segments still miss at 2048x2048; they do not help the short, wide segments at 128x64 either |
| The exact ring as it is, without the cache | right pictures, but 263 set-ups at radius 100 (+40 %): rejected |
| **The exact ring through the band cache** | patch 2 |

## Changed baselines

Every other test passes unchanged.

| Test | Patch 1 | Patch 2 |
|---|---|---|
| `gauge_render_baseline` (picture) | pins | pins |
| `gauge_backends_baseline` (picture) | pins | pins |
| `dashboard_backends_render_baseline` (picture) | pins | pins |
| `gauge_arc_identity` (picture) | its copy of the 0.4.0 drawing rounds too; one pin | **deleted** |
| `gauge_draw_calls`, `gauge_backends_draw_calls`, `dashboard_backends_draw_calls` | pins | pins |
| `chart_draw_call_counts` (upper bounds) | arcs with 3 zones 144 → 145, full circle 275 → 293 | whole gauge 190 → 197, arcs 144 and 145 → 153 |
| `chart_target_adapters` | fixture radius 30 → 29: the gauge now reaches one row above that test's display | – |
| `gauge_builder_gaps` | – | a comment |

The 128x64 frame of the stack scenario also changes; `docs/` names its hash.

| QEMU 128x64 frame | Before | Patch 1 | Patches 1 and 2 |
|---|---|---|---|
| `floating-point` | `b08b2c61`, 677 lit | `c2378c93`, 728 lit | `d1096b08`, 718 lit |
| the others | not all equal | `6d4e4a13`, 724 lit | `d1096b08`, 718 lit |

## Thin zones

`../thin-slices/gauge.patch` (branch commit `32c4db0`, not on main at `2a1514a`)
applies without conflict on top of patch 1 and of patches 1 and 2, with or
without `pie.patch`. Patch 1 also applies after it.

**Patch 2 should not land without it.** That fault is in the exact ring, which
is used today only on targets over 8192 px. With patch 2 alone, a zone from 180
to 180.00002 also paints the far side on a 200 px wide display
(`floating-point`, `fixed-point`; not `cordic-math`). With both, the thin-zone
test passes.

## Running it

```
./check.sh                              # all five backends, about 2 minutes on 4 CPUs
./check.sh --backend libm-math          # one backend, under a minute
./check.sh --cost --stack               # also the cost tables, about 3.5 minutes
./check.sh [options] <commit>           # another commit of this repository
```

Works on copies under `$TMPDIR`. Exit status: 0 the library is right without
the patches, 1 the faults are there and the patches remove them, 2 usage or a
missing tool, 3 build error, 5 unexpected. **At `2a1514a` it is 1.** If the tree
has `../thin-slices/gauge.patch`, it is applied on top and its test run too.

What it checks: each regression test fails without its source change and passes
with it. The exception is `arcs_are_in_place_at_320x240` with
`floating-point`, which was within the limit before. The unit test
`test_arc_points_are_rounded` is not in the script; put into the unpatched
`gauge.rs` it fails on all five backends (0.999 to 1.101 px off, limit 0.65).

Also run on scratch copies, for patch 1 and for patches 1 and 2, with no
failure: `cargo test`, `cargo test --all-features`, `cargo fmt --check`,
`cargo clippy --all-targets --all-features -- -D warnings`, `cargo +1.88.0 check
--all-features`, `thumbv6m-none-eabi` builds, and the gauge tests with each of
the five backends and with none.

## To do when landing

- `docs/STACK_AND_DRAW_CALLS.md`: gauge and dashboard rows, the gauge notes
  (which say the arcs are 0.4.0's segments) and the frame hashes.
- `../display-size/README.md`: limits of `gauge` and `gauge_needle`, G1, G2, N.
- `../small-range/README.md`: fault (E), the needle's rounding.

Draft changelog entries for the commit messages. Patch 1:

```
Changelog:
- **Gauge: arcs and needle end where they should.** The end points of the arc segments, the needle's tip and its arrow head were cut towards the centre by up to a pixel; they are rounded now. Gauges look slightly different, and the arcs can reach one pixel further out.
```

Patch 2:

```
Changelog:
- **Gauge: arcs and zones are exact rings at every size.** They were 60 or more straight thick lines, which left holes in small gauges and flattened large ones. Drawing takes fewer instructions (about 45 to 85 % at radius 100) and 2.6 to 7 KB less flash; a large semicircle takes 5 to 15 % more window set-ups. Gauges no longer match those of 0.4.0 pixel by pixel.
```
