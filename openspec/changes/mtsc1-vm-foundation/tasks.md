<!-- Blocker legend (added 2026-05-30 triage; see docs/WORK-BREAKDOWN.md).
     Tasks with no tag are host-only and startable now.
     **[HW]**      needs a physical board / bus device / analyzer.
     **[DECIDE]**  needs a decision before it can be done well (see the doc).
     **[RESOURCE]** needs a tool/runtime to be installed (Node+tsc, wasm32, …).
     **[DEP: x]**  best done after task x. -->

## 1. Workspace & repository scaffolding

- [x] 1.1 Create the Cargo workspace with the three rings (host/shared/device) and empty crate stubs per SYS-SPEC §9 / PORTS-SPEC §2 (`mtsc-core`, `mtsc-value`, `mtsc-mem`, `mtsc-jit`, `mtsc-stencils`, `mtsc-loader`, `mtsc-resident`, `mtsc-runtime`, `mtsc-hal`, `mtsc-fs`, `mtsc-usb`, `mtsc-boot`, `mtsc-bindings`, `mtsc-shared-module`, `mtsc-cli`, `mtsc-frontend`, `mtsc-ir`, `mtsc-opt`, `mtsc-backend`, `mtsc-emu`, `mtsc-conf`, `mtsc-port-unix`)
- [x] 1.2 Set up `rust-toolchain.toml` (MSRV pin), `rustfmt.toml`, `clippy.toml`, and the `/.config` root (eslint, dprint, typos, cspell, `tsconfig.base.json`)
- [x] 1.3 Add the `cargo xtask` automation crate and `mtsc fmt`/`lint`/`spell`/`ci` wrappers
- [x] 1.4 Add the TypeScript workspace (dialect/stdlib/facades/harness) with the pinned `tsc` version and the canonical tsconfig
- [x] 1.5 Enforce dependency-graph acyclicity ("shared never imports host", "boards select features only") as a CI check

## 2. Bytecode ISA & module container

- [x] 2.1 Define the fixed 32-bit instruction encoding (iABC/iABx/iAsBx, 7-bit op, RK operands) and a decoder with single mask/shift field extraction
- [x] 2.2 Implement the `.mtb` container reader/writer (header magic/version/tier/flags/repr_mode, constant pool, prototypes, relocations, optional debug)
- [x] 2.3 Implement the constant pool and interned, length-prefixed immutable UTF-8 string table
- [x] 2.4 Implement the core opcode set definitions and the sliding register window CALL/RETURN semantics
- [ ] 2.5 Implement upvalue descriptors and the open/closed upvalue mechanism
- [x] 2.6 Implement the single-pass linker and relocation patching (forward references by slot id)
- [x] 2.7 Implement the extension opcode range with a registered handler table and clean trap on unknown opcodes
- [x] 2.8 Unit-test the decoder, encoder round-trip, and module container against golden bytes

## 3. Value representation

- [x] 3.1 Define the `ValueRepr` trait (construction/inspection/semantics methods)
- [x] 3.2 Implement the NaN-boxing variant (immediate doubles, masked payload decode) behind a feature
- [x] 3.3 Implement the tagged-union variant (inline i32/bool/handle, boxed f64) behind a feature
- [x] 3.4 Implement ECMAScript truthiness and `strict_eq` for both variants
- [x] 3.5 Add a cross-representation equivalence test scaffold (run the same module under both, diff results)

## 4. Memory model

- [x] 4.1 Implement bump arenas with O(1) reset and a build-time preallocated arena pool
- [x] 4.2 Implement arena-per-frame acquisition and wholesale reset on RETURN
- [x] 4.3 Implement block-scoped arenas with nesting marks (ENTER_SCOPE/LEAVE_SCOPE)
- [x] 4.4 Implement the 16-bit handle table with `{ptr, generation, layout}` entries and generation validation on every dereference
- [x] 4.5 Implement the reference-counted long-lived heap behind a trait, with an opt-in (non-preemptive) cycle collector
- [ ] 4.6 Implement exception unwinding that resets each frame's arena and runs `finally` before release
- [x] 4.7 Implement bounded pools with catchable `OutOfMemory`/`StackOverflow` (no panic)
- [x] 4.8 Add memory instrumentation hooks (arena high-water, escape-promotion counts, handle occupancy)

## 5. Execution engine

