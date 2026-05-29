#!/usr/bin/env python3
"""Host tool for the MTSC-1 Pico (USB MSC drive + CDC serial console).

The board presents a FAT drive (MTSCPY) with MAIN.TS. Editing+saving MAIN.TS
makes the board recompile and run it on-chip and print to the CDC serial port.

Modes:
  devrun.py --watch [--seconds N]            read the serial console
  devrun.py --push FILE [--drive MOUNT]      write FILE to <drive>/MAIN.TS (triggers a run)
  devrun.py --run FILE [--drive MOUNT]       push FILE then watch the serial output
  devrun.py --reboot                         reboot the board into BOOTSEL (Ctrl-B)
"""
import argparse
import os
import select
import subprocess
import sys
import time

CTRL_BOOT = b"\x02"


def raw_mode(port: str) -> None:
    subprocess.run(["stty", "-F", port, "115200", "raw", "-echo", "clocal"], check=False)


def watch(port: str, seconds: float) -> int:
    raw_mode(port)
    fd = os.open(port, os.O_RDONLY | os.O_NONBLOCK)
    end = time.time() + seconds
    try:
        while time.time() < end:
            r, _, _ = select.select([fd], [], [], 0.3)
            if r:
                try:
                    d = os.read(fd, 256)
                except BlockingIOError:
                    d = b""
                if d:
                    sys.stdout.write(d.decode("utf-8", "replace"))
                    sys.stdout.flush()
    finally:
        os.close(fd)
    return 0


def push(path: str, drive: str) -> int:
    dst = os.path.join(drive, "MAIN.TS")
    data = open(path, "rb").read()
    with open(dst, "wb") as f:
        f.write(data)
        f.flush()
        os.fsync(f.fileno())
    subprocess.run(["sync"], check=False)
    print(f"pushed {path} -> {dst} ({len(data)} bytes)")
    return 0


def reboot(port: str) -> int:
    raw_mode(port)
    with open(port, "wb", buffering=0) as f:
        f.write(CTRL_BOOT)
        f.flush()
    print("sent reboot-to-BOOTSEL")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--drive", default=f"/media/{os.environ.get('USER','user')}/MTSCPY")
    ap.add_argument("--watch", action="store_true")
    ap.add_argument("--push")
    ap.add_argument("--run")
    ap.add_argument("--reboot", action="store_true")
    ap.add_argument("--seconds", type=float, default=6.0)
    a = ap.parse_args()
    if a.reboot:
        return reboot(a.port)
    if a.push:
        return push(a.push, a.drive)
    if a.run:
        # Attach the serial reader FIRST, then push while reading, so the
        # board's one-shot run output isn't missed.
        raw_mode(a.port)
        fd = os.open(a.port, os.O_RDONLY | os.O_NONBLOCK)
        end = time.time() + a.seconds
        pushed = False
        try:
            while time.time() < end:
                if not pushed and time.time() > end - a.seconds + 0.8:
                    push(a.run, a.drive)
                    pushed = True
                r, _, _ = select.select([fd], [], [], 0.3)
                if r:
                    try:
                        d = os.read(fd, 256)
                    except BlockingIOError:
                        d = b""
                    if d:
                        sys.stdout.write(d.decode("utf-8", "replace"))
                        sys.stdout.flush()
        finally:
            os.close(fd)
        return 0
    if a.watch:
        return watch(a.port, a.seconds)
    ap.error("choose --watch / --push / --run / --reboot")


if __name__ == "__main__":
    raise SystemExit(main())
