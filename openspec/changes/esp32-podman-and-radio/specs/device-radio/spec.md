## ADDED Requirements

### Requirement: TypeScript WiFi capability
The dialect SHALL expose a `wifi` API usable from TypeScript — at minimum
`wifi.connect(ssid, password)`, `wifi.status()` (returns a connection state), and
`wifi.ip()` — lowering to HAL operations. On a target without WiFi support the
calls SHALL fail with a **named** diagnostic/runtime reason (not a crash),
following the dialect's capability-gating rule.

#### Scenario: Connect from TypeScript
- **WHEN** a program runs `wifi.connect("ssid", "pw")` on a WiFi-capable target
- **THEN** the firmware joins the network and `wifi.status()` reflects the connection

#### Scenario: Named unavailability
- **WHEN** a program uses `wifi.*` on a target whose silicon/stack has no WiFi (e.g. the C61 esp-hal build)
- **THEN** it surfaces a named reason ("WiFi not available on this target") rather than failing silently or crashing

### Requirement: TypeScript Bluetooth (BLE HID) capability
The dialect SHALL expose a `bluetooth` API including a BLE-HID keyboard:
`bluetooth.startHid(name)` and `bluetooth.sendKey(code)` (and/or `sendText`),
lowering to HAL operations, with the same named-unavailability rule.

#### Scenario: Act as a BLE HID keyboard
- **WHEN** a program runs `bluetooth.startHid("mtsc-kbd")` then `bluetooth.sendText("hi")` on a BLE-capable target
- **THEN** the board advertises as a BLE HID keyboard and a paired host receives the keystrokes

#### Scenario: Named unavailability
- **WHEN** `bluetooth.*` is used on a target without a BLE stack
- **THEN** a named reason is surfaced

### Requirement: WiFi/BLE firmware track for the C61
Because no Rust radio crate supports the ESP32-C61, the WiFi/BLE firmware SHALL
be built on the **ESP-IDF** track (which supports the C61) — an ESP-IDF
application that hosts the MTSC-1 engine and bridges the `wifi`/`bluetooth` HAL
ops to ESP-IDF's WiFi/BLE — built and flashed via the Podman container. The
esp-hal `no_std` firmware SHALL keep working for the non-radio features
(console, on-chip TS, WS2812) and report radio ops as unavailable.

#### Scenario: Radio build targets the C61 via ESP-IDF
- **WHEN** the radio firmware is built for the bench C61
- **THEN** it is the ESP-IDF profile (not esp-hal), produced in the Podman container, and WiFi/BLE HAL ops are functional
