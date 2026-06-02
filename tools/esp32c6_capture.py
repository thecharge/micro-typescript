#!/usr/bin/env python3
"""Capture the ESP32-C6/C61 UART and decode any panic/crash backtrace.

esp-backtrace prints a panic message + a list of raw `0x42xxxxxx` program
addresses on a crash; the ROM prints `rst:0x..` on reset. This reads the serial
port, echoes everything, and when it sees backtrace addresses it resolves them
to `function (file:line)` with `llvm-addr2line` against the firmware ELF — so a
crash is debuggable instead of a mystery.

Usage:
  tools/esp32c6_capture.py [--port /dev/ttyUSB0] [--seconds N] [--elf PATH]

Trigger the crash (e.g. change a colour on the page) while this runs.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import time

DEFAULT_ELF = (
    "ports/esp32/boards/esp32c6-devkitc/target/"
    "riscv32imac-unknown-none-elf/release/mtsc-board-esp32c6"
)
ADDR_RE = re.compile(rb"0x4[0-9a-fA-F]{7}")


def addr2line_tool() -> str | None:
    for name in ("llvm-addr2line", "riscv64-unknown-elf-addr2line", "addr2line"):
        if shutil.which(name):
            return name
    # the one bundled with the Rust toolchain
    try:
        sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        host = subprocess.check_output(["rustc", "-vV"], text=True)
        host = next(l.split(": ", 1)[1] for l in host.splitlines() if l.startswith("host: "))
        cand = os.path.join(sysroot, "lib", "rustlib", host, "bin", "llvm-addr2line")
        if os.path.exists(cand):
            return cand
    except Exception:
        pass
    return None


def decode(tool: str | None, elf: str, addrs: list[bytes]) -> None:
    if not tool or not os.path.exists(elf):
        print("  (no addr2line / ELF; rebuild the firmware or pass --elf)")
        return
    out = subprocess.run(
        [tool, "-fpie", "-e", elf] + [a.decode() for a in addrs],
        capture_output=True, text=True,
    ).stdout
    print("--- decoded backtrace ---")
    print(out.rstrip())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyUSB0")
    ap.add_argument("--baud", type=int, default=115200)
    ap.add_argument("--seconds", type=float, default=120.0)
    ap.add_argument("--elf", default=DEFAULT_ELF)
    args = ap.parse_args()

    try:
        import serial
    except ImportError:
        sys.exit("pyserial required: pip install pyserial")

    tool = addr2line_tool()
    s = serial.Serial(args.port, args.baud, timeout=0.3)
    print(f"capturing {args.port} for {args.seconds:g}s (trigger the crash now)...")
    buf = bytearray()
    addrs: list[bytes] = []
    end = time.time() + args.seconds
    while time.time() < end:
        chunk = s.read(256)
        if not chunk:
            continue
        sys.stdout.write(chunk.decode("utf-8", "replace"))
        sys.stdout.flush()
        buf += chunk
        for m in ADDR_RE.findall(chunk):
            if m not in addrs:
                addrs.append(m)
        if b"rst:0x" in buf or b"PANIC" in buf or b"panicked" in buf:
            # a reset/panic boundary: decode what we have, then keep going
            if addrs:
                print()
                decode(tool, args.elf, addrs)
                addrs = []
            buf = bytearray()
    s.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
