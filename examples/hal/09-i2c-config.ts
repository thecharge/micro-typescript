// Choose the I2C0 pins and speed, then write a byte.
i2cConfig(0, 4, 5, 100000);   // SDA=GP4, SCL=GP5, 100 kHz
i2cWriteByte(0, 60, 1);       // address 60 (0x3C), byte 1
return 0;
