# Do the guides' code blocks build for a microcontroller?

The Rust blocks of `README.md` are doc tests, and `tests/migration_examples.rs`
compiles copies of those in `docs/MIGRATION.md`. Both run on the host with
`std`, so neither notices a block that cannot work on a microcontroller.

`check.sh` links every Rust block of `README.md`, `docs/DISPLAYS.md`,
`docs/MIGRATION.md` and the crate documentation in `src/lib.rs` for
`thumbv6m-none-eabi`. Each block becomes its own `no_std` crate with a panic
handler and no global allocator. `tests/display_guide.rs` tests what the display
guide draws, but with `std`.

The blocks are linked, not run. Nothing here says whether one fits the RAM of a
given part.

## Run

```sh
rustup target add thumbv6m-none-eabi
bash tests/no-std-run/guide-blocks/check.sh              # this repository
bash tests/no-std-run/guide-blocks/check.sh /some/copy   # another tree
bash tests/no-std-run/guide-blocks/check.sh --patched    # a copy of HEAD with patches/ applied
```

It needs `python3`, and takes about 25 seconds on four cores. The tree is only
read. Builds go to a new directory under `$TMPDIR`, which is removed at the end.
The script stops if a `.cargo/config.toml` above that directory sets linker
arguments, because those would decide the result.

| Exit status | Meaning |
|---|---|
| 0 | every block links |
| 1 | a block does not link, or `blocks.list` and the guides disagree |
| 2 | the check could not run, or a patch does not apply |

**At `efd7eef` the status is 1**, and exactly these six blocks fail. With
`--patched` the status is 0.

| Block | Cause |
|---|---|
| `README.md:121`, `README.md:784` | `println!` needs `std` |
| `docs/MIGRATION.md:311`, `:393`, `:422`, `:470` | rustdoc's hidden `# ` lines are visible in Markdown and do not compile when copied |

## How a block is built

- **As a reader sees it.** In `src/lib.rs`, lines that rustdoc hides are left
  out. In the Markdown files every line counts.
- **Stand-ins.** The block becomes the start of a function that returns a
  `Result` and has a variable `display`, a display that accepts every pixel.
- **Fragments.** The blocks of `docs/DISPLAYS.md` leave out what the text around
  them says is there. `PREAMBLES` in `blocks.py` puts it in front of each block
  of that guide: the imports, a monochrome 128x64 `display`, `data` and `value`.
  The block is then built as a braced expression. Another guide with fragments
  needs an entry of its own there.
- **`blocks.list`** names each block by its heading. It gives the library
  features the block needs and a call to its functions, with a closure as the
  sensor. Without that call an unused generic function is type-checked but not
  linked.
- **A new block** needs no entry. It is tried with every chart feature and no
  call, and is marked `not in blocks.list`. Add an entry if it defines functions
  or needs fewer features.
- **The image must have code.** A block whose linked image has no executable
  segment with bytes in the file counts as failed, `the image has no code`.
  Nothing in it was linked, so a missing allocator would not show either.
- **Left out** are the four `BEFORE` entries, which show removed API. The line
  above such a block must be `Before:`, otherwise the check fails.

Library versions come from the repository's `Cargo.lock`.

To see the check fail, add a block to a copy:

```sh
copy="$(mktemp -d)" && git archive HEAD | tar -x -C "$copy"
printf '\n```rust\nextern crate alloc;\nlet v = alloc::vec![1];\n```\n' >>"$copy/README.md"
bash tests/no-std-run/guide-blocks/check.sh "$copy"
# FAILED    README.md:927  no global memory allocator found but one is required; ...
```

## The patches

The files below are held by other work, so the corrections are kept here, one
patch per file. They are made against `b0995fb`, the one for
`docs/STACK_DATA_PATHS.md` against `efd7eef`, and do not depend on each other:

```sh
git apply tests/no-std-run/guide-blocks/patches/*.patch
```

When a patch has landed, delete it here; `--patched` stops at a patch that does
not apply.

| File | Correction |
|---|---|
| `README.md` | Stand-ins replace `println!`. The feature list has `no_std` active instead of `std`. The installation manifest says that its default features need `std`. The two animation blocks name the `animations` feature. New flash sizes. |
| `docs/MIGRATION.md` | The seven visible `# ` lines are deleted. Do not un-hide them instead: `tests/migration_examples.rs` skips them, so its copies would no longer match. |
| `src/lib.rs` | Names the features `gauge` and `color-support`, and says that 0.4.0 from crates.io also needs `no_std` on bare metal. Drop that note at the next release. |
| `examples/simple_{line,bar,pie}_chart.rs` | Say that they are host programs. |
| `examples/memory_report.rs` | The "1KB budget" becomes 2KB. |
| `docs/STACK_DATA_PATHS.md` | New stack figures. |

### Where the numbers come from

All runs with rustc 1.100.1 and QEMU 8.2.2, the stack figures at `efd7eef` and the
rest at `b0995fb`. Nothing was measured on a board.

| Changed numbers | Command |
|---|---|
| `README.md`, link-time size table: 16008 → 16808 and 27940 → 20208 | `bash scripts/board_sizes.sh` |
| `docs/STACK_DATA_PATHS.md`, "After" and "Check" columns, the scenario count and the sentences that repeat a peak | `bash scripts/stack_usage_data.sh` |
| `examples/memory_report.rs`, budget 1KB → 2KB: the parts add up to 1368 bytes on the host | `cargo run --release --features advanced-charts --example memory_report` |

On `thumbv6m-none-eabi` the same parts add up to 1308 bytes, also more than 1KB.

**Still old after the patches:** in `docs/STACK_DATA_PATHS.md` the static sizes
and the status table. The patched text says so.
