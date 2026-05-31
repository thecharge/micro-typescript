# configurable-buses Specification

## Purpose
TBD - created by archiving change rp2040-peripheral-hal. Update Purpose after archive.
## Requirements
### Requirement: Configurable I2C/SPI/UART pins from TypeScript
The dialect SHALL provide `i2cConfig(bus, sda, scl, freq)`,
`spiConfig(bus, sck, tx, rx, freq)`, and `uartConfig(port, tx, rx, baud)`
built-ins. Calling one SHALL set the chosen pins' function and (re)initialize
the bus at the given speed before subsequent transfers use it. Each built-in's
arguments SHALL be packed into the single HAL-call argument and decoded by the
firmware. If a chosen pin cannot carry the requested function, the config SHALL
be rejected (logged) and the previous/default configuration SHALL remain.

#### Scenario: Configure I2C pins then transfer
- **WHEN** a program runs `i2cConfig(0, 4, 5, 100000); i2cWriteByte(0, 60, 1);`
- **THEN** I2C0 is set up on SDA=GP4, SCL=GP5 at 100 kHz and the byte is clocked out on those pins

#### Scenario: Configure SPI pins
- **WHEN** a program runs `spiConfig(0, 18, 19, 16, 1000000); spiTransfer(0, 255);`
- **THEN** SPI0 uses SCK=GP18, TX=GP19, RX=GP16 at 1 MHz for the transfer

#### Scenario: Configure UART pins
- **WHEN** a program runs `uartConfig(0, 0, 1, 115200); uartWriteByte(0, 65);`
- **THEN** UART0 transmits on TX=GP0 at 115200 baud

#### Scenario: Defaults without config
- **WHEN** a program transfers on a bus without ever calling its config
- **THEN** the bus uses the documented Pico default pins and speed

