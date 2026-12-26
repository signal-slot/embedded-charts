# A long-running stream: where the line chart stops being right

A device that uses a running sample number as x draws a wrong line chart after a
while. How soon depends on the maths backend. The streaming buffer's internal
microsecond counter wraps too, but that changes nothing.

```sh
tests/no-std-run/findings/large-x/check.sh   # all five backends, about 3 minutes
```

It runs on the host only, with the library's `std`, `alloc` and `no_std`
features off, and uses only the public API. Nothing was run on an emulator or a
board. The full output of each backend, with half-size pictures, is in
`target/<backend>.chart` and `target/<backend>.wrap`.

## Method

`LineChart` draws the last 64 samples, held in `UnifiedStreamingBuffer<64>`, into
a 128x64 frame. The y values repeat every 16 samples, so the right picture of a
window is known from the same window at a small x. A picture is **wrong** if any
pixel differs from it. `x` is `sample_number as f32`. Every window from the first
sample up to the first wrong one is drawn, so "last correct" has no gaps before
it.

The numbers below are for this window and frame size. A different size can move
the `integer-math` onset.

## Limit per backend

x is the sample number of the newest sample in the window. Times are at 10
samples per second (divide by 100 for 1000 per second).

| Backend | `Number` | Last x correct | First x wrong | After | Why |
|---|---|---|---|---|---|
| `fixed-point` | `I16F16` | 32 768 | 32 769 | 55 minutes | x saturates just below 32 768 |
| `integer-math` | `i32` thousandths | 134 218 | 134 219 | 3.7 hours | x comes back from `Number` rounded |
| `floating-point` | `f32` | 16 777 216 | 16 777 217 | 19 days | neighbouring x become equal |
| `libm-math` | `f32` | 16 777 216 | 16 777 217 | 19 days | same |
| `cordic-math` | `f32` | 16 777 216 | 16 777 217 | 19 days | same |

`cordic-math` does **not** have a smaller range: its `Number` is `f32`
(`src/math/mod.rs`), and its limits equal those of `floating-point`.

`integer-math` goes wrong long before the documented saturation at 2 147 483.
The chart converts x to `Number` and back (`src/chart/line.rs`, `LineView::transform_point`,
lines 519 and 549-553), which is `(x * 1000.0) as i32` and `n as f32 / 1000.0`.
Above 2^27 an `f32` cannot hold every multiple of 1000, and 134 219 is the first
sample number whose x comes back changed.

## How it looks

No backend stops updating or draws an empty frame by itself.

**`fixed-point`**

| Newest x | Picture |
|---|---|
| 32 769 | full width, but already different (448 pixels differ; 332 are lit when right) |
| 32 800 | **compressed**: the older half is spread over the width, the saturated half piles up on the right |
| 32 832 and later | **one vertical line** in the middle column: every x in the window is equal |

**`integer-math`**

| Newest x | Picture |
|---|---|
| 134 219 to 2 147 483 | looks right at a glance; a few pixels differ (12 at the onset). In the stages sampled, 25 to 34 % of 1000 consecutive windows were exact, and the worst one differed in 24 pixels at the onset, 106 at x = 2 000 000 (the stage at 2 147 483 already includes saturation) |
| 2 147 515 | **compressed** as above (saturation) |
| 2 147 547 and later | **one vertical line** |

**`f32` backends** (all three give identical pixel counts)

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
one window** (the `SPAN` lines):

| Backend | Largest span tested that is right | Smallest tested that is wrong |
|---|---|---|
| `fixed-point` | 32 760 | 32 823 |
| `integer-math` | 2 147 481 | 2 148 300 |
| `f32` backends | 16 777 215 | none below 2^24 |

With `fixed-point`, 64 samples stamped in milliseconds must not cover more than
32 seconds.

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

## The microsecond counter: the wrap changes no result

`UnifiedStreamingBuffer` computes a time as `total_points as u32 * 1000`
(`src/data/streaming.rs:381-384`, `wrapping_mul`), so it wraps at push
4 294 968. Its only use that reaches a caller is the difference
`end_time.wrapping_sub(start_time)` (line 237), which stays 1000 across the wrap.
There is **no fault and no patch**.

`large-x wrap` pushes 4 394 968 samples into two buffers (`push` and
`push_with_timestamp`) and a `StreamingDataSource`, with integer overflow checks
on. `counter_us` is computed by the test with the library's formula; the counter
itself is private.

```text
AT push=4294968 counter_us=4294967000 total_points=4294968 len=64 avg_latency_us=1000/1000 x=4294904..4294967 columns=108 from=10 to=117
AT push=4294969 counter_us=704 total_points=4294969 len=64 avg_latency_us=1000/1000 x=4294905..4294968 columns=108 from=10 to=117
WRAP pushes=4394968 wrap_at_push=4294968 states_checked=4044 avg_latency_us_min=1000 max=1000 result_changed=false
```

`total_points`, `dropped_points` and the latency were checked after every push;
the window, the bounds and the picture at every push within 2000 of the wrap and
every 100 000th push.

Not run: 2^32 pushes, where `total_points as u32` itself wraps (13 years at 10
per second). From the code, the difference is still 1000.

Seen on the way: `StreamingMetrics::avg_latency_us` is not a measurement. It is
1000 after every push, although line 153 calls it "Average update latency in
microseconds".

## Where the documentation should say it

The files are held by other work, so these are proposals only.

1. Root `README.md`, under "Real-time Data Streaming":

   > Do not use an ever-growing sample number or time as x: with
   > `sample_number as f32` the line chart is wrong from 32 769 samples with
   > `fixed-point`, 134 219 with `integer-math` and 16 777 217 with the other
   > backends. Draw x relative to the oldest sample of the window, and keep the
   > stored value below 2^24.

2. `LineChart` (`src/chart/line.rs`), and the same for
   `UnifiedStreamingBuffer` and `SlidingWindowSeries`:

   > x values are used as they are, at the precision of the maths backend; for a
   > long-running stream pass x relative to the start of the window (within one
   > window at most 32 767 with `fixed-point` and 2 147 483 with
   > `integer-math`).

3. `StreamingMetrics::avg_latency_us` (`src/data/streaming.rs:153`):

   > Not measured: there is no timer, and the value is 1000 after any push.
