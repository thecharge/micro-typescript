## 1. Restore the working baseline (done)

- [x] 1.1 `git checkout a4be232 -- ports/stm32/boards/blackpill/src/main.rs Cargo.toml` (composite MSC+CDC, default FIFOs, original handlers).
- [x] 1.2 Set `DIAG_CDC_ONLY = false` so the default build is the composite drive + serial.
- [x] 1.3 Remove `ports/stm32/vendor/synopsys-usb-otg/` and the `[patch.crates-io]` + `cdc-only` feature (debugging artifacts).
- [x] 1.4 Builds clean; disk image regenerated from the editable demo program.

## 2. Verify on hardware (in progress)

- [ ] 2.1 Tap NRST: the `MTSCBP` drive AND a CDC serial port both enumerate, reliably and quickly (not the ~30–40 s flaky storm of the MSC-only build).
- [ ] 2.2 The serial prints the program heartbeat (`blink`) and the on-board LED blinks — the VM runs.
- [ ] 2.3 Edit `rate` in `MAIN.TS` on the drive + save → blink/heartbeat speed changes (edit-on-save works on silicon).

## 3. Close

- [ ] 3.1 Record the result; tick the `hardware-acceptance` Black Pill steps.
- [ ] 3.2 Update README/docs to state the F411 uses composite MSC+CDC (drop the "MSC-or-CDC, not both" claim — it was the wrong diagnosis).
- [ ] 3.3 Archive this change; mark `fix-msc-read-overrun` / `fix-stm32-usb-fifo` superseded.
