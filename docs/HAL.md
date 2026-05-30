# Hardware commands (the HAL)

This page lists every command your TypeScript can use to talk to hardware.
Each one is a normal function you just call. Pins are numbers. On the Pico you
can also use the names `LED`, `A0`, `A1`, `A2`.

## How a command reaches the hardware

When you call something like `analogWrite(LED, 32768)`, this happens:

```mermaid
flowchart LR
    TS["analogWrite(LED, 32768)"] --> BC[bytecode HALCALL]
    BC --> VM[the engine]
    VM --> HAL[HAL: the hardware driver]
    HAL --> PIN[the real pin / LED]
```

On your computer (the emulator) the last box is a fake "MockHal" that just
records what you did, so tests can check it. On the board it is the real chip.

## The commands

### LED / digital output — `digitalWrite`, `pinMode`

Turn a pin fully on (1) or fully off (0). Good for LEDs and relays.

```ts
pinMode(LED, 1);        // 1 = output
digitalWrite(LED, 1);   // on
delay(500);
digitalWrite(LED, 0);   // off
```

### Read a button — `digitalRead`

Read if a pin is high (1) or low (0).

```ts
pinMode(16, 2);                 // 2 = input with pull-up
let pressed = digitalRead(16);  // 0 or 1
```

### Brightness — `analogWrite` (PWM)

PWM makes a pin blink very fast so it looks dim or bright. `duty` is `0` (off)
to `65535` (full). On the Pico this controls the real LED.

```ts
analogWrite(LED, 0);      // off
analogWrite(LED, 16384);  // dim  (about 25%)
analogWrite(LED, 65535);  // full
```

```mermaid
flowchart LR
    Z["duty = 0 → off"] --- H["duty = 32768 → half"] --- F["duty = 65535 → full"]
```

### Read a sensor — `analogRead` (ADC)

Read an analog value (like a knob or light sensor). Returns `0` to `65535`.

```ts
let v = analogRead(A0);
console.log("sensor = " + v);
```

### Wait — `delay`

Wait for some milliseconds.

```ts
delay(1000);  // wait 1 second
```

### I2C — `i2cWriteByte`, `i2cReadByte`

Talk to chips on the I2C bus, one byte at a time.

```ts
i2cWriteByte(0, 60, 1);          // bus 0, address 60, send byte 1
let b = i2cReadByte(0, 60);      // read one byte back
```

### SPI — `spiTransfer`

Send one byte over SPI; you get one byte back at the same time.

```ts
let got = spiTransfer(0, 255);   // bus 0, send 0xFF, read the reply
```

### UART (serial) — `uartWriteByte`

Send one byte out a serial port.

```ts
uartWriteByte(0, 65);  // send the letter 'A' (65) on port 0
```

### Chip temperature — `temperatureC`

Read the RP2040's built-in temperature sensor, in degrees Celsius.

```ts
let t = temperatureC();
console.log("temp = " + t);
```

### Read a host command — `serialReadByte`

Read one byte the host computer sent over the USB serial port. Returns `-1`
when nothing is waiting, so you can poll it in a loop. This lets the host
control the board (see the demo in [USAGE.md](USAGE.md)).

```ts
while (true) {
    let b = serialReadByte();
    if (b === 49) { analogWrite(LED, 65535); }  // host sent '1'
    if (b === 48) { analogWrite(LED, 0); }       // host sent '0'
}
```

### Choose bus pins — `i2cConfig`, `spiConfig`, `uartConfig`

Pick which pins (and speed) a bus uses, from TypeScript. Call this once before
you use the bus.

```ts
i2cConfig(0, 4, 5, 100000);          // I2C0: SDA=GP4, SCL=GP5, 100 kHz
spiConfig(0, 18, 19, 16, 1000000);   // SPI0: SCK=GP18, TX=GP19, RX=GP16, 1 MHz
uartConfig(0, 0, 1, 115200);         // UART0: TX=GP0, RX=GP1, 115200 baud
```

