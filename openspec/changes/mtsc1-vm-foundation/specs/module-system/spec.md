## ADDED Requirements

### Requirement: ES-module-only model
The system SHALL support ECMAScript modules only (`import`/`export`, named/`default`, re-export, `import type`). CommonJS, AMD, UMD, `require`, and `import =`/`export =` SHALL NOT be supported. Global script-mode files SHALL be rejected except the well-known entrypoints.

#### Scenario: CommonJS is rejected
- **WHEN** a file uses `require` or `module.exports`
- **THEN** the compiler rejects it as an unsupported module format

### Requirement: Deterministic resolution identical on host and device
The import resolution algorithm SHALL be deterministic and identical on host and device: relative specifiers resolve against the importer's directory with extension order `.mtb`, `.ts`, then frozen entry; alias specifiers are rewritten then re-resolved; reserved/ambient specifiers bind to the platform module without hitting the filesystem; bare specifiers resolve under the on-device `/lib` root then a frozen package, with no registry lookup.

#### Scenario: Same graph resolves identically on both
- **WHEN** an import graph is resolved on the host and on the device
- **THEN** both produce the same resolution result

#### Scenario: Reserved specifier never hits the filesystem
- **WHEN** a reserved/ambient specifier such as `machine` is imported
- **THEN** it binds to the platform module without a filesystem lookup

### Requirement: Registry-less packages
A package SHALL be a directory with an `mtsc.json` manifest declaring name, version, main, types, exports, aliases, tier, frozen flag, and target native sections. Distribution SHALL be copying the directory into `/lib`, with no install step or on-device dependency solver; dependencies SHALL be resolved at author/build time on the host.

#### Scenario: Drop-in package install
- **WHEN** a package directory is copied into `/lib`
- **THEN** its exports become importable with no install step and no on-device dependency resolution

### Requirement: .mtb loader and linking
The loader SHALL validate a `.mtb` header against the runtime capability descriptor, map prototypes, resolve cross-module relocations against the resident symbol table, map any compatible native section into the executable region, and run module top-level init. Incompatible native sections (wrong family/ISA/tier) SHALL be ignored (module runs interpreted); incompatible-tier bytecode SHALL be rejected with a clear error surfaced to `boot_out.txt`/REPL.

#### Scenario: Incompatible native section ignored
- **WHEN** a module's native section does not match the device ISA/family
- **THEN** the loader ignores the section and runs the module's bytecode interpreted

#### Scenario: Wrong-tier module rejected
- **WHEN** an Extended-tier module is loaded on a Core-only build
- **THEN** the loader rejects it with a clear error

### Requirement: Frozen libraries baked into firmware
A library marked frozen SHALL be compiled and linked into the firmware image at build time as a read-only flash module costing zero filesystem space and loading instantly. The loader SHALL check the frozen table before `/lib`.

#### Scenario: Frozen module preferred over /lib
- **WHEN** a specifier matches both a frozen module and a `/lib` entry
- **THEN** the loader resolves the frozen module

### Requirement: Module aliases shared host and device
Module aliases SHALL be authoritative in the project manifest (`mtsc.json`) so the device compiler shares the same aliases as the host `tsconfig.paths`; on-device a fixed alias table SHALL be baked into the image so aliases never require a runtime path search.

#### Scenario: Alias resolves to a path
- **WHEN** code imports `@app/control` with a configured alias
- **THEN** it resolves to the mapped path identically on host and device

### Requirement: Dynamic import gated by capability
`await import(specifier)` SHALL be supported where the loader's dynamic path is enabled, loading/linking/initializing a module at runtime; it SHALL be capability-gated because it needs spare RAM for a transient link.

#### Scenario: Dynamic import on a capable board
- **WHEN** a board enables dynamic import and a script calls `await import("./plugin.mtb")`
- **THEN** the module is loaded, linked, initialized, and its exports become available

### Requirement: Import cycles permitted
Import cycles SHALL be permitted with ES live-binding semantics; the loader SHALL initialize in dependency order using the partial-module-record rule, with forward references handled by slot-id relocation so two bodies need not be co-resident at compile time.

#### Scenario: Cyclic imports initialize correctly
- **WHEN** two modules import each other
- **THEN** they initialize in dependency order with live bindings and forward references resolved by relocation
