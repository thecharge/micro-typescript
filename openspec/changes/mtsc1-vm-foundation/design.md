## Context

MTSC-1 targets a spectrum of MCUs from RP2040 (Cortex-M0+, no FPU, 264 KB SRAM) to ESP32+PSRAM. The recurring failure mode of "TypeScript on an MCU" is treating the whole pipeline as one SRAM-resident image. MTSC-1's defining constraint is the **host/device split**: the expensive parts of compilation (full type checking, optimization, JIT stencil construction) run on the host; the device carries an interpreter, value reps, arenas, a handle table, the HAL, and a gas/Embassy loop — plus, on capable silicon, a cheap copy-and-patch JIT.

Two external contracts bound the system and are *not* owned by it: the **Embassy** cooperative async executor and the per-board **`HalTrait`** (with `BlockDevice`/`UsbStack`/`Bootloader`). Everything is written against these as traits.

Current state: greenfield. No existing crates, specs, or code. This change establishes the entire foundation across host, shared (`no_std`), and device rings.

## Goals / Non-Goals

**Goals:**
- Deterministic real-time behavior: gas-metered cooperative yield; no unbounded pause (no tracing GC on the hot path), no hang (a literal `while(true){}` cannot starve the executor or OOM).
- TypeScript fidelity: the full `tsc` type system at compile time (erased), ECMAScript runtime semantics at runtime, with honest, machine-checkable conformance tiers.
- O(1) memory reclamation via frame/block bump arenas; safe references via generation-checked handles.
- Modularity behind traits: `ValueRepr`, `Pass`, allocator/heap policy, `Backend`, `HalTrait`, `Bootloader`, `OptimizerAdapter` — all swappable; the *same bytecode* runs across FPU/non-FPU targets and across execution tiers.
- A shared-core emulator that executes the exact device dispatch semantics, enabling differential/conformance testing and a one-suite-two-targets harness.
- A CircuitPython-class developer experience: MSC drive, edit `.ts`, compile-on-save, auto-reload, safe mode, UF2 flashing.

**Non-Goals:**
- Not a whole-program tracing JIT and not an on-device type checker (the resident compiler checks only the Core dialect locally).
- Not a Node.js runtime (no runtime `npm` resolution, no filesystem beyond the HAL/FAT) and not a browser engine (no DOM, no on-device `eval`).
- Concrete per-board `HalTrait`/bootloader implementations are out of scope here (the contracts are normative; impls ship per port/board).

## Decisions

