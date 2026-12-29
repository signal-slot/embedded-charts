# A long-running stream: where the line chart stops being right

A device that uses a running sample number as x draws a wrong line chart after a
while: from sample 16 777 217 on, with every maths backend.

```sh
tests/no-std-run/findings/large-x/check.sh   # all five backends, about 3 minutes
```

It runs on the host only, with the library's `std`, `alloc` and `no_std`
features off, and uses only the public API. Nothing was run on an emulator or a
board. The full output of each backend, with half-size pictures, is in
`target/<backend>.chart` and `target/<backend>.wrap`. The numbers here were
measured at `252c986` on 2026-12-27, those of the long buffer run after
`e289d8a`.

## Method

`LineChart` draws the last 64 samples, held in `UnifiedStreamingBuffer<64>`, into
a 128x64 frame. The y values repeat every 16 samples, so the right picture of a
window is known from the same window at a small x. A picture is **wrong** if any
pixel differs from it. `x` is `sample_number as f32`. Every window from the first
sample up to the first wrong one is drawn, so "last correct" has no gaps before
it.

The numbers below are for this window and frame size.

## Limit per backend

x is the sample number of the newest sample in the window. Times are at 10
samples per second (divide by 100 for 1000 per second).

| Backend | `Number` | Last x correct | First x wrong | After | Why |
|---|---|---|---|---|---|
| `fixed-point` | `I16F16` | 16 777 216 | 16 777 217 | 19 days | neighbouring x become equal |
| `integer-math` | `i32` thousandths | 16 777 216 | 16 777 217 | 19 days | same |
| `floating-point` | `f32` | 16 777 216 | 16 777 217 | 19 days | same |
| `libm-math` | `f32` | 16 777 216 | 16 777 217 | 19 days | same |
| `cordic-math` | `f32` | 16 777 216 | 16 777 217 | 19 days | same |

The limit is that of `f32`, the type of x itself: above 2^24 it cannot hold every
integer. The backend's `Number` no longer matters, because `LineView::normalize`
(`src/chart/line.rs`) computes in `f32`. Before `dabf2bb1` the chart converted x
to `Number`, and an earlier run of this finding got 32 768 with `fixed-point` and
134 218 with `integer-math` as the last correct x.

## How it looks

No backend stops updating or draws an empty frame by itself. All five print the
same pictures and pixel counts.

| Newest x | Picture |
|---|---|
| 16 777 217 to about 2^30 | full width, distorted: samples share x positions, the teeth lean and later turn into a **staircase** (3 distinct x positions at x = 2^28) |
| 2^32 | **one vertical line** |

A device that counts x in an `f32` itself (`x += 1.0`) is worse off: x stays at
16 777 216 forever, and after one window the chart is one vertical line
(**frozen** x; the y values still arrive). The `ACCUMULATOR` line shows it.

## The way around, with today's API

Keep the sample number (or timer tick) as an integer. Store it in x **modulo
2^24**, where every integer is an exact `f32`, and subtract the oldest x of the
window when copying the points into the series:

```rust
const MODULUS: u32 = 1 << 24;

// Storing. `tick` is a wrapping u32 (or wider) counter.
buffer.push(Point2D::new((tick % MODULUS) as f32, value))?;

// Drawing.
let first = buffer.data().next().map_or(0.0, |p| p.x);
series.clear();
for p in buffer.data() {
    let mut x = p.x - first;
    if x < 0.0 {
        x += MODULUS as f32; // the stored tick wrapped inside the window
    }
    series.push(Point2D::new(x, p.y))?;
}
chart.draw(&series, chart.config(), viewport, display)?;
```

`check.sh` proves, for all five backends, that this draws the same picture as at
small x:

- for 201 window ends around each of 200, 32 768, 2 147 484, 2^24, 2^25, 2^31,
  2^32, 2^40 and `u64::MAX - 1000`;
- sample by sample across the point where the stored x wraps from 2^24 - 1 to 0;
- with unevenly spaced ticks too (`RELATIVE_UNEVEN`; not at `u64::MAX`).

If samples are evenly spaced, `x = position in the window` (`enumerate()`) is
simpler and gives the chart the same input.

What remains is a limit on **the ticks between the oldest and newest sample of
one window**: they must stay below 2^24, the modulus. The `SPAN` lines are right
with every backend up to 16 777 215, the largest span tested.

Caveats:

- `x - oldest x` alone, without the modulus, is right only up to 2^24
  (`PLAIN_SUBTRACTION first_wrong=16777217`): the stored x is already rounded.
- Anything that reads the stored x itself sees the wrap: `buffer.bounds()`,
  downsampling, hit testing. Rebase first.
- Axis labels then count from the start of the window. A chart with its own x
  axis needs the axis range in the same relative values (not tested here).
- Only `LineChart` without axes was tested, with integer x. Fractional x such as
  `i as f32 * 0.1` (the streaming example in the root `README.md`) was not
  measured.

## A long run of the streaming buffer

`large-x wrap` pushes 4 394 968 samples into two buffers (`push` and
`push_with_timestamp`) and a `StreamingDataSource`, with integer overflow checks
on. Nothing changes on the way.

```text
AT push=4294968 total_points=4294968 dropped_points=4294904 len=64 avg_latency_us=0/0 x=4294904..4294967 columns=108 from=10 to=117
AT push=4294969 total_points=4294969 dropped_points=4294905 len=64 avg_latency_us=0/0 x=4294905..4294968 columns=108 from=10 to=117
WRAP pushes=4394968 wrap_at_push=4294968 states_checked=4044 avg_latency_us_min=0 max=0 result_changed=false
```

`total_points`, `dropped_points` and `avg_latency_us` (0: not measured) were
checked after every push; the window, the bounds and the picture at every push
within 2000 of push 4 294 968 and every 100 000th push. `dropped_points` counts
the points that a newer one overwrote (since `c49795ac`), so once the buffer is
full it is the number of pushes minus the 64 held.

The run was made for an internal microsecond counter, `total_points * 1000` in
`u32`, which wrapped at that push. The wrap changed no result. The counter and
the invented latency of 1000 that came from it have since been removed, and
`dropped_points`, which stayed 0 then, now counts the evictions.

Not run: 2^32 pushes (13 years at 10 per second).

## Where the documentation should say it

The files are held by other work, so these are proposals only.

1. Root `README.md`, under "Real-time Data Streaming":

   > Do not use an ever-growing sample number or time as x: with
   > `sample_number as f32` the line chart is wrong from sample 16 777 217 on.
   > Draw x relative to the oldest sample of the window, and keep the stored
   > value below 2^24.

2. `LineChart` (`src/chart/line.rs`), and the same for
   `UnifiedStreamingBuffer` and `SlidingWindowSeries`:

   > x values are used as they are, at the precision of `f32`; for a
   > long-running stream pass x relative to the start of the window.
