## ADDED Requirements

### Requirement: USB MSC + CDC presentation
During normal operation the device SHALL enumerate as a USB composite device exposing an MSC code drive (default label `MTSCPY`, configurable) backed by a FAT filesystem and a CDC serial REPL/console. Alternate file/console transports (BLE/Wi-Fi) MAY be offered where the board has the radio and the capability is enabled.

#### Scenario: Board appears as a drive and a serial console
- **WHEN** the device is plugged into a host
- **THEN** it presents both an MSC drive and a CDC serial console

### Requirement: FAT single-writer storage
Storage SHALL be a FAT filesystem on a flash block device. The host and device SHALL never write the filesystem simultaneously: by default the host has read/write and the device read-only; `@mtsc/storage.remount` SHALL flip ownership so the device can write (then the host sees it read-only). The supervisor SHALL enforce this invariant and refuse the illegal combination. Writes SHALL be wear-leveled and transactional, and a partially-written file SHALL be detected on mount and rolled back.

#### Scenario: Simultaneous writes refused
- **WHEN** a configuration would let host and device both write the filesystem
- **THEN** the supervisor refuses the illegal combination

#### Scenario: Power-loss rollback
- **WHEN** the device reboots after a power loss mid-write
- **THEN** the partially-written file is detected on mount and rolled back

### Requirement: Compile-on-save via the resident compiler
When a `.ts` file is saved to the MSC drive, the supervisor SHALL detect the completed write (with debounce), re-acquire device write access, and compile the changed module(s) to `.mtb` with the resident sliding-window compiler (Core dialect), resolving imports per the module system. On success the `.mtb` SHALL be cached on-filesystem and the app reloaded; on failure the diagnostic SHALL be written to `compile_out.txt` and shown on the REPL while the previous good build keeps running. A directly deployed `.mtb` SHALL skip the resident compiler.

#### Scenario: Edit and run with no host toolchain
- **WHEN** a user saves `main.ts` to the drive
- **THEN** the resident compiler compiles it on-device and the app reloads with no host tools required

#### Scenario: Compile error keeps last good build running
- **WHEN** a saved file fails to compile on-device
- **THEN** the diagnostic is written to `compile_out.txt` and the previously running build continues

### Requirement: Supervisor lifecycle
`boot.ts` SHALL run once at power-on before USB is fully configured (output to `boot_out.txt`), setting USB/storage policy and not re-running on soft reload. `main.ts` SHALL run after every reload until it finishes, throws, or is interrupted; on completion the VM and hardware SHALL be re-initialized to a clean state (fresh arenas, released handles, deinitialized peripherals). Auto-reload SHALL fire on filesystem writes after a successful compile-on-save and SHALL be suspendable; it SHALL be suspended while the REPL is active.

#### Scenario: Fresh VM per reload
- **WHEN** `main.ts` completes and a reload occurs
- **THEN** the VM and hardware are reset to a clean state so no stale state is inherited

#### Scenario: boot.ts runs once
- **WHEN** a soft reload occurs
- **THEN** `boot.ts` is not re-run while `main.ts` is

### Requirement: REPL over CDC
A line-oriented REPL over CDC SHALL run the same VM, compiling single statements with the resident compiler; entering the REPL SHALL provide a fresh VM not sharing `main.ts` state.

#### Scenario: REPL evaluates a statement
- **WHEN** a user enters an expression at the CDC REPL
- **THEN** it is compiled and evaluated by the same VM and the result is shown

### Requirement: Safe mode crash containment
After a hard fault, brown-out, watchdog reset, repeated reload-crash loop, or unhandled native fault, the supervisor SHALL enter safe mode: it SHALL NOT run user `main.ts`, SHALL keep the MSC drive mounted for repair, SHALL run `safemode.ts` if present, and SHALL expose the reason via `@mtsc/sys.safeModeReason`.

#### Scenario: Bad program can always be replaced
- **WHEN** a program repeatedly crashes on reload
- **THEN** the device enters safe mode with the drive mounted so the offending file can be replaced, and never bricks from user code

### Requirement: Status and output feedback
The device SHALL provide configurable status feedback (e.g. LED codes: completed, ended-on-exception, safe mode, running) and SHALL stream console/exception output and stack traces to the CDC REPL and to `output.txt`.

#### Scenario: Exception is surfaced
- **WHEN** `main.ts` ends on an uncaught exception
- **THEN** the status indicator reflects the error and the trace is written to `output.txt` and the REPL
