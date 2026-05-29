## Why

There is no runtime that runs full-fidelity TypeScript on a 264 KB-class microcontroller with hard real-time guarantees (no GC pauses, no hangs) while still feeling like CircuitPython (plug in, edit a file, it runs). Existing options either drop language semantics (Static TypeScript dropped prototypes), pause unpredictably (tracing GC), or never fit (whole-pipeline-in-SRAM "JS on MCU" attempts). MTSC-1 establishes the foundation: a register-based, gas-metered, zero-GC VM with a host/device compiler split, swappable value representation, a tiered copy-and-patch JIT, and a shared-core emulator that proves device behavior off-hardware.

## What Changes

- Establish the **MTSC-1 bytecode ISA**: fixed 32-bit instructions (iABC/iABx/iAsBx), 7-bit opcodes, RK operands, sliding register window calls, and the `.mtb` position-independent module container.
- Establish a **host-side compiler front-end** that converts TypeScript to IR via a *sliding-window AST* (bounded compile-time memory, full `tsc` type checking as the authoritative oracle).
- Define the **MTSC-TS dialect** contract: full-fidelity erased type system, ECMAScript runtime semantics, and explicit machine-checkable conformance tiers (Core / Extended / Host-Emu) with named compile diagnostics for out-of-tier features.
- Establish a **modular optimizer**: a pluggable, reorderable pass pipeline with declarative analysis caching, plus recognition passes (constant folding, smi/integer-range, inline-cache shape specialization, escape analysis, LICM + scope-arena placement, async lowering).
- Establish a **swappable value-representation layer** (`ValueRepr` trait) with NaN-boxing (FPU targets) and tagged-union (non-FPU targets) variants that MUST be observationally identical.
- Establish the **execution engine**: an Embassy-cooperative `async` dispatch loop with gas metering that yields on a fixed budget, sliding-window frames, typed integer fast paths, and async/await as a resumable state machine.
- Establish a **tiered JIT** (interpreter → copy-and-patch baseline → optimizing) that is gas-cooperative (yield safepoints at back-edges), semantics-preserving, and deoptimizable, gated by silicon class and executable-memory/W^X reality.
- Establish the **zero-GC memory model**: frame/block bump arenas with O(1) reset, generation-checked 16-bit handles, escape analysis, and a reference-counted long-lived heap with opt-in cycle collection.
- Establish the **HAL boundary**: a single async `HalTrait` plus CircuitPython (`board`/`digitalio`/`busio`/…) and MicroPython (`machine`) API-compatibility facades shipped as bytecode.
- Establish the **module & package system**: ES-module resolution (host == device), `mtsc.json` packages without a registry, `.mtb` loading/linking/relocation, frozen libraries, module aliases, and reserved namespaces.
- Establish the **device runtime workflow** (CircuitPython-like, **MUST**): USB MSC + CDC, FAT single-writer storage, on-device resident compile-on-save, supervisor lifecycle (`boot.ts`/`main.ts`/auto-reload/REPL), and safe mode.
- Establish **boot, flashing & OTA**: a UF2 MSC bootloader, a pluggable `Bootloader` trait for new architectures, and dual-bank A/B OTA with rollback.
- Establish **per-board capability profiles** (`board.toml` → Cargo features) and pluggable `OptimizerAdapter`/`Backend` adapters so implementors include/exclude heavy features (JIT first).
- Establish the **ports architecture & capability projection**: `ports/<vendor>/<board>` crates, a binding/opcode/pass/stencil extension model with a build-time collector, and projection of one Capability Set into firmware tables, typed `.d.ts` packages, host test facades, and emulator board models.
- Establish the **emulator & testing assurance**: a shared-core host emulator (MockHal, tracer, snapshots, both value reps), differential/cross-tier/cross-repr/conformance testing, and a seamless one-suite-two-targets (emulator/device) harness.

## Capabilities

