# Development — how the project is built and worked on

This page is for people who want to **change the project itself** (the engine,
a board port, or the TypeScript it understands), not just write `.ts` for a
board. It explains the parts, the everyday loop, and exactly where to make each
kind of change.

For running/flashing/debugging commands, see **[USAGE.md](USAGE.md)** and
**[DEBUG.md](DEBUG.md)**. For what is still unbuilt, see
**[WORK-BREAKDOWN.md](WORK-BREAKDOWN.md)**.

## Golden rule of the workflow: one command per job

Never run a raw `cargo`, `dfu-util`, or `python` line by hand — there is a `make`
target for every job, and they handle the fiddly flags for you. `make help`
lists them all. The important ones for development:

```bash
make build      # build all host/shared crates
make test       # run the whole host test suite
make ci         # the full gate (fmt + lint + spell + deps + test + firmware + uf2)
make emu EX=f.ts        # run one TS file on the PC emulator
make examples           # run every example on the emulator
make firmware           # build the Pico firmware
make blackpill-firmware # build the Black Pill firmware
make devices            # see which boards are plugged in
```

## Set up once

```bash
rustup target add thumbv6m-none-eabi      # the Pico's CPU (RP2040, Cortex-M0+)
rustup target add thumbv7em-none-eabihf   # the Black Pill's CPU (STM32F411, Cortex-M4F)
make debug-tools                          # only if you will use an ST-Link (see DEBUG.md)
```

## The everyday loop

```mermaid
flowchart LR
    Edit[Edit Rust or TS] --> Emu["make test / make emu"]
    Emu --> Flash["make reflash (Pico) / make blackpill-flash-cdc"]
    Flash --> Watch["make monitor on the real board"]
    Watch --> Edit
```

**Prove every change on the emulator first** — it runs the exact same engine, so
if it is right on the PC it behaves the same on the board (except real-world
timing). The board is only needed to check timing and real pins.

## Repo map (three rings)

The dependency rule: `device → port → shared`; `host → shared`; **shared never
imports host**; boards select features, they never fork logic. A script enforces
it: `make deps`.

```
crates/                         (shared + host Rust)
  mtsc-value     how a value (number/bool/handle) is stored — tagged or NaN-box
  mtsc-mem       arenas (O(1) reset) + the safe handle table
  mtsc-core      the engine: bytecode ISA, the run loop, the .mtb module, HAL op ids
  mtsc-resident  the on-device TypeScript compiler (lexer → parser → lower)
  mtsc-hal       the hardware-command trait + MockHal (the fake HAL for tests)
  mtsc-emu       runs the engine on your PC (the emulator)
  mtsc-boot      the UF2 firmware-file format
  mtsc-ir, -opt, -backend, -jit, -stencils, -loader, -runtime, -fs, -usb,
  mtsc-bindings, -shared-module, -cli, -frontend, -conf, -port-unix
                 → STUBS today (4–5 lines). These are the next big areas to build
                   (IR/optimizer, JIT, module system, ports tooling). See WORK-BREAKDOWN.
ports/<vendor>/boards/<board>/  each board's firmware (its own cargo workspace)
toolchain/, xtask/              build automation behind the `make` commands
ts/types/                       the .d.ts files your editor reads
examples/                       example programs
openspec/                       the written plan and the rules (specs)
```

---

# Part 1 — The core engine

The engine is `no_std` Rust. It already runs a full interpreter; the optimizer
and JIT are not built yet.

### How a program runs

```mermaid
flowchart LR
    SRC["MAIN.TS"] --> C["mtsc-resident: compile to bytecode"]
    C --> M[".mtb module (instructions + constants)"]
    M --> VM["mtsc-core: the run loop"]
    VM --> HAL["mtsc-hal: a hardware command"]
    VM --> MEM["mtsc-mem: arenas + handles"]
    VM --> VAL["mtsc-value: numbers/bools/objects"]
```

- **`mtsc-value`** — two ways to store a value, chosen per board by a cargo
  feature: `tagged` (no FPU, the Pico) and `nanbox` (FPU, the Black Pill). Both
  must give **identical** results — there is a cross-representation test.
- **`mtsc-mem`** — bump **arenas** that reset in O(1) (no slow garbage
  collector), and a **handle table** (safe IDs, not raw pointers). Out-of-memory
  is a *catchable error, never a panic*.
- **`mtsc-core`** — the heart:
  - `isa.rs` — the 32-bit instruction format and opcodes.
  - `vm.rs` — the `run_slice` loop with **gas**: it runs a few instructions then
    stops on purpose so USB and other work can happen. This is why a
    `while(true){}` cannot freeze the board.
  - `module.rs` — the `.mtb` file (header with `Tier` + value-repr, constants,
    prototypes). `Tier` is `Core | Extended | HostEmu`.
  - `halop.rs` — the numbered list of hardware commands (the contract between the
    compiler, the engine, and every board).

### Change the engine: add a hardware command (HAL op)