- [x] 5.1 Implement the frame layout and contiguous frame-stack arena with O(1) push/pop
- [x] 5.2 Implement the `run_slice` dispatch loop with single aligned fetch and the `Slice` return enum
- [x] 5.3 Implement gas metering with the data-defined cost table and the budget yield guarantee
- [x] 5.4 Implement all core opcodes (data movement, IEEE arithmetic, comparison/logic, control flow, object/array/handle ops, scoping)
- [x] 5.5 Implement typed integer fast paths (IADD/ISUB/IMUL) with range check and f64 overflow fallback
- [ ] 5.6 Implement async/await as a resumable state machine (persistent slots, AWAIT/RESUME, `Awaiting` future bridge)
- [x] 5.7 Implement clean traps (bad handle, tier violation, stack overflow) distinct from language exceptions
- [ ] 5.8 Wire the VM as an Embassy-cooperative `async` task loop (and the host/`unix` step-driver equivalent)

## 6. Compiler front-end (host + resident)

- [x] 6.1 Implement the streaming, pull-based lexer with a fixed O(1) lookahead ring and 32-bit interning
- [x] 6.2 Implement the recursive-descent, operator-precedence parser emitting closed subtrees
- [ ] 6.3 Implement the bounded window buffer sized by `MAX_NEST` with clean over-depth error and panic-mode recovery
- [ ] 6.4 Implement the persistent symbol/declaration table (slot ids) and string intern table surviving across windows
- [ ] 6.5 Integrate the full `tsc` type-check oracle on the host and record public types at window close **[RESOURCE]** (pinned `tsc` on the host; Node is already used by 17.4, so this is setup not a blocker)
- [ ] 6.6 Implement layout lowering (field order/count/per-field repr tag) and generic erasure to layout
- [x] 6.7 Implement the resident lightweight device checker (Core dialect local inference) sharing `.mtb` output

## 7. MTSC-TS dialect enforcement

- [x] 7.1 Implement the conformance-tier classification table (Core/Extended/Host-Emu) for every runtime feature — `mtsc-resident/src/dialect.rs` (`Availability` + `classify_keyword`/`classify_global`); the resident compiler emits `Tier::Core` modules only.
- [x] 7.2 Implement named diagnostics for out-of-tier and always-unsupported features (with reason text) — parser names `for`/`do`/`switch`/`try`/`async`/`var`/array/object/template forms; lowering names forbidden globals/built-ins (`window`/`Map`/`eval`/…) instead of "undefined variable".
- [x] 7.3 Implement reserved-namespace and restricted-global enforcement (no shadow/redefine/alias)
- [x] 7.4 Author the dialect conformance fixtures (accepted, rejected-with-named-diagnostic) per tier — `mtsc-resident/tests/dialect_tiers.rs` (13 cases: Core accepted; each out-of-tier form rejected by name).

## 8. Middle-end IR & optimizer

- [ ] 8.1 Define the SSA-lite, register-based IR in basic blocks with explicit block parameters and control flow
- [ ] 8.2 Implement the `Pass` trait, the analysis cache, and declarative `requires`/`invalidates` invalidation
- [ ] 8.3 Implement build profiles (`-O0`/`-Os`/`-O2`) as ordered pass lists
- [ ] 8.4 Implement constant folding/algebraic simplification (IEEE-correct), smi/integer-range recognition, and inline-cache shape specialization
- [ ] 8.5 Implement escape analysis (frame-local/block-local/escaping) with conservative promotion
- [ ] 8.6 Implement DCE/DSE/CSE/copy-propagation, LICM + induction-variable simplification, and scope-arena placement
- [ ] 8.7 Implement linear-scan register allocation into the ISA register window (spills as frame slots)
- [ ] 8.8 Implement late async lowering producing labeled suspend points with explicit live-sets
- [ ] 8.9 Implement the IR → bytecode lowering/assembler (near-1:1) correct against unoptimized IR

## 9. JIT tiers

