## ADDED Requirements

### Requirement: Register-based SSA-lite IR
The compiler SHALL lower AST windows to a register-based, SSA-lite IR in basic blocks: unbounded virtual registers, phi-like joins represented as explicit block parameters, 3-address instructions mirroring the target ISA, and explicit control flow (`br`, `br_if`, `switch`) with structured constructs eliminated.

#### Scenario: Structured control flow is lowered to edges
- **WHEN** an `if`/`while`/`for`/`try` is lowered
- **THEN** it becomes basic blocks plus edges with no structured construct remaining in the IR

#### Scenario: Block parameters replace SSA destruction
- **WHEN** control flow joins
- **THEN** the join is represented as block parameters rather than requiring a separate SSA-destruction pass

### Requirement: Pluggable, reorderable pass pipeline
The optimizer SHALL be an ordered list of passes, each implementing a `Pass` trait exposing `name`, `run`, `requires`, and `invalidates`. A build profile SHALL be an ordered list of passes; named presets (`-O0`, `-Os`, `-O2`) SHALL ship, and a board MAY supply its own ordering, drop a pass, or insert a target-specific one. Analyses SHALL be cached and invalidated declaratively via `requires`/`invalidates`.

#### Scenario: Reordering cannot produce stale-analysis bugs
- **WHEN** passes are reordered
- **THEN** any analysis a pass `requires` is recomputed if a prior pass `invalidates` it

#### Scenario: A pass may be absent without breaking correctness
- **WHEN** a build drops an optimization pass
- **THEN** the program still compiles correctly (passes only narrow to faster equivalents)

### Requirement: Recognition and optimization passes
The optimizer SHALL provide independently toggleable passes: constant folding and algebraic simplification (IEEE-correct: fold `1+2` but never fold `0.1+0.2` to a different value), integer-range/smi recognition (internal tag enabling integer opcodes, never observable), inline-cache shape specialization (emit monomorphic field access for recognized layouts), escape analysis, dead-code/dead-store elimination/CSE/copy-propagation, loop-invariant code motion with induction-variable simplification and scope-arena placement, register allocation (linear-scan into the ISA register window with spills as frame slots), and async lowering.

#### Scenario: IEEE-correct constant folding
- **WHEN** the folder encounters `0.1 + 0.2`
- **THEN** it does not fold it to a different value, preserving the observable runtime result

#### Scenario: Scope-arena placement for loops
- **WHEN** the LICM/scope pass processes an allocating loop body
- **THEN** it places `ENTER_SCOPE`/`LEAVE_SCOPE` so per-iteration garbage is reclaimed at each iteration boundary

#### Scenario: Smi recognition stays invisible
- **WHEN** a value is proven to stay in the safe integer fast-path range
- **THEN** the backend may emit integer opcodes while the observable result remains the IEEE-754 Number

### Requirement: Serializable IR and host/device pass split
The IR SHALL be serializable so the host can run heavy passes (escape analysis, IC specialization) that the device skips and ship pre-optimized IR or final bytecode. The asm/lowering stage SHALL be correct against unoptimized IR.

#### Scenario: Host runs passes the device omits
- **WHEN** a board's device adapter omits escape analysis
- **THEN** the host can run it and ship the result, and the device build still produces correct (if less arena-efficient) bytecode

### Requirement: Extension passes pair with extension opcodes
A new opcode SHALL come with an optional matching recognizing pass; if that pass is dropped, the opcode SHALL simply never be emitted.

#### Scenario: Dropped recognizer means unused opcode
- **WHEN** an extension opcode's recognizing pass is not in the pipeline
- **THEN** the opcode is never emitted and lowering falls back to the core path
