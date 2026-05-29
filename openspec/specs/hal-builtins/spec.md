# hal-builtins Specification

## Purpose
TBD - created by archiving change full-hal-and-docs. Update Purpose after archive.
## Requirements
### Requirement: Full HAL operation set
The HAL SHALL define operations for GPIO (mode/write/read), PWM, ADC read, I2C
byte write/read, SPI transfer, UART byte write, and delay, each reachable from
TypeScript via `HALCALL`. `MockHal` SHALL record writes and serve reads for all
of them.

#### Scenario: Every HAL built-in reaches the HAL
- **WHEN** a TypeScript program calls each HAL built-in
- **THEN** the corresponding HAL operation is invoked and recorded (or a value returned for reads)

### Requirement: HAL TypeScript built-ins
The dialect SHALL provide built-ins `pinMode`, `digitalWrite`, `digitalRead`,
`analogWrite`, `analogRead`, `delay`, `i2cWriteByte`, `i2cReadByte`,
`spiTransfer`, and `uartWriteByte`, each lowering to the matching `HALCALL`.

#### Scenario: digitalWrite drives a pin
- **WHEN** source calls `digitalWrite(25, 1)`
- **THEN** the HAL records a GPIO write of pin 25 high

#### Scenario: analogRead returns a value
- **WHEN** the ADC is programmed to return a value and source calls `analogRead(26)`
- **THEN** the call yields that value

### Requirement: Developer type declarations
The toolchain SHALL provide a `mtsc.d.ts` declaring every HAL built-in and the
`console` API, and a per-board pins declaration, so an editor type-checks
programs against the supported surface.

#### Scenario: Editor sees the built-ins
- **WHEN** a developer includes `mtsc.d.ts`
- **THEN** `digitalWrite`, `analogWrite`, etc. and board pin names are typed

