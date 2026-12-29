# Finding: building a legend needs several times the stack of drawing it

**State:** present on `main` (`2a1514a`, 2026-12-27). The patch here is not
applied: `src/` is held by other work.

Drawing a finished `StandardLegend` of three entries needs about 0.7 KB of stack.
Building it with `StandardLegendBuilder` in one chain and drawing it needs about
7 KB, and six entries about 14.6 KB. The patch lowers that for most ways of
writing the chain, **but raises it for some**: see
[What gets worse](#what-gets-worse) before applying it.

All numbers were measured on an emulator, not on a board. They depend on what the
compiler inlines, so they change with the compiler version, the optimisation
level and the code around the legend. Measure again after changing any of these.

## Advice that needs no patch

Skip the builder. Create the legend as a local variable and fill it through
`&mut`:

```rust
let mut legend = StandardLegend::new(LegendPosition::Right);
legend.add_entry(StandardLegendEntry::new("one", entry_type)?)?;
```

This takes about 2.2 KB including the draw (image `advice_local`). With at most 8
entries, a `DefaultLegend` takes about 1.3 KB (`advice_default`). The patch does
not change either.

## Cause

Lines are those of `src/legend/builder.rs` at `2a1514a`.

- `StandardLegendBuilder<Rgb565>` is 1,540 bytes: room for 16 entries of 88
  bytes. Every method (lines 98-271) takes it by value and returns it by value,
  so a step that is not inlined can leave another copy on the caller's stack.
- `build()` (lines 280-291) creates a second legend and moves the entries over
  one by one, so both entry arrays exist at once.

`CompactLegendBuilder` and `CustomLegendBuilder` have the same pattern with
smaller types.

## The patch

[`legend-stack.patch`](legend-stack.patch) puts `#[inline(always)]` on the methods
and on `build()` of the three builders. `build()` hands the whole entry array to
a new `pub(crate)` function `from_parts` of the legend. The public API and the
capacities stay the same.

```sh
git apply tests/no-std-run/findings/legend-stack/legend-stack.patch
```

[`legend-stack.port-for-legend-fixes.patch`](legend-stack.port-for-legend-fixes.patch)
is the same change for the legend fixes in review. They add doc comments that
keep the first patch from applying. Use the port once they have landed.

| Branch in review | Patch that applies | Checked with `check.sh` |
|---|---|---|
| `connected/01a2b374-8350-7710-91a2-18ef710f0831` (`8636bd4`) | port | status 1, `standard_loop` 6,744 → 3,960 |
| `connected/01a2b374-8966-77dd-9d79-19386087fe1c` (`7aaee18`) | port | status 1 |

## Check

```sh
tests/no-std-run/findings/legend-stack/check.sh                  # HEAD, floating-point, level s
tests/no-std-run/findings/legend-stack/check.sh --backend all --opt-level z --opt-level 3
tests/no-std-run/findings/legend-stack/check.sh --target thumbv8m.main-none-eabi
tests/no-std-run/findings/legend-stack/check.sh <commit>         # another version of the library
```

The script copies the committed tree twice, applies the patch to the second copy,
builds the same 17 images in both, runs them on QEMU and compares peaks and frame
checksums. No checksum or peak is stored. It needs `qemu-system-arm` and the Rust
target. The first command takes about 13 seconds on four cores, the second about
three minutes.

| Exit status | Meaning |
|---|---|
| 0 | **Fixed library:** it keeps the limits below without the patch |
| 1 | **Open** (`main` today): the excess is there, and the patch lowers the peaks with the same pictures |
| 2 | Wrong usage, or a tool is missing |
| 3 | Build error |
| 4 | An emulator run timed out |
| 5 | Unexpected: no patch applies to a tree that has the excess, or the patch does not help; a picture changed, is empty or is missing; or a step of the script failed |

Only level `s`, which the FRDM stack measurement (`tests/stack-usage`) uses too,
decides between 0, 1 and "does not help". The limits, in copies of the builder:
`standard_build` below 1, `standard_loop` below 3, `standard_styled` below 4. The
patch must also lower the images marked "judged" below. The others are shown, with
`worse` where the patch raises the peak. Pictures must be equal at every level.

Each case is an image of its own, because inlining depends on how often an image
calls a method. An image paints 64 KiB of stack, runs the case and looks for the
deepest changed word. Peaks count from the harness function that calls the case;
nothing below 64 bytes can be seen. The library has no renderer for
`CompactLegend` and `CustomLegend`, so the harness draws their entries.

Tried by hand on 2026-12-27, on a copy:

| Change | Status |
|---|---|
| a context line of the patch changed | 5 |
| the patch cut off after 3,000 bytes | 5 |
| the patch passes an empty entry array to `from_parts` | 5 |
| the patch says `inline(never)` | 5 |
| a misspelt field name in the patch | 3 |
| the patch committed to the library | 0 |

## Measured

rustc 1.100.1, QEMU 8.2.2, `Rgb565`, LTO, one codegen unit. Peak bytes without →
with the patch, `thumbv6m-none-eabi` code on `mps2-an385` (a Cortex-M3 running
Cortex-M0 code). **Bold:** worse with the patch.

| Image | What it does | `s` | `z` | `3` |
|---|---|---:|---:|---:|
| **StandardLegendBuilder** | | | | |
| `standard_build` (judged) | `build()` alone, 3 entries | 4584 → 68 | 4856 → 68 | 4672 → 1596 |
| `standard_loop` (judged) | 3 legends of 4 entries, each built in a loop and drawn | 6736 → 3952 | 6992 → 4064 | 6720 → 5360 |
| `standard_styled` (judged) | chain with `?` and a style, 3 entries, drawn | 7072 → 5704 | 8384 → 7000 | 2288 → 2120 |
| `standard_chain3` (judged) | chain with `?`, 3 entries, drawn | 7080 → 5688 | 8384 → 7008 | 2288 → 2112 |
| `standard_chain6` (judged) | the same, 6 entries | 14580 → 10344 | 16340 → 11608 | 8120 → 5208 |
| `standard_reassign` (judged) | 3 entries in a loop that reassigns the builder, drawn | 8088 → 5336 | 8320 → 5456 | 2352 → 2112 |
| `standard_and_then3` | chain with `and_then`, 3 entries, drawn | **5632 → 5800** | **6896 → 8384** | 2288 → 2112 |
| `standard_and_then6` | the same, 6 entries | 11372 → 7344 | **11564 → 12960** | **5192 → 6568** |
| `standard_unwrap6` | chain with `unwrap()`, 6 entries, drawn | **5348 → 8552** | **5652 → 12920** | **8160 → 8184** |
| **CompactLegendBuilder** | | | | |
| `compact_build` (judged) | `build()` alone, 3 entries | 1328 → 68 | 1460 → 68 | 584 → 500 |
| `compact_chain` (judged) | chain with `?`, 3 entries, drawn | 3848 → 1424 | 4288 → 2832 | 1192 → 1192 |
| `compact_unwrap6` | chain with `unwrap()`, 6 entries, drawn | **3000 → 3400** | **3072 → 4760** | 2904 → 2408 |
| **CustomLegendBuilder** (cannot add entries) | | | | |
| `custom_build` (judged) | `build()` alone | 3144 → 68 | 3216 → 92 | 2124 → 1116 |
| `custom_chain` | chain, then 3 entries added to the legend, drawn | 1808 → 1800 | 3832 → 1888 | 1692 → 1692 |
| **No builder in the measured part** | | | | |
| `standard_draw` | draw a legend that lies in a static | 720 → 720 | 816 → 816 | 600 → 600 |
| `advice_local` | local `StandardLegend` filled through `&mut`, drawn | 2240 → 2240 | 2456 → 2456 | 2112 → 2112 |
| `advice_default` | local `DefaultLegend`, drawn | 1272 → 1272 | 1400 → 1400 | 1116 → 1116 |

**Maths backends:** all five give exactly these peaks and pictures.

**Cortex-M33 code** (`thumbv8m.main-none-eabi` on `mps2-an505`), with
`floating-point` and `fixed-point`, gives slightly smaller numbers. The same rows
get worse at the same levels. The main rows and the ones that get worse:

| Image | `s` | `z` | `3` |
|---|---:|---:|---:|
| `standard_loop` | 6600 → 3824 | 6904 → 3984 | 6616 → 5264 |
| `standard_styled` | 6944 → 5456 | 8328 → 6952 | 2208 → 2032 |
| `standard_and_then3` | **5512 → 5648** | **6832 → 8328** | 2208 → 2032 |
| `standard_and_then6` | 11292 → 7184 | **11484 → 12896** | **5112 → 6496** |
| `standard_unwrap6` | **5260 → 8456** | **5580 → 12864** | **6576 → 6600** |
| `compact_unwrap6` | **2504 → 2864** | **2648 → 4280** | 2316 → 1900 |

### What gets worse

The study that found this reported that no case gets worse at level `s`. That
holds only for the cases it measured. It depends on how the steps are joined:

- **`?` or `let … else`:** lower or equal in every image here. In a wider trial of
  48 ways to write the standard chain (not kept), one of these forms rose by 8
  bytes at `s` (7048 → 7056) and the rest fell.
- **`and_then`:** worse with 3 entries at `s` and `z`, and with 6 at `z` and `3`.
- **`unwrap()`:** worse with 6 entries at every level for `StandardLegend`.
  Unpatched, this form is flat at `s`: 3 and 6 entries both need about 5.3 KB.

So whoever applies the patch trades the `unwrap()` form, common in examples, for
the `?` form, usual in firmware that handles errors. The advice above avoids the
question.

The study's own images gave, on `thumbv6m`, 6824 → 3952 for the loop and 11488 →
5376 for a styled chain; on `thumbv8m.main`, it saw a 3-entry chain get worse at
`z` (7136 → 8528) and a 6-entry chain at `3` (8352 → 10144). The loop agrees with
the table. The study's images were not kept, so its chains cannot be compared
one to one; `standard_and_then3` and `standard_and_then6` show the same
regressions.

### Why the other two builders are in the patch

- **`CompactLegendBuilder`:** the chain with `?` needs 2.4 KB less at `s`.
- **`CustomLegendBuilder`:** `build()` alone needs 3 KB less and a whole chain
  1.9 KB less at `z`. At `s` and `3` a whole chain hardly changes.

## Proposed commit

```text
perf: build legends with fewer copies on the stack

The legend builders are passed by value at every step, and build() moved the
entries one by one into a second legend. The methods are now always inlined and
build() hands over the entry array as a whole.

Emulated Cortex-M0 code, opt-level s, peak bytes: three standard legends of four
entries built in a loop 6736 -> 3952, a chain of six entries with `?`
14580 -> 10344, a compact legend of three entries 3848 -> 1424. A chain of six
entries joined with unwrap() needs more: 5348 -> 8552. Pictures are unchanged.

Changelog:
- Building a `StandardLegend`, `CompactLegend` or `CustomLegend` with its builder
  usually needs less stack; the picture is unchanged. Long chains joined with
  `unwrap()` or `and_then` can need more. `StandardLegend::new` with `add_entry`
  avoids the builder.
```

## Other checks with the patch

All passed on a copy of `2a1514a` with `legend-stack.patch`: `cargo fmt --check`,
`cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` (2,590
passed), `cargo test --all-features` (3,799 passed), `cargo +1.88.0 check
--all-features` and the `thumbv6m-none-eabi` build with `no_std,basic-charts`.
