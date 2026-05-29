// A PWM-controlled LED, built on the built-in std `analogWrite(pin, duty)`.
// Imported by main.ts. Edit freely — it recompiles on the device on save.
export class PwmLed {
    constructor(pin: number) {
        this.pin = pin;
    }
    setBrightness(duty: number) {
        analogWrite(this.pin, duty);
    }
}