- [ ] 9.1 Define the `Backend` trait and the hot-counter promotion mechanism (threshold at gas checks)
- [ ] 9.2 Implement host-side stencil construction and the per-ISA stencil library packaging (Thumb-2 first)
- [ ] 9.3 Implement the on-device copy-and-patch baseline JIT (memcpy + hole patching, continuation/tail fall-through) **[HW][DECIDE]** — no existing board can run it: both Pico and Black Pill have `exec_region = "none"` / `jit = "none"`. Needs a JIT-capable target first (see the DECIDE note in docs/WORK-BREAKDOWN.md: enable an exec region on the Black Pill as the Thumb-2 target, or add an RP2350 port).
- [ ] 9.4 Implement mandatory yield safepoints at back-edges and non-tail calls sharing the interpreter gas counter **[DEP: 9.7]** (the safepoint logic can be built and tested against the host-AOT path before any on-device JIT)
- [ ] 9.5 Implement guards, deopt side tables, and bail-to-interpreter at the matching pc **[DEP: 9.7]** (host-AOT first)
- [ ] 9.6 Implement the bounded, LRU-evictable code cache and the executable region/W^X cache-maintenance sequence **[HW][DECIDE: 9.3]** — W^X/cache-maintenance can only be proven on a board with an executable region
- [ ] 9.7 Implement the optimizing (Tier 2) path reusing the §8 pipeline (unboxing, IC inlining, LICM) — host-AOT first
- [ ] 9.8 Add cross-tier differential tests (interpret vs JIT identical output; safepoint-coverage assertion)

## 10. HAL boundary & ecosystem facades

- [x] 10.1 Define the async `HalTrait` (GPIO/I2C/SPI/UART/ADC/PWM/pin_alias/now) and the `HALCALL` dispatch convention
- [x] 10.2 Implement `MockHal` with scriptable peripherals and an assertable HAL call trace
- [ ] 10.3 Author the CircuitPython facades (`board`/`digitalio`/`busio`/`analogio`/`pwmio`/`microcontroller`) as TS → bytecode over the trait
- [ ] 10.4 Author the MicroPython `machine` facade as TS → bytecode over the same trait
- [ ] 10.5 Implement compile-time pin aliasing with runtime `pin_alias` fallback

## 11. Module & package system

- [ ] 11.1 Implement the deterministic resolution algorithm (relative/alias/reserved/bare) identical on host and device
- [ ] 11.2 Implement the `.mtb` loader/linker (header validation, prototype mapping, cross-module reloc, native-section mapping, top-level init)
- [ ] 11.3 Implement `mtsc.json` package handling and drop-in `/lib` distribution (no registry, no on-device solver)
- [ ] 11.4 Implement frozen-library baking into firmware and frozen-table-first lookup
- [ ] 11.5 Implement module aliases (manifest-authoritative, baked device alias table) and import cycles (live bindings, partial records)
- [ ] 11.6 Implement capability-gated dynamic `import()`

## 12. Storage, USB, boot & OTA

- [ ] 12.1 Implement the FAT filesystem over a `BlockDevice` trait with wear-leveled transactional writes and mount-time rollback
- [ ] 12.2 Implement the single-writer invariant and `@mtsc/storage.remount` ownership flip
- [x] 12.3 Implement the USB composite MSC + CDC presentation over a `UsbStack` trait
- [x] 12.4 Implement the UF2 block engine (512-byte self-contained blocks, family-ID gating, blockNo/numBlocks completion) and virtual files
- [ ] 12.5 Define the `Bootloader` trait and implement dual-bank A/B OTA with verification and rollback **[HW]** (trait + logic can be modelled in the emulator (task 16.4); real flash-bank A/B + rollback proof needs a board)
- [ ] 12.6 Implement boot-mode entry (gesture/software/hold-pin) and the distinct bootloader vs runtime MSC roles **[HW]** (hold-pin/gesture entry needs a board)

## 13. Supervisor & device workflow

- [ ] 13.1 Implement the supervisor lifecycle (`boot.ts` once, `main.ts` per reload, fresh-VM reinit)
- [x] 13.2 Implement compile-on-save (write detection + debounce, resident compile, `.mtb` cache, `compile_out.txt` on failure)
- [x] 13.3 Implement auto-reload (suspendable, suspended during REPL) and the CDC REPL with a fresh VM
- [ ] 13.4 Implement safe mode (crash/watchdog/brown-out/crash-loop detection, `safemode.ts`, `safeModeReason`, drive stays mounted)
- [ ] 13.5 Implement status feedback (LED codes) and output streaming to REPL + `output.txt` — output streaming is host-startable; the **[HW]** LED-code part needs a board to confirm
- [ ] 13.6 Implement the hardware watchdog fed only on executor progress **[HW]** (the feed-on-progress logic is host-testable; arming a real watchdog + brown-out needs a board)

## 14. Capability profiles & adapters

- [x] 14.1 Implement `board.toml` parsing → Cargo feature set mapping (absent capability = absent code)
- [x] 14.2 Implement build-time rejection of invalid capability combinations
- [ ] 14.3 Implement the runtime capability descriptor (surfaced in `INFO_UF2.TXT` and `microcontroller`)
- [ ] 14.4 Implement the `OptimizerAdapter` and `Backend` adapter contracts (host vs device instantiations) and version negotiation
- [ ] 14.5 Implement and test the graceful-degradation matrix fallbacks

