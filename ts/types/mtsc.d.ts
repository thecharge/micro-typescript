// MTSC-1 built-in API — include this file for editor help.
//   tsconfig: { "compilerOptions": { "types": [], "lib": ["ES2020"] },
//              "include": ["ts/types/mtsc.d.ts", "your-code.ts"] }

/** Set a pin's mode. mode: 0 = input, 1 = output, 2 = input with pull-up. */
declare function pinMode(pin: number, mode: number): void;
/** Set a digital output pin. level: 0 = low, 1 = high. */
declare function digitalWrite(pin: number, level: number): void;
/** Read a digital input pin. Returns 0 or 1. */
declare function digitalRead(pin: number): number;
/** Set PWM (analog-like) output. duty: 0 (off) .. 65535 (full). */
declare function analogWrite(pin: number, duty: number): void;
/** Read an analog input (ADC). Returns 0 .. 65535. */
declare function analogRead(pin: number): number;
/** Set the on-board addressable RGB LED (WS2812). r, g, b each 0 .. 255. */
declare function neopixel(r: number, g: number, b: number): void;
/** Wait for the given number of milliseconds. */
declare function delay(ms: number): void;
/** Milliseconds since the board started (monotonic). */
declare function now(): number;
/** Write one byte to an I2C device. */
declare function i2cWriteByte(bus: number, addr: number, byte: number): void;
/** Read one byte from an I2C device. */
declare function i2cReadByte(bus: number, addr: number): number;
/** Send one byte over SPI and return the byte received. */
declare function spiTransfer(bus: number, byte: number): number;
/** Write one byte to a UART (serial) port. */
declare function uartWriteByte(port: number, byte: number): void;
/** Read the chip's built-in temperature sensor, in degrees Celsius. */
declare function temperatureC(): number;
/** Read one byte the host sent over USB serial, or -1 if none is waiting. */
declare function serialReadByte(): number;

/** Choose the pins and speed for an I2C bus (0 or 1). */
declare function i2cConfig(bus: number, sda: number, scl: number, freq: number): void;
/** Choose the pins and speed for an SPI bus (0 or 1). */
declare function spiConfig(bus: number, sck: number, tx: number, rx: number, freq: number): void;
/** Choose the pins and speed for a UART port (0 or 1). */
declare function uartConfig(port: number, tx: number, rx: number, baud: number): void;

/** Print to the USB serial console. */
declare const console: { log(...args: unknown[]): void };

// --- Radio (WiFi / BLE). Functional only on a radio-capable build (e.g. the
// ESP32 `radio` profile); elsewhere the calls surface a named unavailability
// reason. Flat built-ins, consistent with the rest of the HAL API. ---

/** Set the WiFi SSID to join (call before wifiConnect). */
declare function wifiSsid(ssid: string): void;
/** Set the WiFi password (call before wifiConnect). */
declare function wifiPassword(password: string): void;
/** Join the network using the configured SSID/password. */
declare function wifiConnect(): void;
/** Connection state: 0 = disconnected, 1 = connecting, 2 = connected. */
declare function wifiStatus(): number;
/** The assigned IPv4 address as a packed 32-bit number (0 if not connected). */
declare function wifiIp(): number;

/** Start advertising as a BLE HID keyboard with the given device name. */
declare function bleKeyboard(name: string): void;
/** Send one HID usage code. */
declare function bleSendKey(code: number): void;
/** Type a string as HID keystrokes. */
declare function bleSendText(text: string): void;

// --- HTTP server (radio profile): the page is defined in TypeScript ---
/** Register the HTML the board serves over WiFi (call each loop to update it). */
declare function httpServe(html: string): void;
/** The `?rgb=` value (0xRRGGBB) from the last request, or -1 if none. */
declare function httpParam(): number;

// --- Raspberry Pi Pico (RP2040) pin names ---
/** Onboard LED (GP25). */
declare const LED: number;
/** Analog input 0 (GP26). */
declare const A0: number;
/** Analog input 1 (GP27). */
declare const A1: number;
/** Analog input 2 (GP28). */
declare const A2: number;
