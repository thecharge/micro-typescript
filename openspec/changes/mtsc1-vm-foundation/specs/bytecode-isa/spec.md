## ADDED Requirements

### Requirement: Fixed-width 32-bit instruction encoding
The ISA SHALL use fixed-width 32-bit instructions with a 7-bit opcode and three operand formats: `iABC` (A:8, B:9, C:8), `iABx` (A:8, Bx:17 unsigned), and `iAsBx` (A:8, sBx:17 signed). Field order SHALL allow the opcode and the A operand to each decode with a single mask/shift, with A byte-aligned.

#### Scenario: Decode a three-address instruction
- **WHEN** the decoder reads a 32-bit `iABC` word
- **THEN** it extracts a 7-bit opcode and operands A (8-bit), B (9-bit), and C (8-bit) in a single aligned read with no multi-word fetch

#### Scenario: Signed relative jump range
- **WHEN** an `iAsBx` jump instruction is decoded
- **THEN** sBx is interpreted as a signed offset (sBx = Bx − 65535) supporting relative jumps of ±65535 instructions

### Requirement: RK register-or-constant operands
Operands B and C in `iABC` instructions SHALL be register-or-constant: the high bit selects whether the operand is a constant-pool index or a register, so binary operations can take an immediate constant operand without a separate load instruction.

#### Scenario: Arithmetic with an immediate constant operand
- **WHEN** an arithmetic instruction has its B operand's high bit set
- **THEN** B is resolved as a constant-pool index rather than a register, and no separate load is emitted

### Requirement: Sliding register window for calls
Registers SHALL be frame-local in one contiguous shared array. `CALL A B C` SHALL treat register A as the callee, `A+1 .. A+B-1` as arguments, and place `C-1` results starting at A on return; the callee's register 0 SHALL be the caller's register `A+1` (the window re-bases without copying arguments).

#### Scenario: Call re-bases the window without copying
- **WHEN** `CALL A B C` executes
- **THEN** the callee frame's register base becomes the caller base + A and arguments are not copied into a fresh stack

#### Scenario: Results placed at the call site
- **WHEN** a callee executes `RETURN`
- **THEN** `C-1` result values are placed starting at the caller's register A

### Requirement: Core opcode set
The ISA SHALL define core opcodes covering data movement/constants (`MOVE`, `LOADK`, `LOADBOOL`, `LOADNIL`, `LOADUNDEF`), IEEE-754 arithmetic (`ADD`/`SUB`/`MUL`/`DIV`/`MOD`/`POW`/`NEG`), typed integer fast paths (`IADD`/`ISUB`/`IMUL`), comparison/logic (`EQ`, `LOOSEEQ`, `LT`, `LE`, `GT`, `GE`, `NOT`, `TYPEOF`, `INSTANCEOF`), control flow (`JMP`, `TEST`, `CALL`, `TAILCALL`, `RETURN`, `CLOSURE`), object/array/handle ops (`NEWOBJ`, `NEWARR`, `GET_FIELD`, `SET_FIELD`, `GET_PROP`, `SET_PROP`, `GET_IDX`, `SET_IDX`, `GET_UPVAL`, `SET_UPVAL`), memory scoping (`ENTER_SCOPE`, `LEAVE_SCOPE`), async (`AWAIT`, `YIELD`, `RESUME`), and host dispatch (`HALCALL`).

#### Scenario: Semantic arithmetic preserves Number semantics
- **WHEN** an `ADD` instruction operates on two operands resolved as numbers
- **THEN** the result is the IEEE-754 binary64 value the ECMAScript spec mandates

#### Scenario: Branch-pairing test
- **WHEN** `TEST A C` executes and `truthy(R(A)) != C`
- **THEN** the next instruction is skipped

### Requirement: Position-independent .mtb module container
A compiled module SHALL be a flat, position-independent blob with a header (magic `MTS1`, version, tier, flags, repr_mode), a constant pool (f64 numbers, interned strings, layout descriptors), function prototypes, a relocation table, and an optional strippable debug section. A function prototype SHALL carry `num_params`, `num_regs`, `is_async`, the instruction array, constant indices, upvalue descriptors, and per-block arena hints.

#### Scenario: Module records its tier and representation mode
- **WHEN** a module is assembled
- **THEN** its header records the conformance tier and repr_mode so a VM can reject a module it cannot run

#### Scenario: Strippable debug section
- **WHEN** a release module is produced without debug info
- **THEN** the debug section is absent and the module still loads and runs

### Requirement: Constant pool and interned strings
Numbers SHALL be stored as raw f64; small integers MAY be encoded as RK immediates instead of pool entries. Strings SHALL be interned and stored once per module; a string constant SHALL be a pool index whose entry is the intern id, and the runtime string table SHALL map id → UTF-8, length-prefixed, immutable bytes.

#### Scenario: Deduplicated string literal
- **WHEN** the same string literal appears multiple times in a module
- **THEN** it is interned once and referenced by a single intern id

### Requirement: Upvalues for closures
Closures SHALL capture variables by reference via upvalues. While the enclosing frame is live an upvalue SHALL point into that frame's register slot ("open"); when the frame returns, any still-captured upvalue SHALL be "closed" by copying its value into a heap cell the closure owns.

#### Scenario: Closure outlives its defining frame
- **WHEN** a frame returns while a closure still captures one of its locals
- **THEN** the upvalue is closed into a heap cell and the closure continues to observe by-reference semantics

### Requirement: Linking and relocations
Forward references (mutual recursion, hoisted declarations) SHALL emit a relocation `{ site, callee_slot_id }`. After all prototypes are emitted, the linker SHALL resolve each slot id to a prototype index and patch the `Bx` field in a single linear pass. On-device OTA updates SHALL relink only the changed module against the resident symbol table.

#### Scenario: Mutually recursive functions link without co-residency
- **WHEN** two mutually recursive functions are compiled
- **THEN** each emits a relocation against the other's slot id and the linker patches both without ever holding both bodies live at parse time

### Requirement: ISA extensibility with safe fallback
A contiguous high opcode range SHALL be reserved for vendor/extension opcodes. The decoder SHALL dispatch unknown extension opcodes to a registered handler table or trap cleanly if none is registered; it SHALL NOT exhibit undefined behavior. An extension opcode SHALL ship as a triple (encoder support, recognizing pass, VM handler), and dropping any one SHALL degrade gracefully to the core path.

#### Scenario: Unknown opcode traps cleanly
- **WHEN** the decoder encounters an extension opcode with no registered handler
- **THEN** it raises a clean trap rather than executing undefined behavior

#### Scenario: Missing extension recognizer degrades to core
- **WHEN** an extension's recognizing pass is absent from the build
- **THEN** the extension opcode is never emitted and the program compiles via the core lowering
