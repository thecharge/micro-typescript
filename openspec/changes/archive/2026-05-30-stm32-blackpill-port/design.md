## Context

The Pico firmware (`ports/raspberrypi/boards/pico`) already implements the full
pattern: USB MSC+CDC composite, a FAT12 RAM disk + on-chip FAT reader, the
resident TypeScript compiler, a cooperatively-stepped VM, and a register-based
HAL host (`PicoHal`). The engine (`mtsc-core`/`mtsc-value`/`mtsc-mem`/
`mtsc-resident`) is portable `no_std`. The STM32F411 differs in: CPU
(Cortex-M4F, FPU, `thumbv7em-none-eabihf`), USB IP (Synopsys OTG FS, not the
RP2040 USB), clocks (25 MHz HSE → PLL; USB needs exactly 48 MHz), pins (ports
A–H, `(port,pin)`), LED on **PC13** (active-low), flashing (stock **DFU**
bootloader, not a UF2 mass-storage bootloader), and the value representation
(NaN-box, per the Class-B silicon tier).

The one thing hard-coded to the Pico is the resident compiler's `board_const`
(LED=25, A0=26…). That must become per-board.

## Goals / Non-Goals

**Goals:**
- A `blackpill` firmware that enumerates as the same MSC drive + CDC serial,
  compiles edited TypeScript on-chip, and runs it with a real STM32 HAL.
- GPIO any pin, PWM LED, ADC + temperature, delay/now, I2C/SPI/UART,
  `serialReadByte`.
- NaN-box value representation on hardware (validating §6.4 cross-rep).
- DFU flashing with `dfu-util` (no probe required); ST-Link/`probe-rs` optional.
- Per-board pin bindings shared by compiler, emulator, and `.d.ts`.

**Non-Goals:**
- PIO/DMA/CAN/SDIO/RTC-from-script; multiple USB configs; software DFU re-entry
  (manual BOOT0 this round); RP2350/ESP32.
- Configurable bus pins from TS (tracked in `rp2040-peripheral-hal`); the STM32
  uses fixed default bus pins.

## Decisions

### D1. Per-board pin map in the compiler
Replace the hard-coded `board_const` with a `BoardPins` map (name → number)
passed to a new `compile_with_board(src, resolver, &BoardPins)`. `compile`
keeps working with an empty map (numbers only). Each firmware passes its board's
pins; the emulator gets presets (`pico`, `blackpill`) so a Black-Pill program
type-checks/runs on the host. **Alternative:** keep pins global and namespaced
(`pico::LED`) — rejected as noisier; a per-board map is simpler and matches the
projection idea (PORTS-SPEC §5). The Pico keeps `LED=25`; the Black Pill gets
`LED=45` (PC13), `PA0=0`, `PB0=16`, `PC13=45`, etc.

