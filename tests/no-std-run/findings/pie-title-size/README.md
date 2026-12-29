# Finding: an untitled pie links the text code for a title nobody sets

**State:** present on main (`ad2adba`). The patch here is not applied: `src/`
is held by results in review.

## The fault

A program that builds a pie with `PieChart::builder()`, sets no title and draws
it with `chart.config()` still links the text code of `embedded-graphics` and
its font `FONT_6X10`. In the small image of [`image/`](image/) that is about
3.6 KB of flash for code that never runs (13280 bytes, 9640 with the patch).

The default image of `hardware/frdm-mcxa153` showed this first: it paid about
6 KB (28660 bytes, 22432 with the patch, at `303e15c`). **That figure applied
before `f06b3fe`.** Since then `chart-bench` passes a constant config without a
title, so the default board image no longer links the text code. The library
did not change.

## Cause

The compiler cannot see that `config.title` stays `None`. Lines are those of
`src/chart/pie.rs` at `ad2adba`:

| Lines | What happens |
|---|---|
| 1265, 1285-1293 | `Text::with_alignment(title, ..)` takes a reference into the chart's config and `.draw` hands it to code that is not inlined |
| 1381-1389 | `PieChartBuilder::colors(mut self, ..)` clears and fills `self.style.colors` in place, inside the builder that also holds the title |

In both places the address of something inside the chart or its builder can
reach code that is not inlined, and the optimiser then no longer treats the
title as known.

Both places have to change. The image with each edit of the patch on its own
(rustc 1.100.1, `ad2adba`, text + data):

| Tree | image | text code linked |
|---|---:|---|
| unpatched | 13280 | yes |
| title copy only | 13256 | yes |
| `colors` only | 13076 | yes |
| both (the patch) | 9640 | no |

This explanation fits the measurements; the compiler's escape analysis was not
inspected. `Circle::draw` was reported by the study that found the fault and is
not checked by `check.sh`.

## The patch

[`pie-title-size.patch`](pie-title-size.patch) changes no behaviour and no
public signature (`colors(mut self, ..)` to `colors(self, ..)` is the same
type). The choice of a black or white title (`af7b459`) stays as it is.
Apply it from the repository root:

```sh
git apply tests/no-std-run/findings/pie-title-size/pie-title-size.patch
```

It needs no changelog line for behaviour; whether a smaller image deserves one
is for whoever applies it.

## Running the check

```sh
./check.sh                          # this tree
./check.sh /path/to/other/checkout  # another library tree, same image and patch
```

`TMPDIR` must be set. It needs `git`, the Rust target
`thumbv8m.main-none-eabi`, and a `size` and an `nm` that read ARM ELF files
(GNU binutils or `rustup component add llvm-tools`). The tree is only read:
everything is built from copies under `$TMPDIR`. The script stores no sizes,
because they move by a few bytes with the build directory.

[`image/`](image/) alone decides the exit status. It has the release profile
and the library features of `hardware/frdm-mcxa153`, draws one untitled pie
into a display of its own and is only linked, never run. It does not use
`chart-bench` or the board crate. It is built without the
`-C llvm-args=-inline-threshold=75` of the board crate's `.cargo/config.toml`,
which a user of the library does not have unless they set it. A second build
with `--features title` must link the text code, so that a change of symbol
names cannot make the fault look cured. The script also prints the sizes of the
default and shield images of the board, for information: they can neither fail
the check nor pass it.

| Status | Meaning |
|---|---|
| 0 | the unpatched library no longer links the text code |
| 1 | the known fault is there, and the patch still cures it |
| 2 | wrong usage, or a tool is missing |
| 3 | build error of the small image |
| 5 | unexpected result: the patch does not apply or does not cure the fault, the image with a title shows no text code, or a step of the script failed |

Once the patch (or another cure) is in `src/`, the status is 0. A newer
compiler may also give 0 by itself.

## Measured

rustc 1.100.1, `ad2adba` (which contains `f06b3fe`), sizes are text + data of
the linked ELF as `check.sh` prints them. These are link-time figures; nothing
ran on a board or in an emulator.

| Image | unpatched | patched | saved | text code |
|---|---:|---:|---:|---|
| `image/` | 13280 | 9640 | 3640 | linked, gone with the patch |
| FRDM default | 23784 | 22400 | 1384 | in neither |
| FRDM shield | 30460 | 29080 | 1380 | in both: the shield code draws text of its own |

The patch therefore still saves about 1.4 KB in each board image, although the
default one no longer has the text code to lose. Where those bytes come from was
not looked into.

The same image with one build setting changed (by hand, same commit and
compiler):

| Setting | unpatched | patched | text code |
|---|---:|---:|---|
| `-inline-threshold=75`, as the board crate | 12576 | 9396 | gone with the patch |
| `opt-level = "s"` | 13436 | 9376 | gone with the patch |
| `opt-level = 3` | 17580 | 11624 | gone with the patch |
| `lto = false` | 16520 | 16412 | **linked with and without the patch** |

So the patch does not help a build without LTO; why was not looked into.

## Stack and other checks, not repeated

The following was measured at `303e15c`, before `f06b3fe`, and was not measured
again.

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

All passed on a copy of `303e15c` with the patch: `hardware/qemu-an505/check.sh` (4 of 4 lines
match, the same checksums), `cargo test`, `cargo test --all-features`, `cargo
fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
`cargo +1.88.0 check --all-features`, the `thumbv6m-none-eabi` build with
`no_std,basic-charts`, the default build of `tests/no-alloc-link` for
`thumbv6m-none-eabi`, and `scripts/stack_usage.sh`.
