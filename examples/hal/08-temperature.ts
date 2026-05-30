// Read the RP2040's built-in temperature sensor and print it.
let t: number = temperatureC();
console.log("chip temperature = " + t + " C");
return t;
