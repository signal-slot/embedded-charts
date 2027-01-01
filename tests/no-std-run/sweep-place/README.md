# Seeded sweep of unusual places

Small displays often show a chart in a part of the screen. This sweep draws
generated charts into viewports that lie over the edge, beside, or far from the
frame, or are only a few pixels wide or high, also through embedded-graphics'
`translated`, `clipped` and `cropped` draw targets. It

1. compares the frames of two emulated processors with those of the host, and
2. tests two properties of the pictures on the host.

No expected value is stored: all programs are built from this tree in the same
run, with the same maths backend and without the library's `std` and `no_std`
features.

```sh
./check.sh                          # all five backends
./check.sh fixed-point libm-math    # only these
./check.sh --self-test              # proves that the check can fail
SWEEP_CASES=400 ./check.sh          # more cases
cargo test                          # the generator of the places
```

| Target | Machine |
|---|---|
| `thumbv6m-none-eabi` | QEMU `mps2-an385`: a Cortex-M3 that runs Cortex-M0 code |
| `riscv32imac-unknown-none-elf` | QEMU riscv32 `virt` with `-bios none` |

An emulator pass is not an on-board result, emulator times are not measurements,
and the images use far more memory than a small processor has.

## Cases

There are 15 families (`FAMILIES` in `src/cases.rs`): the 13 chart types, axes
with a grid (`axes_grid`) and the two legends (`legend`). With 40 cases each that
is 600 per backend and target. The chart and its place come from two xorshift32
generators, seeded from the seed, the family and the case number, so a case stays
the same whatever runs before it, and one chart can be drawn at several places.

The place changes with a period of 8 and the adapter with one of 5, so 40 cases
have each pair once (`src/place.rs`):

| Place | Viewport |
|---|---|
| `Inside` | inside the 128x64 frame |
| `Edge` | over one edge or corner |
| `Outside` | beside the frame, up to 20 pixels away |
| `Far` | 200 to 100,000 pixels away; the adapters that translate bring it back into view |
| `Cover` | larger than the frame on every side |
| `Narrow`, `Low`, `Tiny` | 1 to 20 pixels wide, high, or both |

| Adapter | Draw target |
|---|---|
| `direct` | the frame |
| `translated` | `frame.translated(d)`, `d` up to 300 pixels, more for `Far` |
| `clipped` | `frame.clipped(area)`, `area` meets the viewport |
| `cropped` | `frame.cropped(area)` |
| `clipped+translated` | `frame.clipped(area).translated(d)` |

Offsets at the ends of `i32` are in [`../extreme`](../extreme/).

A line is `<family> <case> <place> <adapter> <result> sum=<FNV-1a of the frame>
lit=<pixels>`. The result is `ok` or the library's error. A pixel counts as lit if
it was drawn at all, also in black. Many cases show nothing, because they are
outside the frame on purpose.

The `floating-point` backend also draws some cases anti-aliased. The library's
`anti-aliasing`, `smooth-curves` and `no_std` features force that backend, so the
other four are built without them.

## Properties

`sweep-place properties` (`src/properties.rs`) draws every case of every family on
the host into a window that reaches 64 pixels around the viewport:

| Name | Property |
|---|---|
| `translated` | the picture through `translated(d)` is the one drawn directly, moved by `d` |
| `moved` | it is also the one drawn directly into the viewport moved by `d` |
| `clipped` | the picture through `clipped(area)` is the full picture inside `area`; nothing outside is touched |

`translated` alone holds for every chart that does not read the bounding box of
its target wrongly. `moved` is the stricter reading: the chart must not depend on
where its viewport is.

The `outside` lines of the check say how many cases of a family draw outside their
own viewport, and the most pixels one of them wrote there. That is a report, not a
failure.

Properties that fail are findings, explained in
[`../findings/sweep-place.md`](../findings/sweep-place.md). Their cases are listed
by name at the top of `check.sh` and printed as `known`; every other failure fails
the check. The names belong to the default seed, so with another `SWEEP_SEED`
every failure counts, and more `SWEEP_CASES` find more cases of the same
findings: both fail until the library is fixed.

