# chart-bench

The board-independent part of the embedded-charts board measurements. It is a
standalone `no_std` crate (`publish = false`, its own `[workspace]`, not part
of the main package) shared by the FRDM-MCXA153 and M5Stack Core Basic
firmware, and it is also run on the host as the reference.

It provides:

- a line-oriented command protocol (`list`, `std`, `run`, `help`) and the
  result lines it prints (`READY`, `SCENARIO`, `RUN`, `INFO`, `ERR`, `END`);
- the standard scenarios (line, bar, pie) per board `Profile`, drawn with
  embedded-charts;
- a draw-stream checksum (`HashTarget`) over everything a chart sends to a
  `DrawTarget`;
- a 128x64 one-bit `FrameBuffer` (FNV-1a of the frame and lit-pixel count) and
  a `NullTarget` standing in for the Core Basic panel on the host;
- output without `core::fmt`: decimal and hex are written by hand.

A board firmware supplies only the hardware: a draw target, a way to measure
time and stack, and a byte sink.

## What a firmware supplies

| Item | Type | Notes |
| --- | --- | --- |
| Profile | `Profile<C>` | `FRDM_MCXA153` (`BinaryColor`, 128x64) and `M5STACK_CORE_BASIC` (`Rgb565`, 320x240) exist. For another board build a `Profile` value: `board` name, `size`, viewport and colours per chart kind, `bar_width`, and the `standard` set (one line, one bar, one pie scenario). |
| Draw target | `BenchTarget` (a `DrawTarget`) | Colour `C` must implement `ColorCode` (`BinaryColor` and `Rgb565` do) and `From<Rgb565>`. Methods: `prepare(viewport)` (called before each draw, outside timing and checksum), `fnv()` and `lit()` (`Option`; `None` if the target keeps no frame). |
| Probe | `Probe` | `const TIME: TimeUnit` (`Cycles`, `Micros` or `None`), `start()`, `stop() -> u64`, `stack_begin()`, `stack_end() -> Option<u32>`. Order per timed draw: `stack_begin`, `start`, draw, `stop`, `stack_end`. `NoProbe` measures nothing. |
| Sink | `Sink` | `fn write(&mut self, bytes: &[u8])`; must write all bytes (RTT, UART, a buffer). |

### Input loop

`handle_byte` is the whole input loop: feed it every received byte. It pushes
the byte into a `LineBuffer` and, on a complete line, calls `run_command`
(or `write_line_too_long`). A sketch (the board's own `read_byte`, `target`,
`probe` and `sink` are yours):

```rust
use chart_bench::{handle_byte, write_banner, LineBuffer, FRDM_MCXA153};

let mut lines = LineBuffer::new();
write_banner(FRDM_MCXA153.board, &mut sink); // READY board=... backend=...
loop {
    let byte = read_byte();
    handle_byte(&mut lines, byte, &FRDM_MCXA153, &mut target, &mut probe, &mut sink);
}
```

`handle_byte(buf, byte, profile, target, probe, sink)` and
`run_command(line, profile, target, probe, sink)` are generic over
`C: ColorCode + From<Rgb565> + 'static`, `D: BenchTarget<Color = C>`,
`P: Probe`, `S: Sink + ?Sized`. `run_command` takes one line without the LF and
is what a host test calls directly. `LineBuffer::push(byte)` returns
`Push::Pending`, `Push::Line(&[u8])` or `Push::TooLong`.

## Command grammar

Input is ASCII lines of at most `MAX_LINE` (80) bytes ending in LF. CR is
ignored. Tokens are separated by spaces. An empty line produces no output
(not even `END`).

| Command | Meaning |
| --- | --- |
| `list` | one `SCENARIO` line per standard scenario |
| `std [reps=<n>]` | one `RUN` line per standard scenario |
| `run kind=<line\|bar\|pie> [n=<count>] [radius=<r>] [reps=<n>]` | one `RUN` line; omitted `n` and `radius` default to the profile's standard scenario of that kind |
| `help` | `INFO` lines |

`list` and `help` take no arguments. Numbers are decimal digits only, at most
9 digits. Limits: `reps` 1..=`MAX_REPS` (1000, default 1); `n` 1..=`MAX_SERIES`
(256) for line and bar, 1..=`MAX_SLICES` (16) for pie; `radius` (pie only)
1..=half the smaller side of the profile's pie viewport. For line and bar,
`radius` may be omitted or `0`, otherwise it is an error, so the parameters of
a `RUN` line can be sent back. `kind` is required for `run` and `reps` is
the only parameter `std` accepts.

