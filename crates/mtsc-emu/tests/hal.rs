//! One test per HAL built-in, plus strings — all via TypeScript source.

use mtsc_emu::{run_source, run_source_for, run_source_on, Board};
use mtsc_hal::MockHal;

#[test]
fn digital_write_and_pin_mode() {
    let r =
        run_source("pinMode(25, 1); digitalWrite(25, 1); digitalWrite(25, 0); return 0;").unwrap();
    assert_eq!(r.pin_modes, vec![(25, 1)]);
    assert_eq!(r.gpio_writes, vec![(25, true), (25, false)]);
}

#[test]
fn digital_read_returns_programmed_level() {
    let mut hal = MockHal::new();
    hal.gpio_inputs.push((16, true));
    let r = run_source_on("return digitalRead(16);", hal).unwrap();
    assert_eq!(r.result, Some(1.0));
}

#[test]
fn analog_write_pwm() {
    let r = run_source("analogWrite(25, 512); return 0;").unwrap();
    assert_eq!(r.pwm_writes, vec![(25, 512)]);
}

#[test]
fn string_hal_builtins_pass_text() {
    // String-argument builtins carry the text to the host via hal_call_str.
    let r = run_source(
        "wifiSsid(\"my-net\"); wifiPassword(\"secret\"); bleKeyboard(\"kbd\"); bleSendText(\"hi\"); return 0;",
    )
    .unwrap();
    // ops: WIFI_SSID=18, WIFI_PASSWORD=19, BLE_HID_START=23, BLE_SEND_TEXT=25
    assert_eq!(
        r.str_calls,
        vec![
            (18, "my-net".to_string()),
            (19, "secret".to_string()),
            (23, "kbd".to_string()),
            (25, "hi".to_string()),
        ]
    );
}

#[test]
fn numeric_radio_builtins_lower() {
    // wifiConnect/wifiStatus/wifiIp and bleSendKey lower to numeric HALCALLs.
    let r = run_source("wifiConnect(); bleSendKey(4); return wifiStatus();").unwrap();
    assert!(r.hal_calls.contains(&(20, 0.0)), "wifiConnect: {:?}", r.hal_calls); // WIFI_CONNECT
    assert!(r.hal_calls.contains(&(24, 4.0)), "bleSendKey: {:?}", r.hal_calls); // BLE_SEND_KEY
    assert!(r.hal_calls.iter().any(|&(op, _)| op == 21)); // WIFI_STATUS
}

#[test]
fn neopixel_lowers_to_ws2812() {
    // neopixel(r,g,b) lowers to HALCALL WS2812 (op 17) with arg = 0xRRGGBB.
    let r = run_source("neopixel(255, 128, 64); return 0;").unwrap();
    let expected = 255.0 * 65536.0 + 128.0 * 256.0 + 64.0; // 16744512
    assert!(
        r.hal_calls.contains(&(17, expected)),
        "neopixel should encode RRGGBB into one HALCALL: {:?}",
        r.hal_calls
    );
}

#[test]
fn analog_read_adc() {
    let mut hal = MockHal::new();
    hal.adc_inputs.push((26, 4095));
    let r = run_source_on("return analogRead(26);", hal).unwrap();
    assert_eq!(r.result, Some(4095.0));
}

#[test]
fn i2c_write_and_read() {
    let mut hal = MockHal::new();
    hal.i2c_inputs.push((0, 0x3c, 0xAB));
    let r = run_source_on("i2cWriteByte(0, 60, 1); return i2cReadByte(0, 60);", hal).unwrap();
    assert_eq!(r.i2c_writes, vec![(0, 60, 1)]);
    assert_eq!(r.result, Some(0xAB as f64));
}

#[test]
fn spi_transfer() {
    let mut hal = MockHal::new();
    hal.spi_inputs.push((0, 0x42));
    let r = run_source_on("return spiTransfer(0, 255);", hal).unwrap();
    assert_eq!(r.spi_writes, vec![(0, 255)]);
    assert_eq!(r.result, Some(0x42 as f64));
}

#[test]
fn uart_write_and_delay() {
    let r = run_source("uartWriteByte(0, 65); delay(100); delay(50); return 0;").unwrap();
    assert_eq!(r.uart_writes, vec![(0, 65)]);
    assert_eq!(r.delay_total_ms, 150);
}

#[test]
fn strings_print_and_concatenate() {
    let r = run_source("console.log(\"hello\"); console.log(\"duty=\" + 512); return 0;").unwrap();
    assert_eq!(r.console, vec!["hello".to_string(), "duty=512".to_string()]);
}

#[test]
fn string_concat_mixed_with_bool_and_number() {
    let r = run_source("console.log(\"x=\" + 1 + \" ok=\" + true); return 0;").unwrap();
    assert_eq!(r.console, vec!["x=1 ok=true".to_string()]);
}

#[test]
fn temperature_read() {
    let mut hal = mtsc_hal::MockHal::new();
    hal.temperature_c = 28.5;
    let r = run_source_on("return temperatureC();", hal).unwrap();
    assert_eq!(r.result, Some(28.5));
}

#[test]
fn serial_read_byte_then_minus_one() {
    let mut hal = mtsc_hal::MockHal::new();
    hal.serial_input = vec![b'A', b'B'];
    let src = "let a = serialReadByte(); let b = serialReadByte(); let c = serialReadByte(); \
               console.log(a); console.log(b); console.log(c); return 0;";
    let r = run_source_on(src, hal).unwrap();
    assert_eq!(r.console, vec!["65".to_string(), "66".to_string(), "-1".to_string()]);
}

#[test]
fn bus_config_records_pins_and_speed() {
    let r = run_source(
        "i2cConfig(0, 4, 5, 100000); spiConfig(1, 10, 11, 12, 1000000); uartConfig(0, 0, 1, 115200); return 0;",
    )
    .unwrap();
    assert_eq!(r.i2c_config, vec![(0, 4, 5, 100000)]);
    assert_eq!(r.spi_config, vec![(1, 10, 11, 12, 1000000)]);
    assert_eq!(r.uart_config, vec![(0, 0, 1, 115200)]);
}

#[test]
fn control_loop_reacts_to_host_bytes() {
    // The board control logic, terminating when input is exhausted (-1).
    let src = "analogWrite(LED, 0); \
        while (true) { \
            let b = serialReadByte(); \
            if (b === -1) { return 0; } \
            if (b === 49) { analogWrite(25, 65535); console.log(\"LED on\"); } \
            if (b === 48) { analogWrite(25, 0); console.log(\"LED off\"); } \
            if (b === 116) { console.log(\"temp=\" + temperatureC()); } \
        }";
    let mut hal = mtsc_hal::MockHal::new();
    hal.temperature_c = 28.5;
    hal.serial_input = vec![b'1', b't', b'0']; // on, temperature, off
                                               // Uses the `LED` pin name → compile for the Pico board (LED=25).
    let r = run_source_for(src, Board::Pico, hal).unwrap();
    assert_eq!(
        r.console,
        vec!["LED on".to_string(), "temp=28.5".to_string(), "LED off".to_string()]
    );
    // initial off (0), then on (65535), then off (0)
    assert_eq!(r.pwm_writes, vec![(25, 0), (25, 65535), (25, 0)]);
    assert!(r.trap.is_none(), "trap: {:?}", r.trap);
}
