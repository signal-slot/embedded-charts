# chart-bench

`chart-bench` is the board-independent part of the embedded-charts board
measurements. It is a `no_std` library crate (`publish = false`, with its own
`[workspace]`, so it is neither part of the published `embedded-charts` package
nor of any workspace). The FRDM-MCXA153 and M5Stack Core Basic measurement
firmware use it, and a host test can use it as the reference.

The crate contains:

- the **command protocol**: it collects input bytes into lines and parses them
  (`LineBuffer`, `parse`, `Command`);
- the **scenarios**: a line, bar or pie chart with a given point, bar or slice
  count and pie radius, with fixed data (`Scenario`, `Kind`, `draw_scenario`,
  `draw_line`, `draw_bar`, `draw_pie`);
- the **board profiles**: viewports, colours and the standard set of each board
  (`Profile`, `FRDM_MCXA153`, `M5STACK_CORE_BASIC`);
- the **runner**: it runs a command, times it through a board-supplied probe,
  and writes the `RUN`/`END`/`ERR` lines without `core::fmt` (`handle_byte`,
  `run_command`, `write_banner`, `write_line_too_long`, `Probe`, `TimeUnit`,
  `NoProbe`, `Sink`);
- the **draw-stream checksum**: an FNV-1a 32 over every call a chart makes on
  its draw target (`HashTarget`, `Fnv1a`, `ColorCode`);
- **two draw targets**: a 128x64 one-bit frame buffer (`FrameBuffer`, `FB_WIDTH`,
  `FB_HEIGHT`) and a 320x240 Rgb565 target that discards everything
  (`NullTarget`). Both implement `BenchTarget`.

The host reference runs the same code with `NoProbe`. A board run is then
checked by comparing its lines with the host's: `draw=`, and `fnv=`/`lit=`
where the target keeps a frame. The `reference` example prints those lines
for a board, and `hardware/run.sh check <board> <log>` compares a board log
with them:

```sh
cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference -- <frdm-mcxa153|m5stack-core-basic>
```

The `draw=` of this crate is not the `fnv=` that `hardware/camera-check/render`
prints in its `REF` lines; that is a separate hash of drawn pixels and is not
comparable with a board value. Run `cargo doc --manifest-path
hardware/chart-bench/Cargo.toml --open` for the item-level documentation.

## What a firmware supplies

The whole input loop is one call per received byte:

```rust
pub fn handle_byte<C, D, P, S>(
    buf: &mut LineBuffer,
    byte: u8,
    profile: &Profile<C>,
    target: &mut D,
    probe: &mut P,
    sink: &mut S,
) where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
    P: Probe,
    S: Sink + ?Sized;
```

`handle_byte` passes the byte to `LineBuffer::push`. When a line is complete it
calls `run_command` with that line. For a line that was too long it calls
`write_line_too_long`. A firmware that already has whole lines (without the LF)
can call `run_command(line, profile, target, probe, sink)` directly, with the
same bounds.

The firmware supplies these four things:

1. **A `Profile<C>`.** Use `FRDM_MCXA153` (`Profile<BinaryColor>`) or
   `M5STACK_CORE_BASIC` (`Profile<Rgb565>`), or build your own. A profile holds
   `board` (the name printed in `RUN board=`), `size`, a viewport per chart kind
   (`line_viewport`, `bar_viewport`, `pie_viewport`), `line_color`, `bar_width`
   (used as `BarWidth::Fixed`), `bar_colors`, `pie_colors`, and `standard`, which
   is three `Scenario`s. The standard set should have one scenario per kind,
   because `Profile::standard_for` takes the defaults of `run kind=<k>` from
   it. If a kind is missing, the default is `n=1` and, for pie, `radius=1`.
   `Profile::max_radius` is half the smaller side of the pie viewport.
2. **A draw target implementing `BenchTarget`**, which is
   `DrawTarget<Color = C>` plus:
   - `prepare(&mut self, viewport: Rectangle)`: called before every draw,
     outside the timing and outside the checksum. A frame buffer clears itself
     here; a panel may clear `viewport` or do nothing.
   - `fnv(&self) -> Option<u32>` and `lit(&self) -> Option<u32>`: the FNV-1a of
     the frame and the number of set pixels after the last draw, or `None` if
     the target keeps no frame. They are printed as `fnv=` and `lit=` (`-` for
     `None`).

   `FrameBuffer` returns `Some` for both, and `NullTarget` returns `None` for
   both.
   The colour type must implement `ColorCode` and `From<Rgb565>`. The crate
   implements `ColorCode` for `BinaryColor` and `Rgb565` only.
   The runner wraps the target in a `HashTarget` itself for the checksummed
   draw, so the firmware does not wrap it.
