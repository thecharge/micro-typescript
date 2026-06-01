#!/usr/bin/env python3
"""Build a small, mountable FAT12 image containing MAIN.TS + README.TXT.

The image is embedded in the RP2040 firmware and presented over USB-MSC so the
host can mount it as a drive named MTSCPY and edit MAIN.TS. The device parses
the same fixed FAT12 layout to read the file back (see fat12.rs).

Geometry (64 KiB, 512-byte sectors):
  sector 0      : boot sector (BPB)
  sector 1      : FAT #1   (1 sector)
  sector 2      : FAT #2   (1 sector)
  sector 3      : root directory (16 entries)
  sectors 4..   : data area, cluster 2 = sector 4
"""
import struct
import sys

SECTOR = 512
TOTAL_SECTORS = 128            # 64 KiB
RESERVED = 1
NUM_FATS = 2
SEC_PER_FAT = 1
ROOT_ENTRIES = 16
ROOT_SECTORS = (ROOT_ENTRIES * 32 + SECTOR - 1) // SECTOR  # = 1
DATA_START = RESERVED + NUM_FATS * SEC_PER_FAT + ROOT_SECTORS  # sector 4
LABEL = b"MTSCPY-PICO"        # 11 bytes (FAT volume label max)

import os

_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def _read(rel: str) -> bytes:
    with open(os.path.join(_ROOT, rel), "rb") as f:
        return f.read()


MAIN_TS = _read("examples/main.ts")
PWMLED_TS = _read("examples/pwmled.ts")

README = b"""MTSC-1 Pico - edit TypeScript, drive the LED.

This drive holds two TypeScript files:
  PWMLED.TS  a class (PwmLed) over the built-in analogWrite(pin, duty)
  MAIN.TS    the index: imports PwmLed and loops setting LED brightness

Edit MAIN.TS (e.g. change `step` or `max`) and SAVE. The board recompiles
both files on-chip and runs them; the onboard LED breathes. console.log
output goes to the USB serial port (/dev/ttyACM0, or: make monitor).
"""


def boot_sector(total_sectors: int = TOTAL_SECTORS, label: bytes = LABEL) -> bytes:
    b = bytearray(SECTOR)
    b[0:3] = b"\xeb\x3c\x90"                 # jmp
    b[3:11] = b"MSWIN4.1"                    # OEM
    struct.pack_into("<H", b, 11, SECTOR)    # bytes/sector
    b[13] = 1                                # sectors/cluster
    struct.pack_into("<H", b, 14, RESERVED)  # reserved sectors
    b[16] = NUM_FATS                         # number of FATs
    struct.pack_into("<H", b, 17, ROOT_ENTRIES)
    struct.pack_into("<H", b, 19, total_sectors)
    b[21] = 0xF8                             # media descriptor
    struct.pack_into("<H", b, 22, SEC_PER_FAT)
    struct.pack_into("<H", b, 24, 1)         # sectors/track
    struct.pack_into("<H", b, 26, 1)         # heads
    struct.pack_into("<I", b, 28, 0)         # hidden sectors
    struct.pack_into("<I", b, 32, 0)         # large sectors
    b[36] = 0x80                             # drive number
    b[38] = 0x29                             # extended boot signature
    struct.pack_into("<I", b, 39, 0x1234_5678)  # volume id
    b[43:54] = label
    b[54:62] = b"FAT12   "
    b[510] = 0x55
    b[511] = 0xAA
    return bytes(b)


def dir_entry(name83: bytes, attr: int, cluster: int, size: int) -> bytes:
    e = bytearray(32)
    e[0:11] = name83
    e[11] = attr
    struct.pack_into("<H", e, 26, cluster)
    struct.pack_into("<I", e, 28, size)
    return bytes(e)


