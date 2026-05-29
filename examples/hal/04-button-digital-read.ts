// Read a button on pin 16 and turn the LED on while it is pressed.
pinMode(16, 2);   // 2 = input with pull-up
pinMode(LED, 1);  // output
while (true) {
    let pressed: number = digitalRead(16);
    digitalWrite(LED, pressed);
    delay(20);
}