3. **A `Probe`** for time and stack. It has an associated constant
   `const TIME: TimeUnit` and four methods, which the runner calls around each
   timed draw in the order `stack_begin`, `start`, (draw), `stop`, `stack_end`:
   - `start(&mut self)` and `stop(&mut self) -> u64`. `stop` returns the time
     since `start` in the unit `TIME`: `TimeUnit::Cycles` is printed as
     `cycles=<n> us=-`, `TimeUnit::Micros` as `cycles=- us=<n>`, and
     `TimeUnit::None` as `cycles=- us=-`.
   - `stack_begin(&mut self)`, for example to paint the free stack, and
     `stack_end(&mut self) -> Option<u32>`, which returns the stack bytes used
     since `stack_begin`, or `None` if stack is not measured.

   `NoProbe` measures nothing (`TIME = TimeUnit::None`, `stack_end` returns
   `None`). The host reference uses it.
4. **A `Sink`**, where the output bytes go (RTT, a UART, a host buffer). It has
   one method, `fn write(&mut self, bytes: &[u8])`, which writes all of
   `bytes`. Write errors cannot be reported back to the runner.

At boot, the firmware writes the banner with `write_banner(board, sink)`.

### Sketch

The sketch below uses the real API. `read_byte`, `cycle_counter` and
`send_to_host` are placeholders for board code:

```rust
use chart_bench::{
    handle_byte, write_banner, FrameBuffer, LineBuffer, Probe, Sink, TimeUnit, FRDM_MCXA153,
};

struct Out;

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        send_to_host(bytes); // RTT up channel, UART, ...
    }
}

struct Cycles {
    t0: u32,
}

impl Probe for Cycles {
    const TIME: TimeUnit = TimeUnit::Cycles;
    fn start(&mut self) {
        self.t0 = cycle_counter();
    }
    fn stop(&mut self) -> u64 {
        u64::from(cycle_counter().wrapping_sub(self.t0))
    }
    fn stack_begin(&mut self) {}
    fn stack_end(&mut self) -> Option<u32> {
        None // prints stack=-
    }
}

fn main_loop() -> ! {
    let profile = &FRDM_MCXA153;
    let mut fb = FrameBuffer::new();
    let mut probe = Cycles { t0: 0 };
    let mut out = Out;
    let mut buf = LineBuffer::new();
    write_banner(profile.board, &mut out);
    loop {
        if let Some(byte) = read_byte() {
            handle_byte(&mut buf, byte, profile, &mut fb, &mut probe, &mut out);
        }
    }
}
```

For a panel without a frame, implement `BenchTarget` on the display type (or on
a wrapper around it):

```rust
use chart_bench::BenchTarget;
use embedded_graphics::{pixelcolor::{Rgb565, RgbColor}, prelude::*, primitives::Rectangle};

impl BenchTarget for Panel {
    fn prepare(&mut self, viewport: Rectangle) {
        let _ = self.fill_solid(&viewport, Rgb565::BLACK); // not timed, not hashed
    }
    fn fnv(&self) -> Option<u32> { None } // fnv=-
    fn lit(&self) -> Option<u32> { None } // lit=-
}
```

## Input

Input is ASCII lines, defined in `src/protocol.rs`:

- LF ends a line. CR is dropped wherever it appears.
- A line can be at most `MAX_LINE` (80) bytes, not counting the LF and any CR.
  If a line is longer, `LineBuffer` drops all of it, `push` returns
  `Push::TooLong` at its LF, and the answer is `ERR line too long` followed by
  `END`.
- Tokens are separated by one or more spaces (only the byte `b' '`). Commands
  and keys are lowercase and matched exactly.
- An empty line, or a line of only spaces, produces no output and no `END`.
- Numbers are 1 to 9 ASCII decimal digits, with no sign.

Commands:

