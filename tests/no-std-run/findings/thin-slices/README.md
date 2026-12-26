# Finding: thin pie slices and thin gauge zones drawn on the far side

**State:** present on main (`1794062`). Also present on review commit
`bf27efe`. Not fixed by any branch known here. `src/` is not changed by this
directory; the fixes are the patch files.

Two faults with the same cause. A wedge of a circle is tested with one
half-plane per edge. When the two edge directions round to the same integer
direction, or cross, both half-planes also accept the opposite ray.

## Fault A: pie and donut, all five maths backends

A very thin slice is also painted, or only painted, on the far side of the
centre, as a line one pixel wide over the whole radius. At radius 60 that is
60 wrong pixels in a pie and 30 in a donut with a hole of 30.

Smallest calls found, from 0 degrees:

| Data | Backends that paint the far side |
|---|---|
| `[1e7, 1]` | all five |
| `[1e6, 1]` | `fixed-point`, `integer-math` |
| `[1e4, 1]` | `integer-math` |

Source: the half-plane tests in `Wedge::contains`, `src/chart/pie.rs` lines 842
and 844 at `1794062` (924 and 926 at `bf27efe`); the kind of
wedge is chosen at line 816.

## Fault C: gauge, rare

The same, for a very thin threshold zone in the exact ring path. The gauge uses
that path here only because the target is wider than 8192 columns.

Smallest call: full circle, value range 0 to 360, radius 60, zone 180 to
180.00002 (the next `f32` above 180), target 8200 px wide. It paints 9 pixels
right of the centre and 9 left of it.

| Zone end | Backends that paint the far side |
|---|---|
| 180.00002 | all but `cordic-math` |
| 180.00005, 180.0002 | `fixed-point` |
| 180.01, 181 | none |

Source: `ArcBand::contains`, `src/chart/gauge.rs` lines 1843 and 1845 at
`1794062`; the kind of band is chosen at line 1815.

## Running it

```
./check.sh            # the tree that holds this directory, as it is
./check.sh --patch    # a copy of it under $TMPDIR with the patches applied
./check.sh [--backend <name>]... [--patch] [<library tree>]
```

It needs `qemu-system-arm` and the `thumbv6m-none-eabi` target. Each case is run
on the host and as `thumbv6m-none-eabi` code on QEMU mps2-an385. **That is an
emulated Cortex-M3 running Cortex-M0 code, not a board.** Exit status: 0 all
correct, 1 a fault is there, 2 usage or missing tool, 3 build error, 4 time-out,
5 unexpected (`check.sh --help` lists the causes).

Results, with QEMU 8.2.2. The host and the image printed the same lines in every
run. "Cases" counts the wrong ones of 7 pie and donut cases and of 5 gauge
cases; one of the pie cases, `[3, 1]`, is a control.

| Backend | A on `1794062` | C on `1794062` | With the patches |
|---|---|---|---|
| `floating-point` | 2 | 1 | none wrong |
| `libm-math` | 2 | 1 | none wrong |
| `fixed-point` | 4 | 3 | none wrong |
| `integer-math` | 6 | 1 | none wrong |
| `cordic-math` | 2 | 0 | none wrong |

The same counts came out for `bf27efe` and for `bf27efe` merged into `1794062`.

## Patches

Each holds its source change and its test.

| File | Changes | Test | Applies to |
|---|---|---|---|
| `pie.patch` | `src/chart/pie.rs` | `tests/pie_thin_slices.rs` | a tree without `close_wheel`, such as `1794062` |
| `pie-after-close-wheel.patch` | `src/chart/pie.rs` | `tests/pie_thin_slices.rs` | a tree with `close_wheel`, such as `bf27efe` |
| `gauge.patch` | `src/chart/gauge.rs` | `tests/gauge_thin_zones.rs` | both |

`check.sh --patch` picks the pie patch by looking for `fn close_wheel`.

### Landing order with `bf27efe`

`bf27efe` (in review) adds `WedgeKind::between` and `close_wheel`.

- **`bf27efe` lands first:** use `pie-after-close-wheel.patch`. Do not merge
  `pie.patch` there by hand: `close_wheel` treats every kind except `Narrow` as
  `Wide`, so a `Ray` wedge that it moves could fill the whole pie.
- **`pie.patch` lands first:** `bf27efe` then conflicts in `src/chart/pie.rs`.
  The resolution needs what the other patch has: `between` returns `Ray` for a
  short and thin wedge, both calls of `between` in `close_wheel` pass
  `kind != WedgeKind::Wide`, and `contains` keeps the `Ray` test.

### Draft changelog entries

For the commit message of whoever lands a patch.

`pie.patch` or `pie-after-close-wheel.patch`:

```
Changelog:
- **Pie and donut: a very thin slice is no longer painted on the far side of the centre.** A slice whose two edges the maths backend could not tell apart (from about 1 in 10,000 with `integer-math`, 1 in 1,000,000 with `fixed-point` and 1 in 10,000,000 with the others) drew a line across the opposite half. It is now drawn on its own side only, or not at all.
```

`gauge.patch`:

```
Changelog:
- **Gauge: a very thin threshold zone is no longer painted on the far side of the centre.** This concerned targets wider than 8192 columns, where the arcs are exact rings.
```

## Limits

- After the pie patch a slice too thin to resolve may stay undrawn: `[1e7, 1]`
  (1 in 10,000,001) lights no pixel with any backend, where before it was painted
  only on the wrong side.
- Stack and speed cost of the patches: **not measured**.
- Flash cost, measured on this directory's image only (`.vector_table`, `.text`,
  `.rodata` and `.data`; `opt-level = "s"`, LTO; `1794062`), in bytes:

| Backend | Image | Pie patch | Gauge patch | Both |
|---|---|---|---|---|
| `floating-point` | 22,464 | +212 | +156 | +364 |
| `libm-math` | 28,556 | +212 | +156 | +360 |
| `fixed-point` | 24,204 | +216 | +156 | +368 |
| `integer-math` | 23,160 | +212 | +156 | +364 |
| `cordic-math` | 23,956 | +212 | +156 | +364 |

## Open documentation proposal

Not a patch. For `GaugeChart`:

> The ends of the needle and of the arcs' line segments are cut to whole pixels
> towards the centre. The needle's tip is therefore up to 1.5 px from its exact
> place at a radius of up to 150, and by up to one pixel per axis in a different
> place under another math backend. On small gauges (radius 20 and below) the
> arcs' edges can be 3 to 5 px off.

Review commit `bae01f7` says in the text for `GaugeType::Custom` that
`fixed-point` places the needle less accurately at any angle. The study behind
this finding measured the largest tip error between -200 and 360 degrees as
1.402 px for `fixed-point` and 1.472 px for `floating-point`, so that remark
should be checked. The figures in this section are the study's; this directory
does not measure them again.
