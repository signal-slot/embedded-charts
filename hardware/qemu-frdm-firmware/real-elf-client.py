#!/usr/bin/env python3
"""Runs a FRDM-MCXA153 firmware ELF on an emulated Cortex-M33 and talks to it
over RTT, as a debug probe does: through QEMU's gdb stub it reads the up buffer
and writes the down buffer. The image is not changed.

    python3 -I real-elf-client.py <elf> [<command>...]

Prints what the firmware writes up to READY, then for each command a line
"# cmd: <command>" and the answer up to its END line, and at last
"# commands done".

A pass is not an on-board result: the emulated machine (mps2-an505, FPU and DSP
off) has 32 KiB of RAM instead of 24, writable flash and no cycle counter. The
cycle counts in the output are not measurements.

Environment: QEMU=<program> replaces qemu-system-arm, QEMU_TIMEOUT=<seconds>
is the longest wait for READY or for one answer (default 20).

Exit status: 0 every command was answered; 1 the firmware did not start or
answer, or QEMU failed; 2 QEMU is missing, Python is too old, or wrong usage.
Standard library only (Python 3.7 or newer).
"""
import ctypes
import os
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time

RAM = 0x20000000
RAM_SIZE = 0x6000  # the MCXA153's 24 KiB, where the RTT control block must be
RTT_ID = b"SEGGER RTT\0\0\0\0\0\0"
READY = b"READY frdm-mcxa153\n"
# How long the CPU runs between two stops. Much shorter slices can keep it from
# leaving the reset address; a slice without output makes the next one longer.
SLICE = 0.05
LONGEST_SLICE = 0.5


class Failure(Exception):
    pass


def die(status, message):
    sys.stderr.write("real-elf-client.py: %s\n" % message)
    sys.exit(status)


class Stub:
    """The part of the gdb remote protocol that is needed here."""

    def __init__(self, sock):
        self.sock = sock
        self.pending = b""

    def byte(self):
        if not self.pending:
            self.pending = self.sock.recv(4096)
            if not self.pending:
                raise Failure("QEMU closed the gdb connection")
        first, self.pending = self.pending[:1], self.pending[1:]
        return first

    def send(self, packet):
        self.sock.sendall(b"$" + packet + b"#%02x" % (sum(packet) & 255))

    def receive(self):
        while self.byte() != b"$":
            pass
        data = bytearray()
        while True:
            char = self.byte()
            if char == b"#":
                break
            data += char
        self.byte()
        self.byte()
        self.sock.sendall(b"+")
        return bytes(data)

    def command(self, packet):
        self.send(packet)
        return self.receive()

    def read(self, address, length):
        data = bytearray()
        for start in range(address, address + length, 1024):
            size = min(1024, address + length - start)
            reply = self.command(b"m%x,%x" % (start, size))
            if len(reply) != 2 * size:
                raise Failure("cannot read %d bytes at 0x%x: %r" % (size, start, reply))
            data += bytes.fromhex(reply.decode())
        return bytes(data)

    def write(self, address, data):
        if not data:
            return
        packet = b"M%x,%x:%s" % (address, len(data), data.hex().encode())
        if self.command(packet) != b"OK":
            raise Failure("cannot write %d bytes at 0x%x" % (len(data), address))

    def register(self, number):
        reply = self.command(b"p%x" % number)
        if len(reply) != 8:
            raise Failure("cannot read register %d: %r" % (number, reply))
        return struct.unpack("<I", bytes.fromhex(reply.decode()))[0]

    def monitor(self, text):
        self.send(b"qRcmd," + text.encode().hex().encode())
        while True:
            reply = self.receive()
            if reply == b"OK":
                return
            if not reply.startswith(b"O"):
                raise Failure("QEMU monitor command '%s' failed: %r" % (text, reply))


class Firmware:
    """The firmware's RTT channel 0 in both directions."""

    def __init__(self, stub, timeout):
        self.stub = stub
        self.timeout = timeout
        self.block = None  # address of the RTT control block
        self.output = bytearray()

    def buffer(self, offset):
        """Address, size, write and read offset of the buffer at `offset`."""
        fields = struct.unpack("<6I", self.stub.read(self.block + offset, 24))
        _, address, size, write, read, _ = fields
        if not (0 < size <= RAM_SIZE and RAM <= address <= RAM + RAM_SIZE - size
                and write < size and read < size):
            raise Failure("damaged RTT control block at 0x%x" % self.block)
        return address, size, write, read

    def step(self, seconds):
        """Lets the CPU run, stops it and drains the up buffer."""
        self.stub.send(b"c")
        time.sleep(seconds)
        self.stub.sock.sendall(b"\x03")
        reply = self.stub.receive()
        if not reply.startswith(b"T02"):
            raise Failure("the CPU stopped by itself: %r" % reply)
        if self.block is None:
            found = self.stub.read(RAM, RAM_SIZE).find(RTT_ID)
            if found < 0:
                return
            self.block = RAM + found
        address, size, write, read = self.buffer(24)
        if write == read:
            return
        data = self.stub.read(address, size)
        if write > read:
            self.output += data[read:write]
        else:
            self.output += data[read:] + data[:write]
        self.stub.write(self.block + 40, struct.pack("<I", write))

    def until(self, done, what):
        """Runs until done(output); returns the output and forgets it."""
        end = time.monotonic() + self.timeout
        seconds = SLICE
        while True:
            before = len(self.output)
            self.step(seconds)
            failed = b"PANIC" in self.output or b"HARDFAULT" in self.output
            if not failed and done(self.output):
                break
            if failed or time.monotonic() > end:
                raise Failure("%s (pc=0x%08x sp=0x%08x lr=0x%08x, %s)" % (
                    "PANIC or HARDFAULT before " + what if failed
                    else "no %s within %g s" % (what, self.timeout),
                    self.stub.register(15), self.stub.register(13),
                    self.stub.register(14),
                    "no RTT control block" if self.block is None else "RTT found"))
            if len(self.output) == before:
                seconds = min(seconds * 1.5, LONGEST_SLICE)
            else:
                seconds = SLICE
        output = bytes(self.output)
        del self.output[:]
        return output

    def send(self, line):
        address, size, write, read = self.buffer(48)
        data = line.encode() + b"\n"
        if len(data) > (read - write - 1) % size:
            raise Failure("the down buffer has no room for '%s'" % line)
        first = size - write
        self.stub.write(address + write, data[:first])
        self.stub.write(address, data[first:])
        self.stub.write(self.block + 60, struct.pack("<I", (write + len(data)) % size))


