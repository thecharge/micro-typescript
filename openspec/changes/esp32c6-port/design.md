## Context

The engine (`mtsc-core`, `mtsc-value`, `mtsc-resident`) is `no_std` and already runs on two Cortex-M ports. The ESP32-C6 is a single-core RISC-V RV32IMAC (no FPU) with a fixed-function **USB Serial/JTAG** peripheral (CDC-ACM + JTAG) — there is no USB-OTG, so the MSC edit-and-run drive used on the other boards is not available. Flashing uses `espflash` over that same USB Serial/JTAG. `esp-hal` is the `no_std` HAL.

## Goals / Non-Goals

**Goals:**
- A `riscv32imac` firmware that compiles + runs TypeScript on-chip and does CDC console I/O, proving the core on a new ISA.
- A serial loader so the program is editable without reflashing.
- `make` targets to build/flash/monitor via `espflash`.

**Non-Goals:**
- No MSC drive / FAT (the C6 has no USB-OTG). No persistence to flash in v1 (program lives in RAM; serial-upload replaces it).
- No WS2812 RGB-LED driver (the DevKitC's only "LED" is addressable on GPIO8 — out of scope for v1; the deliverable is the TS core over CDC).
- No JIT (the core interpreter only).

## Decisions

**D1 — `tagged` representation.** The C6 has no hardware float; `tagged` (used by the Pico) keeps `f64` in a boxed payload and is the right default. NaN-box would also work but tagged matches the Class-A profile and the soft-float path.

**D2 — `esp-hal` synchronous API, no async/Embassy.** Mirror the other ports' cooperative single loop: poll the USB Serial/JTAG, step the VM in bounded slices, drain output. A blocking, no-executor build keeps the port small and matches the existing firmware shape. The exact `esp-hal` version is pinned at implementation time against what builds; the USB Serial/JTAG is driven through its `embedded-io` `Read`/`Write`.

**D3 — Serial loader protocol.** Lines accumulate into a source buffer; a sentinel line (e.g. a lone `\x04`/EOT or a marker) ends the upload and triggers recompile+run. Until the first upload, a baked default program runs so the board does something out of the box. A compile error is printed and the prior module is kept.

**D4 — Flash over USB Serial/JTAG with `espflash`.** No probe needed; `espflash flash`/`monitor` use the CDC. The board auto-resets into the bootloader via the USB Serial/JTAG, so flashing is buttonless.

## Risks / Trade-offs

- **`esp-hal` API churn** → pin a known-good version and drive USB Serial/JTAG via the stable `embedded-io` traits; iterate against the compiler.
- **Soft-float is slower** on RV32 without an FPU → acceptable; correctness (IEEE-754 equivalence) is what the spec requires, not speed.
- **No persistence in v1** → a reset loses an uploaded program (the baked default returns). Flash persistence can be a follow-up once the core is proven on the board.
- **USB Serial/JTAG TX can back-pressure** when no host is reading → writes must tolerate "would block" and not hang the VM loop.

## Migration Plan

1. Land the port crate + `.cargo/config.toml` + `make` targets; build for `riscv32imac`.
2. `espflash flash --monitor`; confirm the banner + program output on the CDC.
3. Rollback = delete the port; no shared-code changes to revert.

## Open Questions

- Final `esp-hal` version and the exact USB Serial/JTAG constructor — resolved against what compiles at implementation time.
