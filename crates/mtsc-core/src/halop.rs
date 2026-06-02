//! HAL operation selectors for `HALCALL` (VM-SPEC §9.1).
//!
//! `HALCALL A B C`: `B` selects the operation, `C` is the argument register,
//! the result lands in `R(A)`. These ids are the shared contract between the
//! compiler (which emits `HALCALL`), the engine, and HAL implementations.

/// `console.log(arg)` — host prints the value; returns `undefined`.
pub const CONSOLE_LOG: u16 = 0;
/// `gpio_set(pin_encoded)` — argument encodes pin and level; returns `undefined`.
pub const GPIO_SET: u16 = 1;
/// `gpio_get(pin)` — returns the pin level as a number (0/1).
pub const GPIO_GET: u16 = 2;
/// `now()` — returns a monotonic millisecond timestamp as a number.
pub const NOW: u16 = 3;
/// `analogWrite` — set PWM duty. Argument encodes `pin * 65536 + duty`
/// (duty 0..65535); returns `undefined`.
pub const PWM_SET: u16 = 4;
/// `analogRead(pin)` — returns the ADC reading (0..65535) as a number.
pub const ADC_READ: u16 = 5;
/// `i2cWriteByte(bus, addr, byte)` — argument `bus*65536 + addr*256 + byte`.
pub const I2C_WRITE: u16 = 6;
/// `i2cReadByte(bus, addr)` — argument `bus*256 + addr`; returns the byte read.
pub const I2C_READ: u16 = 7;
/// `spiTransfer(bus, byte)` — argument `bus*256 + byte`; returns the byte read.
pub const SPI_XFER: u16 = 8;
/// `uartWriteByte(port, byte)` — argument `port*256 + byte`.
pub const UART_WRITE: u16 = 9;
/// `delay(ms)` — busy/cooperative delay in milliseconds.
pub const DELAY: u16 = 10;
/// `pinMode(pin, mode)` — argument `pin*8 + mode` (0=input,1=output,2=input-pullup).
pub const PIN_MODE: u16 = 11;
/// `temperatureC()` — returns the chip temperature in Celsius.
pub const TEMP_READ: u16 = 12;
/// `serialReadByte()` — returns the next byte from the host serial, or -1.
pub const SERIAL_READ: u16 = 13;
/// `i2cConfig(bus, sda, scl, freq)` — `bus*2^40 + sda*2^32 + scl*2^24 + freq`.
pub const I2C_CONFIG: u16 = 14;
/// `spiConfig(bus, sck, tx, rx, freq)` — `bus*2^39 + sck*2^34 + tx*2^29 + rx*2^24 + freq`.
pub const SPI_CONFIG: u16 = 15;
/// `uartConfig(port, tx, rx, baud)` — `port*2^40 + tx*2^32 + rx*2^24 + baud`.
pub const UART_CONFIG: u16 = 16;
/// `neopixel(r, g, b)` — set the on-board addressable RGB LED (WS2812). The
/// argument packs the colour as `r*65536 + g*256 + b` (0xRRGGBB, each 0..255).
pub const WS2812: u16 = 17;

// --- Radio (WiFi / BLE). String-argument ops carry a string handle and are
// dispatched to `Host::hal_call_str`; the rest carry/return numbers. ---

/// `wifiSsid(name)` — set the WiFi SSID (string arg).
pub const WIFI_SSID: u16 = 18;
/// `wifiPassword(pw)` — set the WiFi password (string arg).
pub const WIFI_PASSWORD: u16 = 19;
/// `wifiConnect()` — join using the configured SSID/password.
pub const WIFI_CONNECT: u16 = 20;
/// `wifiStatus()` — 0 = disconnected, 1 = connecting, 2 = connected.
pub const WIFI_STATUS: u16 = 21;
/// `wifiIp()` — the IPv4 address as a packed `u32` (0 if not connected).
pub const WIFI_IP: u16 = 22;
/// `bleKeyboard(name)` — start advertising as a BLE HID keyboard (string arg).
pub const BLE_HID_START: u16 = 23;
/// `bleSendKey(code)` — send one HID usage code.
pub const BLE_SEND_KEY: u16 = 24;
/// `bleSendText(text)` — type a string as HID keystrokes (string arg).
pub const BLE_SEND_TEXT: u16 = 25;
/// `httpServe(html)` — register the HTML body the board serves over WiFi (the
/// page is defined in TypeScript; string arg).
pub const HTTP_SERVE: u16 = 26;
/// `httpParam()` — the `?rgb=` value from the last HTTP request as a number
/// (0xRRGGBB), or -1 if none since the last call.
pub const HTTP_PARAM: u16 = 27;
