# Start Here — the simple how-to

This page is for your **first time**. It uses easy words. Follow the steps in
order. By the end, your board will run code that *you* can change.

If you have never done this before, that is fine. Read slowly. Do one step at a
time.

---

## What are we doing? (the big idea)

You write a small program in **TypeScript** (a simple, popular language). The
board reads your program and runs it. Your program can blink a light, make a
light dim or bright, or read a sensor.

The cool part: the board shows up on your computer **like a USB memory stick**.
You open a file on it, change it, and save. The board sees the change and runs
your new program right away. No special app needed.

```mermaid
flowchart LR
    A[You write TypeScript] --> B[You save the file on the board's drive]
    B --> C[The board reads it]
    C --> D[The board runs it]
    D --> E[A light blinks, or text appears]
    E --> A
```

---

## Words you will see (in plain language)

You do not need to memorize these. Come back if a word confuses you.

| Word | What it really means |
|------|----------------------|
| **Board** | The small computer chip you hold in your hand (the "Pico" or the "Black Pill"). |
| **Firmware** | The main program that lives *inside* the board. We build it once and copy it on. |
| **Build** | Turn the project's code into one program file the board can use. |
| **Flash** | Copy that program file onto the board. ("Flash" is just a fancy word for copy-onto-the-chip.) |
| **Run** | The board does what the program says. |
| **USB drive** | The board pretends to be a memory stick so you can drop files on it. |
| **Serial** / **monitor** | A text channel over the same USB cable. The board prints messages here. |
| **Terminal** | The black window where you type commands. On Linux it is often called "Terminal". |

There are a few button names on the boards too. We explain those when you need
them.

---

## Step 0 — Set up your computer (do this once)

You only do this part one time, ever.

1. **Install Rust.** Rust is the tool that builds the firmware. Go to
   <https://rustup.rs> and run the one command it gives you. Say "yes" to the
   defaults.