Errors, each printed as `ERR <reason>` followed by `END`: `unknown command`,
`unexpected argument`, `bad parameter` (token without `=`), `unknown parameter`,
`duplicate parameter`, `bad number`, `unknown kind`, `missing kind`,
`reps out of range`, `n out of range`, `radius out of range`,
`radius only for pie`, and `line too long`.

## Output lines

Every non-empty command ends with the line `END`; a firmware's host side
collects lines until it. All lines end in LF. After a boot, `write_banner`
writes:

```text
READY board=<board> backend=<BACKEND>
```

`BACKEND` is the crate's `&str` constant naming the math backend.

`list`:

```text
SCENARIO name=<name> kind=<k> n=<n> radius=<r>
```

`name` is `line<n>`, `bar<n>` or `pie<n>r<radius>`.

`std` and `run` print the `RUN` line, with every field always present:

```text
RUN board=<b> name=<name> kind=<k> n=<n> radius=<r> reps=<reps> ok=<0|1> cycles=<u64|-> us=<u64|-> stack=<u32|-> draw=<8 hex> fnv=<8 hex|-> lit=<u32|->
```

- `ok=0` if any draw reported an error.
- `cycles` or `us` is the mean over `reps` timed draws, according to
  `Probe::TIME` (`Cycles`: `us=-`; `Micros`: `cycles=-`; `None`: both `-`).
- `stack` is the largest `stack_end()` over the repetitions, `-` if any was
  `None`.
- `draw` is the draw-stream checksum below, of one extra untimed draw after
  the timed ones. Hex is 8 lowercase digits.
- `fnv` and `lit` come from `BenchTarget::fnv()` and `lit()`, `-` for `None`.

`help` prints `INFO` lines; it lists the commands and the limits. A rejected
command prints `ERR <reason>` and `END` only.

## Draw checksum

`HashTarget::new(&mut inner)` wraps a `DrawTarget`. Every call is forwarded to
the same method of the inner target and hashed in order. There is no clipping
and no expansion of fills into pixels: the call is hashed as the chart made
it, whatever the inner target does with it. So two targets give the same
checksum only if the chart makes the same calls.

Hash function: FNV-1a, 32 bits (offset basis `0x811C9DC5`, prime
`0x01000193`, per byte `h = (h ^ b) * prime`, wrapping). Integers are
little endian. Records:

| Call | Record |
| --- | --- |
| `draw_iter` | per pixel: `b'P'`, x `i32`, y `i32`, colour `u32` |
| `fill_contiguous` | `b'C'`, area top-left x `i32`, y `i32`, width `u32`, height `u32`, then each colour `u32` in iteration order |
| `fill_solid` | `b'S'`, area as above, colour `u32` |
| `clear` | `b'K'`, colour `u32` |

The colour is `ColorCode::code`: `BinaryColor` 0 or 1; `Rgb565` its 16-bit
RGB565 value, zero-extended. Pixels and colours are hashed as the inner target
consumes the iterator, so the inner target must consume all of it (`FrameBuffer`,
`NullTarget` and the embedded-graphics defaults do). Another colour type needs a
`ColorCode` impl.

The separate `fnv` field is different: `FrameBuffer::fnv` is FNV-1a over the
1024 frame bytes, pixel `i = y * 128 + x` being bit `i % 8` of byte `i / 8`;
`lit` counts the set bits. The `FrameBuffer` ignores pixels outside 128x64.

## Math backend

The math backend of embedded-charts is a build-time choice made with this
crate's features; it cannot be changed at run time. Features: `floating-point`
(default), `libm-math`, `fixed-point`, `cordic-math`, `integer-math`. The
library's precedence applies when several are on: floating-point > libm-math >
fixed-point > cordic-math > integer-math. `BACKEND` reports the winner (or
`none`), and the `READY` banner prints it. `floating-point` also enables the
library's `no_std` feature; the other backends build the library with std, so
they are for host runs only.

## Tests

```sh
cargo test --manifest-path hardware/chart-bench/Cargo.toml
cargo build --manifest-path hardware/chart-bench/Cargo.toml --target thumbv6m-none-eabi
```

The first runs the unit tests and `tests/protocol.rs` on the host; the second
checks that the crate builds for bare metal (needs the target, `rustup target
add thumbv6m-none-eabi`). Build output goes to `hardware/chart-bench/target/`.
