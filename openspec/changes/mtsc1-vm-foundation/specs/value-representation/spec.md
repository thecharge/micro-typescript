## ADDED Requirements

### Requirement: ValueRepr trait abstraction
Every opcode and the dispatch loop SHALL be written against a `ValueRepr` trait exposing construction (`from_number`, `from_bool`, `undefined`, `null`, `from_handle`), inspection (`tag`, `as_number`, `as_bool`, `as_handle`), and semantics (`is_truthy`, `strict_eq`). The interpreter SHALL NOT assume any concrete representation. The concrete encoding SHALL be selected at build time per target.

#### Scenario: Opcodes use only trait methods
- **WHEN** an opcode operates on a value
- **THEN** it does so only through `ValueRepr` methods, with no representation-specific code in the interpreter

### Requirement: NaN-boxing variant for FPU targets
On FPU targets a value SHALL be a 64-bit slot where non-NaN doubles are themselves and all other types live in the payload of a quiet NaN (a tag plus a payload holding a 16-bit handle or 32-bit int). `as_number` on a non-NaN slot SHALL be the identity (zero cost); handles/bools/undefined/null SHALL be decoded by masking the payload.

#### Scenario: Immediate double in a numeric hot loop
- **WHEN** a numeric value is stored in a NaN-box slot
- **THEN** reading it as a number requires no boxing and no heap access

### Requirement: Tagged-union variant for non-FPU targets
On non-FPU targets a value SHALL be a tagged union keeping integer/bool/handle cases inline in a 32-bit payload with a cheap tag switch; genuine fractional `f64` values SHALL be boxed into the heap and referenced by handle, so software-emulated float cost is paid only by code that uses fractional numbers.

#### Scenario: Integer stays 32-bit on a no-FPU chip
- **WHEN** an integer value is held on a non-FPU build
- **THEN** it lives inline in the 32-bit payload without being routed through f64 bit-twiddling

### Requirement: Observational equivalence of representations
The two representations SHALL be observationally identical at the language level: `as_number` SHALL always yield the exact IEEE-754 value the program expects and results such as `0.1 + 0.2` SHALL be identical across representations. The internal integer inlining and immediate-double optimizations SHALL be invisible.

#### Scenario: Same program, same result on both reps
- **WHEN** the same module is run under NaN-box and under tagged-union on the emulator
- **THEN** the observable outputs are identical

### Requirement: Unboxed locals permitted between box boundaries
The optimizing tiers and the JIT MAY keep proven-numeric registers unboxed (native `f64`/`i32`) within a basic block, between a box-out and box-in pair. The interpreter baseline SHALL re-box at block boundaries so observable semantics are unchanged.

#### Scenario: Unboxing does not change observable behavior
- **WHEN** the JIT unboxes a register inside a block
- **THEN** the value is re-boxed at the block boundary and the observable result matches the interpreter
