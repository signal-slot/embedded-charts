# Finding: scatter collision detection does not work under `integer-math`

**State:** present on main (`9cc4200`). No fix was found on the branches
copied into the task that wrote this. Patch A in
[`scatter-collision.patch`](scatter-collision.patch) fixes it and is not
applied: `src/**` was held by other plans.

## The fault

`ScatterChart::check_collision`, `src/chart/scatter.rs` lines 651-654:

```rust
let dx_num = (dx as f32).to_number();
let dy_num = (dy as f32).to_number();
let distance_squared = dx_num * dx_num + dy_num * dy_num;
let distance = f32::from_number(Math::sqrt(distance_squared)) as u32;
```

An `integer-math` `Number` is the value times 1000. The products carry that
scale twice, but `Math::sqrt` expects it once, so the distance comes out
sqrt(1000), about 31.6, times too large. Points up to 20 pixels apart on each
axis take this branch; further apart the library compares integers and is right.

The documented rule (`CollisionStrategy`): two points collide if their centres
are closer than half the sum of their sizes plus `min_distance`.

**Smallest call:** two square markers of size 1, 1 pixel apart, `min_distance`
5 (so they must be 6 apart), strategy `Hide`. `integer-math` draws 2 markers;
1 is right.

**Introduced by** `d72050d`, which corrected `Math::sqrt`. With `check.sh`, the
five cases below are right on its parent and 4 of them wrong on `d72050d`.

**Size**

- Of the 25,000 combinations of dx 0..=24, dy 0..=24 and required distance
  1..=40, `integer-math` gets 10,945 wrong (the patch's test on the host).
- From the study, not repeated here: in a 97-point scatter chart with strategy
  `Offset` and offset 4, none of the 74 points that should move is moved.
- Host and emulated processor give the same wrong counts, so comparing them
  cannot show this fault. The check has to compare with the rule.
- `tests/scatter_collision_baseline.rs` does not see it: it is compiled only for
  `floating-point`.

## Running it

```sh
./check.sh                          # this tree, all five backends
./check.sh --patched                # the same on a scratch copy with patch A
./check.sh --backend integer-math   # one backend
./check.sh /path/to/other/checkout  # against another library tree
```

It needs `qemu-system-arm` and the Rust target `thumbv6m-none-eabi`. Each run is
a release build, on the host and as a `thumbv6m-none-eabi` image without an
allocator on QEMU `mps2-an385`. That machine is an emulated Cortex-M3 running
Cortex-M0 code; this is not a board result.

| Status | Meaning |
|---|---|
| 0 | every case is correct |
| 1 | the known fault is still there |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a run timed out (`RUN_TIMEOUT`, default 20 s) |
| 5 | unexpected result: another wrong count, a panic, a lost line, another backend than asked, the patch does not apply, or a failed step of the script |

The cases, all with markers of size 1 and strategy `Hide`:

| (dx, dy) | Required | Markers, correct | `integer-math` today |
|---|---|---|---|
| (1, 0) | 6 | 1 | 2 |
| (3, 4) | 6 | 1 | 2 |
| (3, 4) | 5 | 2 | 2 |
| (20, 0) | 21 | 1 | 2 |
| (21, 0) | 24 | 1 (control: the other branch) | 1 |

The other four backends give the correct count in every case, on both sides.
Today `check.sh` exits 1 (3 wrong cases on the host, 3 on the target); with
`--patched` it exits 0.

## Patch A (recommended)

It squares the pixel distances before the conversion to `Number`, and changes
the output of `integer-math` only. It also adds
`tests/scatter_collision_distance.rs`.

```sh
git apply tests/no-std-run/findings/scatter-collision/scatter-collision.patch
cargo test --no-default-features --features integer-math,scatter \
    --test scatter_collision_distance
```

**Neither `cargo test` nor `cargo test --all-features` runs that test under
`integer-math`:** the default features do not include `scatter`, and with all
features `floating-point` is the backend. The command above does.

Results on a scratch copy of `9cc4200` with the patch:

- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo test`, `cargo test --all-features`, `cargo +1.88.0 check --all-features`
  and the `thumbv6m-none-eabi` build with `no_std,basic-charts` pass.
- The new test passes with `integer-math`; without the source change both of its
  tests fail there (10,945 wrong).
- `tests/scatter_collision_baseline.rs` passes unchanged.

## Patch B: an open decision for the owner of `src/`

Replace the whole `if`/`else` with the integer comparison that the `else` branch
already uses:

```rust
let (dx, dy) = (dx as u64, dy as u64);
dx < min_distance && dy < min_distance && dx * dx + dy * dy < min_distance * min_distance
```

It also fixes a smaller fault: `floating-point` has an approximate square root
and misses 147 of the 25,000 combinations, all less than 1.4 pixels too close,
for example markers (2, 2) apart that must be 3 apart. Patch A leaves that in
place, and the new test allows for it.

The cost: `floating-point` pictures change, so
`tests/scatter_collision_baseline.rs` needs new pins. Tried on a scratch copy:
the new test passes with `floating-point` (without its allowance) and
`integer-math`, and the baseline fails. No other check was run with patch B, and
no new pins were made.

## Draft changelog line

> **Scatter collision detection works again under `integer-math`:** distances
> came out about 32 times too large, so overlapping points were neither hidden
> nor moved.
