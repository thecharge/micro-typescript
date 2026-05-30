// Choose the SPI0 pins and speed, then transfer a byte.
spiConfig(0, 18, 19, 16, 1000000);  // SCK=GP18, TX=GP19, RX=GP16, 1 MHz
let got: number = spiTransfer(0, 255);
console.log("spi got " + got);
return got;