def emit(data):
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()


def session(stub, commands, timeout):
    stub.command(b"qSupported")
    # QEMU 8.2.2 starts this machine at PC 0: the vector table is not yet in
    # memory when the CPU first resets. A second reset loads it.
    stub.monitor("system_reset")
    vector = struct.unpack("<I", stub.read(4, 4))[0]
    end = time.monotonic() + timeout
    while True:  # the reset runs in QEMU's main loop
        time.sleep(0.1)
        pc = stub.register(15)
        if pc | 1 == vector | 1 and pc != 0:
            break
        if time.monotonic() > end:
            raise Failure("after system_reset PC is 0x%08x, not the reset vector "
                          "0x%08x" % (pc, vector))

    firmware = Firmware(stub, timeout)
    try:
        emit(firmware.until(lambda out: READY in out, "READY"))
        for command in commands:
            emit(b"# cmd: " + command.encode() + b"\n")
            firmware.send(command)
            emit(firmware.until(
                lambda out: out.endswith(b"\n")
                and out.splitlines()[-1].startswith(b"END"),
                "END of '%s'" % command))
    except Failure:
        emit(bytes(firmware.output))
        raise
    emit(b"# commands done\n")


def die_with_parent():
    """Linux: QEMU is killed even if this script is killed with SIGKILL."""
    try:
        ctypes.CDLL(None).prctl(1, signal.SIGKILL)  # PR_SET_PDEATHSIG
    except (OSError, AttributeError):
        pass


def interrupted(number, _frame):
    sys.exit(128 + number)


def main():
    if sys.version_info < (3, 7):
        die(2, "Python 3.7 or newer is needed")
    if len(sys.argv) < 2:
        die(2, "usage: real-elf-client.py <elf> [<command>...]")
    elf, commands = sys.argv[1], sys.argv[2:]
    qemu = os.environ.get("QEMU") or "qemu-system-arm"
    try:
        timeout = float(os.environ.get("QEMU_TIMEOUT") or 20)
    except ValueError:
        die(2, "QEMU_TIMEOUT is not a number")
    try:
        with open(elf, "rb") as image:
            # QEMU would load any other file as a raw binary.
            if image.read(4) != b"\x7fELF":
                die(1, "%s is not an ELF file" % elf)
    except OSError as error:
        die(1, "cannot read %s: %s" % (elf, error.strerror))

    for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(number, interrupted)

    # QEMU gets a socket that already listens on a free port, so no other run
    # can take the port and this one cannot connect to another run's QEMU.
    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    port = listener.getsockname()[1]
    fd = listener.fileno()
    errors = tempfile.TemporaryFile()
    process = None
    sock = None
    status = 0
    try:
        try:
            process = subprocess.Popen(
                [qemu, "-machine", "mps2-an505", "-cpu", "cortex-m33",
                 "-global", "iotkit.CPU0_FPU=off", "-global", "iotkit.CPU0_DSP=off",
                 "-display", "none", "-serial", "null", "-monitor", "none",
                 "-kernel", elf, "-S",
                 "-chardev", "socket,id=gdb0,fd=%d,server=on,wait=off,nodelay=on" % fd,
                 "-gdb", "chardev:gdb0"],
                stdin=subprocess.DEVNULL, stdout=errors, stderr=errors,
                pass_fds=(fd,), preexec_fn=die_with_parent)
        except FileNotFoundError:
            die(2, "%s not found" % qemu)
        sock = socket.create_connection(("127.0.0.1", port), timeout)
        # The packets are small: do not wait to collect them.
        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        # Only QEMU holds the listener now: if it exits, the connection closes.
        listener.close()
        session(Stub(sock), commands, timeout)
    except (Failure, OSError) as error:
        sys.stderr.write("real-elf-client.py: %s\n" % error)
        status = 1
    finally:
        for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(number, signal.SIG_IGN)
        if process is not None:
            process.kill()
            process.wait()
        if sock is not None:
            sock.close()
        listener.close()
    if status:
        errors.seek(0)
        said = errors.read().decode("utf-8", "replace").strip()
        if said:
            sys.stderr.write("QEMU said:\n%s\n" % said[-2000:])
    sys.exit(status)


if __name__ == "__main__":
    main()
