// Breathe the on-board LED (GP25 Pico / PC13 Pill) ~2s. EDIT step/ms for speed.
import { PwmLed } from "./pwmled";

let led = new PwmLed(LED);
let max: number = 65535;
let step: number = 512;
let duty: number = 0;

while (true) {
  led.setBrightness(duty);
  delay(8);
  duty = duty + step;
  if (duty > max) { duty = max; step = 0 - step; }
  if (duty < 0) { duty = 0; step = 0 - step; }
}
