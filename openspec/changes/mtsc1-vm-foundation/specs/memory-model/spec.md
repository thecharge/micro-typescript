## ADDED Requirements

### Requirement: Bump arenas with O(1) reset
An arena SHALL be a fixed-size contiguous block with a single bump pointer; allocation SHALL be bump-plus-bounds-check and reclamation SHALL be resetting the bump pointer to base in O(1), with no per-object work and no fragmentation. Arenas SHALL be drawn from a small pool of preallocated blocks sized at build time; the VM SHALL NOT call a system allocator on the hot path.

#### Scenario: Whole-arena reset
- **WHEN** an arena is reclaimed
- **THEN** its bump pointer resets to base in O(1) and every object it held is freed at once

### Requirement: Arena-per-frame reclamation
Each function call SHALL acquire an arena; non-escaping objects/arrays SHALL be bump-allocated in it. On `RETURN` the arena SHALL be reset wholesale, reclaiming every non-escaping allocation in O(1). Frame teardown SHALL be pop frame record + reset arena + close upvalues, with no scan or free list.

#### Scenario: Frame allocations die at return
- **WHEN** a function returns
- **THEN** all of its non-escaping allocations are reclaimed by a single O(1) arena reset

### Requirement: Block-scoped arenas for bounded loops
The compiler SHALL emit `ENTER_SCOPE` at the top of an allocating loop body/block and `LEAVE_SCOPE` at its end. `ENTER_SCOPE` SHALL push a bump-pointer mark; `LEAVE_SCOPE` SHALL reset the bump pointer to that mark, reclaiming each iteration's garbage in O(1) at the iteration boundary. Marks SHALL nest. Values that must outlive the iteration SHALL be placed in the enclosing frame/heap by escape analysis.

#### Scenario: Allocating infinite loop runs in fixed RAM
- **WHEN** a script runs `while(true){ let x = {}; }`
- **THEN** per-iteration garbage is reclaimed at each `LEAVE_SCOPE` and the loop runs forever in fixed RAM

#### Scenario: Nested scopes reclaim correctly
- **WHEN** blocks/loops are nested
- **THEN** each `LEAVE_SCOPE` resets to its matching mark without affecting outer scopes

### Requirement: Generation-checked object handles
Objects SHALL be referenced only by 16-bit handles into a per-VM handle table whose entries hold `{ ptr, generation, layout }`; the language SHALL expose no raw pointers. Every dereference SHALL validate the handle's generation; resetting an arena SHALL bump a region-wide generation so handles into a reset region fail validation and trap deterministically.

#### Scenario: Stale handle traps deterministically
- **WHEN** code dereferences a handle into a region that has been reset
- **THEN** the generation check fails and the VM raises a clean trap rather than dangling

#### Scenario: Object opcodes use handles
- **WHEN** `NEWOBJ` allocates an object
- **THEN** it returns a handle, and subsequent field/index/property opcodes operate through that handle

### Requirement: Escape analysis classification
For each allocation site the compiler SHALL classify the object as frame-local (→ frame arena), block-local (→ scope arena), or escaping (→ long-lived heap). Classification SHALL be conservative: if escape cannot be proven impossible, the object SHALL be promoted. The pass SHALL be optional — with it off, all objects go to the heap and the program remains correct.

#### Scenario: Conservative promotion stays correct
- **WHEN** escape cannot be proven impossible for an allocation
- **THEN** the object is promoted to the long-lived heap (correct, if less arena-efficient)

#### Scenario: Analysis off still runs
- **WHEN** escape analysis is disabled (e.g. on a small device, run on host instead)
- **THEN** all objects allocate on the heap and the program behaves correctly

### Requirement: Exception unwinding resets arenas
`throw` SHALL unwind frames until a matching `catch`; as each frame is discarded its arena SHALL be reset exactly as on normal return, so error paths reclaim memory identically with no leak. `finally` blocks SHALL run during unwind before their frame's arena is released. The unwind SHALL walk the contiguous frame stack and be allocation-free.

#### Scenario: No leak on the throw path
- **WHEN** an exception unwinds several frames to a `catch`
- **THEN** each unwound frame's arena is reset and no memory leaks on the error path

#### Scenario: finally runs before arena release
- **WHEN** a frame with a `finally` block is unwound
- **THEN** the `finally` body runs before that frame's arena is released

### Requirement: Reference-counted long-lived heap with opt-in cycle collection
Escaping objects, closed upvalues, module-level state, and interned strings SHALL live in a long-lived region managed by reference counting (deterministic, pause-free reclamation the instant the last handle drops). A cycle collector SHALL run only on explicit request or at safe idle points, never preemptively, so it cannot introduce a real-time pause. The heap manager SHALL be behind a trait so a target may substitute a policy.

#### Scenario: Last handle drop reclaims immediately
- **WHEN** the last handle to a heap object is dropped
- **THEN** the object is reclaimed immediately with no tracing pass

#### Scenario: Cycle collector never runs preemptively
- **WHEN** the program is executing under real-time load
- **THEN** the cycle collector does not run unless explicitly requested or at a safe idle point

### Requirement: Bounded resources with catchable exhaustion
All pools (arena, heap, code cache, FS buffers, handle table, frame stack) SHALL be fixed-size, build-configured, and allocated up front. Exhaustion SHALL be a graceful, catchable script-level error (`OutOfMemory`, `StackOverflow`), not a panic; arena/heap-full SHALL unwind and reset arenas; handle-table-full SHALL raise catchably; code-cache-full SHALL evict LRU.

#### Scenario: Out of memory is catchable
- **WHEN** an allocation cannot be satisfied from its pool
- **THEN** a catchable `OutOfMemory` is raised (no panic) and arenas reset on unwind

#### Scenario: Recursion overflow is catchable
- **WHEN** recursion exceeds the frame-stack arena size
- **THEN** a catchable `StackOverflow` is raised rather than a hardware fault
