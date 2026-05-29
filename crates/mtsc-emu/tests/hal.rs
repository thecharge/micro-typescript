//! One test per HAL built-in, plus strings — all via TypeScript source.

use mtsc_emu::{run_source, run_source_on};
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
