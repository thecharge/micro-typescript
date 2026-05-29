// Talk to an I2C device: write one byte, then read one byte back.
i2cWriteByte(0, 60, 1);                 // bus 0, address 60 (0x3C), byte 1
let b: number = i2cReadByte(0, 60);
console.log("I2C read: " + b);
return b;
