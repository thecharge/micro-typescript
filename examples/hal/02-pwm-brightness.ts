// Set the LED to half brightness with PWM (no blinking).
// duty goes from 0 (off) to 65535 (full). 32768 is about half.
analogWrite(LED, 32768);
console.log("LED set to half brightness");
return 0;
