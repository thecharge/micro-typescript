// Choose the UART0 pins and speed, then send a byte.
uartConfig(0, 0, 1, 115200);  // TX=GP0, RX=GP1, 115200 baud
uartWriteByte(0, 65);         // 'A'
return 0;
