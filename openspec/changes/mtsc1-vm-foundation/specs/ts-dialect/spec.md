## ADDED Requirements

### Requirement: Full type-system fidelity, erased
The front-end SHALL accept the full TypeScript *type* language and reject exactly the programs the pinned `tsc` release rejects, modulo runtime-feature tier gating. Anything that is purely a type (annotations, generics, conditional/mapped/template-literal types, unions/intersections, `readonly`, discriminated unions, inference, utility types) SHALL be accepted and then erased, with zero runtime representation.

#### Scenario: A pure type construct emits no bytecode
- **WHEN** source uses generics, conditional types, or interfaces with no runtime expression
- **THEN** type checking passes using the full `tsc` rules and no bytecode is emitted for the type-level constructs

#### Scenario: Type error parity with tsc
- **WHEN** a program contains a type error that the pinned `tsc` rejects
- **THEN** MTSC-TS reports a type error for the same program

### Requirement: ECMAScript runtime semantics
At runtime the VM SHALL reproduce ECMAScript observable semantics for the supported feature set, including IEEE-754 binary64 numbers (`NaN`, `±0`, `±Infinity`, and the exact `0.1 + 0.2` result), `==` vs `===` coercion, `typeof`, `instanceof`, truthiness, short-circuit evaluation, closure capture by reference, per-iteration `let` binding, and prototype method dispatch. Integer fast paths SHALL NOT be observable.

#### Scenario: Floating-point result is exact
- **WHEN** a script evaluates `0.1 + 0.2`
- **THEN** the result is `0.30000000000000004`, identical across all targets and execution tiers

#### Scenario: NaN inequality
- **WHEN** a script evaluates `NaN !== NaN`
- **THEN** the result is `true`

### Requirement: Conformance tiers
The dialect SHALL define machine-checkable conformance tiers — Core (every target including Class-A), Extended (Class-B/C with the capability enabled), and Host/Emulator (development only) — with each runtime feature assigned a tier. The tier SHALL be recorded in the `.mtb` header.

#### Scenario: Core feature runs everywhere
- **WHEN** a program uses only Core-tier features
- **THEN** it compiles and runs on a Class-A (Core-only) build

#### Scenario: Extended feature on a Core build is rejected
- **WHEN** a program uses an Extended-tier feature (e.g. a `RegExp` literal) on a Core-tier build
- **THEN** the compiler emits a diagnostic naming the feature and the tier that would allow it, and does not silently accept it

### Requirement: Named diagnostics for unsupported and out-of-tier features
The compiler SHALL emit a named compile-time diagnostic (never a silent acceptance or silent runtime surprise) for any always-unsupported feature (`with`, `arguments`, `WeakRef`/`FinalizationRegistry`, CommonJS/AMD, `import =`/`export =`, DOM/Node/Web globals, non-strict-mode behaviors) and for any out-of-tier feature, stating the feature and the reason.

#### Scenario: Unsupported feature names the reason
- **WHEN** source references a DOM/Node global such as `window` or `process`
- **THEN** the compiler reports a compile error naming the global and the reason it is unavailable

#### Scenario: On-device eval is rejected
- **WHEN** source uses `eval` or `new Function(string)` targeting a device build
- **THEN** the compiler rejects it as Host/Emulator-only

### Requirement: Reserved namespaces
The dialect SHALL reserve a fixed set of module specifiers (`board`, `digitalio`, `busio`, `analogio`, `pwmio`, `microcontroller`, `machine`, `@mtsc/*`, and standard subsets such as `os`/`time`/`random`/`json`/`struct`). User code MAY import them but SHALL NOT declare, shadow, redefine, or alias them to another name.

#### Scenario: Shadowing a reserved module is rejected
- **WHEN** user code attempts to declare or redefine a reserved specifier such as `machine`
- **THEN** the compiler rejects the attempt

#### Scenario: No aliasing of reserved names
- **WHEN** user code attempts to alias `os` to a different runtime name
- **THEN** the compiler rejects it (reserved names are not aliasable)

### Requirement: Restricted global surface
The available global/`lib` surface SHALL be a defined ES2020 core subset with no DOM and no Node; `globalThis` SHALL expose only the reserved globals. Referencing any global outside this surface SHALL be a compile error.

#### Scenario: globalThis is not an open namespace
- **WHEN** a script reads a property of `globalThis` that is not a reserved global
- **THEN** the compiler reports it as unavailable