### Print — `console.log`

Show text or numbers on the USB serial console (`make monitor`).

```ts
console.log("hello");
console.log("value = " + 42);
```

## Quick table

| Command | What it does | Returns |
|---|---|---|
| `pinMode(pin, mode)` | set pin direction (0 in, 1 out, 2 in-pullup) | — |
| `digitalWrite(pin, level)` | set pin on/off | — |
| `digitalRead(pin)` | read pin on/off | 0 or 1 |
| `analogWrite(pin, duty)` | set brightness (PWM), duty 0..65535 | — |
| `analogRead(pin)` | read sensor (ADC) | 0..65535 |
| `delay(ms)` | wait | — |
| `i2cWriteByte(bus, addr, byte)` | I2C write | — |
| `i2cReadByte(bus, addr)` | I2C read | a byte |
| `spiTransfer(bus, byte)` | SPI send + receive | a byte |
| `uartWriteByte(port, byte)` | serial write | — |
| `console.log(...)` | print | — |

Runnable versions of every example above are in `examples/hal/`. Try one:
```bash
make emu EX=examples/hal/02-pwm-brightness.ts
```

## How a pin number is written (per board)

A command like `digitalWrite(pin, level)` carries **one number** for the pin.
Each board decides what that number means:

- **Pico (RP2040):** the number *is* the GPIO number. `LED` = 25, `A0` = 26.
- **Black Pill (STM32F411):** ports are letters (A–H), so a pin is encoded as
  **`port * 16 + pin`**. PA0 = 0, PB0 = 16, PC0 = 32, and the on-board LED
  **PC13 = 2 × 16 + 13 = 45**. The firmware splits that back into a port and a
  bit and drives the right GPIO register.

You almost never compute this yourself — you use the **names**. Include the
board's types file (`ts/types/mtsc.d.ts` for the Pico, `ts/types/blackpill.d.ts`
for the Black Pill) and write `LED`, `PC13`, `PA0`, … The compiler fills in the
right number for the board you are building for.

> The on-board LED differs: on the Pico, `digitalWrite(LED, 1)` turns it **on**;
> on the Black Pill, PC13 is **active-low**, so `digitalWrite(LED, 0)` turns it
> **on**.

## What runs where (today)

| Command | Emulator (your PC) | Pico (RP2040) | Black Pill (STM32F411) |
|---|---|---|---|
| console.log, strings, math | ✅ | ✅ | ✅ |
| analogWrite (PWM) | ✅ | ✅ real LED | ✅ real on PA0/TIM2; LED (PC13) on/off |
| pinMode / digitalWrite / digitalRead | ✅ | ✅ any pin 0–29 | ✅ any pin, by port+pin |
| analogRead (ADC) | ✅ (set in tests) | ✅ (GP26–28) | ✅ (PA0–PA7, PB0/1, PC0–5) |
| temperatureC | ✅ | ✅ internal sensor | ✅ internal sensor (IN18) |
| delay / now | ✅ | ✅ hardware timer | ✅ hardware timer (TIM5) |
| serialReadByte | ✅ | ✅ USB serial input | ✅ USB serial input |
| i2c/spi/uart byte ops | ✅ (recorded) | ✅ register-level (I2C0/1, SPI0/1, UART0/1; any bus, configurable pins) | ✅ register-level (I2C1/SPI1/USART1) |

The emulator is the complete, tested reference for every command. Both boards now
implement the I2C/SPI/UART buses at the register level — on the Pico you can pick
any bus by number and choose its pins with `i2cConfig`/`spiConfig`/`uartConfig`
(defaults: I2C0 GP4/5, SPI0 GP18/19/16, UART0 GP0/1). A missing or stuck device
times out quickly and returns 0, so the board never hangs. The on-silicon timing
check for both boards is the remaining hardware step.