def build_fat(chains) -> bytes:
    # chains: dict cluster -> next (0xFFF = EOC). Cluster 0/1 reserved.
    entries = {0: 0xFF8, 1: 0xFFF}
    entries.update(chains)
    maxc = max(entries) + 1
    vals = [entries.get(i, 0) for i in range(max(maxc, 2))]
    out = bytearray()
    # FAT12 packs two 12-bit entries into 3 bytes.
    for i in range(0, len(vals), 2):
        a = vals[i] & 0xFFF
        b = vals[i + 1] & 0xFFF if i + 1 < len(vals) else 0
        out.append(a & 0xFF)
        out.append(((a >> 8) & 0x0F) | ((b & 0x0F) << 4))
        out.append((b >> 4) & 0xFF)
    fat = bytearray(SEC_PER_FAT * SECTOR)
    fat[: len(out)] = out
    return bytes(fat)


BLACKPILL_README = b"""MTSC-1 Black Pill (STM32F411) - edit TypeScript, drive the LED.

  PWMLED.TS  a class (PwmLed) over the built-in analogWrite(pin, duty)
  MAIN.TS    breathes the on-board LED (PC13) - the same program as the Pico

Edit MAIN.TS (e.g. change `step` or `max`) and SAVE. The board recompiles
on-chip and runs it; `LED` resolves to PC13, which the firmware software-PWMs
so it fades. console.log output goes to the USB serial port (/dev/ttyACM0,
or: make blackpill-monitor).
"""


def _profile(board: str):
    """Return (out_path, total_sectors, label, main_ts, readme) for a board."""
    if board == "blackpill":
        return (
            "ports/stm32/boards/blackpill/disk.img",
            64,  # 32 KiB
            b"MTSCPY-PILL",  # FAT label max 11 chars ("Black Pill" → PILL)
            MAIN_TS,  # same breathing program as the Pico (examples/main.ts)
            BLACKPILL_README,
        )
    # default: pico
    return (
        "ports/raspberrypi/boards/pico/disk.img",
        TOTAL_SECTORS,
        LABEL,
        MAIN_TS,
        README,
    )


def main() -> int:
    args = [a for a in sys.argv[1:]]
    board = "pico"
    if "--board" in args:
        i = args.index("--board")
        board = args[i + 1]
        del args[i : i + 2]
    default_out, total_sectors, label, main_ts, readme = _profile(board)
    out_path = args[0] if args else default_out

    # cluster 2 = MAIN.TS, cluster 3 = PWMLED.TS, cluster 4 = README.TXT
    for name, data in (("MAIN.TS", main_ts), ("PWMLED.TS", PWMLED_TS), ("README", readme)):
        assert len(data) <= SECTOR, f"{name} exceeds one 512B cluster ({len(data)} bytes)"
    fat = build_fat({2: 0xFFF, 3: 0xFFF, 4: 0xFFF})

    root = bytearray()
    root += dir_entry(label, 0x08, 0, 0)  # volume label
    root += dir_entry(b"MAIN    TS ", 0x20, 2, len(main_ts))
    root += dir_entry(b"PWMLED  TS ", 0x20, 3, len(PWMLED_TS))
    root += dir_entry(b"README  TXT", 0x20, 4, len(readme))
    root = root.ljust(ROOT_SECTORS * SECTOR, b"\x00")

    img = bytearray(total_sectors * SECTOR)
    img[0:SECTOR] = boot_sector(total_sectors, label)
    img[RESERVED * SECTOR : (RESERVED + 1) * SECTOR] = fat
    img[(RESERVED + 1) * SECTOR : (RESERVED + 2) * SECTOR] = fat
    img[3 * SECTOR : 3 * SECTOR + len(root)] = root
    # cluster N data at sector DATA_START + (N-2)
    img[4 * SECTOR : 4 * SECTOR + len(main_ts)] = main_ts
    img[5 * SECTOR : 5 * SECTOR + len(PWMLED_TS)] = PWMLED_TS
    img[6 * SECTOR : 6 * SECTOR + len(readme)] = readme

    with open(out_path, "wb") as f:
        f.write(img)
    print(f"wrote {out_path} ({len(img)} bytes), board={board}, data_start_sector={DATA_START}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
