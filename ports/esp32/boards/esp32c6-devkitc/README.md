# MTSC-1 — ESP32-C6 / C61 DevKitC-1 port

Runs the MTSC-1 engine (the `mtsc-core` interpreter + the `mtsc-resident`
on-chip TypeScript compiler) on the ESP32-C6/C61 — a single-core **RISC-V
RV32IMAC** with **no FPU** (so it uses the `tagged` value representation, like
the Pico Class-A profile). This proves the `no_std` core is portable across ISAs
(it already runs on two Cortex-M boards).

> **Silicon note:** the DevKitC-1 on the bench reports as **`esp32c61`** to
> `espflash` (the board is labelled C6). The firmware therefore builds with the
> `esp32c61` chip features. RV32IMAC + the peripherals used here are common to
> both; retarget the chip features in `Cargo.toml` if you have a true C6.

## I/O is over UART0 (the CP210x port), not the native USB

The C6/C61 has **USB Serial/JTAG** (fixed-function CDC + JTAG), **no USB-OTG**.
`esp-hal` 1.1.1 has **no USB Serial/JTAG driver for this silicon**, so the
console + program I/O run over **UART0** — `GPIO16` (TX) / `GPIO17` (RX) — which
is wired to the board's **USB-to-UART (CP210x) port**. Plug the host cable into
that port (it enumerates as `/dev/ttyUSB0`). Output is via `esp-println`'s UART
backend; input (the loader) reads the UART0 RX FIFO directly.

## Build / flash / run (Podman — the canonical path)

The RISC-V Rust toolchain + `espflash` are containerized (`ports/esp32/Containerfile`)
so builds are reproducible and need no host-installed tools. The make targets run
inside the container over the bind-mounted repo; flash/monitor pass the serial
device through (`--device` + `--group-add keep-groups`).

```bash
make esp32c6-image                    # build the Podman image once (Rust + espflash)
make esp32c6-build                    # build the firmware in the container
make esp32c6-flash                    # flash over the CP210x UART from the container
make esp32c6-monitor                  # open the console (Ctrl-R reset, Ctrl-C exit)
make esp32c6-push SRC=examples/main.ts  # upload a TS file over the UART and run it
```

Override the device with `C6_PORT=/dev/ttyUSB1`. Flashing uses `espflash` over
the CP210x (reliable DTR/RTS auto-reset — no probe, no buttons). For quick local
iteration without a container, `make esp32c6-firmware-host` / `esp32c6-flash-host`
use host `cargo`/`espflash`.

## Edit-and-run (no drive — upload over the UART)

There's no mass-storage drive (no USB-OTG), so the CircuitPython-style workflow
is a **serial loader**: send TypeScript source over the UART terminated by
**Ctrl-D (0x04)**; the firmware recompiles it on-chip and runs it.

```bash
make esp32c6-push SRC=examples/main.ts      # upload a file and print its output
```

A compile error is reported over the console (named, not a crash) and the
previous program keeps running. Until the first upload, a baked default program
runs: it prints `0.1 + 0.2` (→ `0.30000000000000004`, IEEE-754 equivalence on
RISC-V) and cycles the RGB LED.

## Driving the on-board WS2812 RGB LED from TypeScript

`GPIO8` is the addressable **WS2812** LED. TypeScript drives it with the built-in
`neopixel(r, g, b)` (each 0..255); the firmware bit-bangs the WS2812 waveform
with cycle-accurate timing (the `mcycle` CSR at a fixed 160 MHz CPU clock, with
interrupts masked). The colour pattern lives in **TypeScript**, e.g.:

```ts
while (true) {
  neopixel(40, 0, 0); delay(350);   // red
  neopixel(0, 40, 0); delay(350);   // green
  neopixel(0, 0, 40); delay(350);   // blue
}
```

## WiFi (radio profile) — a webpage served *by TypeScript*

A second firmware profile (`--features radio`) brings up WiFi on the no_std
esp-radio/Embassy stack (esp-radio 0.18 + esp-rtos + esp-phy + the C61 WiFi
blob). It starts an **open SoftAP `MTSC-C61`** with a DHCP server, and — the
point — **the webpage is a TypeScript program running on the MTSC VM**, not
hardcoded Rust. The firmware is only plumbing; it runs the engine and exposes:

- `httpServe(html)` — the TS program sets the page HTML (called each update),
- `httpParam()` — the request's `?rgb=RRGGBB` value (0xRRGGBB) or -1,
- `neopixel(r, g, b)` — drive the on-board WS2812.

The baked TS program reads the query, drives the LED, and rebuilds the page —
all in TypeScript (see `src/radio.rs` `PROGRAM`).

```bash
make esp32c6-radio            # build (--features radio) + flash, in the container
# then on your phone/laptop: join WiFi "MTSC-C61" and open http://192.168.2.1/
# click a colour link (or type a hex) -> the on-board LED changes
```

Proof it's TypeScript: the UART prints the program's own `console.log`,
`[TypeScript] built page; LED rgb …`. (Also verified: no panic/trap, and a host
WiFi scan sees `MTSC-C61`.) The default (non-radio) firmware — UART console,
on-chip TS, WS2812 — is unchanged; the radio profile is a separate async entry.
BLE-HID keyboard (via `trouble-host`) is the next radio piece.

## Debugging crashes

On a panic, esp-backtrace prints `panicked at …` + raw `0x42xxxxxx` addresses; on
a reset the ROM prints `rst:0x..`. Two ways to make that actionable:

```bash
make esp32c6-debug      # espflash monitor --elf: live, symbolicates panics
make esp32c6-capture    # reads the UART for 120s and decodes any backtrace to
                        # function (file:line) via llvm-addr2line — trigger the
                        # crash (e.g. change a colour) while it runs
```

**Hard rule learned here:** in the `radio` profile, **never disable interrupts**
(no `critical_section` around anything slow) and never alloc/copy with interrupts
off — esp-radio asserts and resets the chip on interrupt latency. The WS2812
bit-bang runs un-masked; the shared page is swapped by pointer only.

## Status / not yet done

- **USB HID:** not possible over USB on this chip — there is no USB-OTG, only
  USB Serial/JTAG (CircuitPython sets `CIRCUITPY_USB_HID = 0` for this port for
  the same reason). The HID route is **BLE HID** (the C6/C61 has BT5 LE) on the
  esp-radio/`trouble-host` stack — the next radio task.
- **Flash persistence:** an uploaded program currently lives in RAM, so a reset
  reverts to the baked default. Persisting it to a flash partition (so edits
  survive a power-cycle, as on the Pico/Black Pill) is a follow-up.
- **No interrupts:** the firmware is a pure polling loop and masks machine
  interrupts (esp-hal leaves them enabled and routes them into async machinery
  that faults with no handler installed).
