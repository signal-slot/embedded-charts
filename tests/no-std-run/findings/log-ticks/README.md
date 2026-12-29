# Logarithmic scales whose upper decades get no ticks

`LogarithmicScale::get_ticks` returns at most 16 ticks and fills them from the
bottom. On a base 10 scale from 1 to 10,000 the list is full at 70, so 100, 1,000
and 10,000 have no tick. [log-ticks.patch](log-ticks.patch) puts a tick on every
power of the base.

**State:** open on `main` at `855afb4`, present since the function was added
(`e7adc8b`). `src/**` is not edited here. Checked on the host and on QEMU
mps2-an385, a Cortex-M3 running Cortex-M0 code; no board was used.

```sh
tests/no-std-run/findings/log-ticks/check.sh   # about 1 minute on 4 cores
```

It needs `TMPDIR`, `qemu-system-arm` and the Rust target `thumbv6m-none-eabi`.
Exit 0 means that the fault is there and the patch repairs it, or that the patch
has landed and works. A damaged patch gives 5, or 4 if a call does not return;
`--help` lists the other codes.

## Missing powers

Exponents of the powers without a tick, `floating-point`. "Every 2nd" means that
more than 16 powers lie in the range, and every second one has a tick.

**From 1:**

| Decades | Range | Base 10 before | after | Base 2 before | after | Base e before | after |
|---|---|---|---|---|---|---|---|
| 1 | 1..10 | none | none | none | none | none | none |
| 2 | 1..100 | 2 | none | none | none | none | none |
| 3 | 1..1e3 | 2..3 | none | none | none | none | none |
| 4 | 1..1e4 | 2..4 | none | none | none | none | none |
| 5 | 1..1e5 | 2..5 | none | 16 | every 2nd | none | none |
| 6 | 1..1e6 | 2..6 | none | 16..19 | every 2nd | none | none |
| 7 | 1..1e7 | 2..7 | none | 16..23 | every 2nd | 16 | every 2nd |
| 8 | 1..1e8 | 2..8 | none | 16..26 | every 2nd | 16..18 | every 2nd |
| 9 | 1..1e9 | 2..9 | none | 16..29 | every 2nd | 16..20 | every 2nd |

**From 0.001:**

| Decades | Range | Base 10 before | after | Base 2 before | after | Base e before | after |
|---|---|---|---|---|---|---|---|
| 1 | 0.001..0.01 | -2 (rounding) | none | none | none | none | none |
| 2 | 0.001..0.1 | -1 | none | none | none | none | none |
| 3 | 0.001..1 | -1..0 | none | none | none | none | none |
| 4 | 0.001..10 | -1..1 | none | none | none | none | none |
| 5 | 0.001..100 | -1..2 | none | none | none | none | none |
| 6 | 0.001..1e3 | -1..3 | none | 7..9 | every 2nd | none | none |
| 7 | 0.001..1e4 | -1..4 | none | 7..13 | every 2nd | none | none |
| 8 | 0.001..1e5 | -1..5 | none | 7..16 | every 2nd | 10..11 | every 2nd |
| 9 | 0.001..1e6 | -1..6 | none | 7..19 | every 2nd | 10..13 | every 2nd |

The other backends give the same tables, except for base 10 from 0.001:
`libm-math` has the tick 0.01 on 0.001..0.01, and `fixed-point`, `integer-math`
and `cordic-math` have it but lack 0.001 on all nine ranges. After the patch all
five agree. `check.sh --keep <dir>` leaves these lists for 108 ranges, also from
2 and from 0.025.

**A second cause: rounding.** Some power functions give 0.00099999993 for 10^-3
or 1000.00006 for 10^3, which falls outside a range that ends there. Without a
repair, 1..1000 would still lack its last tick on three backends.

## The patch

It changes `get_ticks` of the logarithmic scale only and adds
`tests/axis_log_ticks.rs`. No public API change, no `alloc`.

1. Base 10: all powers and the values 2 to 9 times each power below 1000, as
   today, if all of them fit into 16 places.
2. Otherwise the powers alone: 1..1000 has 1, 10, 100, 1000.
3. More than 16 powers: every second, third, ... from the first one.
4. A power within 0.001 % of a limit counts as inside and takes the limit's value.
5. Every loop has a fixed number of rounds, and each tick is above the last one.
   The powers of a base such as 1.0000033 have exponents beyond 2^24, where
   adding 1 changes nothing: a loop up to the last exponent would never end.

