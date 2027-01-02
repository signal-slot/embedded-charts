# Patches for the board session's scripts and guides

One flash of the two boards will be judged with `hardware/run.sh check` and
`hardware/measure-tables.sh`. Rehearsals without a board found that both accept
some damaged logs, and that the guides have wrong or missing steps. Other plans
hold these files, so the fixes were kept here as patches for their owners.
Most have landed since; see "Status".

**Nothing here was verified on hardware.** The logs are invented or come from the
host reference, and the run-mode tests use fake tools. No board was used.

## Status

Checked on 2027-01-02.

| Patch | State | Landing commit |
|---|---|---|
| 01 | landed | `012cf66` `fix: run.sh check fails on a log of a failed or cut-off run` (PR #4776) |
| 02 | landed | `012cf66` |
| 03 | landed | `aab6143` `fix: measure-tables.sh exits 1 on a fault outside a block or another board` (PR #4770) |
| 04 | landed | `aab6143` |
| 05 | carried over by hand | `docs: the board guides describe the corrected run.sh and measure-tables.sh`, which added this table |
| 06 | carried over by hand | the same commit |
| 07 | landed in other words | `51a5c18` `docs: correct the shield bridges, FRDM pins, set-up order and sizes` (after `37d059d`) |
| 08 | landed | `51a5c18` |
| 09 | **open, in part** | - |
| 10 | landed | `5f65f1e` `fix: run.sh flashes the new image, always detaches and reports bad answers` (PR #4776) |
| 11 | landed | `5f65f1e` |
| 12 | landed | `6376d83` `fix: measure-tables.sh exits 1 on mixed maths backends and impossible times` (PR #4770) |
| 13 | landed | `6376d83` |

- **Open: 09, the comment in `frdm-mcxa153/.cargo/config.toml` only.** It still
  says that the inline flag shrinks the image from about 32 KiB to about 27 KiB.
  The other parts of 09 add sizes of `bcdae5d` to `README.md` and `SHIELD.md`;
  newer figures are there now (`db256b6`, `51a5c18`), so do not apply them.
- 07: `SHIELD.md` prints the command in place of the size table, with newer
  figures than the patch.
- 01, 02 and 10 landed with small differences: `run.sh check` adds
  `, <n> errors` to its summary line only when there are errors, and
  `run-selftest.sh` has one more case for that line.
- 05, 06: text that `main` had already replaced with newer text was left out,
  such as the image sizes.
- Later commits changed the scripts further: `c635e25` (PR #4776) and `0c0c069`
  (`run.sh`, the messages of `probe-rs`), `f9b89a33` (`measure-tables.sh`, the
  same messages) and `afc33d3` (`run.sh`, a panic before the first command). No
  patch here holds them.

`check-patches.sh`, run on the commit that added this table, **exits 1**
(`FAIL`):

- `does not apply` for 01, 02, 03, 04, 05, 06, 07, 09, 10 and 12. For all but
  09 this is expected: the landed or current text differs from the patch.
- `already in this commit` for 08, 11 and 13.
- Two more `FAIL`, for the new cases of patches 02 and 04: their lists are
  empty, because the patches do not apply and so add none.
- The good logs, the three self-tests and shellcheck pass.

## Apply and check

The patches were made to be applied in the order of their numbers. At this
commit that fails, see "Status"; do not apply them all.

```sh
hardware/session-patches/check-patches.sh [commit]      # default: HEAD
```

`check-patches.sh` changes nothing in the working tree. It applies the patches
to a copy of the commit under `$TMPDIR` and runs the three self-tests there. It
also checks that each new case fails without its script patch (those of 11 and 13
with 01 to 04 in place, but without 10 and 12), that a good log
of each board passes both scripts, and that shellcheck is silent. It takes two
to three minutes, because the mock test waits for timeouts. The mock test builds
chart-bench in a target directory of its own, and the script checks that it did.
A patch that has landed unchanged
is a `note`. It exits 0 if all is well, 1 if a check failed and 2 if it could
not run (no such commit, or the host reference does not build). Delete this
directory when the open part of 09 has landed or been dropped.

## The patches

| Patch | File in `hardware/` | Needs | Commit |
|---|---|---|---|
| 01 | `run.sh` | - | A |
| 02 | `run-selftest.sh` | 01 | A |
| 03 | `measure-tables.sh` | - | B |
| 04 | `measure-tables-selftest.sh` | 03 | B |
| 05 | `MEASURING.md` | 01, 03 | C |
| 06 | `README.md` | 01 | D |
| 07 | `frdm-mcxa153/SHIELD.md` | - | D |
| 08 | `camera-check/render/README.md` | - | E |
| 09 | `README.md`, `frdm-mcxa153/SHIELD.md`, `frdm-mcxa153/.cargo/config.toml` | 06, 07 | F |
| 10 | `run.sh` | 01 | G |
| 11 | `run-selftest.sh` | 02, 10 | G |
| 12 | `measure-tables.sh` | 03 | H |
| 13 | `measure-tables-selftest.sh` | 04, 12 | H |

Draft commit subjects:

- A: `fix: run.sh check fails on a log of a failed or cut-off run`
- B: `fix: measure-tables.sh exits 1 on a fault outside a block or another board`
- C: `docs: send std in the MEASURING.md blocks and read the panel label by eye`
- D: `docs: correct the commands, checksum and image sizes in the board guides`
- E: `docs: correct the pie checksum in the render README`
- F: `docs: add the image sizes of bcdae5d to the board guides`
- G: `fix: run.sh flashes the new image, always detaches and reports bad answers`
- H: `fix: measure-tables.sh exits 1 on mixed maths backends and impossible times`

A script patch and its self-test patch belong in one commit. 10 and 11 land after
or with A, 12 and 13 after or with B.

### 01, 02: `run.sh check`

Exit 1, with an `ERROR` line, for each of these. Before, all of them gave exit 0
if the `RUN board=` lines matched:

- a `PANIC` or `HARDFAULT` line, also behind a timestamp, which `clean()` dropped
- `ERR draw failed`, or any `ERR` line between a `RUN` line and its `END`
- `RUN` lines without their `END`, at the end of the log or earlier

A failed run counts even if it was repeated later in the same log: after a reset,
start a new log. Patch 05 says so.

**Which `ERR` lines mean a failed run.** Only `ERR draw failed` (MCXA153) and
`ERR draw failed i=<k>` (Core Basic) are printed after a run has started. All
other reasons in `chart-bench/src/protocol.rs`, `frdm-mcxa153/src/main.rs` and
`m5stack-core-basic/src/` (`unknown command`, `bad count`, `line too long`,
`uart rx error` and so on) answer a line that was rejected before anything ran.
They cannot spoil a result: a missing standard run is reported as `MISSING`, and
each `RUN scn=` line names its own switches. They print
`WARN refused command: ...` and leave the exit status alone.

A `READY board=` line whose `backend=` differs from the reference's also gives
only a `WARN`. A reference file without a `READY` line gives none.

Not detected: a lone `run kind=...` whose `END` is missing, directly followed by
a `run kind=...` of another name. It looks like the start of `std`.

Patch 02 also adds the missing `END n=1` to an invented log of an old case.

### 03, 04: `measure-tables.sh`

Exit 1, where it was 0, for:

- a `PANIC` or `HARDFAULT` line outside a block, because the log does not say
  which run it ended
- blocks that follow the `READY` line of another board (they are refused), and a
  `READY` line of a board that has no `RUN scn=` line in the logs

One log may still hold both boards. The column "Camera label confirmed" becomes
"Label read on the panel" (see patch 05).

### 05: `MEASURING.md`

- `std` is an early line of both command blocks, so that `check` has something to
  compare. The guide says that `measure-tables.sh` does not compare with the host.
- The person reads the panel label. `CAMERA.md` says the camera cannot.
- After a `PANIC` or `HARDFAULT`: keep the log, start a new one.
- The old image size is replaced by the command that prints it.

### 06, 07, 08: the other guides

- `README.md`: `bar6` has `draw=b94cbaa5`; the 1.88.0 build needs
  `rustup target add`; another maths backend needs a build without `--locked`;
  commands say that they start in the repository root. The size table stays as a
  record of commit `ef98978`, and the command for today's size comes first.
- `SHIELD.md`: the size table is replaced by the command that prints the sizes.
  This includes the figures of `95f90c8` that `37d059d7` put there (default
  28660, shield 33500); 09 adds the later ones of `bcdae5d`.
- `render/README.md`: pie is `fnv=5aa5e979 fb=0a974213 lit=1522`.

## 09: image sizes of `bcdae5d`

Apply after 06 and 07, whose text it extends. Dated figures of older commits
stay; those of `bcdae5d` are added beside them. **None of these numbers was
measured on a board.** They are link-time sizes of host builds of 2026-12-27
(rustc 1.100.1 and 1.88.0; esp rustc 1.100.0-nightly `860c29730`, espflash
4.7.0). The build directory can move them by a few bytes. All figures in the
table below were built again at `252c986` with the same toolchains, and are the
same there.

| Number | Command, from the repository root |
|---|---|
| default 23780, shield 30464, difference 6684, bss 2256 | `hardware/frdm-mcxa153/shield-image-check.sh` |
| 1.88.0: 44056, bss 2256 | `cd hardware/frdm-mcxa153 && cargo +1.88.0 build --release --locked`, then `llvm-size` on the ELF |
| without the inline flag: 43704 | `cd hardware/frdm-mcxa153 && RUSTFLAGS= cargo build --release --locked`, then `llvm-size` |
| ESP32 app image 157360 | in `hardware/m5stack-core-basic`, after `. ~/export-esp.sh`: `cargo build --release --locked && espflash save-image --chip esp32 target/xtensa-esp32-none-elf/release/m5stack-core-basic-demo app.bin && wc -c app.bin` |
| ESP32 text 110533, data 1524, bss 195340 | `xtensa-esp32-elf-size <ELF>` |
| ESP32 `.stack` 194460, `.bss` 880 | `llvm-size -A <ELF>` |

The other numbers in the text follow from these: 28672 - 23780 = 4892,
30464 - 28672 = 1792, 157360 - 144080 = 13280, 44056 / 1024 = 43.0 and
6684 / 1024 = 6.5. A build of `ef98978` the same way gave its recorded app
image of 144080 bytes.

The patch does not repeat what 05 to 07 already correct: the `bar6` checksum and
the "about 24 KiB" of `README.md`, and the sizes in `MEASURING.md`, which 05
replaces with the command.

## 10 to 13: more faults in the two scripts

Found by a study of 2026-12-28 with invented logs and fake tools.

### 10, 11: `run.sh`

Run mode:

- It flashes the image it just built. With `CARGO_TARGET_DIR` or cargo's
  configuration set, it flashed an old one in the crate directory.
- Ctrl-C during the attach or the cleanup no longer leaves the board attached or
  probe-rs running. A failed detach prints `NOT detached` with the commands.
- A restart of the firmware between two commands ends the session with exit 2.
  Before, it went on with the default switches.
- An `END n=` line that arrives in two pieces is no longer cut.
- A failed draw or a wrong number of runs prints `BAD:`, and the exit status is 1
  at the end. A refused command prints a warning.

`check`:

- Exit 1 for a time that is not from 1 to 4294967295, a `READY` or `RUN` line of
  another board, a cut reference and a board log given as the reference.
- `WARN`, with the exit status left alone, for several boots or no `READY` line.

**A log of another maths backend stays a `WARN` with exit 0.** All five backends
give the same three checksums on the FRDM, so that `WARN` is the only sign. Read
it.

### 12, 13: `measure-tables.sh`

- Exit 1 for one board's `READY` lines with different maths backends (their times
  were mixed silently), a second log without a `RUN scn=` line, and a time that
  is not from 1 to 4294967295. The report names the backend.
- `WARNING`, with the exit status left alone, for a time under half or over twice
  the median (a lost digit), and a chart block with fewer than 4 kept runs.

### What cannot be judged without a board

Both would change the serial protocol, so they are needs, not patches:

- a flash that was wrongly skipped: needs a build id in the `READY` line
- a lost digit in a single time: needs a checksum per line

### Together with `28e7a8f`

`28e7a8f` ends the session inside `run_mode`, to look for a fault behind the last
`END`. Patch 10 ignores Ctrl-C from there on: otherwise Ctrl-C at that moment
leaves probe-rs running. The case "Ctrl-C during the cleanup" of patch 11 fails
without that line.

## No patch needed

`run.sh` kept only the FRDM's last `READY` line, without the backend. `6809361`
has fixed that: both lines are printed, and `run_sh_mock.sh` tests it.
