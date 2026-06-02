## ADDED Requirements

### Requirement: ESP32 builds run in a reproducible Podman container
The ESP32 RISC-V toolchain (the pinned Rust target + `espflash`) SHALL be
provided by a `Containerfile`, and the `make esp32c6-*` targets SHALL build the
firmware inside that container by default (mounting the repo), so a build does
not depend on host-installed tools. Host-only fallbacks MAY exist as separate
`*-host` targets.

#### Scenario: Build without host toolchain
- **WHEN** `make esp32c6-image` then `make esp32c6-build` is run on a machine with only Podman
- **THEN** the firmware ELF is produced inside the container, without installing Rust/espflash on the host

### Requirement: Flash/monitor from the container with device pass-through
The flash and monitor targets SHALL run `espflash` inside the container with the
serial device passed through (`--device`) and the host's serial group retained,
so flashing/monitoring work containerized.

#### Scenario: Flash over the UART from the container
- **WHEN** `make esp32c6-flash` is run with the board on its UART (CP210x) port
- **THEN** the container's `espflash` flashes the board over the passed-through device

### Requirement: The container workflow is documented
The port README SHALL document the Podman image build, the container build/flash/
monitor targets, the device pass-through, and the host fallbacks.

#### Scenario: Documented commands
- **WHEN** a developer reads the ESP32 port README
- **THEN** it shows the `make esp32c6-image/build/flash/monitor` commands and how the serial device is passed into the container
