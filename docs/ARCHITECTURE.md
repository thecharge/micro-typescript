# How MTSC-1 works inside

This page explains the parts and how they fit. It uses simple words and
diagrams.

## The big parts

```mermaid
flowchart TD
    SRC["Your TypeScript (MAIN.TS)"] --> COMP["Compiler (mtsc-resident): turns text into bytecode"]
    COMP --> MOD[".mtb module: a list of tiny instructions"]
    MOD --> VM["Engine (mtsc-core): runs the instructions"]
    VM --> HAL["HAL (mtsc-hal): the hardware driver"]
    HAL --> HW["Real chip pins, OR the fake MockHal on your PC"]
    VM --> VAL["Values (mtsc-value) + Memory (mtsc-mem)"]
```

- **Compiler** (`mtsc-resident`): reads your code letter by letter, understands
  it, and writes simple instructions (bytecode). It runs on your PC **and on the
  chip itself**.
- **Engine** (`mtsc-core`): a small machine that runs the instructions one by
  one. It is careful about time (see "It never freezes" below).
- **Values** (`mtsc-value`): how a number or a true/false is stored.
- **Memory** (`mtsc-mem`): where objects live. No slow "garbage collector".
- **HAL** (`mtsc-hal`): the set of hardware commands. Real on the chip, fake
  (recording) on your PC for tests.
- **Emulator** (`mtsc-emu`): runs the same engine on your PC.
- **Board firmware** (`ports/raspberrypi/boards/pico`): the USB drive, the
  serial port, and the real pins.

## How your edit becomes a running program

```mermaid
sequenceDiagram
    participant You
    participant Drive as USB drive (MTSCPY)
    participant Board as Pico firmware
    participant VM as Engine
    You->>Drive: Save MAIN.TS
    Drive->>Board: New file bytes arrive
    Board->>Board: Read MAIN.TS + PWMLED.TS from the FAT
    Board->>Board: Compile both on-chip
    Board->>VM: Start the program
    VM->>Board: analogWrite sets the LED; console.log sends text
    Board->>You: LED changes; text on /dev/ttyACM0
```

## Inside the compiler

```mermaid
flowchart LR
    T["Text"] --> L["Lexer: split into words/symbols"]
    L --> P["Parser: build a tree"]
    P --> Low["Lowering: write bytecode + handle classes/functions"]
    Low --> M[".mtb module"]
```

- The **lexer** turns `let x = 1 + 2;` into pieces: `let`, `x`, `=`, `1`, `+`, `2`, `;`.
- The **parser** builds a small tree that shows what means what.
- **Lowering** writes the final instructions. Classes become objects whose
  methods are stored inside them; functions become little sub-programs.

## It never freezes (real-time safety)

The engine runs a few instructions, then **stops on purpose** to let the USB and
other work happen, then continues. This is called "gas". Because of this, even
a program with `while (true) { ... }` cannot lock up the board.

```mermaid
flowchart LR
    R[Run a small batch of instructions] --> Y[Pause and let USB work]
    Y --> R
```

## Memory without pauses

Most small systems either leak memory or stop to clean up at random times.
MTSC-1 uses **arenas** (big blocks it can clear all at once) and **handles**
(safe IDs instead of raw pointers). Long-lived things use simple reference
counting. There is no surprise "stop the world" pause.

## Two places to run the same engine

```mermaid
flowchart LR
    CORE["Same engine code (mtsc-core)"] --> PC["On your PC: emulator + MockHal"]
    CORE --> CHIP["On the Pico: real HAL + USB"]
```

Because the PC and the chip run the **same** engine, if it works in the emulator
it behaves the same on the board (except real-world timing).

## Where the code lives

```
crates/mtsc-value   how values are stored
crates/mtsc-mem     arenas + safe handles
crates/mtsc-core    the engine + bytecode + .mtb files
crates/mtsc-resident the TypeScript compiler (runs on PC and chip)
crates/mtsc-hal     the hardware commands + MockHal
crates/mtsc-emu     run TypeScript on your PC
crates/mtsc-boot    UF2 (the firmware file format)
ports/.../pico      the Pico firmware (USB drive, serial, pins)
tools/              helper scripts (uf2, disk image, serial)
examples/           example programs
docs/               these guides
openspec/           the written plan and rules
```
