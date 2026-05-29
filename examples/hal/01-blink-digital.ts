// Blink the LED on and off using a digital pin.
pinMode(LED, 1);          // 1 = output
let on: number = 0;
while (true) {
    on = 1 - on;          // flip between 0 and 1
    digitalWrite(LED, on);
    delay(500);           // wait half a second
}
