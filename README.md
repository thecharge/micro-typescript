# MTSC-1 — write TypeScript, run it on a tiny chip

MTSC-1 lets you write **TypeScript** and run it on a small microcontroller.
Two boards work today: the **Raspberry Pi Pico (RP2040)** and the
**STM32F411 "Black Pill"**. You do not need any special tools. You plug the
board into your computer. It shows up like a **USB stick**. You open a file,
change it, and save. The board reads your code, turns it into a tiny program by
itself, and runs it. Your code can blink lights, set brightness, read sensors,
and more.

## The idea in one picture

```mermaid
flowchart LR
    A[You edit MAIN.TS on the USB drive] --> B[You press Save]
    B --> C[The board reads the file]
    C --> D[The board turns TypeScript into bytecode on-chip]
    D --> E[The board runs it]
    E --> F[The LED changes / text appears on the serial port]
    F --> A
```

> **New here? Read [docs/START-HERE.md](docs/START-HERE.md) first.** It is a slow,
> plain-words how-to that walks you through build → flash → run, with every word
> explained and no jargon.

## Try it in 3 steps

1. **Put the program on the board.**
   Hold the **BOOTSEL** button, plug in the Pico, then run:
   ```bash
   make flash
   ```
2. **Open the drive.** A USB drive named **MTSCPY** appears. It has two files:
   - `MAIN.TS` — your main program (a loop that sets the LED brightness)
   - `PWMLED.TS` — a small class that controls the LED
   Open `MAIN.TS`, change a number, and **save**. The LED changes.
3. **See messages.** Anything you `console.log` shows up here:
   ```bash
   make monitor
   ```

### On a Black Pill (STM32F411) instead

The same workflow, with a different way to put the firmware on:

1. Hold the **BOOT0** button, tap **reset** (or replug), then run `make blackpill-flash`.
   This uses `dfu-util` — no extra hardware needed.
2. A USB drive named **MTSCBP** appears with `MAIN.TS` (it uses the pin name
   `LED` = PC13, the on-board LED). Edit and save; the board recompiles and runs.
3. `make blackpill-monitor` shows `console.log` output.

Use `ts/types/blackpill.d.ts` in your editor for the Black Pill's pin names.

No board? Run the same TypeScript on your computer:
```bash
make emu EX=examples/sum.ts
```

## What can the TypeScript do?

It can do math, `if`/`while`, functions, classes, and talk to hardware:

```ts
analogWrite(LED, 32768);          // set the LED to half brightness
let light = analogRead(A0);       // read a sensor
console.log("light = " + light);  // print it
```

A full list of hardware commands (with one example each) is in
**[docs/HAL.md](docs/HAL.md)**. The list of TypeScript features is in
**[docs/DIALECT.md](docs/DIALECT.md)**.

## Documentation

| Read this | To learn |
|-----------|----------|
| **[docs/START-HERE.md](docs/START-HERE.md)** | First time? A slow, plain-words how-to: build, flash, and run, step by step |
| **[docs/USAGE.md](docs/USAGE.md)**       | How to flash, edit on the drive, and watch messages |
| **[docs/HAL.md](docs/HAL.md)**           | Every hardware command with an example (LED, PWM, sensor, I2C, SPI, UART) |
| **[docs/DIALECT.md](docs/DIALECT.md)**   | What TypeScript MTSC-1 understands, with examples |
| **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** | How the whole thing works inside (with diagrams) |
| **[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)**   | How to build, test, and add a new board |
| **[docs/WORK-BREAKDOWN.md](docs/WORK-BREAKDOWN.md)** | What's left, what's blocked (and on what), and what to start now |

Put `ts/types/mtsc.d.ts` (Pico) or `ts/types/blackpill.d.ts` (Black Pill) in your
editor’s project so it knows all the commands and that board's pin names.

## What is real today

- Edit-on-drive workflow on the RP2040 (USB drive + serial), verified on hardware.
- On-chip TypeScript compiler: numbers, strings, `if`/`while`, `&&`/`||`,
  functions, recursion, **classes** (`new`, `this`, methods), `import` between
  files, and all the hardware commands.
- Full hardware command set runs on the emulator; on the Pico, **PWM is wired to
  the real LED**, GPIO/ADC/temperature/delay work on real pins, and the
  **I2C/SPI/UART buses are wired at the register level** (any bus by number, with
  pins you can pick from TypeScript). On-silicon timing is the remaining check.
- A host **emulator** that runs the exact same engine, for fast tests.

## What is not done yet (being honest)

Full TypeScript *type checking* (types are accepted but not checked yet), a JIT,
rich strings/arrays, and more chips (ESP32, RP2350). The STM32 Black Pill
firmware is complete and builds, including a register-level HAL (GPIO, ADC +
temperature, PWM, I2C/SPI/UART) and a USB MSC+CDC drive; it is verified on the
host/emulator (including NaN-box cross-representation equivalence), but its
**on-silicon bring-up** (clocks, USB, bus timing) is **not yet verified on a
physical board** — that hardware acceptance step is the one remaining item.
The Pico's I2C/SPI/UART buses are now implemented in firmware too; their
real-bus timing is likewise pending an on-hardware check.
Progress is tracked in `openspec/` (this project is spec-driven).

## Build & test

```bash
make ci      # format, lint, spelling, tests, build the firmware
make test    # just the tests
```
