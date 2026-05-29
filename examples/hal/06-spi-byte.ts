// Send a byte over SPI and read the byte that comes back.
let got: number = spiTransfer(0, 255);  // bus 0, send 0xFF
console.log("SPI got: " + got);
return got;
