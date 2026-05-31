# Atomic on-silicon acceptance. Each box is one observable outcome. **Every task
# here is BLOCKED until a physical board is on the bench** — see the equipment
# note on each. Nothing here is doable on the emulator (the emulator already
# covers the functional behavior).

<!-- STM32 STATUS (2026-05-30 HIL session, partial):
     * DFU flashing WORKS reliably (dfu-util to 0x08000000; use `-d 0483:df11`
       to avoid a co-present 04f2:b805 webcam that breaks auto-select).
     * Crystal is 25 MHz (confirmed by the owner). HSE_MHZ=25 is CORRECT — the
       committed default of 8 is WRONG for this board (working tree set to 25).
       (An 8 MHz detour was tried and reverted.)
     * The firmware RUNS: a plain NRST boots it and the on-board LED comes on.
     * The USB-MSC drive DOES enumerate — kernel log showed
       `Product: MTSC-1 BlackPill`, `BlackPill Disk`, sda 64x512B (32 KiB) —
       but only after a HARDWARE NRST, not after a soft DFU `:leave`, and
       enumeration is INTERMITTENT (the drive re-enumerates / didn't stay up
       long enough to auto-mount in repeated 40-50s windows). First-silicon USB
       robustness issue, consistent with deferred task 8.2.
     * On the F411 you get MSC OR CDC, not both (documented 4-EP limit). The
       MSC build has NO serial console, so the serial-dependent checks (1.3,
       1.5-1.10) can't be done in this mode; they need the CDC_ONLY build.
     NEXT (needs real-time hands-on, ideally an ST-Link for defmt logs):
       stabilise OTG-FS enumeration (suspect soft-reboot OTG state / a clean
       USB reset on boot), then verify the edit-on-drive workflow; separately
       flash CDC_ONLY=true to verify console.log/serialReadByte/NaN-box. -->
<!-- NOTE: this async flash-and-watch flow could not sync with the owner's
     physical NRST taps; finishing the STM32 needs an interactive session. -->

## 1. Black Pill (STM32F411) — needs: 1 Black Pill + USB cable

- [x] 1.1 DFU verified — `dfu-util -l` lists `0483:df11`; `dfu-util -d 0483:df11 -a 0 -s 0x08000000:leave -D …` downloads and leaves cleanly. (Crystal confirmed 25 MHz → HSE_MHZ=25.)
- [~] 1.2 PARTIAL — firmware runs (LED on after NRST) and the `MTSCBP` MSC drive enumerates (`BlackPill Disk`, 32 KiB, per kernel log), but only after a hardware reset and only intermittently; it didn't stay mounted long enough to use. No serial in MSC mode. See the STATUS note above.
- [ ] 1.3 `make blackpill-monitor` shows the running `MAIN.TS` banner/output.
- [ ] 1.4 Edit `MAIN.TS` on the drive, save; the board recompiles on-chip and the new output appears (compile-and-run on silicon).
- [ ] 1.5 `digitalWrite(LED, 0)` lights the on-board LED; `digitalWrite(LED, 1)` turns it off (active-low confirmed).
- [ ] 1.6 `analogWrite(PA0, duty)` produces a PWM signal on PA0 (LED breathes if wired, or scope/meter shows duty change).
- [ ] 1.7 `analogRead(PA1)` (or another ADC pin) tracks an applied voltage; `temperatureC()` returns a plausible die temperature.
- [ ] 1.8 Run `examples/host/blackpill-control.js`: sending `1`/`0`/`t` switches the LED and prints temperature (USB-CDC two-way path).
- [ ] 1.9 With no I2C/SPI/UART device attached, the bus calls return and the loop keeps running (no hang). With a device/analyzer (needs: I2C sensor or logic analyzer), confirm one real transfer.
- [ ] 1.10 `0.1 + 0.2` prints `0.30000000000000004` on silicon (NaN-box cross-representation on hardware).

## 2. Pico (RP2040) — needs: 1 Pico + USB cable

- [x] 2.1 `make reflash` copied the UF2; the `MTSCPY` drive + `/dev/ttyACM0` appeared. The buttonless Ctrl-B reboot-to-BOOTSEL also worked.
- [x] 2.2 Drove a non-LED GPIO (GP20) high then low via `pinMode`/`digitalWrite` and read it back (`hi=1`, `lo=0`) — output path proven by self-readback without external instruments.
- [x] 2.3 `pinMode(16,2); digitalRead(16)` → `1` (internal pull-up reads high).
- [x] 2.4 `analogRead(26)` → `87` (plausible floating value); `temperatureC()` → `~28–31 °C` (plausible die temp).
- [x] 2.5 `let a=now(); delay(50); now()-a` → `50` (closes rp2040-peripheral-hal 5.2). NOTE: revealed `now()` was missing from the resident built-in table — fixed in `mtsc-resident` + `mtsc.d.ts`.
- [x] 2.6 (closes rp2040-peripheral-hal 3.3) GPIO blink (2.2) + read (2.3) pass on real pins.
- [x] 2.7 With no device attached, `i2cReadByte`/`spiTransfer` returned `0` and `uartWriteByte` returned; the program ran to `DONE-OK` (no hang) on default pins.
- [x] 2.8 After `i2cConfig(0,4,5,100000)` the bus call still returned `0` and did not hang. (Invalid-pin rejection is internal — covered by the `*_pin_ok` validation + no-hang.)
- [ ] 2.9 (closes rp2040-peripheral-hal 6.6 fully) With a device/analyzer (needs: I2C sensor, SPI/UART loopback jumper, or logic analyzer), confirm one *real* transfer. **STILL OPEN — no bus device attached.** (6.6's "otherwise confirm no hang" bar is met by 2.7/2.8.)
- [x] 2.10 Two-way control demo on silicon: sent `1`/`t`/`a`/`0` → board replied `LED on` / `temp=30.88` / `adc=81` / `LED off` (serialReadByte + LED PWM + ADC + temp + USB-CDC).

## 3. Record & close

Result — **Pico (RP2040)**: board = Raspberry Pi Pico; firmware commit `7ad63ef`
(working tree, with the Pico bus HAL + `now()` fix); date 2026-05-30.
PASS: 2.1–2.8, 2.10. OPEN: 2.9 (no external bus device). Verified via USB-CDC
serial + the editable drive.

Result — **Black Pill (STM32F411)**: PARTIAL. DFU flash works; crystal = 25 MHz
(HSE_MHZ=25 correct); firmware runs (LED on); USB-MSC drive enumerates
(`BlackPill Disk`, 32 KiB) after a hardware NRST but **intermittently** — not a
stable mount. F411 is MSC-or-CDC (no serial in MSC mode). The remaining 1.x
checks need an interactive session (and ideally an ST-Link for logs) to
stabilise OTG-FS enumeration; see the STATUS note above.

- [x] 3.1 Pico result recorded above (and in the board memory notes).
- [x] 3.2 Tick `rp2040-peripheral-hal` 3.3, 5.2, 6.6 (no-hang bar met) and update README/HAL.md.
- [ ] 3.3 Archive this change once the STM32 result is in too (the Pico half is done; the STM32 half is blocked on the HSE re-flash). The STM32 result will close the orphaned `stm32-blackpill-port` 8.2.