### New Capabilities
- `bytecode-isa`: Instruction encoding, opcode table, sliding register window, constant pool, upvalues, linking/relocations, ISA extensibility, and the `.mtb` module container.
- `ts-dialect`: The exact accepted/rejected TypeScript surface, type-system fidelity + erasure, ECMAScript semantics preservation, conformance tiers, and reserved-namespace rules.
- `compiler-frontend`: Streaming lexer, sliding-window recursive-descent parser, persistent symbol/intern tables, typechecker integration, and lowering to IR under bounded memory.
- `compiler-optimizer`: SSA-lite IR, the pluggable `Pass` pipeline with analysis caching, build profiles, and the recognition/optimization passes.
- `value-representation`: The `ValueRepr` trait, NaN-box and tagged-union variants, unboxed-local rules, and the observational-equivalence requirement.
- `execution-engine`: Embassy-task run loop, gas metering and the budget yield, frame layout, dispatch, typed fast paths, async/await suspension, traps.
- `jit-tiers`: Copy-and-patch baseline JIT, optimizing JIT, gas-cooperative safepoints, deoptimization, executable-memory/W^X handling, and the `Backend` trait.
- `memory-model`: Bump arenas (frame/block), handle table + generations, escape analysis, exception unwinding, the RC long-lived heap + cycle collector, and leak/safety guarantees.
- `hal-and-facades`: The async `HalTrait` calling convention plus CircuitPython and MicroPython facade surfaces lowering to one HAL.
- `module-system`: ES-module resolution, registry-less packages, `.mtb` loader/linker, frozen libraries, dynamic import, aliases, and reserved specifiers.
- `device-runtime-workflow`: USB MSC+CDC presentation, FAT single-writer storage, resident compile-on-save, supervisor lifecycle/auto-reload/REPL, safe mode, and status feedback.
- `boot-flashing-ota`: UF2 format handling, boot-mode entry, the pluggable `Bootloader` trait, and A/B OTA with rollback.
- `capability-config`: `board.toml` capability profiles, Cargo-feature mapping, runtime capability descriptor, graceful-degradation matrix, and the `OptimizerAdapter`/`Backend` adapter contracts.
- `ports-and-projection`: Ports/boards/extension crate topology, the binding/opcode/pass/stencil declaration + collector, and projection of the Capability Set into the five consumer artifacts.
- `emulator-and-testing`: The shared-core emulator (MockHal, tracer, snapshots, dual-repr), differential/conformance/property/fuzz strategy, control gates, and the seamless emulator/device test harness.

### Modified Capabilities
<!-- None — greenfield project, no existing specs. -->

## Impact

- **New repository** structured per SYS-SPEC §9 / PORTS-SPEC §2: host crates (`mtsc-cli`, `mtsc-frontend`, `mtsc-ir`, `mtsc-opt`, `mtsc-backend`, `mtsc-emu`, `mtsc-conf`), shared `no_std` crates (`mtsc-core`, `mtsc-value`, `mtsc-mem`, `mtsc-jit`, `mtsc-stencils`, `mtsc-loader`, `mtsc-resident`, `mtsc-runtime`, `mtsc-hal`, `mtsc-fs`, `mtsc-usb`, `mtsc-boot`, `mtsc-bindings`, `mtsc-shared-module`), and device crates (`mtsc-port-*`, `mtsc-board-*`, `mtsc-port-unix`).
- **Languages/toolchains**: Rust (`no_std` engine + std host) and TypeScript (dialect, stdlib, facades, `@mtsc/*` packages, test harness). Pinned `tsc` release as the type oracle.
- **External contracts the VM is written against (not owned)**: the Embassy cooperative executor and the per-board `HalTrait`/`BlockDevice`/`UsbStack`/`Bootloader` implementations.
- **Footprint budget**: interpreter-only engine targets MicroQuickJS/Espruino class (~10 KB RAM working set, ~100 KB ROM); JIT adds flash (stencil library) + bounded evictable RAM (code cache).
- **CI/assurance**: emulator-first gates (unit, conformance, differential, property, workflow), plus release-gate HIL on a board farm, soak, and reproducibility/provenance records.
