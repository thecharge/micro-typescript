# Working on MTSC-1 (the development process)

This page is for people who want to **change the project itself**, not just
write TypeScript for the board.

## Set up once

```bash
rustup target add thumbv6m-none-eabi   # the Pico's CPU
# (clippy, rustfmt come with the toolchain)
```

## The everyday loop

```mermaid
flowchart LR
    Edit[Edit Rust or TS] --> Emu[make emu / cargo test]
    Emu --> Flash[make reflash]
    Flash --> Watch[make monitor on real board]
    Watch --> Edit
```

Most work is checked on your PC first (fast). The board is only needed to check
real timing and real pins.

## Common commands

```bash
make ci            # everything CI checks: format, lint, spell, deps, tests, firmware, uf2
make test          # run the host tests
make emu EX=f.ts   # run one TypeScript file on the emulator
make examples      # run all examples on the emulator
make firmware      # build the Pico firmware
make reflash       # reboot the board to BOOTSEL over USB, then flash (no button)
make monitor       # read the board's serial output
make dev-run SRC=f.ts  # copy a file to the board and watch the result
```

## How we plan work: OpenSpec

This project is **spec-driven**. Before code, we write a *change* in
`openspec/changes/<name>/` with three things:

```mermaid
flowchart LR
    P[proposal.md: why + what] --> S[specs: rules with examples]
    S --> T[tasks.md: checklist]
    T --> Code[then we write code]
```

Check a change is well-formed:
```bash
openspec validate <change-name> --strict
openspec list
```

Two changes exist: `mtsc1-vm-foundation` (the whole VM/toolchain plan) and
`pwm-led-dialect` / `full-hal-and-docs` (the dialect, HAL, and docs work).

## Rules we keep

- **Shared code never depends on host-only code.** A script checks this:
  `cargo run -p xtask -- deps`.
- **No panics in the engine.** Errors are returned, not crashed.
- **Tests first where possible.** Each HAL command and language feature has an
  emulator test.
- **Docs match the code.** If behavior changes, the docs/specs change too.

## How to add a new hardware command (HAL op)

```mermaid
flowchart TD
    A["1. Add an id in mtsc-core/src/halop.rs"] --> B["2. Handle it in MockHal (mtsc-hal)"]
    B --> C["3. Add a built-in name in mtsc-resident (hal_builtin table)"]
    C --> D["4. Add an emulator test"]
    D --> E["5. Implement it on the board (ports/.../pico)"]
    E --> F["6. Document it in docs/HAL.md + ts/types/mtsc.d.ts"]
```

The argument is packed into one number (for example `pin * 65536 + duty`) so it
fits the single-argument HAL call. The MockHal unpacks it the same way.

## How to add a new board

```mermaid
flowchart TD
    A["Make a folder ports/<vendor>/boards/<name>"] --> B["board.toml: chip + memory + features"]
    B --> C["pins.csv: pin names"]
    C --> D["board.rs / main.rs: USB, clocks, and the HAL for that chip"]
    D --> E["Add its pin names to mtsc-resident board_const + a .d.ts"]
```

Today only the Pico (RP2040) is implemented. Adding the RP2350 or an ESP32 means
writing the HAL for that chip behind the same `HalTrait`.

## Running the firmware build by hand

```bash
cd ports/raspberrypi/boards/pico
cargo build --release
# then from the repo root:
make uf2     # turn the ELF into a UF2 file
make flash   # copy it to a board in BOOTSEL
```

The firmware is its own little workspace and only builds for the Pico's CPU, so
`cargo test --workspace` at the top does **not** try to build it for your PC.
