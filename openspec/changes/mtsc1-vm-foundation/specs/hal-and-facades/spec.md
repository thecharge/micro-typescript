## ADDED Requirements

### Requirement: Single async HalTrait calling convention
The VM core SHALL reach hardware only through one Rust `HalTrait` whose operations (GPIO configure/set/get; I2C init/write/read/scan; SPI init/configure/xfer; UART init/write/read; ADC read; PWM configure; `pin_alias`; `now`) are `async` and return `Result<_, HalError>`. The VM SHALL invoke it solely via `HALCALL A B C`, where B selects the operation, C is a handle to an args object, and the result is placed in `R(A)`.

#### Scenario: HAL op integrates with async suspension
- **WHEN** a script awaits a HAL operation that is not yet ready
- **THEN** the operation is a real Embassy future and the core sleeps until the peripheral is ready

#### Scenario: HALCALL routes by operation selector
- **WHEN** `HALCALL A B C` executes
- **THEN** operation B is dispatched with the args object at handle C and its result is stored in `R(A)`

### Requirement: CircuitPython-compatible facade
The platform SHALL ship CircuitPython-compatible facades (`board`, `digitalio`, `busio`, `analogio`, `pwmio`, `microcontroller`) as TypeScript compiled to bytecode (not engine code), reproducing the published API surface (e.g. `DigitalInOut` with `.direction`/`.value`/`.pull`/`.drive_mode`/`.deinit()`; `I2C` with `.scan()`/`.writeto()`/`.readfrom_into()`/`.try_lock()`/`.unlock()`; `SPI`; `UART`). These facades SHALL lower to `HalTrait` calls.

#### Scenario: Setting a digital pin lowers to HAL
- **WHEN** a script sets `led.value = true` on a `DigitalInOut`
- **THEN** it lowers to a `gpio_set` HAL operation

#### Scenario: board.LED maps to the onboard LED
- **WHEN** a script references `board.LED`
- **THEN** it resolves to the board's onboard LED pin, consistent across boards

### Requirement: MicroPython-compatible facade
The platform SHALL ship a MicroPython-compatible `machine` facade (`Pin`, `I2C`, `SPI`, `ADC`, `PWM`, `UART`, `Timer`) reproducing the published API surface, lowering to the same `HalTrait` calls as the CircuitPython facade.

#### Scenario: machine.Pin value lowers to HAL
- **WHEN** a script calls `p.value(1)` on a `machine.Pin`
- **THEN** it lowers to a `gpio_set` HAL operation

### Requirement: One HAL implementation serves both ecosystems
A board author SHALL implement `HalTrait` once and thereby provide both the CircuitPython and MicroPython facade surfaces. Where the two ecosystems disagree (e.g. unified cross-board pins vs per-port numeric pins), each facade SHALL preserve its own ecosystem's contract rather than forcing a merge.

#### Scenario: Both facades work over one HAL impl
- **WHEN** a board provides a single `HalTrait` implementation
- **THEN** both `digitalio`/`busio`/… and `machine` facade code run against it

### Requirement: Pin aliasing resolution
Board pin names (`board.*`) SHALL be resolved at compile time to a `PinId` where the board is known, falling back to a runtime `pin_alias` lookup for late-bound boards.

#### Scenario: Compile-time pin resolution
- **WHEN** the target board is known at compile time
- **THEN** `board.SCL` is resolved to its `PinId` during compilation

### Requirement: MockHal for host execution
A `MockHal` implementing `HalTrait` SHALL exist with scriptable peripherals so identical facade code runs unmodified on the host, and tests SHALL be able to assert on the resulting HAL call trace.

#### Scenario: Facade code runs unmodified on MockHal
- **WHEN** CircuitPython/MicroPython facade code runs under `MockHal`
- **THEN** it produces a HAL call trace that tests can assert on, with no source changes
