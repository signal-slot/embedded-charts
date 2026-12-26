# Patches for the board session's scripts and guides

One flash of the two boards will be judged with `hardware/run.sh check` and
`hardware/measure-tables.sh`. Rehearsals without a board found that both accept
some damaged logs, and that the guides have wrong or missing steps. Other plans
hold these files, so the fixes are kept here as patches for their owners.

**Nothing here was verified on hardware.** The logs are invented or come from the
host reference, and the run-mode tests use fake tools. No board was used.

Made for `main` at `b0995fb` (2026-12-26).

## Apply and check

From the repository root, in the order of the numbers:

```sh
git apply hardware/session-patches/0*.patch
hardware/session-patches/check-patches.sh [commit]      # default: HEAD
```

`check-patches.sh` changes nothing in the working tree. It applies the patches
to a copy of the commit under `$TMPDIR` and runs the three self-tests there. It
also checks that each new case fails without its script patch, that a good log
of each board passes both scripts, and that shellcheck is silent. It takes about
two minutes, because the mock test waits for timeouts. A patch that has landed
is a `note`. Delete this directory when all have landed.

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

Draft commit subjects:

- A: `fix: run.sh check fails on a log of a failed or cut-off run`
- B: `fix: measure-tables.sh exits 1 on a refused rerun, a stray fault or another board`
- C: `docs: send std in the MEASURING.md blocks and read the panel label by eye`
- D: `docs: correct the commands, checksum and image sizes in the board guides`
- E: `docs: correct the pie checksum in the render README`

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

- a rerun that is refused while an older block of the same configuration is
  used; a later valid rerun clears it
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
- `render/README.md`: pie is `fnv=5aa5e979 fb=0a974213 lit=1522`.

## No patch needed

`run.sh` kept only the FRDM's last `READY` line, without the backend. `6809361`
has fixed that: both lines are printed, and `run_sh_mock.sh` tests it.

## Conflicts with results in review

On 2026-12-26 a trial merge with these branches showed conflicts:

| Branch `connected/...` | Conflicts with | What to do |
|---|---|---|
| `01a2b04b-0893-75e4-a9b4-796f764a296c` | 03, 04 | Its `121d749` has the same fix for a refused rerun (`passed_over`). Keep the branch's version and add the rest of 03 |
| `01a2b00d-99ea-7724-9453-bc52c7410422` | 02 | Both add cases; keep both |
| `01a2adea-1cfa-7384-80ae-b27563c9dcff` | 07 | It writes the sizes of `51a4044` into the same section, which are old again. Prefer 07 there |
| `01a2ae24-f37f-7041-85d9-99921e1e0a59` | 07 | The same section |
