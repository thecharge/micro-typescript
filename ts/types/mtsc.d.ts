// MTSC-1 built-in API — include this file for editor help.
//   tsconfig: { "compilerOptions": { "types": [], "lib": ["ES2020"] },
//              "include": ["ts/types/mtsc.d.ts", "your-code.ts"] }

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
/** Set PWM (analog-like) output. duty: 0 (off) .. 65535 (full). */
    function analogWrite(pin: number, duty: number): void;
/** Read an analog input (ADC). Returns 0 .. 65535. */
    function analogRead(pin: number): number;
/** Set the on-board addressable RGB LED (WS2812). r, g, b each 0 .. 255. */
    function neopixel(r: number, g: number, b: number): void;
/** Wait for the given number of milliseconds. */
    function delay(ms: number): void;
/** Milliseconds since the board started (monotonic). */
    function now(): number;
/** Write one byte to an I2C device. */
    function i2cWriteByte(bus: number, addr: number, byte: number): void;
/** Read one byte from an I2C device. */
    function i2cReadByte(bus: number, addr: number): number;
/** Send one byte over SPI and return the byte received. */
    function spiTransfer(bus: number, byte: number): number;
/** Write one byte to a UART (serial) port. */
    function uartWriteByte(port: number, byte: number): void;
/** Read the chip's built-in temperature sensor, in degrees Celsius. */
    function temperatureC(): number;
/** Read one byte the host sent over USB serial, or -1 if none is waiting. */
    function serialReadByte(): number;

/** Choose the pins and speed for an I2C bus (0 or 1). */
    function i2cConfig(bus: number, sda: number, scl: number, freq: number): void;
/** Choose the pins and speed for an SPI bus (0 or 1). */
    function spiConfig(bus: number, sck: number, tx: number, rx: number, freq: number): void;
/** Choose the pins and speed for a UART port (0 or 1). */
    function uartConfig(port: number, tx: number, rx: number, baud: number): void;

/** Print to the USB serial console. */
    const console: { log(...args: unknown[]): void };

// --- Radio (WiFi / BLE). Functional only on a radio-capable build (e.g. the
// ESP32 `radio` profile); elsewhere the calls surface a named unavailability
// reason. Flat built-ins, consistent with the rest of the HAL API. ---

/** Set the WiFi SSID to join (call before wifiConnect). */
    function wifiSsid(ssid: string): void;
/** Set the WiFi password (call before wifiConnect). */
    function wifiPassword(password: string): void;
/** Join the network using the configured SSID/password. */
    function wifiConnect(): void;
/** Connection state: 0 = disconnected, 1 = connecting, 2 = connected. */
    function wifiStatus(): number;
/** The assigned IPv4 address as a packed 32-bit number (0 if not connected). */
    function wifiIp(): number;

/** Start advertising as a BLE HID keyboard with the given device name. */
    function bleKeyboard(name: string): void;
/** Send one HID usage code. */
    function bleSendKey(code: number): void;
/** Type a string as HID keystrokes. */
    function bleSendText(text: string): void;

// --- HTTP server (radio profile): the page is defined in TypeScript ---
/** Register the HTML the board serves over WiFi (call each loop to update it). */
    function httpServe(html: string): void;
/** The `?rgb=` value (0xRRGGBB) from the last request, or -1 if none. */
    function httpParam(): number;

// --- Raspberry Pi Pico (RP2040) pin names ---
/** Onboard LED (GP25). */
    const LED: number;
/** Analog input 0 (GP26). */
    const A0: number;
/** Analog input 1 (GP27). */
    const A1: number;
/** Analog input 2 (GP28). */
    const A2: number;
}
