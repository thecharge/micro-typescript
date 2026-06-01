## MODIFIED Requirements

### Requirement: Full STM32F411 HAL
The firmware SHALL implement, behind the existing HAL ops, GPIO for any pin by
`(port,pin)` (`pinMode`/`digitalWrite`/`digitalRead`), PWM, ADC `analogRead` and
the internal `temperatureC()`, `delay`/`now`, I2C/SPI/UART byte operations, and
`serialReadByte` from USB-CDC input.

`analogWrite(pin, duty)` SHALL behave as follows: a timer-capable pin (PA0 =
TIM2_CH1) outputs a real hardware PWM signal at that duty; the on-board LED
(PC13, which has no timer channel) SHALL instead be driven by **software PWM** —
the firmware records the last duty written for PC13 and reproduces that
brightness by toggling the pin in its cooperative loop at a flicker-free carrier
(active-low), so intermediate duty values yield intermediate brightness; any
other non-timer pin SHALL threshold the duty to a digital on/off level.

#### Scenario: GPIO any pin
- **WHEN** TypeScript runs `pinMode(PC13, 1); digitalWrite(PC13, 0)` (LED is active-low)
- **THEN** the onboard LED turns on

#### Scenario: Read the chip temperature
- **WHEN** TypeScript runs `temperatureC()`
- **THEN** a plausible STM32 die temperature in Celsius is returned (internal sensor IN18, STM32 V25/slope formula)

#### Scenario: Real PWM on a timer pin
- **WHEN** TypeScript runs `analogWrite(PA0, duty)` (PA0 = TIM2_CH1)
- **THEN** PA0 outputs a real hardware PWM signal at that duty

#### Scenario: Software PWM on the on-board LED
- **WHEN** TypeScript runs `analogWrite(LED, duty)` with a mid-range duty (e.g. half scale) on PC13
- **THEN** the firmware software-PWMs PC13 (active-low) so the LED shows intermediate brightness, and a continuous duty sweep produces a visible fade up and down

#### Scenario: Threshold on other non-timer pins
- **WHEN** TypeScript runs `analogWrite(pin, duty)` on a non-timer pin that is not the on-board LED
- **THEN** the firmware thresholds the duty to a digital on/off level

#### Scenario: Host-controlled LED via serial
- **WHEN** the host sends `1`/`0` over serial and the board runs the control program
- **THEN** the LED switches on/off accordingly

## ADDED Requirements

### Requirement: Delay keeps the on-board LED software PWM alive
The firmware SHALL continue to service the on-board LED's software PWM for the
full duration of a `delay()` call (rather than freezing the pin at one
instantaneous on/off level), so that a delay-paced program — e.g. the
breathing-LED demo — keeps the LED at its requested brightness while it is
blocked in a delay.

#### Scenario: The LED keeps fading during a delay
- **WHEN** a program sets `analogWrite(LED, duty)` then calls `delay(ms)`
- **THEN** for the whole `ms` the LED is held at the `duty` brightness via software PWM, not stuck fully on or fully off

#### Scenario: Breathing across delays
- **WHEN** the breathing program steps the duty with a `delay()` between steps
- **THEN** the LED shows a smooth fade, because each held brightness is reproduced by software PWM throughout its delay
