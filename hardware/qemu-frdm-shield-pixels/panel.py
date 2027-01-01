"""Decodes the register trace of the FRDM shield driver (trace.bin, written by
rtt-target/src/recorder.rs) into what an ST7789V panel shows, and compares it
with the host pictures. Started by check.sh:

    python3 -I panel.py TRACE PICTURES

PICTURES is the directory with boot.png, line.png, bar.png and pie.png of
camera-ref --screen frdm-mcxa153. Exit status: 0 no differing pixel, 1 a
difference, a fault of the driver, or a file that cannot be read.
"""

import os
import random
import struct
import sys
import zlib

WIDTH, HEIGHT = 320, 240  # the panel as it is looked at, landscape
COLUMNS, ROWS = 240, 320  # the panel's display memory

# Number of the mark (see COMMANDS in rtt-target/src/lib.rs) at which a picture
# is complete. Marks 1, 3 and 5 come after a `scn`, which draws nothing.
PICTURES = {0: "boot", 2: "line", 4: "bar", 6: "pie"}
MARKS = 7

# Notes of the recorder, and its FAULT codes.
MARK, FAULT, END = 0xFFFFFF00, 0xFFFFFF04, 0xFFFFFF08
FAULTS = {
    1: "a byte was written to a full transmit FIFO",
    2: "chip select or D/CX changed while a byte was still being sent",
}

GPIO2, GPIO3, LPSPI1 = 0x40104000, 0x40105000, 0x4009D000
PSOR, PCOR, PDDR = 0x44, 0x48, 0x54
CR, CFGR1, CCR, TCR, TDR = (LPSPI1 + o for o in (0x10, 0x24, 0x40, 0x60, 0x64))
CS, DC = 1 << 6, 1 << 1  # GPIO2, GPIO3

# The ST7789V commands the driver uses, with their number of parameters.
SWRESET, SLPOUT, NORON, INVOFF, INVON, DISPON = 0x01, 0x11, 0x13, 0x20, 0x21, 0x29
CASET, RASET, RAMWR, MADCTL, COLMOD = 0x2A, 0x2B, 0x2C, 0x36, 0x3A
PARAMETERS = {
    SWRESET: 0, SLPOUT: 0, NORON: 0, INVOFF: 0, INVON: 0, DISPON: 0,
    CASET: 4, RASET: 4, MADCTL: 1, COLMOD: 1,
    # Porch, gate, power and gamma: counted, but their values are not checked.
    0xB2: 5, 0xB7: 1, 0xBB: 1, 0xC0: 1, 0xC2: 1, 0xC3: 1, 0xC4: 1, 0xC6: 1,
    0xD0: 2, 0xE0: 14, 0xE1: 14,
}  # fmt: skip
MY, MX, MV, BGR = 0x80, 0x40, 0x20, 0x08


class Bad(Exception):
    """A fault of the driver, or a trace or picture that cannot be used."""


