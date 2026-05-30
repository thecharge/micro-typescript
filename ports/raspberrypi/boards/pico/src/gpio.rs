//! GPIO for any pin 0..29 by number, using the RP2040 SIO / IO-bank / PADS
//! registers directly (the typed `rp2040-hal` pins cannot be selected by a
//! runtime number). Covers `pinMode`, `digitalWrite`, `digitalRead`.
//!
//! Mode: 0 = input, 1 = output, 2 = input with pull-up.

use rp_pico::hal::pac;

const FUNC_SIO: u8 = 5; // IO-bank function select value for SIO (software GPIO)

/// Configure a pin's direction and pulls.
pub fn set_mode(pin: u8, mode: u8) {
    if pin > 29 {
        return;
    }
    // SAFETY: we only touch the GPIO control registers for one pin; these
    // register blocks are not owned elsewhere for raw GPIO use.
    unsafe {
        let io = &*pac::IO_BANK0::ptr();
        let pads = &*pac::PADS_BANK0::ptr();
        let sio = &*pac::SIO::ptr();

        // Route the pin to SIO (software-controlled GPIO).
        io.gpio(pin as usize).gpio_ctrl().write(|w| w.funcsel().bits(FUNC_SIO));

        // Enable input, set pulls.
        pads.gpio(pin as usize).write(|w| {
            w.ie().set_bit(); // input enable
            w.od().clear_bit(); // output not disabled
            match mode {
                2 => {
                    w.pue().set_bit();
                    w.pde().clear_bit();
                }
                _ => {
                    w.pue().clear_bit();
                    w.pde().clear_bit();
                }
            }
            w
        });

        let mask = 1u32 << pin;
        if mode == 1 {
            sio.gpio_oe_set().write(|w| w.bits(mask)); // output enable
        } else {
            sio.gpio_oe_clr().write(|w| w.bits(mask)); // input
        }
    }
}

/// Set an output pin high (true) or low (false).
pub fn write(pin: u8, level: bool) {
    if pin > 29 {
        return;
    }
    let mask = 1u32 << pin;
    // SAFETY: single GPIO bit set/clear via the atomic SIO registers.
    unsafe {
        let sio = &*pac::SIO::ptr();
        if level {
            sio.gpio_out_set().write(|w| w.bits(mask));
        } else {
            sio.gpio_out_clr().write(|w| w.bits(mask));
        }
    }
}

/// Read a pin's level (true = high).
pub fn read(pin: u8) -> bool {
    if pin > 29 {
        return false;
    }
    // SAFETY: read-only access to the SIO input register.
    unsafe {
        let sio = &*pac::SIO::ptr();
        (sio.gpio_in().read().bits() >> pin) & 1 != 0
    }
}