## 15. Ports architecture & capability projection

- [ ] 15.1 Lay out `shared-bindings`, `shared-module`, the `ports/<port>/boards/<board>` topology, and the first-class `unix` port
- [ ] 15.2 Implement the `#[mtsc_binding]`/`#[mtsc_opcode_ext]`/`#[mtsc_pass]`/`#[mtsc_stencil]`/`#[mtsc_intrinsic]` proc-macros with the Rust→TS type map (un-mappable = build error)
- [ ] 15.3 Implement `pins.csv` parsing into the `board` module and `pin_alias` table
- [ ] 15.4 Implement the `mtsc gen` collector producing a deterministic `capset.json` with reserved-name conflict detection
- [ ] 15.5 Implement projection of the five artifacts (firmware tables, `@mtsc/board-<board>` `.d.ts` + tsconfig fragment, `@mtsc/board-<board>-host`, emulator board model, reserved-namespace registry)
- [x] 15.6 Bring up the reference `raspberrypi` port (RP2040 Class-A tagged/interpreter, RP2350 Class-B nanbox/baseline-JIT) board definitions

## 16. Emulator & full-device simulation

- [x] 16.1 Implement the shared-core host build with virtual clock, gas table parity, and the per-instruction tracer
- [ ] 16.2 Implement snapshot/restore of the whole `Vm` and the three run modes (free-run/slice/single-step)
- [x] 16.3 Implement dual-representation back-to-back diffing in the emulator
- [ ] 16.4 Implement virtual USB/MSC/FAT (write `.ts` → resident compile → auto-reload) and the virtual bootloader/UF2 path (incl. A/B rollback)
- [ ] 16.5 Implement virtual display/inputs and selectable board models (Class-A vs Class-B behavior)
- [ ] 16.6 Compile the core to WASM for the `@mtsc/board-<board>-host` emulator backend **[RESOURCE]** (needs the `wasm32-unknown-unknown` target + a JS glue/harness choice — see the DECIDE note in the doc)

## 17. Test harness, conformance & assurance

- [ ] 17.1 Implement the `Device` transport abstraction and the `@mtsc/test` package (adapters for vitest/bun/jest/node:test)
- [ ] 17.2 Implement the `mock`/`emulator`/`device` backends and the `mode`-aware timing matcher — `mock`/`emulator` are host-startable; the **[HW]** `device` backend needs a board
- [ ] 17.3 Implement device attach/discovery with board-id verification and mismatch refusal **[HW]** (needs a board on USB to test attach/mismatch)
- [x] 17.4 Implement the differential oracle bridge (Node/QuickJS) and the curated test262 subsets per tier
- [x] 17.5 Implement property/metamorphic tests (number semantics, coercion/truthiness, prototype lookup, O(1) live-memory, zero residual on reload)
- [ ] 17.6 Implement fuzzers (`.mtb`/UF2/FAT/bytecode) with the "trap cleanly or match oracle, never UB" invariant and snapshot fuzzing
- [x] 17.7 Implement golden-trace capture and review-diff workflow
- [ ] 17.8 Implement coverage tooling (cargo-llvm-cov, vitest v8) and the opcode/deopt/fallback/stencil checklist coverage

## 18. CI control gates & release provenance

- [ ] 18.1 Wire the merge gate (all profiles build; emulator unit/conformance/differential/property/workflow; fmt/lint/spell; full `tsc`; coverage; size; acyclicity; unsafe review; spec sync)
- [ ] 18.2 Wire the safety gate (no panic-on-OOM; watchdog/safe-mode recovery; W^X verified; 100% safepoint coverage) — the no-panic-OOM and safepoint-coverage parts are host-startable; **[HW]** "W^X verified" needs a JIT board (DEP: 9.6)
- [ ] 18.3 Wire the release gate (extended fuzzing; HIL board farm; real-time bound; ≥24 h soak with flat memory; UF2/OTA/rollback on hardware; per-tier conformance report; recorded `tsc`/toolchain/stencil/backend versions) **[HW]** (HIL farm, soak, OTA-on-hardware need boards; the extended-fuzzing + conformance-report + version-recording parts are host-startable)
- [ ] 18.4 Implement reproducibility/provenance records (`.mtb` producer metadata; per-release pinned versions and capability profiles)
