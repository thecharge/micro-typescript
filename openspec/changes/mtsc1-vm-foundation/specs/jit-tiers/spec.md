## ADDED Requirements

### Requirement: Tiered execution model
The engine SHALL support tiered execution: Tier 0 (interpreter, always present), Tier 1 (baseline copy-and-patch JIT), and Tier 2 (optimizing JIT). A function SHALL start interpreted; only proven-hot functions (a per-prototype hot counter crossing a threshold at gas checks) SHALL be promoted. Tier availability SHALL be gated by silicon class.

#### Scenario: Cold function stays interpreted
- **WHEN** a function has not crossed the hot threshold
- **THEN** it executes under the Tier 0 interpreter

#### Scenario: Class-A silicon runs interpreter only
- **WHEN** the build targets Class-A silicon with no JIT
- **THEN** all functions execute under the interpreter and the program still runs correctly

### Requirement: Copy-and-patch baseline JIT
The baseline JIT SHALL use copy-and-patch: each bytecode operation SHALL be compiled at build time on the host into a relocatable stencil (binary fragment with patch holes for operands and the next-stencil address) frozen into a per-ISA stencil library in flash. On-device JITing SHALL be `memcpy` of stencils into the code-cache buffer plus hole patching — no assembler, register allocator, or IR on-device. Stencils SHALL be continuation/tail-style so consecutive stencils fall through.

#### Scenario: On-device codegen costs about a copy
- **WHEN** a hot function is JIT-compiled on-device
- **THEN** code generation consists of copying its stencils and patching holes, with no on-device assembler or register allocation

#### Scenario: Per-ISA stencil library
- **WHEN** a board targets Thumb-2 (or Xtensa/RV32)
- **THEN** it ships the matching stencil library and Cortex-M0+ class targets fall back to a minimal set or stay interpreted

### Requirement: Bounded, evictable code cache
Native code SHALL live in a bounded code cache; when full it SHALL evict least-recently-used native code and fall back to interpretation for evicted functions.

#### Scenario: Code-cache-full evicts LRU
- **WHEN** the code cache is full and a new function is promoted
- **THEN** the least-recently-used native code is evicted and that function falls back to interpretation

### Requirement: Gas-cooperative safepoints in native code
JIT'd code SHALL insert a yield safepoint at every loop back-edge and every non-tail call: decrement the shared gas counter and, if zero, store live state and return `Yielded` exactly as the interpreter does. A JIT'd function SHALL share the same gas counter as the interpreter so the budget guarantee holds across the interpreter/JIT boundary. `await` inside JIT'd code SHALL lower to the same suspend/`Awaiting` path.

#### Scenario: Native infinite loop still yields
- **WHEN** a `while(true){}` is compiled to native code
- **THEN** it yields on its back-edge safepoint and does not starve the executor

#### Scenario: Safepoint coverage is complete
- **WHEN** native code is generated for a function
- **THEN** every back-edge and non-tail call carries a safepoint (no back-edge without a safepoint)

### Requirement: Semantics preservation and deoptimization
JIT'd code SHALL be observationally identical to interpretation, inheriting compile-time safety proofs and keeping numbers IEEE-754 (no Viper-style non-compliant integer math). Monomorphic assumptions baked into native code SHALL carry a guard; on violation the code SHALL deoptimize — bail to the interpreter at the corresponding bytecode pc with registers reconstructed from a side table emitted at JIT time.

#### Scenario: Guard violation deoptimizes correctly
- **WHEN** an object's actual layout violates a guarded monomorphic assumption
- **THEN** execution deoptimizes to the interpreter at the matching pc with reconstructed registers and continues correctly

#### Scenario: Cross-tier output is identical
- **WHEN** a test runs interpreted and JIT'd
- **THEN** the observable output is identical

### Requirement: Executable-memory and W^X handling
The JIT SHALL write native code into a dedicated, build-configured executable region (IRAM or an XIP-flash code area), never the data heap, and SHALL perform the architecture's instruction-barrier/cache-maintenance sequence before the first call. Targets without any executable-writable region SHALL be Tier-0 only or consume host-AOT native sections placed in flash at link time.

#### Scenario: Cache maintenance before first call
- **WHEN** native code has just been patched on a Cortex-M target
- **THEN** the required barrier/cache-clean sequence runs before the code is first executed

#### Scenario: No executable region means interpret
- **WHEN** a target has no executable-writable region and no host-AOT section
- **THEN** the function executes under the interpreter

### Requirement: Backend trait modularity
The JIT SHALL sit behind a `Backend` trait (`compile(proto, &StencilLib) -> CodeRef`). An absent backend SHALL mean Tier-0 everywhere and still correct. The stencil library SHALL be versioned in the module header, and a board SHALL ship only the ISA it needs.

#### Scenario: Absent backend is still correct
- **WHEN** a build links no JIT backend
- **THEN** all execution is interpreted and the program behaves identically (just slower)
