// MTSC-1 built-in API for the STM32F411 "Black Pill" board.
// Include this file (instead of mtsc.d.ts) for editor help on a Black Pill.
//   tsconfig: { "compilerOptions": { "types": [], "lib": ["ES2020"] },
//              "include": ["ts/types/blackpill.d.ts", "your-code.ts"] }
//
// Pins encode as `port * 16 + pin` (PA0=0…PA15=15, PB0=16…, PC0=32…, PC13=45).

/** Set a pin's mode. mode: 0 = input, 1 = output, 2 = input with pull-up. */
// Module form: `export {}` makes this a module; `declare global` keeps
// the API as ambient globals (call `neopixel(...)` etc. without importing).
export {};

declare global {
    function pinMode(pin: number, mode: number): void;
/** Set a digital output pin. level: 0 = low, 1 = high. */
    function digitalWrite(pin: number, level: number): void;
/** Read a digital input pin. Returns 0 or 1. */
    function digitalRead(pin: number): number;
/** PWM duty on a timer pin (PA0/TIM2_CH1); the LED (PC13) is on/off. 0..65535. */
    function analogWrite(pin: number, duty: number): void;
/** Read an analog input (ADC1). Returns 0 .. 4095. */
    function analogRead(pin: number): number;
/** Wait for the given number of milliseconds. */
    function delay(ms: number): void;
/** Write one byte to an I2C device (I2C1: PB6=SCL, PB7=SDA). */
    function i2cWriteByte(bus: number, addr: number, byte: number): void;
/** Read one byte from an I2C device (I2C1). */
    function i2cReadByte(bus: number, addr: number): number;
/** Send one byte over SPI (SPI1: PA5=SCK, PA6=MISO, PA7=MOSI), return received. */
    function spiTransfer(bus: number, byte: number): number;
/** Write one byte to a UART (USART1: PA9=TX, PA10=RX, 115200). */
    function uartWriteByte(port: number, byte: number): void;
/** Read the STM32's internal temperature sensor, in degrees Celsius. */
    function temperatureC(): number;
/** Read one byte the host sent over USB serial, or -1 if none is waiting. */
    function serialReadByte(): number;

/** Print to the USB serial console. */
    const console: { log(...args: unknown[]): void };

// --- STM32F411 "Black Pill" pin names ---
/** On-board LED — PC13 (active-low: write 0 to light it). Encoded 45. */
    const LED: number;
/** PA0 — ADC1_IN0 and TIM2_CH1 (PWM). Encoded 0. Also `A0`. */
    const PA0: number;
    const A0: number;
/** PA1 — ADC1_IN1 / TIM2_CH2. Encoded 1. */
    const PA1: number;
    const A1: number;
/** PA2 — ADC1_IN2 / USART2_TX. Encoded 2. */
    const PA2: number;
    const A2: number;
/** PA5 — SPI1_SCK. Encoded 5. */
    const PA5: number;
/** PA6 — SPI1_MISO. Encoded 6. */
    const PA6: number;
/** PA7 — SPI1_MOSI. Encoded 7. */
    const PA7: number;
/** PA9 — USART1_TX. Encoded 9. */
    const PA9: number;
/** PA10 — USART1_RX. Encoded 10. */
    const PA10: number;
/** PB6 — I2C1_SCL. Encoded 22. */
    const PB6: number;
/** PB7 — I2C1_SDA. Encoded 23. */
    const PB7: number;
/** On-board LED, by its name. PC13, encoded 45. */
    const PC13: number;

// Every P<A..H><0..15> name is available (encoded `port*16 + pin`); only the
// commonly-used ones are documented above.
}
