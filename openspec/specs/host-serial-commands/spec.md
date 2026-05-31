# host-serial-commands Specification

## Purpose
TBD - created by archiving change rp2040-peripheral-hal. Update Purpose after archive.
## Requirements
### Requirement: Read host input from TypeScript
The dialect SHALL provide `serialReadByte()` returning the next byte the host
sent over the USB serial port, or `-1` when no byte is waiting. The firmware
SHALL buffer received bytes so a script can poll them; the BOOTSEL reboot
control byte SHALL NOT be delivered to the script.

#### Scenario: Read a sent byte
- **WHEN** the host sends the character `A` and the program runs `serialReadByte()`
- **THEN** the call returns `65`, and a subsequent call returns `-1` until more arrives

### Requirement: Host↔board control demo
The project SHALL ship a board program and a host Node program that communicate
over the serial port: the host sends single-character commands and the board
acts and replies. `1`/`0` SHALL switch the LED on/off, `t` SHALL report the chip
temperature, and `a` SHALL report an ADC reading.

#### Scenario: Switch the LED from the host
- **WHEN** the Node program sends `1` then `0`
- **THEN** the board turns the LED on then off and replies `LED on` / `LED off`

#### Scenario: Read the sensor from the host
- **WHEN** the Node program sends `t`
- **THEN** the board replies with the temperature (e.g. `temp=28.5`)