| Range (base 10) | Before | After |
|---|---|---|
| 1..50 | 1, 2, ... 10, 20, ... 50 | the same |
| 1..100 | 1, 2, ... 10, 20, ... 70 | 1, 10, 100 |
| 1..10,000 | 1, 2, ... 10, 20, ... 70 | 1, 10, 100, 1000, 10000 |
| 100..1e6 | 100, 200, ... 1000, 1e4, 1e5, 1e6 | the same |
| 2..95 | 2, 3, ... 10, 20, ... 80 | the same |

Decisions to review:

- **One exception to rule 2.** 2..95 and 15..950 have 17 ticks but only one power.
  The rule would leave a single tick, so they keep the first 16, as today. No
  power is missing there.
- **1..95 goes from 16 ticks to two, 1 and 10.** It has 18 ticks and two powers.
  This follows the rule, although no power is missing today. Using 1, 2, 5, 10,
  20, 50 instead would be a third step between rules 1 and 2.
- **Bases below 1** (accepted by `new`) had one tick at most ranges, because their
  powers fall. They now have the same ticks as the inverse base.
- **Equal ticks are gone.** With a base that close to 1 `main` can return one
  value many times, and with an infinite maximum several infinite ticks. Each
  value now appears once.
- The comment in `test_log_scale_ticks` (`tests/axis_scales_comprehensive.rs`)
  expects "intermediate values" on 1..1000. Its assertions, at least 4 ticks with
  1 and 10 among them, hold. No rustdoc or guide promises particular ticks.

**The smaller speed patch is not needed.** Leaving the loop when the list is full
would keep the missing ticks. The new code is also faster on base 10, see below.

### Ranges that do not change

- `ticks_that_fit_do_not_change` pins such ranges and passes with and without the
  patch.
- `check.sh` compares the bits of 17,834 ticks on 3,000 random ranges whose ticks
  have always fitted, on each backend and on both processors: identical.
- **The limit of that:** a range that ends within 0.001 % of a power gets this
  power's tick, which it lacked. In a separate trial with about 2 million random
  ranges, 32 gained a tick this way (`libm-math`). With bases within a few percent
  of 1, `floating-point` changes more ranges, because its logarithm is several
  powers off there; the old lists were wrong or empty too.

## The three questions

**`LogTickGenerator`** (`src/axes/ticks.rs`) does not share the fault, but has a
similar limit. It returns powers only, at most `max_ticks` and never more than
32, and keeps the *lowest*: 1..1e9 with `max_ticks` 5 ends at 1e4, base 2 on
0.001..1e9 ends at 2^22. **No axis or chart uses either one:** `LinearAxis` always
holds a `LinearTickGenerator`, and README.md says that no chart accepts a scale.
Both are for programs that draw their own axis, so no picture of the library
changes. Another fault seen there and left alone: with `fixed-point` its ticks on
1..1e9 end in a false 32768, with `integer-math` in a false 2147483.8, because
their number types saturate.

**`format_value`** writes 100 as `10^2` and 1000 as `1000`. This is not in the
rustdoc or in docs/, but it is deliberate: the condition `value < 1000.0` is in
the code, and tests pin both sides (`test_log_scale_format_value`,
`s6_log10_labels_1000_as_a_number`). One axis can therefore read 10^0, 10^1,
10^2, 1000, 10000, which now shows on every range from 1 to 1000 or more. Not
changed.

**`transform`** can store the logarithm of the base. Tried in a scratch copy:

- Results: bit-identical for 10 million values on each of `std`,
  `floating-point`, `libm-math` and `fixed-point`. `floating-point` must store the
  *inverse*, because micromath computes `(1 / ln(base)) * ln(value)`.
- Size: `LogarithmicScale` stays at 28 bytes if the value takes the place of
  `log_max`, which `main` never reads.
- Saving per call, thumbv6m: 4,048 to 2,165 instructions (`floating-point`),
  5,801 to 3,165 (`libm-math`), 4,917 to 2,731 (the other three).

These numbers were measured at `ab1ae22`, before `34ccade` changed the fallback
`exp` and `powf`. The change is **not in the patch**: it is one of speed only,
needs new helpers in `src/math/f32ops.rs`, and this patch reads `log_max`, which
would have to be computed again (3,600 to 5,500 instructions per `get_ticks`). It
is worth a commit of its own.

## Cost

Instructions of one `get_ticks`, thumbv6m code on QEMU with `-icount`, measured
in a scratch program. They are counts, not times.