### Counts of wrong pixels

Each entry also stores how many pixels of the case are wrong today, so that a
known fault cannot get worse unnoticed:

```text
<finding> <backend or *> <property> <chart type> <case> <wrong pixels>
4 floating-point moved line 8 13
```

The number is the `N pixels` of the `FAILED` line. A `*` entry holds for every
backend; an entry that names a backend goes before it for that one, for a case
where the backends differ. The counts describe faults, not correct pictures:
expected checksums are still computed from the same commit, never stored.

| A listed case | Result | What to do |
|---|---|---|
| has more wrong pixels than stored | failure that names backend, case and both counts | find the cause; do not raise the count to hide it |
| has as many | `known` | nothing |
| has fewer | `known` and a `note` | lower the count |
| passes | `note` | remove the entry |
| has no count, in the list or in the output (another result) | failure | correct the entry or look at the result |

After a library fix, run `./check.sh` for all five backends and follow the notes.
If a `*` entry changes for some backends only, keep it at the largest count and
add an entry with the own count for each backend that has fewer. If it passes with
some backends only, replace it by one entry for each backend that still fails. If
a change makes a count larger on purpose (the case draws more now, so more of its
pixels are wrong), say why in the commit that raises it.

All entries today are finding 4: `floating-point` computes an anti-aliased line in
absolute `f32` screen positions, so far from the origin the coverage of a few edge
pixels is rounded to the neighbouring colour. Which pixels depends on the line
itself, so a fix that draws another line also changes the cases and counts.
Commit `9cf2f314` did that: anti-aliased smoothed lines now follow their curve
instead of the straight lines between the data points. `moved smoothed_line 16`
went from 25 to 27 pixels, `18` began to fail with one, and `2` stopped failing.
The finding has the pixel evidence that this is the same fault and the pictures got
better. Before you raise a count for this reason, show the same: every wrong pixel
is off by one step, and with positions relative to the viewport the case passes.

## check.sh

Exit status: 0 all lines match and only listed cases fail a property, with no more
wrong pixels than stored; 1 a difference, missing case, failed property, count of
wrong pixels that grew or cannot be read, panic, timeout or failed build; 2 wrong
usage or an emulator is missing. It also fails if

- a family is lost, has too few cases or draws almost nothing, even if host and
  target agree, or a backend has fewer than 400 cases in all,
- a property was not tested for a family,
- the library uses another maths backend than the one asked for,
- a build fails: the programs of an earlier build are deleted first.

A first check takes about three minutes on 4 cores, nearly all of it
compiling. The outputs stay in `target/check/<backend>/` (`host.txt`, `arm.txt`,
`riscv.txt`, `properties.txt`).

Requirements: both Rust targets, `qemu-system-arm` and `qemu-system-riscv32`
(tried: 8.2.2).
`qemu-system-riscv32` is taken from `$QEMU_SYSTEM_RISCV32` (or `$QEMU_RISCV32`),
then `PATH`, then a copy unpacked in `$CONNECTED_DEPS_DIR/qemu-riscv32/root`
(without that variable: in `target/`). One counts only if it runs and has the
`virt` machine; a variable that names one that does not is an error.
Ubuntu 26.04 has the program in the package `qemu-system-riscv`, older
releases such as 24.04 in `qemu-system-misc`.
Without root, unpack it there:

```sh
mkdir -p "$CONNECTED_DEPS_DIR/qemu-riscv32"
cd "$CONNECTED_DEPS_DIR/qemu-riscv32"
apt-get download qemu-system-riscv || apt-get download qemu-system-misc
dpkg-deb -x qemu-system-*.deb root
```

`QEMU_TIMEOUT` is the limit in seconds for one run of a program (120; in the
self-test 10 for the image that hangs).

A difference between host and target is a finding: reduce it to the smallest call,
and do not store or tolerate it.
