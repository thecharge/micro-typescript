## Context

The firmware already steps the VM cooperatively and applies one effect (PWM
duty) to hardware between steps via a `DeviceHost` that records intent. The VM
host (`Host` trait) is synchronous and has no heap/peripheral access, so all
hardware effects must be applied by the firmware loop, not inside `hal_call`.
The RP2040 peripherals are available through `rp2040-hal` (re-exported by
`rp-pico`) and the `rp2040-pac` register blocks.

Constraints:
- The HAL call passes one `f64` argument (encoded), returns one value.
- `rp2040-hal` GPIO pins are *typed per pin*, which does not fit "set any pin by
  number". GPIO must therefore be driven by register access that works for all
  30 pins from a runtime pin number.
- Reads (`digitalRead`, `analogRead`, `i2cReadByte`, `spiTransfer`,
  `temperatureC`) must return synchronously from `hal_call`, so the peripherals
  they read must be reachable at call time — i.e. the host must hold them.

## Goals / Non-Goals

**Goals:**
- `pinMode`/`digitalWrite`/`digitalRead` work for any GPIO 0–29.
- `analogRead(26..29)` reads ADC channels 0–3; `temperatureC()` reads channel 4.
- `delay(ms)`/`now()` use the timer.
- `i2cWriteByte`/`i2cReadByte`, `spiTransfer`, `uartWriteByte` drive the real
  buses on their default Pico pins.
- One `PicoHal` type implements `mtsc_core::vm::Host<Tagged>` and owns every
  peripheral, so reads return real values synchronously.

**Non-Goals:**
- Configurable bus pins from TypeScript (fixed default pins per bus this round).
- PIO, DMA, multicore, USB-from-script, interrupts-from-script.
- Per-call I2C/SPI bus re-init; buses are initialized once at boot.

## Decisions

### D1. Move hardware ownership into a `PicoHal` host
Replace the recording `DeviceHost` with `PicoHal`, which **owns** the timer, ADC,
PWM channel, I2C0/1, SPI0/1, UART0/1, and the GPIO register access, and
implements `Host<Tagged>`. `hal_call` then performs the effect (and reads return
real values) directly. **Alternative:** keep recording + apply in the loop —
rejected because reads (`digitalRead`/`analogRead`/`i2cReadByte`) must return a
value *from* `hal_call`, which recording cannot do. PWM stops being special; it
is just another op.

### D2. GPIO by direct register access (any pin)
For a runtime pin number, configure the pad and IO-bank function to SIO and set
direction/level via the SIO `GPIO_OE`/`GPIO_OUT`/`GPIO_OE_SET/CLR`,
`GPIO_OUT_SET/CLR` and read `GPIO_IN`. Pull-ups are set in the pad control
register. This single path covers all 30 pins from a number. **Alternative:**
`rp2040-hal` typed pins or `DynPin` — rejected as awkward to index by number and
to hold 30 of them; raw SIO/PADS is the standard idiom for "GPIO by number".

### D3. ADC including the temperature sensor
Use `rp2040_hal::Adc`. `analogRead(pin)` maps pin 26→ch0 … 29→ch3 and reads a
one-shot. `temperatureC()` enables the temp sensor (channel 4), reads the raw
value, and converts with the datasheet formula `27 - (V - 0.706)/0.001721`,
where `V = raw * 3.3 / 4096`. Returns degrees Celsius as a number. The raw ADC is
12-bit; `analogRead` returns 0..4095 (documented).

### D4. Buses initialized once at boot with default Pico pins
- I2C0 on GP4 (SDA)/GP5 (SCL); I2C1 on GP6/GP7, 100 kHz.
- SPI0 on GP18 (SCK)/GP19 (TX)/GP16 (RX); SPI1 on GP10/GP11/GP12, 1 MHz, mode 0.
- UART0 on GP0 (TX)/GP1 (RX); UART1 on GP8/GP9, 115200 8N1.
`i2cWriteByte`/`readByte`/`spiTransfer`/`uartWriteByte` use the bus index in the
encoded argument to pick `0` or `1`. Pins are fixed this round (documented).

### D5. delay/now via the timer
`PicoHal` holds the `Timer`. `delay(ms)` busy-waits using `timer.get_counter()`;
because the firmware loop already bounds VM steps, a short on-call busy delay is
acceptable. `now()` returns `get_counter().ticks()/1000` as milliseconds.

### D6. New `temperatureC()` built-in
Add HAL op `TEMP_READ`. The dialect built-in `temperatureC()` takes no args and
lowers to `HALCALL TEMP_READ`. MockHal returns a programmable temperature so the
emulator/test can exercise it.

