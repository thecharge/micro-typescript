## ADDED Requirements

### Requirement: Build-time board capability profile
A board SHALL ship a `board.toml` descriptor consumed by the build, declaring identity (name, family_id, arch), capabilities (`value_repr`, `jit`, `tier`, `fpu`, `exec_region`, `resident_compiler`, `dynamic_import`), memory pool sizes (arena/heap/code-cache/fs), peripheral inventory, and enabled workflows (USB MSC/CDC, BLE, Wi-Fi). The build SHALL link only the selected pieces.

#### Scenario: jit=none drops the JIT entirely
- **WHEN** a board sets `jit = "none"`
- **THEN** the JIT crate and stencil library are not linked, saving the corresponding flash

#### Scenario: Invalid capability combination rejected at build
- **WHEN** a board sets `jit` to a non-none value with `exec_region = "none"`
- **THEN** the build is rejected as an invalid combination

### Requirement: Cargo-feature mapping
Each capability SHALL map to a Cargo feature on the shared crates so the descriptor compiles to a feature set; absent features SHALL mean absent code, not runtime-flagged dead code.

#### Scenario: Absent capability means absent code
- **WHEN** a capability is disabled in the profile
- **THEN** the corresponding code is not compiled into the firmware (not merely disabled at runtime)

### Requirement: Runtime capability descriptor
The firmware SHALL expose a small read-only runtime descriptor (also surfaced in `INFO_UF2.TXT` and via `microcontroller`): arch, family ID, tier, repr, JIT availability, memory pools, and peripheral inventory. The loader SHALL check each `.mtb` header against it and refuse incompatible modules with a clear message; apps SHALL be able to branch on it.

#### Scenario: App branches on capability
- **WHEN** an app reads `microcontroller.caps.jit`
- **THEN** it can choose behavior based on whether JIT is available

### Requirement: Graceful degradation matrix
Every optional capability SHALL have a defined fallback so the same app behaves correctly (if slower) when the capability is absent: JIT off → interpret; Extended tier off → compile error naming the feature; resident compiler off → run `.mtb` only (edit requires host deploy); optimizing passes off → baseline/no opt; native section for this ISA absent → interpret; display/radio absent → facade throws `NotSupported` at init.

#### Scenario: Missing capability degrades, not crashes
- **WHEN** an app uses a capability the board lacks (e.g. JIT)
- **THEN** it falls back to the defined behavior (interpretation) and still runs correctly

#### Scenario: Unsupported peripheral surfaces cleanly
- **WHEN** an app initializes a display/radio facade the board does not provide
- **THEN** the facade throws a clean `NotSupported` error rather than faulting

### Requirement: Pluggable optimizer and backend adapters
The toolchain SHALL expose an `OptimizerAdapter` (`passes(profile)` ordered, `budget()`) and a `Backend` (`arch()`, `lower(ir, profile)`, `stencils()`) so an implementor selects or overrides stages per board. A host adapter SHALL run full passes and may emit native sections for several targets; a device adapter SHALL run a minimal pass set within an on-device budget. `Backend = None` SHALL produce bytecode only.

#### Scenario: Board supplies a custom pass ordering
- **WHEN** a board's `OptimizerAdapter` supplies its own ordered pass list
- **THEN** the optimizer runs exactly that ordering within the declared budget

#### Scenario: Adapter version negotiation
- **WHEN** a `.mtb` native section was produced by an incompatible backend version
- **THEN** the loader ignores that section and interprets the bytecode rather than mis-executing it
