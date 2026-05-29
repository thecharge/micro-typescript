use mtsc_emu::run_source;

#[test]
fn analog_write_records_pwm() {
    // Ramp the LED (pin 25) brightness in a loop — this is the PWM-from-TS path.
    let src = "let d = 0; while (d <= 200) { analogWrite(25, d); d = d + 100; } return d;";
    let r = run_source(src).unwrap();
    // duties written: 0, 100, 200 on pin 25
    assert_eq!(r.pwm_writes, vec![(25, 0), (25, 100), (25, 200)]);
    assert!(r.trap.is_none());
}

#[test]
fn analog_write_encoding_pin_and_duty() {
    let r = run_source("analogWrite(25, 512); return 0;").unwrap();
    assert_eq!(r.pwm_writes, vec![(25u16, 512u16)]);
}

#[test]
fn class_over_pwm_across_two_files() {
    let pwmled = "export class PwmLed { constructor(pin) { this.pin = pin; } \
                  setBrightness(duty) { analogWrite(this.pin, duty); } }";
    let main = "import { PwmLed } from \"./pwmled\"; \
                let led = new PwmLed(25); \
                let d = 0; \
                while (d <= 300) { led.setBrightness(d); d = d + 100; } \
                return 0;";
    let r = mtsc_emu::run_files(main, &[("./pwmled", pwmled)]).unwrap();
    assert_eq!(r.pwm_writes, vec![(25, 0), (25, 100), (25, 200), (25, 300)]);
    assert!(r.trap.is_none(), "trap: {:?}", r.trap);
}
