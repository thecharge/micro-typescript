// MTSC-1 Black Pill. Edit `rate` and SAVE — the board recompiles on-chip and
// the on-board LED (PC13) blink speed changes. Bigger = slower.
// (No delay(): paces off the VM loop so USB keeps being serviced.)
pinMode(LED, 1);

let on: number = 0;
let n: number = 0;
let rate: number = 300;

while (true) {
    n = n + 1;
    if (n >= rate) {
        n = 0;
        on = 1 - on;
        digitalWrite(LED, on); // PC13 active-low: 0 = lit
    }
}
