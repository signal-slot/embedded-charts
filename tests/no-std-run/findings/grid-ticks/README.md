# Grids draw fewer lines than their axis draws ticks

An axis draws up to 32 ticks. Three grid paths ask for fewer, so the last ticks
get no grid line. Reproduced on `main` at `8df31eb` on the host, through the
public API, with each of the five maths backends. No emulator or board was used.
`src/**` is not edited here.

| Limit | Line | Public path | Lost when | Judgement | State |
|---|---|---|---|---|---|
| 10 | `src/grid/mod.rs:205` (x axis), `:238` (y axis) | `GridSystem::draw_with_axes` | more than 10 ticks, minor ones included | fault | open, [patch](grid-ticks.patch) |
| 16 | `src/grid/types.rs:378` | `TickBasedGrid::draw_with_axis` | more than 16 ticks, minor ones included | fault | open, same patch |
| 16 | `src/grid/types.rs:419` | `TickBasedGrid::calculate_tick_positions` | the same | fault | open, same patch |
| 20 | `src/axes/linear.rs:427` | `LinearAxis::draw_grid_lines` | more than 20 major ticks, only with `fixed-point` | fault, narrow | open, same patch |

**Why faults:** each method says that it draws lines at the axis ticks ("Draw
grid lines that align with axis ticks", "Draw grid lines aligned with axis
ticks"). No rustdoc or guide names a limit below the 32 of `generate_ticks`; the
only comment is `// max ticks`. `LinearAxis` itself asks for 50 and gets up to
32 (`linear.rs:361`).

No fix was found on other branches; see "Fix elsewhere" below.

## Smallest configurations

All axes start at 0 and use `LinearTickGenerator`. The same holds for a
horizontal axis (vertical lines) and a vertical one (horizontal lines).

| Path | Configuration | Ticks | Lines | Missing |
|---|---|---|---|---|
| `draw_with_axes` | `new(11)`, 0..10 | 11 | 10 | the line at 10 |
| | `new(2).with_minor_ticks(9)`, 0..1 | 11 | 10 | the line at 1 |
| | `new(5).with_minor_ticks(2)`, 0..4 (default count) | 13 | 10 | 3 minor lines |
| `draw_with_axis`, `calculate_tick_positions` | `new(17)`, 0..16 | 17 | 16 | the line at 16 |
| | `new(5).with_minor_ticks(3)`, 0..4 (default count) | 17 | 16 | 1 minor line |
| `draw_grid_lines` | `new(5)`, 0..2,000,000, `fixed-point` | 21 | 20 | the line at 2,000,000 |

- Without minor ticks a generator makes at most as many ticks as its count
  (2 to 20), so the default count of 5 loses no line that way. The exception is
  a very wide range with `fixed-point` (the last row), where the limits of 10
  and 16 are passed as well.
- With minor ticks the limit is spent on the major ticks first. The minor lines
  stop part of the way up (or across) while the major lines go on.
- `draw_grid_lines` draws major ticks only. With `floating-point`, `libm-math`,
  `integer-math` and `cordic-math` no range tried (limits up to 2,000,000, six
  counts) made more major ticks than the count, so the limit of 20 was not reached. `fixed-point` takes a step above
  about 32768 as at most 100,000, so a wide range has up to 32 ticks.
  `LineChart` draws its axis grid lines through this method.
- **Positions:** every line that is drawn lies on a tick. No grid line at another
  position was found. (`Grid::draw` of a `TickBasedGrid`, without an axis, uses
  even spacing by design and was not compared.)

### With `tick-steps.patch`

[`../tick-steps`](../tick-steps/README.md) gives narrow ranges their ticks, so
the same limits are reached on them:

| Configuration on 0..1 | Path | Ticks before that patch | With it | Lines |
|---|---|---|---|---|
| `new(5).with_minor_ticks(4)` | `draw_with_axes` | 1 | 11 | 10 |
| `new(3).with_minor_ticks(7)` | `draw_with_axis` | 1 | 17 | 16 |

That patch changes steps below 1 only, so configurations without minor ticks
stay within their count.

**`tick-steps.patch` no longer applies as it is** at `8df31eb`: `e9d0912`
changed the loop of `LogTickGenerator`, and that one hunk is rejected. The other
hunks apply, and no grid uses that generator. `check.sh --tick-steps` applies
the patch without that hunk.

## Running it

```sh
tests/no-std-run/findings/grid-ticks/check.sh                        # exit 1
tests/no-std-run/findings/grid-ticks/check.sh --patch                # exit 0
tests/no-std-run/findings/grid-ticks/check.sh --tick-steps           # exit 1
tests/no-std-run/findings/grid-ticks/check.sh --tick-steps --patch   # exit 0
```

`check.sh --help` lists the options and exit codes. The crate has `std` and
`alloc` of the library off; the program itself is a host program. It draws each
axis, then its grid, and compares the positions of the tick marks with those of
the grid lines.

Drawings that miss lines, of 22 (both orientations):

| Backend | Tip | Tip, `--patch` | `--tick-steps` | both |
|---|---|---|---|---|
| `floating-point`, `libm-math`, `integer-math`, `cordic-math` | 10 | 0 | 14 | 0 |
| `fixed-point` | 12 | 0 | 16 | 0 |

## The patch

[grid-ticks.patch](grid-ticks.patch) replaces 10, 10, 16, 16 and 20 by 32, the
capacity of the `Vec` that `generate_ticks` returns, and adds
`tests/grid_tick_limits.rs`. No public API change and no `alloc`.

```sh
git apply tests/no-std-run/findings/grid-ticks/grid-ticks.patch
```

**Stack cost: none.** The buffers already hold 32 ticks
(`Vec<Tick, 32>`) or 64 positions whatever the limit is. For
`thumbv6m-none-eabi` (`opt-level = "s"`, Rgb565, `f32` axis, each of the five
backends), the assembly of a probe that calls the four methods differs only in
the five constants (`movs r0, #10` to `#32` and so on), so every stack frame is
the same. This compares code, not a measured peak. The cost is time: up to 32
lines are drawn instead of 10, 16 or 20.

**What changes in existing drawings:** only grids with more ticks than the old
limit get more lines. `draw_with_axes` draws minor ticks in the major grid
style, as it does today, so such a grid can look dense.

Checks in a scratch copy with the patch: `cargo fmt --check`, clippy on all
targets and features with `-D warnings`, `cargo test` (2,564 passed, 0 failed),
`cargo test --all-features` (3,768 passed, 0 failed),
`cargo +1.88.0 check --all-features` and the `thumbv6m-none-eabi` build with
`no_std,basic-charts`. No existing expectation changed. The new test passes with
each backend alone; without the fix two of its three tests fail, and all three
with `fixed-point`.

## Fix elsewhere

None of the 500 remote-tracking and local branches in this clone changes one of
the five limits. 3,471 other refs were left out of the clone and were not
searched.

## Changelog entry for the library fix

For the commit message of the fix, not for `docs/CHANGELOG.md`:

```markdown
Changelog:
- **Grids have a line for every axis tick.** `GridSystem::draw_with_axes` stopped after 10 ticks, `TickBasedGrid::draw_with_axis` and `calculate_tick_positions` after 16, and `LinearAxis::draw_grid_lines` after 20 major ticks, while the axis drew up to 32. Grids of axes with more ticks than that, for example with minor ticks, now show all their lines; other drawings do not change.
```