### D2. STM32 pin encoding `port*16 + pin`
A HAL call carries one number. Encode a pin as `port*16 + pin`
(PA0=0…PA15=15, PB0=16…, PC0=32, **PC13=45**, …PH=112). `digitalWrite(pin,level)`
stays `pin*2+level`; the STM32 host decodes `port = pin>>4`, `bit = pin&15`,
selects `GPIOA..GPIOH`, and drives BSRR/IDR/MODER/PUPDR registers — one path for
all pins (mirrors the Pico's register GPIO). MockHal/emulator are unchanged:
they just record the number; only the firmware interprets it.

### D3. NaN-box on the STM32 (Class-B per spec)
Build the board crate against `mtsc-core`/`mtsc-value` with the **`nanbox`**
feature. The same `.mtb`/bytecode runs; this is the first hardware exercise of
NaN-box and of the cross-representation equivalence. (Note: the M4 FPU is
single-precision, so `f64` is still software-emulated; NaN-box is chosen to
follow the spec's tier table and to validate the path, not for a perf win.)

### D4. USB OTG FS composite (MSC + CDC)
Use `synopsys-usb-otg`'s `UsbBus` with `usb-device`, then the same
`usbd-storage` (SCSI/BBB) + `usbd-serial` classes and the same SCSI handler and
RAM FAT12 disk as the Pico. USB needs a 48 MHz clock: configure the PLL so
`USB clock = 48 MHz` from the 25 MHz HSE (e.g. sysclk 96 MHz, USB 48 MHz). The
FAT12 disk image, the `fat12` reader, and the SCSI/compile-on-save/VM-step loop
are board-independent and are factored so both firmwares share them (a small
shared module or duplicated file initially).

### D5. STM32 HAL implementation
- **GPIO:** register access to `GPIOx` MODER/OTYPER/PUPDR/IDR/BSRR by
  `(port,bit)`; `pinMode` sets MODER (input/output) + PUPDR (pull-up).
- **PWM:** the LED (PC13) has no timer-output alternate function on most Black
  Pills, so PWM drives a **timer-capable LED pin** — drive PWM on an exposed
  pin (e.g. PA0/TIM2_CH1) and document it; the on-board PC13 LED uses
  on/off (full/zero) via GPIO when `analogWrite` targets it. (Decision: map
  `analogWrite(LED,duty)` to PWM on a timer pin if `LED` is timer-capable, else
  threshold to on/off — documented.)
- **ADC + temperature:** `stm32f4xx-hal` ADC1; `analogRead` on ADC-capable pins
  (PA0…); `temperatureC()` reads the internal sensor (ADC1 IN18) with the STM32
  calibration formula.
- **delay/now:** a free-running timer (TIM5 32-bit) or the DWT cycle counter for
  microseconds; `delay` busy-waits, `now` returns ms.
- **I2C/SPI/UART:** `stm32f4xx-hal` peripherals on default Black-Pill pins
  (I2C1 PB6/PB7; SPI1 PA5/PA6/PA7; USART1 PA9/PA10).
- **serialReadByte:** buffer USB-CDC RX, same as the Pico.

### D6. Flashing via DFU
No UF2 bootloader on a stock Black Pill. Build the ELF, `llvm-objcopy -O binary`
to a `.bin`, and flash with `dfu-util -a 0 -s 0x08000000:leave -D firmware.bin`
after entering DFU (hold **BOOT0**, tap reset → device `0483:DF11`). Add
`make blackpill-firmware|bin|flash` and document BOOT0. Optional ST-Link path:
`probe-rs run --chip STM32F411CEUx`. Software DFU re-entry is a follow-up.

## Risks / Trade-offs

- [USB composite MSC+CDC on STM32 via `synopsys-usb-otg` is less-trodden than on
  RP2040] → bring CDC up first (prove serial + on-chip compile output), then add
  MSC; if the composite is unstable, ship CDC-only first (edit via `mtsc deploy`
  over serial) and add MSC after.
- [48 MHz USB clock from a 25 MHz HSE] → pick a documented PLL config; some Black
  Pills have 8 MHz HSE — expose `HSE_HZ` as a constant and document the variant.
- [PC13 LED has no PWM AF] → drive `analogWrite(LED,…)` as on/off, or document a
  timer pin for true PWM; example uses a timer pin for the breathe demo.
- [Manual BOOT0 for each flash] → documented; software DFU entry deferred.
- [Shared FAT/SCSI/loop code duplicated between two firmwares] → start by
  copying, factor into a shared `no_std` helper crate once both work.
- [Engine must build for `thumbv7em-none-eabihf`] → it is `no_std`; verify early
  (a cargo check is the first task).

## Migration Plan

1. Make pins per-board in the compiler + emulator presets + `blackpill.d.ts`
   (host-only, testable now).
2. `cargo check` the shared crates for `thumbv7em-none-eabihf` + NaN-box.
3. Scaffold `ports/stm32/boards/blackpill`: clocks, **CDC-only** USB, on-chip
   compile, VM step, serial output → prove a program runs and prints.
4. Add the STM32 HAL (GPIO/ADC/temperature/delay), verify over serial.
5. Add the MSC drive (FAT12 + SCSI) → edit-on-drive works.
6. Add I2C/SPI/UART.
7. `make blackpill-flash` (DFU) + docs.

Rollback is per-step; the new board is isolated under `ports/stm32` and the only
shared-code change (per-board pins) is additive with a default.

## Open Questions

- Black-Pill HSE frequency (25 vs 8 MHz) on the user's board — expose as a
  constant; confirm at bring-up.
- Whether to factor the FAT/SCSI/VM-loop into a shared crate now or after the
  port works (leaning: after).
- Whether `analogWrite(LED,…)` should be on/off (PC13) or true PWM on a timer pin
  (leaning: document both; example uses a timer pin).
