// Host-controlled board demo. The host (examples/host/control.js) sends one
// character over the USB serial port; the board reacts and replies.
//   '1' (49) = LED on      '0' (48) = LED off
//   't' (116) = report temperature   'a' (97) = report ADC reading on A0
analogWrite(LED, 0);
while (true) {
    let b: number = serialReadByte();
    if (b === 49) { analogWrite(LED, 65535); console.log("LED on"); }
    if (b === 48) { analogWrite(LED, 0); console.log("LED off"); }
    if (b === 116) { console.log("temp=" + temperatureC()); }
    if (b === 97) { console.log("adc=" + analogRead(A0)); }
}
