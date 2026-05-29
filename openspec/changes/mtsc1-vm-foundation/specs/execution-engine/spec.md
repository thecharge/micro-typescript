## ADDED Requirements

### Requirement: VM run loop as a cooperative Embassy task
The VM run loop SHALL be an `async fn` spawned as an Embassy task sharing the single cooperative executor with firmware tasks. `run_slice` SHALL execute up to a gas budget of operations and then return one of `Yielded`, `Awaiting(future)`, `Done(value)`, or `Trap(t)`; suspension SHALL be returning from the function (state is the `Vm` struct), not stack unwinding.

#### Scenario: Slice yields back to the executor
- **WHEN** `run_slice` exhausts its gas budget
- **THEN** it returns `Yielded` and the task loop lets the executor schedule other ready tasks before resuming

### Requirement: Gas metering and the budget yield guarantee
The VM SHALL maintain a per-slice gas counter with a configurable default budget (1000), decrementing per instruction (weighted ops cost more per a data-defined gas table). When gas reaches zero the slice SHALL yield. Between any two yields at most the budget's worth of weighted work SHALL execute, so no script — including a literal `while(true){}` — can starve USB/network/timer tasks.

#### Scenario: Infinite loop cannot hang the device
- **WHEN** a script runs `while(true){}`
- **THEN** the VM still yields every budget so other tasks see bounded latency

#### Scenario: Weighted ops bound wall-clock between yields
- **WHEN** a slice contains heavy ops such as `CALL`, `NEWOBJ`, or a dynamic `GET_PROP`
- **THEN** their higher gas cost keeps the inter-yield wall-clock bounded, not just the instruction count

### Requirement: Frame layout and O(1) push/pop
A frame SHALL carry `{ proto, pc, reg_base, arena, upvals, ret_slot }` and live on a contiguous frame-stack arena; the register file SHALL be the shared sliding array indexed by `reg_base`. Frame push and pop SHALL be bump/reset operations in O(1).

#### Scenario: Call/return is pointer arithmetic
- **WHEN** a call pushes a frame and the corresponding return pops it
- **THEN** both are O(1) bump/reset operations with no scan

### Requirement: Single-fetch dispatch
The dispatch loop SHALL perform a single aligned 32-bit fetch per instruction before dispatch. Implementations MAY use a `match` baseline or a computed-goto/tail-dispatch where the toolchain supports it.

#### Scenario: One aligned read per instruction
- **WHEN** the loop fetches the next instruction
- **THEN** it performs exactly one aligned 32-bit read at `pc`

### Requirement: Typed integer fast paths with overflow fallback
`IADD`/`ISUB`/`IMUL` and integer comparisons SHALL compute in `i32` on the compiler-proven safe fast path, check the fast-path range, and on overflow fall back to the f64 semantics, so the result is always the Number the spec mandates.

#### Scenario: Overflow falls back to float semantics
- **WHEN** an `IADD` result would overflow the integer fast-path range
- **THEN** the operation falls back to f64 `ADD` semantics and yields the correct Number

### Requirement: Async/await as a resumable state machine
A function containing `await` SHALL store locals live across suspends in persistent frame slots (an arena not reset on yield, only on completion). `AWAIT A` SHALL continue immediately for an already-resolved value, or return `Awaiting(future)` for a pending host future; on completion the state machine SHALL `RESUME` at the labeled suspend point with the result in `R(A)`, unifying script `await` with the executor's `.await` so the CPU can sleep.

#### Scenario: await on a pending peripheral sleeps the CPU
- **WHEN** a script awaits a pending HAL future (e.g. an I2C read)
- **THEN** `run_slice` returns `Awaiting`, the task awaits the real Embassy future, and the CPU follows the low-power path until completion

#### Scenario: Resume places the result
- **WHEN** an awaited future completes
- **THEN** the state machine resumes at its labeled suspend point with the result placed in the awaiting register

### Requirement: Clean traps distinct from exceptions
VM-level traps (bad handle, tier violation, stack overflow, gas-accounting invariant break) SHALL abort the current script task cleanly and report via the debug channel, never producing undefined behavior. Language-level exceptions (`throw`) SHALL be handled by the memory model's unwinding path, not as traps.

#### Scenario: Bad handle traps, not UB
- **WHEN** an instruction dereferences a stale/invalid handle
- **THEN** the VM raises a clean trap and reports it rather than exhibiting undefined behavior
