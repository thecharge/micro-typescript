// Edit `rate` and SAVE — recompiles on-chip; LED blink + serial beat change.
pinMode(LED, 1);
let on: number = 0;
let n: number = 0;
let rate: number = 300;
while (true) {
    n = n + 1;
    if (n >= rate) {
        n = 0;
        on = 1 - on;
        digitalWrite(LED, on);
        console.log("blink");
    }
}
