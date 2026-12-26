# The frame timer's unchecked addition

`AnimationFrameRenderer::update` (feature `animations`, on by default through
`std`). Run on `main` at `9947777` with host programs; no emulator or board was
used. `src/**` is not edited here: results in review hold it.

| Suspicion | Fault? | Existing fix |
|---|---|---|
| 1. The `u32` addition overflows | **Yes**, but only after the clock went back or wrapped | committed on unmerged branches |
| 2. After a pause, `true` on every call until the backlog is used up | **No**: it happens, but nothing documents otherwise | changed by the same branches |

**Source:** `src/render/base.rs:856`, `self.time_accumulator += delta;`. Each
`true` takes off one frame (`1000 / frame_rate` ms, lines 861-862).

Nothing in `src/` calls `update`, so only a program that calls it is affected.

## 1. The addition overflows

**Smallest calls**

```rust
let mut frames = AnimationFrameRenderer::new(1);
frames.update(0);
frames.update(u32::MAX); // true; the accumulator holds u32::MAX - 1000
frames.update(0);        // the clock went back, delta 0; true
frames.update(2001);     // u32::MAX - 2000 + 2001
```

**Expected:** `true`, 2001 ms have passed. **Actual:** with overflow checks
(a debug build) a panic, `attempt to add with overflow` at
`src/render/base.rs:856:13`; in a normal release build the sum wraps to 0 and the
call returns `false`.

**Large time steps alone do not overflow.** While the times never decrease, the
accumulator is at most the last time minus the first, which fits in a `u32`. The
time has to go back at least once, so three calls are not enough.

**An ordinary way to get there:** a `u32` millisecond clock wraps after 49.7
days, and `update` counts the step over the wrap as 0 but keeps the backlog. A
program that calls it less often than the frame rate builds such a backlog. At
60 fps with a call every 100 ms the build with checks panics on a clock that only
counts up and wraps. From the arithmetic that is about call 51 million, 59 days of
device time; the run shows the panic but does not print the call number. Without
checks the sum wraps there and the backlog is silently lost: every call in the
run still returned `true`, because a call returns `false` only if the wrapped sum
is shorter than a frame.

## 2. Calls after a pause

```rust
let mut frames = AnimationFrameRenderer::new(60);
frames.update(0);
while frames.update(1000) {} // true 62 times with no time passing
```

This is as suspected: every following call returns `true` until less than one
frame (16 ms) is left. 62 is `1000 / 16`.

**Not a fault by the documentation.** The doc comments say "Update the frame
renderer with elapsed time", and the line that returns `true` says "Frame should
be rendered". Neither they nor `README.md`, `docs/` or `examples/` promise that
missed frames are dropped or that calls are limited to the frame rate. A program
that wants no burst can call `reset` after a pause.

## Existing fix

`src/render/base.rs` on unmerged branches under `refs/connected/origin/` already
rewrites this function, in two commits:

- `27a769d` "fix: keep the frame rate of AnimationFrameRenderer": saturating
  arithmetic, and at most one pending frame;
- `88566b8` "fix: lose no step when the clock of AnimationFrameRenderer wraps".

Both are, for example, on
`remotes/origin/connected/01a2a62a-b21e-733c-ae06-ca70073406a2`. Rebased copies
(`b358eb2`, `91ce868`) are on
`remotes/origin/connected/01a2b113-d455-75c0-b87c-6b761e5b5f3a`. The example
below, run on the latter branch, passes with and without overflow checks, and
prints 2 instead of 62 for suspicion 2.

**If that fix lands, drop the patch here.** It will not apply on top of it.

## Proposed patch

[frame-timer.patch](frame-timer.patch) is for `main` without that fix. It makes
the addition saturate and adds `tests/animation_frame_overflow.rs`. Results
change only where the addition would have overflowed; suspicion 2 is left as it
is. No public API change.

```sh
git apply tests/no-std-run/findings/frame-timer/frame-timer.patch
```

## The example's output

[frame_timer.rs](frame_timer.rs) says at the top how to run it. No normal build
compiles it. `checks` is `CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS`, in
`cargo test --release`. The panics are cut to their first two lines.

Before the patch, `checks=false` (2 passed, 1 failed):

```text
suspicion 1, smallest calls: update(2001) = false
thread 'a_due_frame_after_the_clock_went_back' panicked at tests/frame_timer.rs:28:5:
a frame is due
suspicion 1, wrapping clock: all 85899345 calls true
suspicion 2: 62 calls in a row return true at the same time value
```

Before the patch, `checks=true` (1 passed, 2 failed):

```text
thread 'a_due_frame_after_the_clock_went_back' panicked at src/render/base.rs:856:13:
attempt to add with overflow
thread 'a_slow_caller_across_two_clock_wraps' panicked at src/render/base.rs:856:13:
attempt to add with overflow
suspicion 2: 62 calls in a row return true at the same time value
```

After the patch, `checks=false` and `checks=true` alike (3 passed):

```text
suspicion 1, smallest calls: update(2001) = true
suspicion 1, wrapping clock: all 85899345 calls true
suspicion 2: 62 calls in a row return true at the same time value
```

## Checks of the patch

In a scratch copy of `9947777` with the patch:

- its regression test alone fails without the source change (both settings) and
  passes with it (both settings), as do the 20 tests of
  `tests/render_comprehensive.rs`;
- the example and the regression test pass with
  `--no-default-features --features no_std,animations`;
- `cargo test`: 2,435 passed; `cargo test --all-features`: 3,549 passed;
- `cargo clippy --all-targets --all-features -- -D warnings` and
  `cargo +1.88.0 check --all-features` pass;
- `thumbv6m-none-eabi` builds with `no_std,basic-charts`, with and without
  `animations`.