| Range | `floating-point` | `libm-math` | the other three |
|---|---|---|---|
| base 10, 1..50 | 11,028 → 10,725 | 11,509 → 9,357 | 30,036 → 26,289 |
| base 10, 1..1e4 | 24,153 → 16,824 | 75,933 → 54,780 | 75,136 → 53,134 |
| base 10, 1..1e9 | 47,907 → 25,872 | 200,268 → 110,243 | 149,944 → 79,165 |
| base 2, 1..1e4 | 21,492 → 28,434 | 70,112 → 81,264 | 62,088 → 70,941 |
| base 2, 1..1e9 | 30,408 → 34,255 | 98,374 → 92,259 | 83,482 → 75,566 |

Base 2 can be slower because the ends of the range are searched first. The second
`powf` and the `log10` per decade are gone; they never changed a value.

Flash of the `axis_scales` image of `tests/no-alloc-link`, bytes:

| | `floating-point` | `libm-math` | `fixed-point` | `integer-math` | `cordic-math` |
|---|---|---|---|---|---|
| before | 26,516 | 28,368 | 26,280 | 26,300 | 26,300 |
| after | 27,308 (+792) | 29,196 (+828) | 27,108 (+828) | 27,132 (+832) | 27,128 (+828) |

## Together with other patches

"Applies" was tried with this patch first and last.

| Patch | Result |
|---|---|
| `library-patches` 01 to 07 | applies |
| `tick-steps/tick-steps.patch` | no longer applies to `main` by itself (`ticks.rs`), with or without this patch. It shares no file with this one. |
| tick-labels (`01a2b47a`): `tick-steps-rebased`, `tick-labels`, `scale-labels` | applies |
| axis-large (`01a2b533`): `1-common`, `2-main` or `2-after-tick-labels` | applies |
| single-tick (`01a2b52b`): both patches and their `needs/` | applies |
| tick-labels and axis-large at once | applies; the `axis_*`, `axes_*` and `robustness_axes` tests pass (224 with default features, 181 with `fixed-point`) |
| branch `01a2b6ec`, which contains `01a2b5a1` (limits of scales, open, same file) | this patch applies on it, and git merges the two without a conflict; the scale tests of both pass. That branch refuses infinite limits, which the test here accepts too |

The ids are the beginnings of branch names `connected/<id>…`.

## Checks

| `tests/axis_log_ticks.rs`, each backend alone | Without the patch | With it |
|---|---|---|
| `floating-point` | 6 of 8 fail | 8 pass |
| the other four | 5 of 8 fail | 8 pass |

Two tests pass on both sides on purpose; `extreme_ranges_have_few_ticks_in_order`
fails without the patch on `floating-point` only.

`bases_near_one_and_infinite_limits_return` runs its calls in a thread and fails
after 20 s if one does not return. The program in `src/` makes the same calls on
the emulated processor, where the time limit of `check.sh` ends them. In a sweep
of 121,242 ranges with odd bases and limits on each backend, on the host, every
call returned with rising ticks inside the range.

In a scratch copy with the patch:

- `cargo test`: 2,606 passed, 0 failed. `cargo test --all-features`: 3,819
  passed, 0 failed. **No baseline or expectation changed.**
- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo +1.88.0 check --all-features` and the thumbv6m-none-eabi build with
  `no_std,basic-charts` pass.
- Unit, `axes_value_gaps` and `robustness_axes` tests pass with `libm-math` and
  `fixed-point` alone.
- `cargo test` in `tests/no-std-run` passes. Its scenarios and sweeps that call
  `get_ticks` compare host and target of one build, so their checksums move on
  both sides together; the emulator checks themselves were not run with the patch.

`check.sh` was tried with `libm-math` and a cut and an empty patch, one without
the test file, with a wrong stride, without rule 4, with a lost intermediate value
and with equal ticks (exit 5 each), with the stride loop unbounded (4) and with a
tree that has the patch (0).

## Proposed commit

```text
fix: give every decade of a logarithmic scale its tick

LogarithmicScale::get_ticks filled its 16 places from the bottom. On 1..10000
the list was full at 70, so 100, 1000 and 10000 had no tick. The values 2 to 9
times a power are now used only if all ticks fit, and more than 16 powers are
thinned evenly. A power that the maths backend rounds just past a limit is kept.

Changelog:
- **Logarithmic scales have ticks in all decades.** `LogarithmicScale::get_ticks` returned 1, 2, ... 70 for 1..10000 and nothing above; it now returns 1, 10, 100, 1000, 10000. Ranges whose ticks all fit into the 16 places, such as 1..50, keep theirs. With more than 16 powers of the base in the range, every second, third, ... power has a tick. The first or last power is no longer lost to rounding, and bases below 1 have all their ticks. No tick appears twice.
```
