# developer-docs Specification

## Purpose
TBD - created by archiving change full-hal-and-docs. Update Purpose after archive.
## Requirements
### Requirement: Plain-language, diagram-rich documentation
The project SHALL provide documentation written in simple words with mermaid
diagrams covering: a simple README, an architecture overview, a HAL reference
with one runnable example per peripheral, the development process, and the full
dialect reference (what TypeScript is supported, how to use it).

#### Scenario: A beginner can find how to use each HAL
- **WHEN** a developer opens the HAL reference
- **THEN** each peripheral (GPIO, PWM, ADC, I2C, SPI, UART) has a short example and a diagram

#### Scenario: The dialect is fully documented
- **WHEN** a developer opens the dialect reference
- **THEN** every supported construct and built-in is listed with an example

