## ADDED Requirements

### Requirement: Ports/boards/extensions topology
Boards SHALL be handled via a ports architecture: a port is an MCU family, a board is a concrete product within a port, and a vendor groups boards, organized as `ports/<vendor-or-port>/boards/<board>` with an `extensions/` slot. Shared portable layers (`shared-bindings` typed API contract, `shared-module` portable logic) SHALL be separate from per-port `common-hal` hardware code. A first-class `unix` host port SHALL exist as the emulator/local-test target.

#### Scenario: Adding a board is mostly declaration
- **WHEN** a new board is added within an existing port
- **THEN** it is a new `boards/<board>/` directory (typically `board.toml` + `pins.csv` + a small `board.rs`) without forking engine logic

#### Scenario: Host runs are just the unix port
- **WHEN** a developer runs code on the host
- **THEN** it is built for the `unix` port using the same shared core

### Requirement: Strict crate dependency direction
Each layer SHALL be a crate with strict dependency direction: boards depend on ports depend on shared; nothing shared SHALL import a port or host crate; a board crate SHALL only select features and declare bindings/extensions/pins, never contain a copy of engine logic.

#### Scenario: Board crate selects, does not fork
- **WHEN** a board crate is built
- **THEN** it links the engine via features and the port's `common-hal` without re-implementing engine logic

### Requirement: Declarative binding and extension model
A port/board/extension crate SHALL be able to extend the end compilation declaratively: TS-visible bindings (`#[mtsc_binding]`), board pins (`pins.csv`), and compilation extensions as a coherent triple plus optional intrinsic — an interpreter handler (`#[mtsc_opcode_ext]`), a recognizing optimizer pass (`#[mtsc_pass]`), a JIT stencil (`#[mtsc_stencil]`), and a TS intrinsic (`#[mtsc_intrinsic]`). Each binding SHALL record a machine-readable manifest entry (module, name, derived TS signature, tier, dispatch id) and its runtime registration; non-mappable Rust types SHALL be a build error. Extensions SHALL be optional and capability-gated, degrading to the core lowering when absent.

#### Scenario: Binding produces a typeable module entry
- **WHEN** a `#[mtsc_binding]` declares a function with mappable parameter/return types
- **THEN** the collector records its TS signature and a dispatch id, and the runtime routes calls to it

#### Scenario: Un-typeable binding fails the build
- **WHEN** a binding uses a Rust type with no TS mapping
- **THEN** the build fails rather than producing an un-typeable module

#### Scenario: Absent extension degrades gracefully
- **WHEN** a board does not include an extension
- **THEN** its opcode is never emitted and the recognizer degrades to core lowering, preserving portability

### Requirement: Build-time capability collector
A collection step (`mtsc gen`) SHALL run over the selected port + board + opted-in extensions and assemble a single deterministic, order-independent Capability Set (modules, pins, intrinsics, opcodes, passes, stencils, caps) emitted as a stable JSON artifact (`capset.json`). Two crates claiming the same reserved name SHALL be a hard build error.

#### Scenario: Deterministic, diffable collection
- **WHEN** the collector runs twice on the same inputs
- **THEN** it produces the same `capset.json`, keyed by `module::name`, suitable for review diffs

#### Scenario: Reserved-name conflict fails the build
- **WHEN** two crates claim the same reserved module name
- **THEN** the build fails with a conflict error

### Requirement: Multi-consumer projection from one Capability Set
The projector SHALL emit, from one Capability Set: (1) device firmware bindings/opcode tables + frozen-module set; (2) a typed TypeScript package `@mtsc/board-<board>` (`.d.ts` + a `tsconfig.mtsc.json` fragment) for local development; (3) a host facade package `@mtsc/board-<board>-host` with mock and WASM-emulator backends; (4) an emulator board model; and (5) the reserved-namespace registration. The `.d.ts` and the host implementation SHALL both derive from the same Capability Set so they cannot drift.

#### Scenario: Different boards project different surfaces
- **WHEN** a user installs `@mtsc/board-<board>` for a specific board
- **THEN** their editor and `tsc` type exactly that board's supported surface, and an API the board lacks fails to type-check locally

#### Scenario: Types and host impl cannot drift
- **WHEN** the Capability Set changes
- **THEN** both the projected `.d.ts` and the host facade implementation are regenerated from it together

### Requirement: tsconfig wiring for reserved modules
The projected `tsconfig.mtsc.json` fragment SHALL wire the reserved specifiers and the dialect config so a user extends it to get the board's types and aliases.

#### Scenario: User extends the board tsconfig
- **WHEN** a user's `tsconfig.json` extends `@mtsc/board-<board>/tsconfig.mtsc.json`
- **THEN** reserved specifiers such as `digitalio` and board aliases resolve and type-check in their editor