| Command | Output |
|---|---|
| `list` | one `SCENARIO name=<name> kind=<k> n=<n> radius=<r>` line per standard scenario |
| `std [reps=<n>]` | one `RUN` line per standard scenario, in the profile's order (line, bar, pie in both built-in profiles) |
| `run kind=<line\|bar\|pie> [n=<count>] [radius=<r>] [reps=<n>]` | one `RUN` line |
| `help` | `INFO <text>` lines (commands, limits, defaults) |

The parameters follow these rules:

- `list` and `help` take no arguments.
- `std` takes only `reps`.
- Parameters are `key=value` and can be given in any order. Each key can
  appear at most once.
- `reps` must be in `1..=MAX_REPS` (1000) and defaults to 1.
- `kind` is required for `run`. Omitted `n` and `radius` default to that
  kind's standard scenario in the profile.
- `n` must be in `1..=MAX_SERIES` (256) for line and bar, and in
  `1..=MAX_SLICES` (16) for pie.
- For pie, `radius` must be in `1..=profile.max_radius()`. For line and bar,
  `radius` may be omitted or `0`, and is printed as `radius=0`. This lets a
  `RUN` line's parameters be sent back as a command.

Scenario names are `line<n>`, `bar<n>` and `pie<n>r<radius>`. The built-in
standard sets are:

| Profile | line | bar | pie |
|---|---|---|---|
| `FRDM_MCXA153` (`frdm-mcxa153`) | `line32` | `bar6` | `pie5r28` |
| `M5STACK_CORE_BASIC` (`m5stack-core-basic`) | `line48` | `bar6` | `pie5r50` |

The scenario data is fixed:

- line: point `i` is `(i, ((i*7) % 23) + 0.5*i)`;
- bar: bar `i` is `(i, [30,50,20,60,40,55][i % 6])`;
- pie: slice `i` is `(i + 1, [30,25,20,15,10][i % 5])`.

Each draw function builds the data series and the chart and then draws it, so
the timed part includes building them.

## Output

Output is defined in `src/run.rs`, `src/out.rs` and `src/scenario.rs`. Every
line ends with LF. Integers are written in decimal, and checksums as 8
lowercase hex digits. Both are formatted by hand, without `core::fmt`.

- Banner, from `write_banner`: `READY board=<board> backend=<BACKEND>`.
- Error: `ERR <reason>`, then `END`. The reasons are `unknown command`,
  `unexpected argument`, `bad parameter` (a token without `=`),
  `unknown parameter`, `duplicate parameter`, `bad number`, `unknown kind`,
  `missing kind`, `n out of range`, `radius out of range`,
  `radius only for pie`, `reps out of range` and `line too long`.
- Every other non-empty command ends with the line `END`.
- `RUN` line, with every field always present and in this order:

```text
RUN board=<b> name=<name> kind=<k> n=<n> radius=<r> reps=<reps> ok=<0|1> cycles=<u64|-> us=<u64|-> stack=<u32|-> draw=<8 hex> fnv=<8 hex|-> lit=<u32|->
```

`run_command` produces each `RUN` line like this:

1. It does `reps` timed draws. Each one is `target.prepare(viewport)`, then
   `stack_begin`, `start`, `draw_scenario`, `stop`, `stack_end`.
2. `cycles` or `us` is the sum of the `stop` values (wrapping) divided by
   `reps`, using integer division.
3. `stack` is the largest `stack_end` value over the reps. It is `-` if any rep
   returned `None`.
4. Then it does one more draw, untimed: `prepare`, then `draw_scenario` through
   a `HashTarget` wrapped around the target. `draw` is that wrapper's
   checksum. `fnv` and `lit` are read from the target after this draw.
5. `ok=1` only if every draw, timed and untimed, built its chart and drew
   without error.

For example, the host reference produces this with `FRDM_MCXA153`,
`FrameBuffer` and `NoProbe`:

```text
RUN board=frdm-mcxa153 name=line32 kind=line n=32 radius=0 reps=1 ok=1 cycles=- us=- stack=- draw=<8 hex> fnv=<8 hex> lit=<n>
END
```

## Draw checksum (`draw=`)

The draw checksum is defined in `src/hash.rs`. `HashTarget<'a, T>` wraps a
`&mut T` where `T: DrawTarget` and `T::Color: ColorCode`. It forwards every
`DrawTarget` call to the same method of the inner target and hashes the calls
in the order they arrive.

