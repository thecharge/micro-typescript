//! ADC reads by channel and the internal temperature sensor, via registers.
//! The ADC must be brought out of reset/enabled once at boot (done in `main`
//! with `rp2040_hal::Adc::new`); here we just select a channel and read.

use rp_pico::hal::pac;

/// Map an analog pin to its ADC channel: GP26→0, GP27→1, GP28→2, GP29→3.
pub fn pin_to_channel(pin: u8) -> Option<u8> {
    match pin {
        26 => Some(0),
        27 => Some(1),
        28 => Some(2),
        29 => Some(3),
        _ => None,
    }
}

fn prepare_pad(pin: u8) {
    // SAFETY: disable the digital input/output on an analog pad.
    unsafe {
        let pads = &*pac::PADS_BANK0::ptr();
        pads.gpio(pin as usize).write(|w| {
            w.ie().clear_bit();
            w.od().set_bit();
            w
        });
    }
}

/// One-shot read of an ADC channel (0–4 incl. temp), 12-bit (0–4095).
pub fn read_channel(ch: u8) -> u16 {
    // SAFETY: select the channel, start one conversion, wait, read the result.
    unsafe {
        let adc = &*pac::ADC::ptr();
        adc.cs().modify(|_, w| w.ainsel().bits(ch).start_once().set_bit());
        while adc.cs().read().ready().bit_is_clear() {}
        adc.result().read().result().bits()
    }
}

/// Read an analog input pin (GP26–29). Returns 0 for non-analog pins.
pub fn analog_read(pin: u8) -> u16 {
    match pin_to_channel(pin) {
        Some(ch) => {
            prepare_pad(pin);
            read_channel(ch)
        }
        None => 0,
    }
}

/// Read the internal temperature sensor and convert to Celsius (datasheet).
pub fn read_temperature_c() -> f64 {
    // SAFETY: enable the temperature sensor bit before reading channel 4.
    unsafe {
        (*pac::ADC::ptr()).cs().modify(|_, w| w.ts_en().set_bit());
    }
    let raw = read_channel(4) as f64;
    let v = raw * 3.3 / 4096.0;
    27.0 - (v - 0.706) / 0.001721
}
