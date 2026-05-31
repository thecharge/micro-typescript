# Usage — one command for each job

This page lists **every thing you might want to do, and the one command for it.**
Each job is a single line you type. Easy words. No long setups.

> Rule of this project: **one command = one job.** If you ever feel like typing a
> long raw command (like `cargo ...`, `dfu-util ...`, or `python ...`), stop —
> there is a `make` command for it. They are all below.

## The one-command table

Type these from the top folder of the project.

| I want to… | Type this one command |
|------------|-----------------------|
| Run my TypeScript on my PC (no board) | `make emu EX=examples/sum.ts` |
| Run **all** the example programs on my PC | `make examples` |
| Build the whole project | `make build` |
| Run the tests | `make test` |
| Check everything is OK before sharing code | `make ci` |
| **See which boards are plugged in** | `make devices` |
| **Pico:** put the program on the board (first time) | `make flash` |
| **Pico:** put a new program on again (no button) | `make reflash` |
| **Pico:** send my file and watch it run | `make dev-run SRC=examples/blink.ts` |
| **Pico:** just copy my file to the board | `make push SRC=examples/blink.ts` |
| **Pico:** read the board's messages | `make monitor` |
| **Black Pill:** put the **drive** firmware on | `make blackpill-flash` |
| **Black Pill:** put the **serial** firmware on | `make blackpill-flash-cdc` |
| **Black Pill:** copy my file to the drive | `make blackpill-push SRC=examples/board/blackpill-main.ts` |
| **Black Pill:** read the board's messages | `make blackpill-monitor` |
| Build just the Pico firmware | `make firmware` |
| Build just the Black Pill firmware | `make blackpill-firmware` |
| Install the debug tool (do once) | `make debug-tools` |
| Debug the Black Pill with an ST-Link | `make blackpill-debug` |
| Debug the Pico with an ST-Link | `make pico-debug` |
| See this list any time | `make help` |

Debugging has its own page with pictures: **[DEBUG.md](DEBUG.md)**.

---

## No board? Start here

You do **not** need a board to try the language. Your PC can run the exact same
engine. This is the fastest way to learn.

```bash
make emu EX=examples/sum.ts
```

Swap the file for any `.ts` file. Try `examples/blink.ts` or `examples/floats.ts`.

---

## The everyday picture

Once a board has the firmware on it, your day looks like this:

```mermaid
flowchart LR
    A[Edit MAIN.TS on the board's drive] --> B[Save]
    B --> C[The board reads it and runs it]
    C --> D[Watch the light, or read messages]
    D --> A
```

You only **flash** again when you change the project's own Rust code — not when
you change your TypeScript. Your TypeScript runs straight off the drive.

---

## Pico (Raspberry Pi Pico) — step by step

The Pico has one small button: **BOOTSEL**. Holding it while you plug in tells the
board "get ready for new firmware."

### Put the firmware on (first time)

```mermaid
flowchart LR
    A[Hold BOOTSEL] --> B[Plug in the USB cable]
    B --> C[A drive named RPI-RP2 shows up]
    C --> D["make flash"]
    D --> E[The board restarts and runs]
```

1. Hold **BOOTSEL**.
2. Plug in the USB cable (keep holding).
3. Let go. A drive named **RPI-RP2** appears.
4. Type: `make flash`

After this, a drive named **MTSCPY** and a serial port appear. You never need the
button again — next time just type `make reflash`.

### Run your code and see messages

```bash
make dev-run SRC=examples/blink.ts   # sends the file and shows the output
make monitor                         # just read the messages
```

`console.log("hello")` in your program shows up here.

---

## Black Pill (STM32F411) — step by step

The Black Pill has two small buttons: **BOOT0** and **NRST** (NRST = reset).
To get ready for new firmware: **hold BOOT0, tap NRST, let go of BOOT0.**

```mermaid
flowchart LR
    A[Hold BOOT0] --> B[Tap NRST, then release BOOT0]
    B --> C[The board is ready for firmware]
    C --> D["make blackpill-flash"]
    D --> E[Tap NRST once more for a clean start]
```

### Two firmware choices (pick one)

The Black Pill's chip can do **either** the editable drive **or** the serial
messages — **not both at once** (a chip limit). So there are two commands:

| You want… | Command | You get |
|-----------|---------|---------|
| The editable USB drive | `make blackpill-flash` | A drive named **MTSCBP** (edit `MAIN.TS`). No messages. |
| The serial messages | `make blackpill-flash-cdc` | `console.log` on the serial port. No drive. |

After either one, **tap NRST once** so the USB starts cleanly.

> **Known issue (being honest):** the drive firmware does not work fully on the
> real chip yet — the drive shows up but the computer cannot read it reliably.
> The serial firmware (`make blackpill-flash-cdc`) is the one that works for
> trying the engine right now. See [DEBUG.md](DEBUG.md). The crystal on this
> board is 25 MHz (already set).

### Copy a file / read messages

```bash
make blackpill-push SRC=examples/board/blackpill-main.ts   # copy to the drive
make blackpill-monitor                                     # read messages (serial build)
```

---

## If a command says "no board" or "not mounted"

1. Type `make devices` to see what the computer can find.
2. **Pico:** hold **BOOTSEL** while plugging in, then run the command again.
3. **Black Pill:** hold **BOOT0**, tap **NRST**, let go, then run the command again.
4. Try a different USB cable — some cables only carry power, not data.
5. After flashing the Black Pill, always **tap NRST once** to start it cleanly.

---

## What each "check" command does (for `make ci`)

`make ci` runs all of these for you; you can also run them one at a time:

| Command | What it checks |
|---------|----------------|
| `make fmt` | Tidies the code spacing |
| `make lint` | Looks for code smells |
| `make spell` | Checks spelling |
| `make deps` | Makes sure shared code does not depend on PC-only code |
| `make test` | Runs the tests |
| `make firmware` / `make uf2` | Builds the Pico firmware |

See **[DEVELOPMENT.md](DEVELOPMENT.md)** to learn how the project is built inside,
and **[DEBUG.md](DEBUG.md)** for fixing a board that misbehaves.