### D7. Configurable bus pins, packed into the one HAL argument
A HAL call carries one `f64`; the existing built-in lowering already encodes
arguments as `sum(arg[i] * multiplier[i])`. Bus config packs several small
fields the same way, and every value stays an exact integer below `2^53`:
- `i2cConfig(bus, sda, scl, freq)` → `bus*2^40 + sda*2^32 + scl*2^24 + freq`
- `spiConfig(bus, sck, tx, rx, freq)` → `bus*2^39 + sck*2^34 + tx*2^29 + rx*2^24 + freq`
- `uartConfig(port, tx, rx, baud)` → `port*2^40 + tx*2^32 + rx*2^24 + baud`

(`freq`/`baud` < 2^24 = 16.7M covers 100 kHz I2C, MHz SPI, and 115200 baud.)
The firmware decodes with integer/bit math. To honor chosen pins at runtime, the
firmware sets each pin's **IO-bank function select** to the bus function (I2C/
SPI/UART) and configures the peripheral register block, rather than the
typed-pin `rp2040-hal` constructors (which cannot take a pin chosen by number).
If a chosen pin cannot carry that function, the config is rejected and logged;
the previous/default config stays. Without any config call, buses use Pico
defaults (I2C0 GP4/5, SPI0 GP18/19/16, UART0 GP0/1). **Alternative:** a
multi-argument HAL call or an args-object handle — rejected to avoid changing
the call ABI; packing fits comfortably.

### D8. Host↔board command channel and the advanced demo
The board already exposes a USB-CDC serial port for output. To receive commands,
the firmware **buffers received serial bytes** in `PicoHal`; a new
`serialReadByte()` built-in (`SERIAL_READ`) returns the next byte or `-1` when
the buffer is empty, so a TypeScript loop can react to host input. `Ctrl-B`
(reboot to BOOTSEL) is still intercepted by the firmware and not delivered to the
script.

The advanced demo is two programs over one serial line:

```mermaid
sequenceDiagram
    participant Node as Host (Node: examples/host/control.js)
    participant Board as Pico (examples/board/control.ts)
    Node->>Board: '1'  (LED on)
    Board-->>Node: "LED on"
    Node->>Board: 't'  (temperature?)
    Board-->>Node: "temp=28.5"
    Node->>Board: 'a'  (ADC?)
    Board-->>Node: "adc=2014"
    Node->>Board: '0'  (LED off)
    Board-->>Node: "LED off"
```

Board side: a `while (true)` loop reads `serialReadByte()`; on `1`/`0` it sets
the LED (PWM full/off), on `t` it `console.log`s `temperatureC()`, on `a` it
`console.log`s `analogRead(A0)`. Host side: a small Node script using the serial
port that sends a character and prints the reply (also usable interactively).
MockHal queues input bytes so the same loop is testable in the emulator.

## Risks / Trade-offs

- [Borrowing all peripherals into one `PicoHal` while the VM owns the host] →
  build `PicoHal` once before constructing the VM; the VM owns it for the
  program's lifetime; on recompile a fresh VM is built but the peripherals must
  be moved out and back in → keep peripherals in the `PicoHal` and move the
  whole host across VM rebuilds (take it out of the old VM, reuse for the new).
- [Raw SIO/PADS register access is `unsafe`] → confine it to a small, reviewed
  `gpio` module with `// SAFETY:` notes; it only touches GPIO registers.
- [I2C/SPI to a missing device blocks/errs] → use the HAL's non-panicking
  results; on error return 0 and continue (a missing device must not hang the
  board).
- [Fixed bus pins may not match a user's wiring] → documented; configurable pins
  are a follow-up change.
- [Temperature formula precision] → datasheet formula; good enough for a demo,
  documented as approximate.

## Migration Plan

1. Add `TEMP_READ` op + `temperatureC` built-in + MockHal temp + emulator test
   (host-only, no hardware).
2. Build `PicoHal` owning timer/adc/pwm/gpio and move the firmware from
   `DeviceHost` to it; keep PWM behavior identical; verify LED still breathes.
3. Add GPIO register driver; verify `digitalWrite`/`digitalRead` on a real pin.
4. Add ADC + `temperatureC`; verify `analogRead` and temperature over serial.
5. Add I2C/SPI/UART init + ops; verify with a logic analyzer or a known device
   where available, else confirm they run without hanging.
6. Update `board.toml`, `mtsc.d.ts`, docs, examples.

Rollback: the change is contained to the Pico firmware plus one new op; revert
the firmware to the recording `DeviceHost` if a peripheral misbehaves.

## Open Questions

- Should bus pins be selectable from TypeScript (needs a multi-arg HAL call or an
  args object)? Deferred.
- Should `delay` cooperatively yield instead of busy-wait for long delays? For
  now short busy-wait; long delays are discouraged in the docs.
