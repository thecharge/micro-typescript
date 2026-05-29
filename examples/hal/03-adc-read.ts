// Read an analog input and print it. Try turning a knob on A0.
let value: number = analogRead(A0);
console.log("A0 reading: " + value);
return value;
