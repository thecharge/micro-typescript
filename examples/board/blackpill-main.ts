// MTSC-1 Black Pill. Edit, SAVE; recompiles on-chip.
// LED = PC13 (on-board). PA0 = TIM2_CH1 (PWM).
import { PwmLed } from "./pwmled";

let led = new PwmLed(0); // PA0 breathes
let max: number = 65535;
let step: number = 2048;
let duty: number = 0;

pinMode(LED, 1);
let on: number = 0;

while (true) {
    led.setBrightness(duty);
    duty = duty + step;
    if (duty >= max) { step = 0 - step; on = 1 - on; digitalWrite(LED, on); }
    if (duty <= 0) { step = 0 - step; }
}
