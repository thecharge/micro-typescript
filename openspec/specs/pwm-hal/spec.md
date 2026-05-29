# pwm-hal Specification

## Purpose
TBD - created by archiving change pwm-led-dialect. Update Purpose after archive.
## Requirements
### Requirement: PWM HAL operation
The HAL SHALL expose a `PWM_SET` operation reachable from TypeScript via `HALCALL`, taking an encoded `(pin, duty)` argument, that sets the PWM duty cycle on the given pin. The RP2040 board SHALL implement it for the onboard LED (GP25).

#### Scenario: TypeScript sets LED brightness
- **WHEN** a TypeScript program calls the PWM intrinsic with the LED pin and a duty value
- **THEN** the firmware sets the LED PWM duty to that value and the LED brightness changes accordingly

#### Scenario: Duty is editable from the drive
- **WHEN** the user edits the TypeScript on the MSC drive to use a different duty value and saves
- **THEN** the recompiled program drives the LED at the new brightness

### Requirement: analogWrite intrinsic
The dialect SHALL provide a built-in `analogWrite(pin, duty)` that lowers to `HALCALL PWM_SET`, usable directly or wrapped in a user class.

#### Scenario: analogWrite lowers to a HAL call
- **WHEN** source calls `analogWrite(25, 512)`
- **THEN** the compiler emits a `HALCALL PWM_SET` with the encoded pin/duty and the HAL records the write

