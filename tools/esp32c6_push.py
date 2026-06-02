#!/usr/bin/env python3
"""Upload a TypeScript file to the ESP32-C6/C61 firmware over the UART and run it.

The board has no USB mass-storage drive (the C6/C61 has no USB-OTG), so the
edit-and-run workflow is: send the source over the UART console terminated by
Ctrl-D (0x04); the firmware recompiles it on-chip and runs it. This streams the
file, then prints whatever the board emits (the `---- running ----` banner,
`console.log` output, and the `=> result`).

Usage: esp32c6_push.py [--port /dev/ttyUSB0] [--seconds 4] FILE.ts
"""
import argparse
import sys
import time

try:
    import serial
except ImportError:
    sys.exit("pyserial is required: pip install pyserial")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("file", help="TypeScript source to upload")
    ap.add_argument("--port", default="/dev/ttyUSB0")
    ap.add_argument("--baud", type=int, default=115200)
    ap.add_argument("--seconds", type=float, default=4.0, help="how long to read output")
    args = ap.parse_args()

    with open(args.file, "rb") as f:
        src = f.read()

    s = serial.Serial(args.port, args.baud, timeout=0.5)
    time.sleep(0.2)
    s.reset_input_buffer()
    s.write(src)
    s.write(b"\x04")  # Ctrl-D: end of source -> compile + run
    s.flush()

    end = time.time() + args.seconds
    out = bytearray()
    while time.time() < end:
        chunk = s.read(256)
        if chunk:
            out += chunk
    s.close()
    sys.stdout.write(out.decode("utf-8", "replace"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