### D1. Register-based, fixed 32-bit ISA with a sliding window (Lua 5.x lineage)
Fixed-width instructions make each fetch one aligned, branch-predictor-friendly read; RK operands let binary ops take an immediate constant without a load; a sliding register window makes call/return pointer arithmetic instead of argument copying. **Alternative:** stack-based bytecode (smaller, simpler decode) — rejected because register code needs fewer dispatches per operation, which matters most on slow in-order cores. 7-bit opcode (vs Lua's 6) buys headroom for typed fast paths and handle/object ops.

### D2. Two-contract TypeScript compliance with explicit tiers
Compile-time type fidelity and runtime value semantics are verified independently because they have different MCU cost profiles. Rather than silently dropping costly features (Static TypeScript) or pretending to support them, MTSC-1 defines **Core / Extended / Host-Emu** tiers, encodes the tier in the `.mtb` header, and emits a *named compile diagnostic* for out-of-tier use. The type oracle is the real pinned `tsc`, so the type contract is whatever that release says. **Alternative:** a bespoke checker — rejected as unmaintainable and non-authoritative.

### D3. Sliding-window front-end for bounded compile memory
At most one compilation-unit window of AST is live; closed subtrees are lowered to IR and freed; only the symbol table and string intern table persist. Window sizing is by nesting depth (`MAX_NEST`, default 64) → "fits or fails" deterministically, never OOM. This discipline is what lets a resident on-device compiler exist at all. **Alternative:** full-AST compile on host only — rejected because the resident compile-on-save loop (a MUST) needs bounded device memory.

### D4. Swappable value representation behind `ValueRepr`
NaN-boxing on FPU targets (immediate doubles, zero-cost numeric hot loops); tagged union on non-FPU targets (keep integer/bool/handle in a 32-bit payload, pay f64 only when truly used — NaN-boxing would force every integer through software-f64 bit-twiddling). The two MUST be observationally identical; the emulator runs both back-to-back and diffs. **Alternative:** one universal repr — rejected; benchmarks show struct size dominates and the right encoding differs by target.

### D5. Zero-GC region memory with generation-checked handles
Bump arenas reset in O(1) on `RETURN` (frame) and `LEAVE_SCOPE` (block/iteration). Escape analysis decides arena vs heap; conservative promotion keeps it correct when the pass is off. Objects are referenced by 16-bit handles with per-region generations, so a stale handle traps deterministically (the dangling-pointer class is eliminated). Escaping/long-lived state uses **reference counting** (deterministic, pause-free) with an *opt-in* cycle collector that runs only at idle/explicit points. **Alternative:** tracing GC — rejected for unpredictable pauses; **Alternative:** raw pointers — rejected for safety.

### D6. Tiered, gas-cooperative, copy-and-patch JIT
JIT is required but selective and semantics-preserving. Baseline = copy-and-patch: stencils are built on the host by the ordinary compiler and frozen in flash; on-device JIT is `memcpy` + patch (no assembler/regalloc/IR on-device). The hard constraint: native code MUST insert **yield safepoints** at loop back-edges and non-tail calls sharing the interpreter's gas counter, or it would defeat the real-time guarantee. Monomorphic assumptions carry guards and **deoptimize** to the interpreter on violation. **Alternative:** a full on-device assembler JIT — rejected as too heavy; **Alternative:** Viper-style typed-native math — rejected because it breaks Number semantics.

### D7. One HAL, two ecosystem facades
A single async `HalTrait` is the only calling convention; CircuitPython (`board`/`digitalio`/`busio`/…) and MicroPython (`machine`) facades are TypeScript compiled to bytecode (not engine code) over that one trait. A board author implements `HalTrait` once and gets both ecosystems, so the large existing driver corpus ports with type annotations rather than rewrites. All HAL ops are async and unify with the script's `await` so the CPU sleeps on the Embassy low-power path.

### D8. Capability-driven, pluggable build (implementor-favoring)
`board.toml` → Cargo features means absent capabilities are *absent code*, not runtime-flagged dead weight (`jit="none"` drops the JIT crate and stencils entirely). `OptimizerAdapter`/`Backend` adapters let a board choose passes/ISA. A runtime capability descriptor lets the loader reject incompatible `.mtb` and lets apps branch. Every optional capability has a defined fallback (graceful degradation).

### D9. Single-source capability projection (ports architecture)
Bindings/opcodes/passes/stencils/pins are declared in Rust/CSV per port/board/extension, collected by `mtsc gen` into one **Capability Set** (`capset.json`), and projected into five consumers: firmware tables, typed `.d.ts` packages, host test facades, the emulator board model, and the reserved-namespace registry. One declaration, many consumers, zero hand-synchronization. **Alternative:** hand-written `.d.ts` + separate dispatch tables — rejected as drift-prone.

### D10. Shared-core emulator and one-suite-two-targets harness
The VM core compiles for both device and host/WASM; differences live behind traits (real HAL/Embassy vs MockHal/virtual clock/tracer). "Passes on the emulator" ⇒ "behaves identically on device" except real peripheral timing. A `Device` transport abstraction lets the *same* test suite run against `mock`, `emulator`, or a physically attached `device`, with a tolerance-aware timing matcher. Differential testing against a reference JS engine (Node/QuickJS) plus cross-tier and cross-repr diffs demonstrate (not merely assert) compliance.

## Risks / Trade-offs

- **Escape analysis unsoundness would corrupt memory** → handles carry region generations as a safety net; conservative default promotes to heap; arena reset bumps generations so stale handles trap rather than dangle.
- **JIT native code starving the executor** → mandatory yield safepoints at back-edges/calls, verified by a real-time test asserting "no back-edge without a safepoint" and 100% safepoint coverage at the safety gate.
- **NaN-box vs tagged divergence (subtle semantic drift)** → emulator runs both reps on every conformance test and diffs; `0.1+0.2` and `NaN`/`±0` are explicit property tests.
- **Resident compiler OOM on large units** → window sized by depth with `MAX_NEST`; over-budget units produce a clean diagnostic to `compile_out.txt`, never an OOM; previous good build keeps running.
- **FAT corruption from concurrent host/device writes** → single-writer invariant enforced by the supervisor; transactional wear-leveled page writes; corrupt FS detected on mount → safe mode with MSC still mounted for repair.
- **Pinned `tsc` drift breaking the dialect contract** → the `tsc` version is recorded in the release provenance and the `.mtb` producer metadata; conformance report is published per tier.
- **Scope creep of a 15-capability foundation** → capabilities are independently specced and testable; the emulator-first gate lets capabilities land incrementally behind the shared core before any hardware exists.

## Migration Plan

Greenfield — no migration. Bring-up order: (1) `mtsc-core` + `mtsc-value` + `mtsc-mem` against the `unix`/emulator port with the interpreter only; (2) host front-end/optimizer/backend producing `.mtb`; (3) emulator + differential/conformance harness as the primary gate; (4) loader/module system + HAL facades + MockHal; (5) device workflow (USB/FAT/supervisor) on the emulator; (6) per-port `HalTrait`/`Bootloader` + UF2 + first silicon via the `device` target; (7) JIT tiers gated to Class-B/C; (8) capability projection + ports tooling. Each step is provable on the emulator before hardware; rollback is per-crate/feature since absent features are absent code.

## Open Questions

- Exact `MAX_NEST` default and per-class arena/heap/code-cache pool sizes (placeholders from the spec; to be tuned against real footprint measurements).
- Whether the optimizing JIT (Tier 2) ships on-device for Class-C or stays host-AOT-only in the first release.
- Precise gas weights in Appendix B beyond the documented excerpt, validated against wall-clock inter-yield bounds on the slowest target.
- Which test262 cases form the curated Core vs Extended subsets, and the published pass-rate threshold per tier for the release gate.
- Initial set of supported ports/families for v1 (raspberrypi is the reference; espressif/ststm32/nordic ordering TBD).