- **No clipping.** Every pixel the chart sends is hashed, including pixels
  outside the target's bounding box. The pixels are forwarded unchanged, and
  clipping is left to the inner target.
- **No fill expansion.** `fill_contiguous`, `fill_solid` and `clear` are each
  hashed as one record of their own. They are not turned into pixels. They are
  then forwarded to the inner target's same method, and the inner target may
  draw them however it likes.
- **Record layout.** All integers are little endian. Positions and the
  rectangle's top-left are `i32`, sizes are `u32`, and colours are `u32`.

| Call | Bytes hashed |
|---|---|
| `draw_iter` | per pixel: `b'P'`, x, y, colour |
| `fill_contiguous(area, colors)` | `b'C'`, area x, y, width, height, then each colour in iteration order |
| `fill_solid(area, color)` | `b'S'`, area x, y, width, height, colour |
| `clear(color)` | `b'K'`, colour |

- **Colour code** (`ColorCode::code`): the colour's raw storage zero-extended
  to `u32`. For `BinaryColor` it is 0 or 1. For `Rgb565` it is the 16-bit
  RGB565 value, for example `RED` = `0xF800`.
- **Hash function** (`Fnv1a`): FNV-1a, 32 bits, offset basis `0x811C9DC5`
  (`Fnv1a::BASIS`), prime `0x01000193` (`Fnv1a::PRIME`). Each byte is folded in
  as `h = (h ^ byte) * prime` (wrapping). The hash starts fresh for each `RUN`
  line.
- Pixels and colours are hashed as the inner target consumes them. The inner
  target must therefore consume the whole iterator. `FrameBuffer`,
  `NullTarget` and the embedded-graphics default methods all do.

Because the checksum covers the calls the chart makes, and not what the inner
target does with them, it depends only on the profile, the scenario and the
math backend. The board's target does not change it. The host reference
renders with the same profile (into `FrameBuffer` for `FRDM_MCXA153`, or
`NullTarget` for `M5STACK_CORE_BASIC`) and must print the same `draw=` as the
board. `prepare` is called on the target directly, so it is never hashed.

### Frame checksum (`fnv=`, `lit=`) of `FrameBuffer`

`FrameBuffer` is 128x64 pixels (`FB_WIDTH` x `FB_HEIGHT`), one bit per pixel,
row-major, in the layout an SSD1306 driver keeps. Pixel `i = y * 128 + x` is
bit `i % 8` of byte `i / 8`. Pixels outside the frame are ignored. `prepare`
clears the frame. `fnv` is `Fnv1a` over the 1024 frame bytes in order, and
`lit` is the number of set bits.

## Math backend: a build-time choice

The math backend of embedded-charts is chosen with this crate's features. It
cannot be chosen by a command.

| Feature | Enables in embedded-charts |
|---|---|
| `floating-point` (default) | `floating-point`, `no_std` |
| `libm-math` | `libm-math` |
| `fixed-point` | `fixed-point` |
| `cordic-math` | `cordic-math` |
| `integer-math` | `integer-math` |

The constant `BACKEND` names the backend that was built, and the banner
prints it. If several features are enabled, the library's precedence decides:
floating-point > libm-math > fixed-point > cordic-math > integer-math. With
none enabled, `BACKEND` is `"none"` and the library falls back to plain `f32`.
To use a backend other than floating-point, disable the default features, for
example `--no-default-features --features fixed-point`. Different backends can
give different `draw=` values, so compare a board run only with a host run
that used the same backend.

## Tests and builds

Run the host tests (unit tests, plus the files in `tests/`; among them
`tests/protocol.rs` for the protocol, the `RUN`/`END` lines and the checksums,
and `tests/line_format.rs` for the exact grammar of every line it prints):

```sh
cargo test --manifest-path hardware/chart-bench/Cargo.toml
```

Run a bare-metal build to check that the crate stays `no_std` (a Cortex-M0+
target, with the default floating-point backend):

```sh
rustup target add thumbv6m-none-eabi
cargo build --manifest-path hardware/chart-bench/Cargo.toml --target thumbv6m-none-eabi
```

Add `--no-default-features --features <backend>` to build with another
backend; the crate builds for bare metal with every one. The two firmwares
build with `libm-math` and `cordic-math` after editing their `Cargo.toml` (see
[../README.md](../README.md#math-backend)), but do not compile with
`fixed-point` or `integer-math`.
