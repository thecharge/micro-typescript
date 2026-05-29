# CLAUDE.md — MTSC-1

Operational guide for AI-assisted development in this repository. Read this first, then the spec section relevant to your task. This file is the short form; `docs/spec/MTSC-1-Engineering-Handbook.md` is the full reference.

## What this project is
MTSC-1 is a register-based, 32-bit-bytecode virtual machine that runs **TypeScript** on microcontrollers, with a copy-and-patch JIT, O(1) arena memory, an Embassy-cooperative execution loop, a CircuitPython-style mass-storage edit-and-run workflow, and a ports/boards architecture. The engine is `no_std` Rust; the compiler front-end, stdlib, facades, and test harness are TypeScript.

## Golden rules (do not violate)
1. **Specs are authoritative.** Before changing behavior, read the relevant spec (`docs/spec/`): VM (engine), SYS (system/workflow/boot), PORTS (boards/projection/test), DIALECT (what TS is supported). If your change alters documented behavior, **edit the spec in the same PR**.
2. **Never break these invariants** (each has tests that will fail; do not weaken the tests to pass):
   - **Gas/yield:** every loop back-edge and call has a yield safepoint; nothing runs more than the gas budget between Embassy yields (VM §7.5/§7A.4).
   - **No panic on OOM:** arena/heap/handle/stack exhaustion is a *catchable* error, never a panic or UB (SYS §7B.3).
   - **Semantics preservation:** integer fast paths and JIT output are observationally identical to the interpreter; numbers stay IEEE-754 (VM §7.4/§7A.5, DIALECT §9).
   - **W^X:** JIT writes to the executable region with the cache/barrier sequence; never executes from the data heap (VM §7A.6).
   - **Single-writer FS:** host and device never write the filesystem simultaneously (SYS §4.2).
3. **Emulator-first.** Prove changes on the emulator before hardware. HIL is for timing, not correctness.
4. **No silent failure.** Out-of-tier or unsupported dialect features are compile errors with a named reason (DIALECT §8). Runtime errors are typed and surfaced.
5. **Footprint matters.** Don't regress flash/RAM; if you must, say why in the PR.

## Commands
```bash
mtsc ci                      # full local gate: fmt+lint+spell+check+build+test+cov+size
mtsc fmt        / mtsc lint  / mtsc spell      # rustfmt+dprint / clippy+eslint / typos+cspell
mtsc check                   # full tsc --noEmit on dialect/stdlib/facades
mtsc build --board pico2     # build engine for a board   |  mtsc build src/main.ts  → .mtb
mtsc test                    # TS suites on the emulator (mock/emulator backends)
mtsc test --conformance      # test262 subset + differential vs Node/QuickJS
cargo nextest run            # host Rust tests   |  cargo test = on-target via embedded-test
mtsc cov / mtsc size         # coverage (cargo-llvm-cov + vitest v8) / footprint
mtsc emu --board pico2 --trace   # full-device emulator with instruction/HAL trace
mtsc flash --board pico2     # build + flash firmware (probe-rs / UF2)
mtsc deploy                  # push app .mtb/.ts to the MSC drive (auto-reload)
```
Debug on target: `cargo embed` (probe-rs DAP + defmt-rtt logs). Off target: `mtsc emu --trace` (time-travel + snapshots).

## Repo map
```
docs/spec/        normative specs (VM, SYS, PORTS, DIALECT, HANDBOOK)
docs/adr/         architecture decision records
shared-bindings/  typed API contract (→ .d.ts)        shared-module/  portable facade logic
ports/<family>/   common-hal (HalTrait/BlockDevice/UsbStack/Bootloader) + boards/<board>/ + extensions/
ports/unix/       host/emulator port (WASM core) — the local-test target
crates/           mtsc-core, -value, -mem, -jit, -stencils, -loader, -resident, -runtime, -hal, -fs, -usb, -boot
toolchain/        mtsc-frontend, -ir, -opt, -backend, -emu, -conf, mtsc-cli
xtask/            workspace automation (the real implementation behind `mtsc …`)
examples/<board>/ compiled + emulator-run in CI
```
Dependency direction: `device → port → shared`; `host → shared`; **shared never imports host**; boards select features, never fork logic.

## How to do common tasks
- **Add a board:** new `ports/<family>/boards/<board>/` with `board.toml` (capabilities) + `pins.csv` + small `board.rs`; run `mtsc gen --board <board>` to project `@mtsc/board-<board>` types/host/emulator model (PORTS §5). No engine edits.
- **Add a port (new MCU family):** implement `HalTrait`, `BlockDevice`, `UsbStack`, `Bootloader` (SYS §5.4); declare `common-hal` bindings with `#[mtsc_binding]`; run conformance/differential in the emulator then on first silicon.
- **Add a HAL binding/intrinsic:** `#[mtsc_binding]`/`#[mtsc_intrinsic]` in shared-bindings or a port; the `.d.ts` signature derives from the Rust signature (non-mappable types are a build error). It auto-projects into board type packages (PORTS §3.1).
- **Add a JIT-accelerated op (extension):** the triple — `#[mtsc_opcode_ext]` (interpreter handler) + `#[mtsc_pass]` (optimizer recognizer) + `#[mtsc_stencil]` (build-time JIT stencil); capability-gated so it degrades to the core lowering when absent (VM §5.8, PORTS §3.3).
- **Add an optimizer pass:** implement `Pass` with `requires`/`invalidates`; register in the relevant `OptimizerAdapter` profile (VM §4.2, SYS §7). Must be droppable without correctness loss.
- **Change the dialect:** update DIALECT, add a conformance test (incl. the negative test if it's ⛔/🟡), wire the diagnostic, update the stdlib `.d.ts`.

## Conventions
Conventional Commits; PRs reference the spec section + requirement id and state coverage/size impact. Rust: no `unwrap`/`expect`/`panic` in engine/runtime paths (clippy-denied); every `unsafe` has a `// SAFETY:` note and triggers the unsafe-review gate. TS: `strict`, no DIALECT-⛔ constructs (eslint-enforced), no Node/DOM globals.

## When unsure
Prefer adding a test on the emulator that demonstrates the intended behavior, run `mtsc ci`, and cite the spec section in the PR. If a change seems to require weakening an invariant in the Golden Rules, stop and raise it in an ADR instead.
```