class Panel:
    """Display memory and settings, driven by bytes with D/CX."""

    def __init__(self):
        noise = random.Random(7789)
        # Bit 16 marks noise: it never equals a colour.
        self.memory = [
            0x10000 | noise.getrandbits(16) for _ in range(COLUMNS * ROWS)
        ]
        self.black_at_start = None
        self.reset()

    def reset(self):
        self.madctl, self.colmod = 0x00, 0x66
        self.inverted = self.awake = self.on = False
        self.x, self.y = (0, COLUMNS - 1), (0, ROWS - 1)
        self.command, self.data = None, []
        self.target = None  # memory indices of the window, while RAMWR runs

    def start_command(self, command):
        self.end_command()
        if command != RAMWR and command not in PARAMETERS:
            raise Bad(f"unknown panel command {command:02x}")
        self.command, self.data = command, []
        if command == RAMWR:
            if self.colmod & 0x07 != 5:
                raise Bad(f"pixels sent with COLMOD {self.colmod:02x}, not 16 bits per pixel")
            self.target = self.window()

    def parameter(self, byte):
        if self.command is None:
            raise Bad(f"data byte {byte:02x} without a command")
        self.data.append(byte)
        if self.command == RAMWR:
            if len(self.data) == 2:
                index = next(self.target, None)
                if index is None:
                    raise Bad(f"more pixels than the window x {self.x}, y {self.y} holds")
                self.memory[index] = self.data[0] << 8 | self.data[1]
                self.data = []
        elif len(self.data) > PARAMETERS[self.command]:
            raise Bad(f"too many parameters for panel command {self.command:02x}")

    def end_command(self):
        """The next command, or chip select high, ends a command."""
        command, data = self.command, self.data
        self.command, self.data, self.target = None, [], None
        if command is None:
            return
        if command == RAMWR:
            if data:
                raise Bad("half a pixel at the end of a memory write")
            return
        if len(data) != PARAMETERS[command]:
            raise Bad(f"{len(data)} parameters for panel command {command:02x}")
        if command == SWRESET:
            self.reset()
        elif command == SLPOUT:
            self.awake = True
        elif command in (INVOFF, INVON):
            self.inverted = command == INVON
        elif command == DISPON:
            self.on = True
            self.black_at_start = self.memory.count(0)
        elif command == MADCTL:
            self.madctl = data[0]
        elif command == COLMOD:
            self.colmod = data[0]
        elif command in (CASET, RASET):
            first, last = data[0] << 8 | data[1], data[2] << 8 | data[3]
            if command == CASET:
                self.x = (first, last)
            else:
                self.y = (first, last)

    def window(self):
        """Memory indices in the order in which RAMWR fills them."""
        swapped = self.madctl & MV
        width, height = (ROWS, COLUMNS) if swapped else (COLUMNS, ROWS)
        if not (self.x[0] <= self.x[1] < width and self.y[0] <= self.y[1] < height):
            raise Bad(f"window x {self.x}, y {self.y} is outside the {width}x{height} panel")
        return self.indices(swapped)

    def indices(self, swapped):
        for y in range(self.y[0], self.y[1] + 1):
            for x in range(self.x[0], self.x[1] + 1):
                column, row = (y, x) if swapped else (x, y)
                if self.madctl & MX:
                    column = COLUMNS - 1 - column
                if self.madctl & MY:
                    row = ROWS - 1 - row
                yield row * COLUMNS + column

    def picture(self):
        """What a viewer sees, as RGB565. The shield is held so that MADCTL A0,
        the landscape setting of Waveshare's demo, is upright."""
        if not (self.awake and self.on):
            raise Bad("the display is not switched on")
        seen = []
        for y in range(HEIGHT):
            for x in range(WIDTH):
                pixel = self.memory[(ROWS - 1 - x) * COLUMNS + y]
                if pixel < 0x10000:
                    if self.inverted:
                        pixel ^= 0xFFFF
                    if self.madctl & BGR:
                        pixel = pixel >> 11 | pixel & 0x07E0 | (pixel & 0x1F) << 11
                seen.append(pixel)
        return seen


def pictures(trace):
    """Yields (name, picture) and, at the end, checks the start-up."""
    if len(trace) % 8:
        raise Bad("the trace is cut")
    panel = Panel()
    marks = 0
    # Lines as the panel sees them; None until the driver has set them.
    select = data = None
    outputs = {GPIO2: 0, GPIO3: 0}
    enabled = master = False
    frame = None
    ended = False
    for address, value in struct.iter_unpack("<II", trace):
        if address == TDR:
            if select is not False:
                raise Bad("a byte was sent with chip select high")
            if data is None or not (outputs[GPIO2] & CS and outputs[GPIO3] & DC):
                raise Bad("a byte was sent before chip select and D/CX were set up as outputs")
            if not (enabled and master and frame == 7):
                raise Bad("a byte was sent while LPSPI1 was not an enabled master with 8-bit frames, MSB first")
            if value > 0xFF:
                raise Bad(f"{value:#x} written to the 8-bit transmit register")
            if data:
                panel.parameter(value)
            else:
                panel.start_command(value)
        elif address in (GPIO2 + PSOR, GPIO2 + PCOR):
            if value & CS:
                select = address == GPIO2 + PSOR
                if select:
                    panel.end_command()
        elif address in (GPIO3 + PSOR, GPIO3 + PCOR):
            if value & DC:
                data = address == GPIO3 + PSOR
        elif address in (GPIO2 + PDDR, GPIO3 + PDDR):
            outputs[address - PDDR] = value
        elif address == CR:
            enabled = value & 1 != 0
        elif address == CFGR1:
            master = value & 1 != 0
        elif address == TCR:
            # FRAMESZ (bits 11:0) and LSBF (bit 23).
            frame = value & 0x800FFF
        elif address == MARK:
            if value != marks:
                raise Bad("the trace is damaged: a mark is missing")
            if marks in PICTURES:
                yield PICTURES[marks], panel.picture()
            marks += 1
        elif address == FAULT:
            raise Bad(FAULTS.get(value, f"unknown fault {value}"))
        elif address == END:
            ended = True
        elif address & ~0xFFF in (GPIO2, GPIO3, LPSPI1) and address != CCR:
            raise Bad(f"write to {address:#010x}, a register that panel.py does not model")
    if not ended or marks != MARKS:
        raise Bad(f"the trace is cut: {marks} of {MARKS} marks")
    rest = COLUMNS * ROWS - panel.black_at_start
    if rest:
        raise Bad(f"{rest} pixels were not black when the display was switched on")


