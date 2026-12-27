# Finding: scatter distance colours are wrong for negative data

**State:** present on main (`db99ee3`), with all five maths backends.
[`distance-colours.patch`](distance-colours.patch) repairs it. It is not
applied, because `src/` is held by other work.

Nothing here ran on a board. `check.sh` runs on the host only. The study that
found the fault also ran the cases as `thumbv6m-none-eabi` code on QEMU
`mps2-an385` (a Cortex-M3 running Cortex-M0 code) and got the host's output
for all five backends, before and after its patch; that run was not repeated.

## The fault

With `ColorMappingStrategy::DistanceBased` the colour is the point's distance
from the origin divided by that of a corner of the data's bounds.
`ScatterChart::calculate_point_color`, `src/chart/scatter.rs:599-600`, always
takes the corner (largest x, largest y). For negative data that is the corner
**nearest** to the origin, so points get the last colour, or the first one if
the largest value is 0.

4 colours, `(x, y)` points:

| Points | Right | Drawn today | With the patch |
|---|---|---|---|
| (0, -4), (0, -1) | 3, 0 | 3, 3 | 3, 0 |
| (0, -4), (0, 0) | 3, 0 | 0, 0 (`floating-point`: 3, 3) | 3, 0 |
| (-4, 0), (-1, 0) | 3, 0 | 3, 3 | 3, 0 |
| (0, 1), (0, 4), control | 0, 3 | 0, 3 | 0, 3 |

## Running it

```sh
./check.sh                          # this tree
./check.sh /path/to/other/checkout  # another library tree
```

It needs `cargo`, `git` and `TMPDIR`, and takes about 40 s on 4 cores (with the
dependencies already downloaded). The tree is only read; the builds go to
copies under `$TMPDIR`, without the dev-dependencies, so SDL is not needed.

| Status | Meaning |
|---|---|
| 0 | the library tree colours negative data correctly (the patch is in it) |
| 1 | the known fault is still there, and the patch repairs it |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a program timed out (`RUN_TIMEOUT`, default 300 s) |
| 5 | unexpected result: the new test passes without the patch or fails with it, another test fails, a colour of positive data changes, the patch does not apply, or a failed step of the script |

Today it exits 1. For each backend alone it shows:

- `distance_colors_of_negative_data` failing without the patch (the other three
  tests of `tests/scatter_value_mapping.rs` pass) and all four passing with it;
- the same colours before and after for 2,000 seeded data sets with only
  positive values (1 to 32 points, 2 to 16 colours, units from 1e-6 to 1e30);
- as a control of that comparison, the same sets negated: 1,939 of 2,000 change.

Once the patch is in the tree, only the tests run, and the status is 0.

## Decision for the owner of `src/`: what is the distance relative to?

The public text says "distance from origin" and not what a distance is divided
by. The patch takes **the corner of the data's bounds that is farthest from the
origin**: on each axis the larger of `|min|` and `|max|`. It says so in the doc
comment of `DistanceBased`. Why this choice:

- It is what the code already does for positive data, whose colours stay.
- The farthest colour goes to the values farthest from the origin, whatever
  their sign: data and its mirror image get the same colours.
- It needs only the bounds that the chart already has: no extra pass over the
  data, no allocation.

The alternative is the farthest **point** of the data. It would give the last
colour to some point always, but it also changes pictures of positive data
whenever no point sits in the corner (largest x, largest y), and needs a pass
over all points. The patch does not do that: the corner need not be a point.

## Which pictures change

Colours can change only where on x or on y `|min| > |max|`, that is, where the
data reach further below 0 than above it. All other data, including all data
without negative values, is measured from the same corner as before. Infinite
and NaN coordinates do not reach the bounds: the chart takes them from the
finite points only.

Explicit axis ranges do not enter the colour, before or after.

## The patch

[`distance-colours.patch`](distance-colours.patch) changes
`src/chart/scatter.rs` (the doc comment and the corner) and adds
`distance_colors_of_negative_data` to `tests/scatter_value_mapping.rs`. It is
the patch of the study. No public API change and no `alloc`.

```sh
git apply tests/no-std-run/findings/distance-colours/distance-colours.patch
cargo test --no-default-features --features integer-math,scatter \
    --test scatter_value_mapping
```

`cargo test` does not compile that test (the default features lack `scatter`),
and `cargo test --all-features` runs it with `floating-point` only.

### Work in review on the same code

- **Land first:** `95c4914`, "fix: pick scatter distance colours without the
  backend square root" (branch
  `connected/01a2b1ec-a571-75f2-b291-a862ca6e386b`). It changes the same block,
  so that `floating-point` colours are right too. The study calls this fix
  `e3c4a73`; that commit was not in the clone, and `95c4914` is the one found
  with this change. The whole patch applies on top of it (one hunk moves by a
  line), and `check.sh` on that tree gives the results above, with status 1.
- The patch also applies to `18ffc14`, `88ae1df` (scatter `Offset` strategy)
  and `d0fdfd8` (scatter connections). Those trees were not built.

## Checks on a scratch copy of `db99ee3` with the patch

| Command | Result |
|---|---|
| `cargo test` | 2,590 passed, 0 failed, 73 ignored |
| `cargo test --all-features` | 3,800 passed, 0 failed, 121 ignored |
| `cargo clippy --all-targets --all-features -- -D warnings` | passes |
| `cargo fmt --check` | passes |
| `cargo +1.88.0 check --all-features` | passes |
| `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts` | passes |

**Changed baselines: none.** No expectation or stored checksum had to change.

## Proposed commit

```text
fix: colour negative scatter data by its distance from the origin

DistanceBased divided a point's distance by that of the corner (largest x,
largest y), which for negative data is the corner nearest to the origin.
Divide by the distance of the corner of the data's bounds that is farthest
from the origin.

Changelog:
- **Distance-based scatter colours are right for negative data.** The distance is now relative to the corner of the data's bounds that is farthest from the origin; before, all-negative data got a single colour. Colours change only where an axis reaches further below 0 than above it.
```
