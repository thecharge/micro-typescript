# MTSC-1 Usage Guide

How to flash the board, edit TypeScript on the drive, drive the LED with PWM,
watch output, and use the host emulator.

## 0. Prerequisites

- Rust (stable; see `rust-toolchain.toml`) with the `thumbv6m-none-eabi` target:
  `rustup target add thumbv6m-none-eabi`
- A Raspberry Pi Pico (RP2040) and a USB cable.
- Linux with `udisks`/auto-mount (the drive mounts at `/media/$USER/MTSCPY`).
- Your user in the `dialout` group to read the serial port without `sudo`:
  `sudo usermod -aG dialout $USER` then re-login (or use `sudo`).

## 1. Flash the firmware

Put the Pico in BOOTSEL (hold the **BOOTSEL** button while plugging in — the
`RPI-RP2` drive appears), then:

```bash
make flash          # builds firmware, packages UF2, copies it to RPI-RP2
```

The board reboots and enumerates as **two** USB interfaces:
- a mass-storage **drive named `MTSCPY`** (auto-mounts at `/media/$USER/MTSCPY`)
- a **serial console** at `/dev/ttyACM0`

After the first flash you never need the button again — `make reflash` reboots
the board to BOOTSEL over USB (it listens for Ctrl-B / 0x02), then flashes.

### 1b. The STM32F411 "Black Pill" (flash over DFU)

The Black Pill has no UF2 bootloader. It uses the chip's built-in **DFU**
bootloader instead, which `dfu-util` talks to over plain USB — still no extra
hardware. To enter DFU: **hold BOOT0**, tap **NRST** (reset), then release BOOT0
(or just hold BOOT0 while plugging in). The board appears as `0483:df11`.

```bash
make blackpill-flash    # builds firmware → .bin, then dfu-util writes it to 0x08000000
```

```mermaid
flowchart LR
    A[Hold BOOT0 + tap reset] --> B[Board shows up as DFU 0483:df11]
    B --> C["make blackpill-flash"]
    C --> D[dfu-util writes firmware to 0x08000000]
    D --> E[Board reboots: MTSCBP drive + serial appear]
```

It then enumerates as a drive named **`MTSCBP`** plus a serial console, exactly
like the Pico. Its `MAIN.TS` uses the pin name `LED` (which is **PC13**, the
on-board LED — it is *active-low*, so `digitalWrite(LED, 0)` turns it **on**).
Watch output with `make blackpill-monitor`. If you have an ST-Link instead,
`make blackpill-flash-stlink` uses `probe-rs`.

> Some Black Pills use an 8 MHz crystal instead of 25 MHz. If USB does not
> enumerate, change `HSE_HZ` in `ports/stm32/boards/blackpill/src/main.rs`.

## 2. The edit-on-drive workflow

Open `/media/$USER/MTSCPY`. It contains:

| File         | Role |
|--------------|------|
| `PWMLED.TS`  | a `class PwmLed` over the built-in `analogWrite(pin, duty)` |
| `MAIN.TS`    | the index: imports `PwmLed` and loops setting LED brightness |
| `README.TXT` | on-drive notes |

Edit `MAIN.TS` (or `PWMLED.TS`) in any editor and **save**. The board:
1. detects the write, re-reads both files off the FAT,
2. compiles the TypeScript **on-chip** (resolving the `import`),
3. runs it by stepping the VM cooperatively, driving the LED via PWM and
   streaming `console.log` to the serial console.

`PWMLED.TS`:
```ts
export class PwmLed {
    constructor(pin: number) { this.pin = pin; }
    setBrightness(duty: number) { analogWrite(this.pin, duty); }
}
```

`MAIN.TS` (breathe the LED — edit `step` for speed, `max` for peak brightness):
```ts
import { PwmLed } from "./pwmled";
let led = new PwmLed(25);
let max: number = 65535;
let step: number = 2048;
let duty: number = 0;
while (true) {
    led.setBrightness(duty);
    duty = duty + step;
    if (duty >= max) { step = 0 - step; }
    if (duty <= 0) { step = 0 - step; }
}
```

Change `max` to `16000` and save → the LED breathes dimmer. Change `step` to
`512` → it breathes slower. That is hardware brightness controlled entirely
from editable TypeScript.

## 3. Watch output / push files from the host

```bash
make monitor                       # stream the serial console
make dev-run SRC=examples/sum.ts   # copy a file to the drive as MAIN.TS and watch
make push SRC=examples/main.ts     # just copy a file to the drive
make device-reboot                 # reboot to BOOTSEL over USB (buttonless)
```

`console.log(x)` prints `x` on the serial console. A program that `return`s a
value prints `=> <value>`.

## 3b. Advanced: control the board from your computer (Node demo)

The board can take commands from your computer over the serial port. Put the
control program on the board, then send it letters from a Node script:

```bash
# 1. Put the board-side program on the drive as MAIN.TS
make push SRC=examples/board/control.ts

# 2. Send commands from the host (one letter each):
node examples/host/control.js 1    # turn the LED ON   -> board replies "LED on"
node examples/host/control.js 0    # turn the LED OFF  -> board replies "LED off"
node examples/host/control.js t    # read temperature  -> board replies "temp=28.5"
node examples/host/control.js a    # read sensor (A0)  -> board replies "adc=2014"

# Or interactive (type 1/0/t/a then Enter):
node examples/host/control.js
```

What happens:

```mermaid
sequenceDiagram
    participant You as node control.js
    participant Pico
    You->>Pico: '1'
    Pico-->>You: LED on
    You->>Pico: 't'
    Pico-->>You: temp=28.5
```

The board program (`examples/board/control.ts`) is a `while` loop that reads
`serialReadByte()` and acts on each letter. Edit it to add your own commands.

## 4. The host emulator (no hardware)

The emulator runs the **same VM core** as the device, so behavior matches.

```bash
make emu EX=examples/floats.ts     # -> 0.30000000000000004
make examples                      # run every examples/*.ts
cargo run -p mtsc-emu -- path/to/file.ts
```

## 5. All `make` targets

```
make help          list targets
make ci            full local gate (fmt, lint, spell, deps, tests, firmware, uf2)
make test          host test suite
make build         build host/shared crates
make emu EX=f.ts   run a TS file on the emulator
make examples      run all examples on the emulator
make firmware      build the RP2040 firmware (ELF)
make uf2           ELF -> UF2
make flash         flash UF2 to a board in BOOTSEL
make reflash       reboot to BOOTSEL over USB, then flash (buttonless)
make monitor       read the serial console
make push SRC=     copy a TS file to the drive as MAIN.TS
make dev-run SRC=  push a TS file and watch the result
make device-reboot reboot the board into BOOTSEL
```

## 6. Troubleshooting

- **No `/dev/ttyACM0` permission**: add yourself to `dialout` (see Prerequisites).
- **Drive didn't mount**: `udisksctl mount -b /dev/sda`. It is a superfloppy
  (no partition table), 64 KiB FAT12.
- **A serial read hangs**: the board streams output once per run; use the
  non-blocking reader in `tools/devrun.py` (what `make monitor` uses), and
  attach it before saving to catch a run's output.
- **Reflashing**: `make reflash` (buttonless) or hold BOOTSEL + replug + `make flash`.