def read_png(path):
    """The pixels of an 8-bit RGB PNG of the panel's size, as RGB565."""
    with open(path, "rb") as file:
        png = file.read()
    if png[:8] != b"\x89PNG\r\n\x1a\n":
        raise Bad(f"{path} is not a PNG")
    at, packed, header = 8, b"", None
    while at < len(png):
        size, kind = struct.unpack_from(">I4s", png, at)
        body = png[at + 8 : at + 8 + size]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            packed += body
        at += size + 12
    if header != (WIDTH, HEIGHT, 8, 2, 0, 0, 0):
        raise Bad(f"{path} is not a {WIDTH}x{HEIGHT} 8-bit RGB picture: {header}")
    raw = zlib.decompress(packed)
    stride = WIDTH * 3
    if len(raw) != (stride + 1) * HEIGHT:
        raise Bad(f"{path} is damaged")
    pixels, above = [], bytearray(stride)
    for y in range(HEIGHT):
        start = y * (stride + 1)
        method, line = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride) if method else ():
            a = line[i - 3] if i >= 3 else 0
            b = above[i]
            c = above[i - 3] if i >= 3 else 0
            if method == 1:
                guess = a
            elif method == 2:
                guess = b
            elif method == 3:
                guess = (a + b) // 2
            elif method == 4:
                p = a + b - c
                guess = min((a, b, c), key=lambda v: abs(p - v))
            else:
                raise Bad(f"{path}: unknown filter {method}")
            line[i] = (line[i] + guess) & 0xFF
        for i in range(0, stride, 3):
            r, g, b = line[i : i + 3]
            pixels.append(r >> 3 << 11 | g >> 2 << 5 | b >> 3)
        above = line
    return pixels


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: panel.py TRACE PICTURES")
    trace_path, directory = sys.argv[1:]
    differs = False
    try:
        with open(trace_path, "rb") as file:
            trace = file.read()
        for name, seen in pictures(trace):
            wanted = read_png(os.path.join(directory, f"{name}.png"))
            wrong = [i for i in range(WIDTH * HEIGHT) if seen[i] != wanted[i]]
            print(f"{name}: {len(wrong)} differing pixels of {WIDTH * HEIGHT}", flush=True)
            if wrong:
                differs = True
                xs, ys = [i % WIDTH for i in wrong], [i // WIDTH for i in wrong]
                i = wrong[0]
                got = "noise (never written)" if seen[i] > 0xFFFF else f"{seen[i]:04x}"
                print(
                    f"  in x {min(xs)}..{max(xs)}, y {min(ys)}..{max(ys)}; first at "
                    f"({xs[0]}, {ys[0]}): panel {got}, host {wanted[i]:04x}"
                )
    except (Bad, OSError, zlib.error, struct.error) as error:
        print(f"FAULT {error}")
        sys.exit(1)
    sys.exit(1 if differs else 0)


if __name__ == "__main__":
    main()
