// Simplest Black Pill demo: blink the on-board LED (PC13, active-low) and
// breathe a real PWM pin (PA0 / TIM2_CH1). No imports — copy onto the drive as
// MAIN.TS:  make blackpill-push SRC=examples/board/blackpill-blink.ts
pinMode(LED, 1); // PC13 as output

let duty: number = 0;
let step: number = 4096;
let on: number = 0;

while (true) {
    analogWrite(PA0, duty); // PA0 breathes via PWM
    duty = duty + step;
    if (duty >= 65535) { step = 0 - step; }
    if (duty <= 0) {
        step = 0 - step;
        on = 1 - on;
        digitalWrite(LED, on); // 0 lights the active-low LED
    }
    delay(20);
}
