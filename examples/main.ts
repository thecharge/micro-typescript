// Index: breathe the onboard LED (GP25) using the PwmLed class.
// EDIT ME: change `step` for speed, or `max` for peak brightness (0..65535).
import { PwmLed } from "./pwmled";

let led = new PwmLed(25);
let max: number = 65535;
let step: number = 2048;
let duty: number = 0;

while (true) {
    led.setBrightness(duty);
    duty = duty + step;
    if (duty >= max) { step = 0 - step; }
    if (duty <= 0) { step = 0 - step; }
}