This is the most common engine change. A HAL call carries **one** `f64` argument,
so several values are packed into it. Five places, in order:

```mermaid
flowchart TD
    A["1. mtsc-core/src/halop.rs: add an id"] --> B["2. mtsc-resident lower.rs: add to hal_builtin (name + how args pack)"]
    B --> C["3. mtsc-hal MockHal: decode + record/return it (for tests)"]
    C --> D["4. mtsc-emu test: prove it on the PC"]
    D --> E["5. each board's firmware: handle the id (gpio.rs/adc.rs/bus.rs/main.rs)"]
    E --> F["6. ts/types/*.d.ts: declare it so editors know it"]
```

**Worked example (a real bug we hit):** `now()` existed as an op (`halop::NOW`)
and the firmware handled it, but it was **missing from `hal_builtin` and the
`.d.ts`**, so the on-chip compiler rejected `now()`. The fix was step 2 + step 6
+ a test. **Lesson: a HAL op is not usable until it is in `hal_builtin` *and* the
`.d.ts`.**

The argument packing lives in `hal_builtin` as `(op, &[(arg_index, multiplier)])`
and the firmware/MockHal unpack with the same multipliers. Example:
`i2cConfig(bus, sda, scl, freq)` packs as `bus*2^40 + sda*2^32 + scl*2^24 + freq`.

### The optimizer and JIT (not built yet)

`crates/mtsc-ir`, `-opt`, `-backend`, `-jit`, `-stencils` are stubs. The plan
(foundation §8/§9) is an SSA-lite IR → optimizer passes → a copy-and-patch JIT.
**Important constraint:** neither current board has an executable region
(`board.toml` says `exec_region = "none"`), so the on-device JIT cannot be tested
on the Pico or Black Pill yet — it needs a JIT-capable target first. See
WORK-BREAKDOWN.md (decision D1). The *host* pieces (IR, passes, host-AOT) can be
built and tested now.

---

# Part 2 — Ports and boards

A port is the thin firmware layer for one chip family. The engine, dialect, and
compiler **never change per board.** Only two things vary: the **HAL** (how a
command touches the silicon) and the **pin names**.

### A board's files

```
ports/<vendor>/boards/<board>/
  Cargo.toml          its own workspace; picks the value-repr feature + chip HAL
  .cargo/config.toml  the CPU target + linker flags
  memory.x            flash/RAM layout
  board.toml          capabilities (chip, value_repr, fpu, peripherals, usb)
  pins.csv            pin names → the number the HAL uses
  src/main.rs         clocks, USB, the compile-on-save + VM-step loop
  src/gpio.rs         GPIO by register (any pin by number)
  src/adc.rs          ADC + temperature by register
  src/bus.rs          I2C/SPI/UART by register
  src/fat12.rs        the read side of the FAT12 RAM disk
```

Two boards exist: **Pico (RP2040)** — `tagged`, `thumbv6m`, Class-A; and
**Black Pill (STM32F411)** — `nanbox`, `thumbv7em`, Class-B (FPU). The Black Pill
is the worked example of a *second* chip.

### How the firmware loop works

`main.rs` runs one loop that, every pass: polls USB, serves the mass-storage
drive (so the host can read/write files), and — every few milliseconds — steps
the VM a little (bounded gas). When the host saves a file, the loop recompiles it
on-chip and starts a fresh VM. This is why USB must be polled often: if the VM
ran too long between polls, the host would drop the device.

### The HAL is register-level, by pin number

The typed `rp2040-hal`/`stm32f4xx-hal` pin objects fix a pin at compile time, but
MTSC lets a *runtime number* pick a pin. So the HAL uses **raw registers**:
`gpio.rs` (MODER/BSRR/IDR or SIO/PADS), `adc.rs`, `bus.rs` (I2C/SPI/UART). Every
busy-wait is **time-bounded** so a missing device returns 0 and never hangs.

### Per-board pin names (the one shared change a board makes)

Pin names are **not** hard-coded. They live in a small map:

- `crates/mtsc-resident/src/lib.rs` → `pins::pico()` and `pins::blackpill()`.
- The compiler entry point is `compile_with_board(src, resolver, &BoardPins)`;
  each firmware passes its own map. An unknown name is a clean `undefined
  variable` error, never a silent default.
- A pin is just a number to the HAL. STM32 encodes it `port*16 + pin` (PC13 = 45);
  the Pico uses the raw GPIO number.

### USB modes and a real silicon limit

- **Pico:** composite **MSC drive + CDC serial** at once. Flash with UF2
  (`make flash`).
- **Black Pill:** the STM32F411 OTG-FS has only 4 endpoints, so it does **MSC or
  CDC, not both.** Two builds, selected by a cargo feature: default = MSC drive
  (`make blackpill-flash`), `--features cdc-only` = serial (`make
  blackpill-flash-cdc`). Flash over **DFU** (`dfu-util`) or an ST-Link.
  (The MSC read path is currently buggy on real silicon — see DEBUG.md.)

### How to add a new board

