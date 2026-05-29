# ts-dialect-oop Specification

## Purpose
TBD - created by archiving change pwm-led-dialect. Update Purpose after archive.
## Requirements
### Requirement: User functions
The dialect SHALL support function declarations with parameters and `return`, calls, and recursion, compiled to MTSC-1 prototypes invoked via the sliding-window `CALL`/`RETURN`.

#### Scenario: Function call returns a value
- **WHEN** source declares `function add(a, b) { return a + b; }` and evaluates `add(2, 3)`
- **THEN** the result is `5`

#### Scenario: Recursion
- **WHEN** source declares a recursive factorial and calls `fact(5)`
- **THEN** the result is `120`

### Requirement: Dynamic objects and member access
The VM SHALL support dynamic objects keyed by interned property name via `GET_PROP`/`SET_PROP`, and the dialect SHALL support `obj.prop` reads and `obj.prop = value` writes.

#### Scenario: Property round-trip
- **WHEN** source sets `o.x = 7` then reads `o.x`
- **THEN** the value is `7`

### Requirement: Classes
The dialect SHALL support `class` with fields, a `constructor`, and methods; `new C(args)` constructs an instance and runs the constructor with `this`; `obj.method(args)` dispatches to the method with `this` bound to the instance.

#### Scenario: Class method uses this
- **WHEN** a class stores a value in the constructor and a method returns it plus an argument
- **THEN** constructing the instance and calling the method yields the expected sum

### Requirement: Multi-file imports
The resident compiler SHALL resolve `import { X } from "./file"` by reading the sibling `.ts` file from the filesystem and compiling the declarations together, so a class defined in one file is usable from another.

#### Scenario: Index imports a class from another file
- **WHEN** `main.ts` imports a class from `./pwmled` and uses it
- **THEN** both files compile together and the program runs using the imported class

