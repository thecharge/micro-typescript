## 1. Implement (host-side; builds without hardware)

- [x] 1.1 REVERTED the first attempt (a post-`Configured` `apply_usb_fifo()` register poke) — it flushed the FIFOs during the SET_CONFIGURATION control transfer and broke enumeration (`can't set config #1, error -110`). Lesson: FIFOs must be sized in the USB stack's reset path, not poked mid-operation.
- [x] 1.2 Correct fix: vendored `synopsys-usb-otg` 0.4.0 at `ports/stm32/vendor/synopsys-usb-otg` with one change in `src/endpoint_memory.rs::allocate_tx_buffer` — full-size (>=64-byte) IN endpoints get a 128-word TX FIFO (WeAct value) instead of the 16-word minimum; small interrupt endpoints keep 16. Wired via `[patch.crates-io]` in the blackpill `Cargo.toml`. Fits both MSC (EP0+bulk) and CDC (EP0+notify+data) within the 320-word budget.
- [x] 1.3 Builds clean (the FIFO sizes are applied by the crate's `configure_all` at reset, the correct time — no EP0 corruption).

## 2. Verify on hardware (2026-05-31)

- [x] 2.1 **Mounts in ~3 s** now (was ~30 s) — the RX-FIFO + bulk-IN-FIFO sizing fixed enumeration speed.
- [x] 2.2 No more `error -110` enumeration retry storm. (A few non-fatal `ioctl_internal_command` Hardware Errors remain from an unhandled control command — `ReadCapacity16`/`SynchronizeCache` via the `_ => fail()` arm — the kernel tolerates them; tracked separately.)
- [x] 2.3 `cat MAIN.TS` reads; **`sed` edit + `sync` now reports OK** (the RX FIFO fixed the bulk-OUT write path).
- [ ] 2.4 Edit → recompile → LED change: **NOT working yet** — but this is a *VM-execution / recompile-trigger* problem, not USB (the write reaches the host OK). Separate from this FIFO change; under investigation via the CDC build's compile banner.

## 3. Close

- [ ] 3.1 Record the result; tick `hardware-acceptance` Black Pill steps 1.2/1.4.
- [ ] 3.2 Update README/USAGE (drop the "drive firmware does not work" caveat).
- [ ] 3.3 Archive this change (and `fix-msc-read-overrun`).