```mermaid
flowchart TD
    A["ports/<vendor>/boards/<name>/ with board.toml + pins.csv"] --> B["src/main.rs: clocks, USB, the compile+VM loop for that chip"]
    B --> C["src/gpio.rs / adc.rs / bus.rs: that chip's registers"]
    C --> D["mtsc-resident pins::<board>() + an emulator Board preset"]
    D --> E["ts/types/<board>.d.ts + a Makefile target group"]
```

No engine edits. Adding the RP2350 or an ESP32 is the same shape: write that
chip's HAL + a pin map. Check the chip compiles the engine:

```bash
cargo check -p mtsc-core -p mtsc-resident --target <triple> \
  --no-default-features --features mtsc-core/<tagged|nanbox>
```

---

# Part 3 — The TypeScript front-end (the dialect)

`mtsc-resident` is the compiler. It runs **on your PC and on the chip itself**,
turning TypeScript text into `.mtb` bytecode within bounded memory.

### The pipeline

```mermaid
flowchart LR
    T["source text"] --> L["lexer.rs: words/symbols (Tok)"]
    L --> P["parser.rs: build a tree (ast.rs)"]
    P --> Low["lower.rs: write bytecode + handle classes/functions"]
    Low --> M[".mtb module (Tier::Core)"]
    P -. rejects .-> D["dialect.rs: named, reasoned error"]
```

- `lexer.rs` — turns text into tokens; keywords vs identifiers; tracks line/col.
- `parser.rs` — recursive-descent + operator precedence; **bounded nesting**
  (`MAX_NEST`) so deep input is a clean error, not a stack overflow.
- `ast.rs` — the tree node types.
- `lower.rs` — writes bytecode; classes become objects whose methods are stored
  inside them; the `hal_builtin` table lives here.
- `dialect.rs` — the **conformance tiers** (`Core | Extended | HostEmu`) and the
  **named diagnostics**. Anything outside Core is rejected by name and reason —
  never silently accepted (a golden rule). The resident compiler emits **Core
  only**.
- `error.rs` — `CompileError` with a position and message.

### What the dialect supports today

Numbers, booleans, strings, `undefined`; `let`/`const` (type annotations parsed
then erased); `+ - * / % **`, comparisons, `! && ||`; `if/else`, `while`, blocks,
`return`; functions + recursion; **classes** (`new`, `this`, methods); `import`
between files; and all the HAL built-ins. Full list: [DIALECT.md](DIALECT.md).

### Change the dialect: add a language feature

```mermaid
flowchart TD
    A["lexer.rs: a new token (only if it's a new keyword/symbol)"] --> B["parser.rs: parse it into an ast.rs node"]
    B --> C["lower.rs: emit bytecode for the node"]
    C --> D["a test in mtsc-resident/tests or an emulator test"]
    D --> E["DIALECT.md + the .d.ts if it adds a name"]
```

If a feature is **not** supported, do not let it become a confusing parse error —
add it to `dialect.rs` so the user gets a named reason (e.g. *"the 'for' loop is
an Extended-tier feature… use 'while'"*). Fixtures live in
`crates/mtsc-resident/tests/dialect_tiers.rs`.

### The full type-checker (not built yet)

Type annotations are currently **parsed and ignored** — the board does not check
types. The plan (foundation 6.5) is a host-side `tsc` oracle that checks types
with the real TypeScript compiler and records public types, while the device
keeps doing lightweight local inference. Node is already used by the differential
tests, so this is wiring, not a blocker.

### The stdlib / facades (not built yet)

`shared-module` and the CircuitPython/MicroPython facades (foundation §10) are
not authored yet. They will be TypeScript that lowers to the same HAL trait.

---

# Spec-driven development (OpenSpec)

This project writes the spec **before** the code. Work lives in
`openspec/changes/<name>/` as `proposal.md` + `design.md` + `specs/` + `tasks.md`.

```mermaid
flowchart LR
    P["proposal: why + what"] --> S["specs: rules with WHEN/THEN scenarios"]
    S --> T["tasks: an atomic checklist"]
    T --> Code["then write code, ticking tasks"]
    Code --> Arch["openspec archive <name>  (merges specs into openspec/specs/)"]
```

```bash
openspec list                         # active changes + progress
openspec validate <change> --strict   # check a change is well-formed
openspec archive <change>             # when its tasks are done
```

When you change documented behavior, **edit the spec in the same change.** If a
change would weaken a golden-rule invariant, stop and write an ADR instead.

# Rules we keep (each has tests; do not weaken them)

- **Shared never imports host** (`make deps`).
- **No panic in the engine/runtime** — errors are returned, not crashed; OOM is catchable.
- **Gas/yield safepoints** on every loop back-edge and call — nothing freezes the board.
- **Same results everywhere** — `tagged` and `nanbox`, interpreter and (future) JIT, must match.
- **No silent failure** — unsupported features are named compile errors (`dialect.rs`).
- **Tests first where possible**, on the emulator.
- **Docs match the code** — if behavior changes, the docs/specs change too.