2. **Add the chip type.** Each board has a different kind of chip. Tell Rust
   about it. Open your terminal and run **the line for your board**:

   ```bash
   # If you have a Raspberry Pi Pico:
   rustup target add thumbv6m-none-eabi

   # If you have an STM32 "Black Pill":
   rustup target add thumbv7em-none-eabihf
   ```

   (Those long words are just the chip's name. Copy and paste them.)

3. **Allow yourself to read the board's messages.** Run this once, then log out
   and back in (or restart):

   ```bash
   sudo usermod -aG dialout $USER
   ```

4. **Only for the Black Pill:** install one small tool that copies firmware over
   the USB cable:

   ```bash
   sudo apt install dfu-util
   ```

That is the whole setup. You will not do this again.

---

## Which board do you have?

Pick your board and follow that one section. The two boards are almost the same
to use; only the "flash" step differs.

- **Raspberry Pi Pico** → go to [Path A](#path-a--the-raspberry-pi-pico).
- **STM32 "Black Pill"** → go to [Path B](#path-b--the-stm32-black-pill).
- **No board at all?** → go to [Path C](#path-c--no-board-run-it-on-your-computer).

---

## Path A — the Raspberry Pi Pico

### A1. Build and flash

The Pico has a tiny button called **BOOTSEL**. Holding it while you plug in tells
the board: "get ready to receive new firmware."

```mermaid
flowchart LR
    A[Hold the BOOTSEL button] --> B[Plug the Pico into USB]
    B --> C[A drive named RPI-RP2 appears]
    C --> D["Run: make flash"]
    D --> E[The board restarts and runs the firmware]
```

Do this:

1. Hold the **BOOTSEL** button on the Pico.
2. While holding it, plug the Pico into your computer with a USB cable.
3. Let go. A drive named **RPI-RP2** appears.
4. In your terminal, from the project folder, run:

   ```bash
   make flash
   ```

That one command **builds** the firmware and **copies** it onto the board. The
board restarts on its own.

> **Good news:** you only press the button the first time. After that, run
> `make reflash` and the board reboots itself for the next flash.

### A2. Run your own code

After flashing, a new drive named **MTSCPY** appears. That is your board's USB
drive. Open it. You will see a file called **MAIN.TS** — that is your program.

1. Open `MAIN.TS` in any text editor.
2. Change a number (for example, make a brightness value smaller).
3. **Save.**

The board notices the save, reads your file, turns it into a tiny program, and
runs it. The light changes. That is it — you are programming the board.

### A3. See the board's messages

If your program uses `console.log("hello")`, the text shows up here:

```bash
make monitor
```

Leave it running while you save your file to watch the output.

---

## Path B — the STM32 "Black Pill"

The Black Pill flashes a little differently. It has two tiny buttons:

- **BOOT0** — hold this to say "get ready to receive new firmware."
- **NRST** — this is the **reset** button (it restarts the board).

To put the board in "receive firmware" mode, you hold **BOOT0** and tap
**reset**. The board uses a built-in copy-over-USB mode (its name is **DFU**,
which just means "copy new firmware over the USB cable"). You do not need any
extra cable or gadget.

```mermaid
flowchart LR
    A[Hold the BOOT0 button] --> B[Tap the reset NRST button, then let go of BOOT0]
    B --> C[The board is now ready to receive firmware]
    C --> D["Run: make blackpill-flash"]
    D --> E[The board restarts and runs the firmware]
```

### B1. Build and flash

1. Hold **BOOT0**.
2. Tap **reset** (NRST). Then let go of BOOT0. (Or: hold BOOT0 while plugging in
   the USB cable.)
3. In your terminal, from the project folder, run:

   ```bash
   make blackpill-flash
   ```

This one command does three small jobs in a row, all by itself:

```mermaid
flowchart LR
    A["1. Build the firmware"] --> B["2. Pack it into a file the chip wants"]
    B --> C["3. Copy it onto the board over USB"]
```

When it finishes, the board restarts and runs the firmware.

> **Have an ST-Link debug gadget instead?** You can flash with that:
> `make blackpill-flash-stlink`. You do not need it — the step above works with
> just the USB cable.

### B2. Run your own code

After flashing, a drive named **MTSCBP** appears. Open it. It has a file
**MAIN.TS** — your program.

1. Open `MAIN.TS`.
2. Change something and **save**.
3. The board reads it and runs it.

The Black Pill's built-in light is called **LED** (it sits on a pin named PC13).
One thing to know: this light is **backwards**. Sending `0` turns it **on**, and
`1` turns it **off**. That is just how this board is wired. So:

```ts
digitalWrite(LED, 0);   // light ON
digitalWrite(LED, 1);   // light OFF
```

Want a real, smooth fade? Use pin **PA0** with `analogWrite` — that pin can dim a
light smoothly. There is a ready-made example you can copy onto the board:

```bash
make blackpill-push SRC=examples/board/blackpill-blink.ts
```

### B3. See the board's messages

```bash
make blackpill-monitor
```

> **The light or drive did not appear?** Some Black Pill boards use a different
> crystal (a small timing part). If nothing shows up, see
> [Troubleshooting](#if-something-goes-wrong).

---

## Path C — no board, run it on your computer

You do not need a board to try the language. Your computer can run the *exact
same* engine. This is called the **emulator** (a pretend board on your PC).

```bash
make emu EX=examples/sum.ts
```

Swap in any file:

```bash
make emu EX=examples/blink.ts
make emu EX=examples/fizzbuzz.ts
```

This is the fastest way to learn. When it works on the emulator, it works the
same way on a real board.

---

## What can my program do?

Here is a tiny program. It sets the light to half brightness, reads a sensor,
and prints the value.

```ts
analogWrite(LED, 32768);          // set the light to half brightness
let light = analogRead(A0);       // read a sensor on pin A0
console.log("light = " + light);  // print the number
```

- The full list of hardware commands (light, fade, sensor, and more), each with
  an example, is in **[HAL.md](HAL.md)**.
- The list of TypeScript features you can use is in **[DIALECT.md](DIALECT.md)**.

---

## The whole loop, in one picture

This is what your day looks like once the board is flashed:

```mermaid
flowchart LR
    Edit[Edit MAIN.TS on the board's drive] --> Save[Save]
    Save --> Run[The board runs it right away]
    Run --> Watch[Watch the light, or read messages with monitor]
    Watch --> Edit
```

You only **build and flash** again when you change the project's own Rust code —
not when you change your TypeScript. Your TypeScript runs straight off the drive.

---

## If something goes wrong

| Problem | Try this |
|---------|----------|
| `make flash` says **RPI-RP2 not mounted** | Hold the **BOOTSEL** button while plugging the Pico in, then run it again. |
| `make blackpill-flash` says **No DFU device** | Hold **BOOT0**, tap **reset**, let go of BOOT0, then run it again. |
| The board's **drive did not appear** | Unplug and replug the USB cable. Try a different USB cable — some cables only carry power, not data. |
| You **cannot read messages** with monitor | You may have skipped Step 0 part 3. Run the `usermod` line and log out and back in. |
| **Black Pill** shows nothing at all after flashing | Your board may use an 8 MHz crystal. Open `ports/stm32/boards/blackpill/src/main.rs`, find `HSE_HZ`, and set it to match your board, then flash again. |
| You just want to **start over** | The emulator (Path C) always works and needs no board. |

---

## Where to go next

| If you want to… | Read this |
|------------------|-----------|
| See every hardware command with an example | **[HAL.md](HAL.md)** |
| Know which TypeScript features work | **[DIALECT.md](DIALECT.md)** |
| Understand how it all works inside | **[ARCHITECTURE.md](ARCHITECTURE.md)** |
| Do more with flashing, drives, and messages | **[USAGE.md](USAGE.md)** |
| Change the project itself or add a board | **[DEVELOPMENT.md](DEVELOPMENT.md)** |

Tip: in your editor, add the right "types" file so it knows the pin names and
commands as you type — `ts/types/mtsc.d.ts` for the Pico, or
`ts/types/blackpill.d.ts` for the Black Pill.
