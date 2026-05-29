## ADDED Requirements

### Requirement: Shared-core emulator
The VM core (decoder, dispatch loop, value reps, arenas, handle table, async lowering) SHALL be compiled for both device and host from one source, with differences only behind traits (real HalTrait/Embassy/MCU clock vs MockHal/host executor/virtual clock/tracer/snapshotter). Because dispatch, gas, arena math, and value semantics are the same code, emulator results SHALL imply device behavior except for real peripheral timing.

#### Scenario: Same core on host and device
- **WHEN** a module passes on the emulator
- **THEN** it behaves identically on device for everything except real-world peripheral timing

### Requirement: Deterministic clock, gas, and full tracer
The emulator SHALL provide a deterministic virtual clock (advancing only when the script awaits a timer) and gas costs from the same data table as the device, so two runs of the same program produce byte-identical traces. It SHALL provide a per-instruction tracer (pc, opcode, operands, register deltas, arena bump position, gas remaining, yields).

#### Scenario: Reproducible traces
- **WHEN** the same program runs twice on the emulator
- **THEN** both runs produce byte-identical traces

### Requirement: MockHal, snapshots, and step driver
The emulator SHALL provide a `MockHal` with scriptable peripherals (assertable HAL call traces), snapshot/restore of the whole `Vm` (frames, registers, arenas, handle table, heap), and three run modes (free-run, slice-stepped, single-instruction-stepped) all driving the same `run_slice`.

#### Scenario: Snapshot and restore
- **WHEN** the emulator snapshots a `Vm` and later restores it
- **THEN** execution resumes from the restored state identically

#### Scenario: Single-instruction stepping
- **WHEN** the emulator runs in single-instruction mode
- **THEN** it drives the same `run_slice` with a budget of one to observe each step

### Requirement: Dual-representation and memory instrumentation
The emulator SHALL be able to run a module under both NaN-box and tagged-union representations and diff the results to enforce observational equivalence, and SHALL instrument per-arena high-water marks, escape-promotion counts, and handle-table occupancy so a test can assert bounded live memory.

#### Scenario: Cross-representation diff
- **WHEN** a conformance test runs under both representations
- **THEN** the emulator diffs the observable outputs and flags any difference

#### Scenario: O(1) live-memory assertion
- **WHEN** a test runs an allocating loop and inspects memory instrumentation
- **THEN** it can assert the loop keeps O(1) live memory

### Requirement: Differential, cross-tier, and conformance testing
The test strategy SHALL include: differential testing against a reference JS engine (Node/QuickJS) asserting identical observable output (console, return values, thrown errors, HAL trace); cross-tier diff (interpreted vs JIT'd) and cross-representation diff; a curated test262 subset per tier with out-of-tier features expected to produce the named diagnostic; property tests for number semantics, coercion/truthiness, and prototype lookup; and fuzzing of bytecode/`.mtb`/UF2/FAT requiring "trap cleanly or match oracle, never UB".

#### Scenario: Core-tier program matches the oracle
- **WHEN** a Core-tier program runs on both the reference engine and the emulator
- **THEN** the observable outputs are identical

#### Scenario: Out-of-tier feature is a negative test
- **WHEN** a test program uses an out-of-tier feature
- **THEN** the expected result is the named compile diagnostic, and that expectation is itself a test

#### Scenario: Fuzzer never reaches UB
- **WHEN** a fuzzer mutates a `.mtb`/UF2/FAT input
- **THEN** the system either traps cleanly or matches the oracle, never exhibiting undefined behavior

### Requirement: Full-device system emulation
The emulator SHALL simulate the whole device: virtual USB/MSC/FAT (writing a `.ts` triggers the real resident compiler and auto-reload), a virtual bootloader exercising UF2 block-accept/commit including family-ID rejection and A/B rollback, MockHal peripherals, and a virtual display/inputs. Switching board models SHALL change value-repr, JIT availability, and memory pools so Class-A vs Class-B behavior is observable before flashing.

#### Scenario: Edit-and-run loop without hardware
- **WHEN** a `.ts` file is written into the emulator's virtual MSC volume
- **THEN** the real resident compiler and auto-reload path run, exercising the device workflow with no board

#### Scenario: UF2 drop exercises the bootloader
- **WHEN** a `firmware.uf2` is dropped on the emulator's virtual bootloader drive
- **THEN** the block-accept/commit logic runs, including family-ID rejection and rollback

### Requirement: Seamless one-suite-two-targets harness
A single `Device` transport abstraction SHALL let the same test suite run against `mock`, `emulator`, or a physically attached `device` backend by flipping one switch. The `Device` interface SHALL expose `run`, `deploy`, `pin`, `i2c`/`spi`, `advance` (virtual time on emulator, real wait on device), `inject`, `memory`, and `console`. A `mode`-aware timing matcher SHALL be exact under the emulator and tolerance-banded on hardware so the same assertions hold on both. Attaching a device SHALL verify the board id matches the suite's projected board package and refuse a mismatch.

#### Scenario: Same suite, two targets
- **WHEN** a suite written against `Device` is run once with the emulator backend and once with an attached device backend
- **THEN** the same assertions hold on both (within tolerance for hardware timing)

#### Scenario: Board mismatch refused
- **WHEN** a suite targeting one board is run against a physically attached different board
- **THEN** the harness refuses to run rather than executing against the wrong board

### Requirement: Local development on native JS runtimes
Users SHALL be able to design, type-check (full host `tsc`), unit-test, and verify TypeScript on Node/Bun/Deno using the projected `@mtsc/board-<board>` types and `@mtsc/board-<board>-host` facades (mock or WASM-emulator backends) before flashing, runnable in CI in milliseconds.

#### Scenario: Green locally before flashing
- **WHEN** a user runs their unit tests against the host facade and the full `tsc` typecheck passes
- **THEN** design and behavior are verified on the laptop before any hardware is involved

### Requirement: Control gates
CI SHALL enforce a merge gate (build all board profiles; unit + conformance + differential + property + workflow on the emulator; fuzz smoke; coverage not regressed; unsafe review for value-repr/JIT/HAL `unsafe`; crate dependency-graph acyclicity; full `tsc` on bundled libs; spec sync), a release gate (extended fuzzing; HIL on every supported board; real-time bound met; ≥24 h soak with flat memory; UF2/OTA/rollback verified on hardware; published per-tier conformance report; recorded pinned `tsc`/toolchain/stencil versions), and a safety gate (no panic-on-OOM; watchdog/safe-mode recovery; W^X verified on JIT targets; 100% gas-yield safepoint coverage).

#### Scenario: Merge blocked on emulator failure
- **WHEN** any emulator unit/conformance/differential/workflow test fails on a PR
- **THEN** the merge gate blocks the change

#### Scenario: Release requires HIL and soak
- **WHEN** a release is cut
- **THEN** HIL on every supported board and a ≥24 h soak with flat memory must pass in addition to all merge-gate checks
