# Finding: the FRDM image links the text code for a pie title nobody sets

**State:** present on main (`7e4d971`). The patch here is not applied: `src/`
is held by results in review.

## The fault

The default image of `hardware/frdm-mcxa153` draws pies without a title, yet it
links `Text::draw`, `Circle::draw` and the font `FONT_6X10`. About 6 KB of
flash go to code that never runs there. With rustc 1.100.1 the image is 28616
bytes and `scripts/hardware_check.sh` allows 28672, so an unrelated library
edit of more than 56 bytes fails CI.

## Cause

The compiler cannot see that `config.title` stays `None`. Lines are those of
`src/chart/pie.rs` at `7e4d971`:

| Lines | What happens |
|---|---|
| 1201, 1216-1222 | `Text::with_alignment(title, ..)` takes a reference into the chart's config and `.draw` hands it to code that is not inlined |
| 1308-1316 | `PieChartBuilder::colors(mut self, ..)` clears and fills `self.style.colors` in place, inside the builder that also holds the title |

In both places the address of something inside the chart or its builder can
reach code that is not inlined, and the optimiser then no longer treats the
title as known.

Both places have to change. Each edit of the patch built on its own:

| Tree | default | shield |
|---|---:|---:|
| unpatched | 28616 | 33448 |
| title copy only | 28648 | 33480 |
| `colors` only | 28444 | 33280 |
| both (the patch) | 22460 | 29152 |

This explanation fits the measurements; the compiler's escape analysis was not
inspected. `Circle::draw` was reported by the study that found the fault and is
not checked by `check.sh`.

## The patch

[`pie-title-size.patch`](pie-title-size.patch) changes no behaviour and no
public signature (`colors(mut self, ..)` to `colors(self, ..)` is the same
type). Apply it from the repository root:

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
directory (the shield image gave 33444 and 33448, and 29148 and 29152).

| Status | Meaning |
|---|---|
| 0 | the unpatched library no longer links the text code |
| 1 | the known fault is there, and the patch still cures it |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 5 | unexpected result: the patch does not apply or does not cure the fault, or a step of the script failed |

Once the patch (or another cure) is in `src/`, the status is 0. A newer
compiler may also give 0 by itself.

## Measured

rustc 1.100.1, `7e4d971`, sizes are text + data of the linked ELF. These are
link-time and QEMU figures; nothing ran on a board.

| Image | unpatched | patched | saved |
|---|---:|---:|---:|
| default | 28616 | 22460 | 6156 |
| shield | 33448 | 29152 | 4296 |

With the patch, the default image has 6212 bytes left below the limit.

Peak stack from `scripts/stack_usage.sh` (QEMU `mps2-an505`, opt-level `s`,
not the firmware's `z` with its inline threshold), in bytes including the
2092-byte series. "With a title" adds `.with_title("Sales")` to the pie
builders in a scratch copy of `tests/stack-usage`; the script then exits 1
because `pie5` no longer matches its untitled reference, with and without the
patch.

| Scenario | no title, unpatched | no title, patched | title, unpatched | title, patched |
|---|---:|---:|---:|---:|
| `pie5` | 3360 | 3336 | 3744 | 3704 |
| `aa_pie_bw`, `aa_donut_bw` | 3800 | 3800 | 3888 | 3888 |
| `aa_pie_565`, `aa_donut_565` | 3856 | 3856 | 3952 | 3952 |

The study expected a titled pie to need about 68 bytes more with the patch (the
copy of the `String<64>`). It did not: `pie5` needs 40 bytes less, the
anti-aliased pies the same. Frame checksums and lit pixel counts are equal with
and without the patch in every row. The board's own build (opt-level `z`) was
not measured for stack.

## Other checks with the patch

All passed on a copy of `7e4d971`: `hardware/qemu-an505/check.sh` (4 of 4 lines
match, the same checksums), `cargo test`, `cargo test --all-features`, `cargo
fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
`cargo +1.88.0 check --all-features`, the `thumbv6m-none-eabi` build with
`no_std,basic-charts`, the default build of `tests/no-alloc-link` for
`thumbv6m-none-eabi`, and `scripts/stack_usage.sh`.
