# Finding: the FRDM image links the text code for a pie title nobody sets

**State:** present on main (`303e15c`). The patch here is not applied: `src/`
is held by results in review.

## The fault

The default image of `hardware/frdm-mcxa153` draws pies without a title, yet it
links `Text::draw`, `Circle::draw` and the font `FONT_6X10`. About 6 KB of
flash go to code that never runs there. With rustc 1.100.1 at `303e15c` the
image is 28660 bytes (28664 in another build directory) and
`scripts/hardware_check.sh` allows 28672, so an unrelated library edit of more
than about 10 bytes fails CI.

## Cause

The compiler cannot see that `config.title` stays `None`. Lines are those of
`src/chart/pie.rs` at `303e15c`:

| Lines | What happens |
|---|---|
| 1265, 1285-1293 | `Text::with_alignment(title, ..)` takes a reference into the chart's config and `.draw` hands it to code that is not inlined |
| 1381-1389 | `PieChartBuilder::colors(mut self, ..)` clears and fills `self.style.colors` in place, inside the builder that also holds the title |

In both places the address of something inside the chart or its builder can
reach code that is not inlined, and the optimiser then no longer treats the
title as known.

Both places have to change. Each edit of the patch built on its own (rustc
1.100.1, `303e15c`, bytes of text + data; the probe is described under
"Running the check"):

| Tree | default | shield | probe |
|---|---:|---:|---:|
| unpatched | 28664 | 33500 | 10476 |
| title copy only | 28692 | 33528 | 10520 |
| `colors` only | 28476 | 33308 | 10120 |
| both (the patch) | 22428 | 29128 | 7184 |

This explanation fits the measurements; the compiler's escape analysis was not
inspected. `Circle::draw` was reported by the study that found the fault and is
not checked by `check.sh`.

## The patch

[`pie-title-size.patch`](pie-title-size.patch) changes no behaviour and no
public signature (`colors(mut self, ..)` to `colors(self, ..)` is the same
type). The choice of a black or white title (`af7b459`) stays as it is. Apply it from the repository root:

```sh
git apply tests/no-std-run/findings/pie-title-size/pie-title-size.patch
```

It needs no changelog line for behaviour; whether a smaller image deserves one
is for whoever applies it.

## Running the check

```sh
./check.sh                          # this tree
./check.sh /path/to/other/checkout  # another library tree, same patch
```

`TMPDIR` must be set. It needs `git`, the Rust target
`thumbv8m.main-none-eabi`, and a `size` and an `nm` that read ARM ELF files
(GNU binutils or `rustup component add llvm-tools`). The tree is only read: the
images are built from copies under `$TMPDIR`, each with its own target
directory. The script fails on nothing but the text symbols; it prints the
sizes and stores none, because they move by a few bytes with the build
directory (the default image gave 28660 and 28664, and 22428 and 22432).

The script decides by a probe: a small program it adds to the copy of the
firmware crate, which draws one untitled pie with `chart.config()`. The board
image alone would not do. If `chart-bench` passes a constant config without a
title, the board image is free of text code while the library still has the
fault. The patch then saves much less on the board image: with such a config
in a scratch copy of `303e15c` the default image was 23784 bytes unpatched and
22400 patched, the shield image 30464 and 29076.

| Status | Meaning |
|---|---|
| 0 | the unpatched library no longer links the text code, in the probe or in the default image |
| 1 | the known fault is there, and the patch still cures it |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 5 | unexpected result: the patch does not apply or does not cure the fault, only the probe is free of text code, or a step of the script failed |

Once the patch (or another cure) is in `src/`, the status is 0. A newer
compiler may also give 0 by itself.

## Measured

rustc 1.100.1, `303e15c`, sizes are text + data of the linked ELF as
`check.sh` prints them. These are link-time and QEMU figures; nothing ran on a
board.

| Image | unpatched | patched | saved |
|---|---:|---:|---:|
| default | 28660 | 22432 | 6228 |
| shield | 33496 | 29128 | 4368 |
| probe | 10476 | 7184 | 3292 |

With the patch, the default image has 6240 bytes left below the limit.

Peak stack from `scripts/stack_usage.sh` (rustc 1.100.1, `303e15c`, QEMU `mps2-an505`, opt-level `s`,
not the firmware's `z` with its inline threshold), in bytes including the
2092-byte series. "With a title" adds `.with_title("Sales")` to the pie
builders in a scratch copy of `tests/stack-usage`; the script then exits 1
because `pie5` no longer matches its untitled reference, with and without the
patch.

| Scenario | no title, unpatched | no title, patched | title, unpatched | title, patched |
|---|---:|---:|---:|---:|
| `pie5` | 3376 | 3344 | 3760 | 3720 |
| `aa_pie_bw`, `aa_donut_bw` | 3808 | 3808 | 3904 | 3904 |
| `aa_pie_565`, `aa_donut_565` | 3872 | 3872 | 3976 | 3976 |

The study expected a titled pie to need about 68 bytes more with the patch (the
copy of the `String<64>`). It did not: `pie5` needs 40 bytes less, the
anti-aliased pies the same. Frame checksums and lit pixel counts are equal with
and without the patch in every row. The board's own build (opt-level `z`) was
not measured for stack.

## Other checks with the patch

All passed on a copy of `303e15c`: `hardware/qemu-an505/check.sh` (4 of 4 lines
match, the same checksums), `cargo test`, `cargo test --all-features`, `cargo
fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
`cargo +1.88.0 check --all-features`, the `thumbv6m-none-eabi` build with
`no_std,basic-charts`, the default build of `tests/no-alloc-link` for
`thumbv6m-none-eabi`, and `scripts/stack_usage.sh`.
