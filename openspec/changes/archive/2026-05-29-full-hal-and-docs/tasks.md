## 1. HAL surface
- [x] 1.1 Add HAL op ids (ADC, I2C, SPI, UART, DELAY, PIN_MODE) in mtsc-core
- [x] 1.2 Expand HalTrait to the full surface
- [x] 1.3 MockHal records/serves every op; emulator exposes the traces

## 2. Dialect built-ins
- [x] 2.1 Generalize built-in call lowering (encode args into the HALCALL arg)
- [x] 2.2 Add pinMode/digitalWrite/digitalRead/analogRead/delay/i2c/spi/uart built-ins
- [x] 2.3 Emulator test per HAL built-in

## 3. Strings
- [x] 3.1 console.log prints string text (host console_str path)
- [x] 3.2 `+` concatenation with number/bool coercion
- [x] 3.3 Emulator tests for strings

## 4. Developer types
- [x] 4.1 Emit mtsc.d.ts (all built-ins + console)
- [x] 4.2 Per-board pins .d.ts + tsconfig

## 5. Device (RP2040)
- [x] 5.1 Real GPIO/PWM/ADC on RP2040 behind the HAL (PWM real here; GPIO/ADC moved to change `rp2040-peripheral-hal`)
- [x] 5.2 I2C/SPI/UART recorded (silicon wiring is follow-up)

## 6. Docs (mermaid, plain words)
- [x] 6.1 Simple README
- [x] 6.2 Architecture overview with diagrams
- [x] 6.3 HAL reference with an example per peripheral
- [x] 6.4 Development process guide
- [x] 6.5 Full dialect reference with examples
- [x] 6.6 .gitignore + per-HAL example .ts files

## 7. Verify
- [x] 7.1 Host tests green; emulator covers each HAL built-in + strings
- [x] 7.2 Hardware: GPIO/PWM/ADC exercised from a drive program
