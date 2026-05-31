## 1. Fix the SCSI handlers (host-side code; no hardware needed to build)

- [x] 1.1 Black Pill: `Read`/`Write` completion now checks `>= end` (clamped) — done in `main.rs`.
- [x] 1.2 Pico: identical change in `ports/raspberrypi/boards/pico/src/main.rs` (Read + Write).
- [x] 1.3 Both firmwares build; STM32 clippy clean (Pico's 3 warnings are pre-existing `fat12.rs`, not from this change).

## 2. Verify on hardware (2026-05-31, STM32F411 v3.0, cid=0x1200)

- [x] 2.1 Flashed; drive enumerates as `MTSCBP` (slowly — see 2.6).
- [x] 2.2 PARTIAL — the drive now **mounts and STAYS UP past the 30s SCSI timeout** (before the fix it reset-stormed to death at ~30s). The fatal stall is gone. Residual `Hardware Error` retries remain (see 2.6).
- [x] 2.3 Read works: `cat MAIN.TS` returns the program; `dd … bs=64k` (past-end) returns 32 KB cleanly.
- [ ] 2.4 Edit + save recompile-on-drive — not yet confirmed (blocked by the slow/flaky mount below).
- [ ] 2.5 Re-verify Pico (`make reflash`) — not yet re-tested after the same fix.

## 2b. Residual — NOT this change (needs ST-Link logs tomorrow)

- [ ] 2.6 **~29s to mount + intermittent `Hardware Error` on probe reads.** Root cause **not** VBUS (measured `cid=0x00001200`, `gccfg=0x0021ffff` → NOVBUSSENS=1, VBUS sense already off) and **not** the engine (CDC build runs 45s+ clean). Prime suspect: the **bulk-IN TX FIFO is undersized** vs the WeAct reference (Rx=0x80, EP0 Tx=0x40, bulk-IN Tx=0x80 words). `synopsys-usb-otg` auto-sizes from the 64-byte max-packet. Confirm with ST-Link (`GRXFSIZ`@0x50000024, `DIEPTXF1`@0x50000104) and enlarge the bulk-IN TX FIFO. Tracked separately from the read-overrun fix.

## 3. Close

- [ ] 3.1 Record the result; tick `hardware-acceptance` Black Pill steps once the drive is fully reliable (after 2.6).
- [ ] 3.2 Update README/USAGE once the drive is reliable.
- [ ] 3.3 Archive this change after 2.4/2.5 pass (the data-phase fix itself is verified working; held open with 2.6).
